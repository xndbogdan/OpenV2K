//! Faithful CPU reimplementation of V2000's 16-bpp software raster.
//!
//! Retail draws every queued primitive through the Graph2D fill table that
//! `FUN_00480D10` installs for a 16-bpp software surface: a slot handler
//! decodes the primitive packet into raster vertices, the polygon scan
//! converter `FUN_00472B20` walks and clips its edges, and a span filler
//! writes each scanline into the locked RGB565 surface. This module mirrors
//! that pipeline with the same integer arithmetic, state and quirks, so its
//! output can be compared byte for byte with the original. The contract and
//! its evidence are in `docs/re/SOFTWARE_RASTER.md`.

mod attr;
mod direct;
mod fixed;
mod fog;
mod format;
mod material;
pub mod model;
pub mod particle;
mod queue;
mod rows;
mod scan;
mod slots;
mod span;
mod state;
pub mod store;
pub mod terrain;
pub mod water;

pub(crate) use fixed::mul_q31;
pub use fog::FogRamp;
pub use format::PixelFormat;
pub use material::{
    flags as material_flags, MaterialId, MaterialSource, MaterialView, ATLAS_STRIDE,
};
pub use queue::{thunk_address, PrimitiveQueue, QueueCallback, QueueError, WORLD_ARENA_BYTES};
pub use rows::{SpanRow, TexelTable};
pub use slots::FillSlot;
pub use state::ClipRect;

use span::SpanTarget;
use state::RasterState;

/// An RGB565 surface with the retail pitch convention (bytes per row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface565 {
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub pixels: Vec<u16>,
}

/// A rim pixel of `FUN_004494A0`'s globe: four packed terrain words, and a
/// mask (1 to 14) of the ones the framebuffer stands in for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobeRimPixel {
    pub x: u16,
    pub y: u16,
    pub samples: [u16; 4],
    pub mask: u8,
}

/// Colour entry 15 as retail loads it into the RGB565 table: disk 0x3DEF with
/// green moved up one place, so green's low bit is clear too.
pub const GLOBE_HALF_MASK_RGB565: u16 = 0x7BCF;

impl GlobeRimPixel {
    /// 4498AE-449900: halve each word, then the two pairs; no shade. The mask
    /// is colour entry 15, which keeps every channel in its field.
    pub fn mix(self, framebuffer: u16) -> u16 {
        let half = |word: u32| (word >> 1) & u32::from(GLOBE_HALF_MASK_RGB565);
        let [a, b, c, d] = std::array::from_fn(|index| {
            half(u32::from(if self.mask & (1 << index) != 0 {
                framebuffer
            } else {
                self.samples[index]
            }))
        });
        (half(a + b) + half(c + d)) as u16
    }
}

impl Surface565 {
    /// Mix `rim` into this surface, nearest-scaled from `source` to `rect`.
    pub fn mix_globe_rim(
        &mut self,
        rim: &[GlobeRimPixel],
        source: [u32; 2],
        (x, y, width, height): (i32, i32, u32, u32),
    ) {
        for pixel in rim {
            // The destination columns whose nearest source column is this one.
            let span = |at: u16, from: u32, to: u32| {
                (u32::from(at) * to).div_ceil(from)..((u32::from(at) + 1) * to).div_ceil(from)
            };
            for dy in span(pixel.y, source[1], height) {
                for dx in span(pixel.x, source[0], width) {
                    let [Ok(px), Ok(py)] = [x + dx as i32, y + dy as i32].map(u32::try_from) else {
                        continue;
                    };
                    if px >= self.width || py >= self.height {
                        continue;
                    }
                    let at = py as usize * (self.pitch / 2) + px as usize;
                    self.pixels[at] = pixel.mix(self.pixels[at]);
                }
            }
        }
    }

    pub fn new(width: u32, height: u32) -> Self {
        Self::with_pitch(width, height, width as usize * 2)
    }

    pub fn with_pitch(width: u32, height: u32, pitch: usize) -> Self {
        assert!(pitch >= width as usize * 2 && pitch % 2 == 0);
        Self {
            width,
            height,
            pitch,
            pixels: vec![0; pitch / 2 * height as usize],
        }
    }

    pub fn row(&self, y: u32) -> &[u16] {
        let start = y as usize * (self.pitch / 2);
        &self.pixels[start..start + self.width as usize]
    }
}

/// Resolves the dword pixel arrays the word-image slot (`+0x1020`) copies.
pub trait WordImageSource {
    fn word_image(&self, id: u32) -> &[u32];
}

/// A source with no word images, for callers that never use `+0x1020`.
pub struct NoWordImages;

impl WordImageSource for NoWordImages {
    fn word_image(&self, id: u32) -> &[u32] {
        panic!("word image {id} requested from an empty source")
    }
}

/// The software raster's persistent state: the Graph2D block plus the
/// process globals its routines keep between primitives.
#[derive(Debug, Clone)]
pub struct SoftwareRaster {
    state: RasterState,
    fog: FogRamp,
    format: PixelFormat,
    /// ESP at a slot handler's first instruction. Only its effect on the
    /// scan converter's edge-record addresses is observable (the dither seed
    /// of shaded fillers); see [`state::ScanFrame`].
    handler_esp: u32,
}

impl SoftwareRaster {
    pub fn new(clip: ClipRect, format: PixelFormat, handler_esp: u32) -> Self {
        Self {
            state: RasterState::new(clip),
            fog: FogRamp::default(),
            format,
            handler_esp,
        }
    }

    pub fn clip(&self) -> ClipRect {
        self.state.clip
    }

    pub fn set_clip(&mut self, clip: ClipRect) {
        self.state.clip = clip;
    }

    pub fn fog(&self) -> &FogRamp {
        &self.fog
    }

    pub fn fog_mut(&mut self) -> &mut FogRamp {
        &mut self.fog
    }

    /// Graph2D `+0x10C8` after the last draw.
    pub fn dither_word(&self) -> u16 {
        self.state.dither
    }

    /// Graph2D `+0x20`: the span row the last polygon draw bound.
    pub fn span_row(&self) -> SpanRow {
        self.state.row
    }

    /// Draw one primitive packet through `slot`, as the queue thunk would.
    pub fn draw(
        &mut self,
        slot: FillSlot,
        packet: &[u8],
        surface: &mut Surface565,
        materials: &dyn MaterialSource,
        images: &dyn WordImageSource,
    ) {
        let mut target = SpanTarget {
            pixels: &mut surface.pixels,
            pitch: surface.pitch,
            width: surface.width,
            height: surface.height,
        };
        self.dispatch(slot, packet, &mut target, materials, images);
    }
}

#[cfg(test)]
mod globe_rim_tests {
    use super::*;

    #[test]
    fn globe_rim_mixes_halved_words_with_the_framebuffer() {
        // Two samples and two framebuffer words, truncated per field twice.
        let pixel = GlobeRimPixel {
            x: 0,
            y: 0,
            samples: [0xF800, 0x07E0, 0x001F, 0x001F],
            mask: 0b1100,
        };
        assert_eq!(pixel.mix(0xFFFF), 0xB58F);
        let mut surface = Surface565::new(3, 2);
        surface.pixels = vec![0xFFFF; 6];
        surface.mix_globe_rim(&[pixel], [1, 1], (1, 0, 2, 2));
        let mixed = pixel.mix(0xFFFF);
        assert_eq!(surface.pixels, [0xFFFF, mixed, mixed, 0xFFFF, mixed, mixed]);
    }
}
