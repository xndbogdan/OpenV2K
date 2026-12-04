//! Owned Section-3 materials for a software backend.
//!
//! Retail binds pointers into the loaded resource block; the port keeps each
//! bound record's texels and palette in an [`OwnedMaterial`] and hands the
//! raster a [`MaterialView`] of it. Indexed materials keep their authored
//! bytes and palette words. Images that only exist as RGBA in the port are
//! stored as raw display-format texels, which the raw span rows and the
//! sprite blit draw exactly like the palette words they came from.

use std::sync::Arc;

use super::material::{flags, MaterialId, MaterialSource, MaterialView, ATLAS_STRIDE};
use crate::renderer::{NativeSprite, NativeTexels};

/// Texel words and palette of one bound material.
#[derive(Debug, Clone)]
pub struct OwnedMaterial {
    pub flags: u16,
    pub shade_count: u16,
    pub width: u16,
    pub height: u16,
    /// Rows of [`ATLAS_STRIDE`] bytes; the texel pointer is `atlas[origin]`.
    pub atlas: Arc<[u8]>,
    pub origin: usize,
    /// Display-format palette block shared with the record's neighbours
    /// (empty for raw materials), and where this record's palette starts.
    pub palette: Arc<[u16]>,
    pub palette_start: usize,
}

/// RGB565 of an RGBA8 pixel, keeping the top bits of each channel.
#[inline]
pub fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    (u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3)
}

/// RGBA8 of an RGB565 pixel with the usual bit replication.
#[inline]
pub fn rgba8(pixel: u16) -> [u8; 4] {
    let r = (pixel >> 11) as u8;
    let g = ((pixel >> 5) & 0x3F) as u8;
    let b = (pixel & 0x1F) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
        0xFF,
    ]
}

impl OwnedMaterial {
    /// A raw material from RGBA8 pixels. Fully transparent pixels become the
    /// zero key; opaque pixels that would encode as zero become `0x0001`
    /// so a keyed draw keeps them (retail keys the texel index, not its
    /// colour). Images wider than 1024 pixels are cropped to the atlas row.
    pub fn raw_from_rgba(rgba: &[u8], width: u32, height: u32, extra_flags: u16) -> Self {
        let columns = (width as usize).min(ATLAS_STRIDE / 2);
        let rows = height as usize;
        let mut atlas = vec![0u8; ATLAS_STRIDE * rows];
        let mut keyed = false;
        for y in 0..rows {
            for x in 0..columns {
                let at = (y * width as usize + x) * 4;
                let Some(pixel) = rgba.get(at..at + 4) else {
                    continue;
                };
                let word = if pixel[3] == 0 {
                    keyed = true;
                    0
                } else {
                    rgb565(pixel[0], pixel[1], pixel[2]).max(1)
                };
                let byte = y * ATLAS_STRIDE + x * 2;
                atlas[byte..byte + 2].copy_from_slice(&word.to_le_bytes());
            }
        }
        let mut material_flags = flags::RAW | extra_flags;
        if keyed {
            material_flags |= flags::KEYED;
        }
        Self {
            flags: material_flags,
            shade_count: 0,
            width: columns as u16,
            height: rows as u16,
            atlas: atlas.into(),
            origin: 0,
            palette: Arc::from([]),
            palette_start: 0,
        }
    }

    /// An RGBA image as an indexed material: each distinct opaque colour
    /// becomes a palette entry and transparent texels take index 0 under the
    /// keyed flag. Retail's overlay sprites are indexed, and its indexed
    /// half-additive and additive rows read the destination where the raw
    /// ones do not. `None` for images with more than 255 opaque colours,
    /// which are left to the raw path.
    pub fn indexed_from_rgba(
        rgba: &[u8],
        width: u32,
        height: u32,
        extra_flags: u16,
    ) -> Option<Self> {
        let texels = width as usize * height as usize;
        // Index 0 stays reserved for transparent texels; pre-size for the
        // 256-entry cap so the table never rehashes.
        let mut palette = Vec::with_capacity(257);
        palette.push(0u16);
        let mut lookup = rustc_hash::FxHashMap::with_capacity_and_hasher(256, Default::default());
        let mut indices = Vec::with_capacity(texels);
        let mut keyed = false;
        for pixel in rgba.chunks_exact(4).take(texels) {
            if pixel[3] == 0 {
                keyed = true;
                indices.push(0);
                continue;
            }
            let word = rgb565(pixel[0], pixel[1], pixel[2]);
            let index = match lookup.get(&word) {
                Some(&index) => index,
                None if palette.len() < 256 => {
                    palette.push(word);
                    let index = (palette.len() - 1) as u8;
                    lookup.insert(word, index);
                    index
                }
                None => return None,
            };
            indices.push(index);
        }
        indices.resize(texels, 0);
        palette.resize(palette.len().div_ceil(16) * 16, 0);
        let keyed = if keyed { flags::KEYED } else { 0 };
        Some(Self::indexed(
            &indices,
            width,
            height,
            palette,
            extra_flags | keyed,
        ))
    }

    /// An indexed material from texel indices and display-format palette
    /// words (`rows × 16` entries, row 0 first).
    pub fn indexed(
        indices: &[u8],
        width: u32,
        height: u32,
        palette: Vec<u16>,
        material_flags: u16,
    ) -> Self {
        let columns = (width as usize).min(ATLAS_STRIDE);
        let rows = height as usize;
        let mut atlas = vec![0u8; ATLAS_STRIDE * rows];
        for y in 0..rows {
            let source = &indices[y * width as usize..][..columns];
            atlas[y * ATLAS_STRIDE..][..columns].copy_from_slice(source);
        }
        Self {
            flags: material_flags & !flags::RAW,
            shade_count: (palette.len() / 16) as u16,
            width: columns as u16,
            height: rows as u16,
            atlas: atlas.into(),
            origin: 0,
            palette: Arc::from(palette),
            palette_start: 0,
        }
    }

    /// A record registered through [`crate::Renderer::create_native_sprite`].
    pub fn from_native(sprite: &NativeSprite<'_>) -> Self {
        if let NativeTexels::Pooled {
            pool,
            origin,
            palette,
        } = &sprite.texels
        {
            return Self {
                flags: sprite.flags,
                shade_count: sprite.shade_count,
                width: sprite.width,
                height: sprite.height,
                atlas: pool.clone(),
                origin: *origin,
                palette: palette.block.clone(),
                palette_start: palette.start,
            };
        }
        let (width, height) = (usize::from(sprite.width), usize::from(sprite.height));
        let mut atlas = vec![0u8; ATLAS_STRIDE * height];
        let (palette, palette_start) = match &sprite.texels {
            NativeTexels::Indexed { indices, palette } => {
                let columns = width.min(ATLAS_STRIDE);
                for y in 0..height {
                    let row = indices.get(y * width..y * width + columns).unwrap_or(&[]);
                    atlas[y * ATLAS_STRIDE..][..row.len()].copy_from_slice(row);
                }
                (palette.block.clone(), palette.start)
            }
            NativeTexels::Pooled { .. } => unreachable!("handled above"),
            NativeTexels::Raw { words } => {
                let columns = width.min(ATLAS_STRIDE / 2);
                for y in 0..height {
                    for x in 0..columns {
                        let word = words.get(y * width + x).copied().unwrap_or(0);
                        let at = y * ATLAS_STRIDE + 2 * x;
                        atlas[at..at + 2].copy_from_slice(&word.to_le_bytes());
                    }
                }
                (Arc::from([]), 0)
            }
        };
        Self {
            flags: sprite.flags,
            shade_count: sprite.shade_count,
            width: sprite.width,
            height: sprite.height,
            atlas: atlas.into(),
            origin: 0,
            palette,
            palette_start,
        }
    }

    pub fn view(&self) -> MaterialView<'_> {
        MaterialView {
            flags: self.flags,
            shade_count: self.shade_count,
            width: self.width,
            height: self.height,
            atlas: &self.atlas,
            origin: self.origin,
            palette: self.palette.get(self.palette_start..).unwrap_or(&[]),
        }
    }
}

/// Materials addressed by [`MaterialId`], with reusable slots.
#[derive(Debug, Default)]
pub struct MaterialStore {
    slots: Vec<Option<OwnedMaterial>>,
    free: Vec<MaterialId>,
    /// Per slot, which insert bound it; a copy of the texels elsewhere is
    /// stale once this changes.
    serials: Vec<u32>,
    inserted: u32,
}

impl MaterialStore {
    pub fn insert(&mut self, material: OwnedMaterial) -> MaterialId {
        self.inserted = self.inserted.wrapping_add(1);
        if let Some(id) = self.free.pop() {
            self.slots[id as usize] = Some(material);
            self.serials[id as usize] = self.inserted;
            id
        } else {
            self.slots.push(Some(material));
            self.serials.push(self.inserted);
            (self.slots.len() - 1) as MaterialId
        }
    }

    pub fn serial(&self, id: MaterialId) -> u32 {
        self.serials.get(id as usize).copied().unwrap_or(0)
    }

    pub fn remove(&mut self, id: MaterialId) -> Option<OwnedMaterial> {
        let removed = self.slots.get_mut(id as usize)?.take();
        if removed.is_some() {
            self.free.push(id);
        }
        removed
    }

    pub fn get(&self, id: MaterialId) -> Option<&OwnedMaterial> {
        self.slots.get(id as usize)?.as_ref()
    }
}

impl MaterialSource for MaterialStore {
    fn material(&self, id: MaterialId) -> MaterialView<'_> {
        self.get(id)
            .unwrap_or_else(|| panic!("material {id} is not bound"))
            .view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_overlays_become_keyed_indexed_materials() {
        let rgba = [
            0, 0, 0, 0, // transparent
            248, 0, 0, 255, // red
            0, 0, 0, 255, // opaque black stays visible
            248, 0, 0, 255,
        ];
        let material = OwnedMaterial::indexed_from_rgba(&rgba, 2, 2, flags::ADDITIVE).unwrap();
        assert_eq!(material.flags, flags::ADDITIVE | flags::KEYED);
        let view = material.view();
        assert_eq!(&material.atlas[..2], &[0, 1]);
        assert_eq!(&material.atlas[ATLAS_STRIDE..ATLAS_STRIDE + 2], &[2, 1]);
        assert_eq!(&view.palette[..3], &[0, 0xF800, 0]);
        let many: Vec<u8> = (0..256u32)
            .flat_map(|i| [((i & 0x1F) << 3) as u8, ((i >> 5) << 2) as u8, 8, 255])
            .collect();
        assert!(OwnedMaterial::indexed_from_rgba(&many, 256, 1, 0).is_none());
    }

    #[test]
    fn pooled_materials_read_past_their_rectangle() {
        let pool: Arc<[u8]> = (0..3 * ATLAS_STRIDE).map(|i| i as u8).collect();
        let material = OwnedMaterial::from_native(&NativeSprite {
            flags: 0,
            shade_count: 1,
            width: 2,
            height: 1,
            texels: NativeTexels::Pooled {
                pool: pool.clone(),
                origin: ATLAS_STRIDE + 5,
                palette: crate::renderer::NativePalette {
                    block: Arc::from([0u16; 16]),
                    start: 0,
                },
            },
        });
        let view = material.view();
        assert_eq!(view.texel_byte(0), pool[ATLAS_STRIDE + 5]);
        assert_eq!(view.texel_byte(2), pool[ATLAS_STRIDE + 7]);
        assert_eq!(
            view.texel_byte(ATLAS_STRIDE as u32),
            pool[2 * ATLAS_STRIDE + 5]
        );
    }

    #[test]
    fn rgb565_round_trips_through_bit_replication() {
        for pixel in [0x0000u16, 0xFFFF, 0xF800, 0x07E0, 0x001F, 0x1234, 0xABCD] {
            let [r, g, b, _] = rgba8(pixel);
            assert_eq!(rgb565(r, g, b), pixel);
        }
    }

    #[test]
    fn raw_materials_key_transparency_and_keep_opaque_black() {
        let rgba = [0, 0, 0, 0, 0, 0, 0, 255, 255, 0, 0, 255];
        let material = OwnedMaterial::raw_from_rgba(&rgba, 3, 1, 0);
        assert_eq!(material.flags, flags::RAW | flags::KEYED);
        let view = material.view();
        assert_eq!(view.texel_word(0), 0);
        assert_eq!(view.texel_word(1), 1);
        assert_eq!(view.texel_word(2), 0xF800);
    }

    #[test]
    fn store_reuses_freed_slots() {
        let mut store = MaterialStore::default();
        let a = store.insert(OwnedMaterial::raw_from_rgba(&[0; 4], 1, 1, 0));
        let b = store.insert(OwnedMaterial::raw_from_rgba(&[0; 4], 1, 1, 0));
        assert_ne!(a, b);
        assert!(store.remove(a).is_some());
        assert_eq!(
            store.insert(OwnedMaterial::raw_from_rgba(&[0; 4], 1, 1, 0)),
            a
        );
    }
}
