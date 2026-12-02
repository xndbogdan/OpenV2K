//! Retail's Direct3D textures in an atlas filled as packets first name a
//! material (retail's cache is `0x004AA8E0`/`0x004A7D30`): converted by
//! [`hardware_texture`]'s rules to ARGB1555 with the duplicated one-texel
//! border, then widened to RGBA8. CPU only; the batch uploads what is new.

use rustc_hash::FxHashMap;
use v2k_formats::sprites::hardware_image;

use crate::software::store::MaterialStore;
use crate::software::{material_flags, MaterialId, MaterialSource, MaterialView, ATLAS_STRIDE};

/// A page's side. A larger image gets a page of its own size.
const PAGE: u32 = 2048;

/// Past this many pages the atlas starts over: freed room is only reused by
/// images of the same size, so many world loads can strand it.
const MAX_PAGES: usize = 4;

/// Where a material's texels start, inside the border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Slot {
    pub page: usize,
    pub x: u32,
    pub y: u32,
}

/// Texels the batch still has to upload, border included.
#[derive(Debug)]
pub(super) struct Upload {
    pub page: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A shelf of a page: images side by side under one height.
#[derive(Debug)]
struct Shelf {
    y: u32,
    height: u32,
    used: u32,
}

#[derive(Debug)]
struct Page {
    width: u32,
    height: u32,
    shelves: Vec<Shelf>,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    serial: u32,
    slot: Slot,
    size: (u32, u32),
}

#[derive(Debug, Default)]
pub(super) struct HwAtlas {
    /// By material and whether it is the unfiltered sprite's copy.
    entries: FxHashMap<(MaterialId, bool), Entry>,
    pages: Vec<Page>,
    /// Freed rectangles by their bordered size.
    free: FxHashMap<(u32, u32), Vec<Slot>>,
}

impl HwAtlas {
    /// Call between frames, with no vertices pending.
    pub fn begin_frame(&mut self) {
        if self.pages.len() > MAX_PAGES {
            *self = Self::default();
        }
    }

    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    pub fn page_size(&self, page: usize) -> (u32, u32) {
        (self.pages[page].width, self.pages[page].height)
    }

    /// The material's place, and its texels if they are not up yet. `copy` is
    /// the keyed sprite copy, whose half-additive texels stay as stored.
    pub fn texture(
        &mut self,
        id: MaterialId,
        copy: bool,
        materials: &MaterialStore,
    ) -> Option<(Slot, Option<Upload>)> {
        let view = materials.material(id);
        let copy = copy && view.flags & material_flags::HALF_ADDITIVE != 0;
        let serial = materials.serial(id);
        if let Some(entry) = self.entries.get(&(id, copy)) {
            if entry.serial == serial {
                return Some((entry.slot, None));
            }
            // The id was freed and bound again.
            let stale = *entry;
            self.free.entry(stale.size).or_default().push(stale.slot);
            self.entries.remove(&(id, copy));
        }
        let rgba = convert(view, copy)?;
        let size = (u32::from(view.width) + 2, u32::from(view.height) + 2);
        let corner = self.allocate(size);
        let slot = Slot {
            page: corner.page,
            x: corner.x + 1,
            y: corner.y + 1,
        };
        self.entries
            .insert((id, copy), Entry { serial, slot, size });
        // Freed rectangles are kept as the same inner slot.
        let upload = Upload {
            page: slot.page,
            x: slot.x - 1,
            y: slot.y - 1,
            width: size.0,
            height: size.1,
            rgba,
        };
        Some((slot, Some(upload)))
    }

    /// The top left corner of a free `size` rectangle.
    fn allocate(&mut self, size: (u32, u32)) -> Slot {
        if let Some(inner) = self.free.get_mut(&size).and_then(Vec::pop) {
            return Slot {
                page: inner.page,
                x: inner.x - 1,
                y: inner.y - 1,
            };
        }
        let (width, height) = size;
        for (index, page) in self.pages.iter_mut().enumerate() {
            // A shelf not much taller than the image, else a new one below.
            if let Some(shelf) = page.shelves.iter_mut().find(|shelf| {
                shelf.height >= height
                    && shelf.height <= height + height / 2
                    && shelf.used + width <= page.width
            }) {
                let x = shelf.used;
                shelf.used += width;
                return Slot {
                    page: index,
                    x,
                    y: shelf.y,
                };
            }
            let top = page.shelves.last().map_or(0, |s| s.y + s.height);
            if top + height <= page.height && width <= page.width {
                page.shelves.push(Shelf {
                    y: top,
                    height,
                    used: width,
                });
                return Slot {
                    page: index,
                    x: 0,
                    y: top,
                };
            }
        }
        self.pages.push(Page {
            width: PAGE.max(width),
            height: PAGE.max(height),
            shelves: vec![Shelf {
                y: 0,
                height,
                used: width,
            }],
        });
        Slot {
            page: self.pages.len() - 1,
            x: 0,
            y: 0,
        }
    }
}

/// RGBA8 of the bordered ARGB1555 image.
fn convert(view: MaterialView<'_>, copy: bool) -> Option<Vec<u8>> {
    let flags = if copy {
        view.flags & !material_flags::HALF_ADDITIVE
    } else {
        view.flags
    };
    let raw = view.flags & material_flags::RAW != 0;
    let row = if view.flags & material_flags::ROW_28 != 0 {
        28 * 16
    } else {
        0
    };
    let image = hardware_image(
        u32::from(flags),
        (usize::from(view.width), usize::from(view.height)),
        |x, y| {
            let at = (y * ATLAS_STRIDE) as u32;
            if raw {
                let word = view.texel_word(at / 2 + x as u32);
                (word, word == 0)
            } else {
                let index = view.texel_byte(at + x as u32);
                (view.palette_word(row, u32::from(index)), index == 0)
            }
        },
    )?;
    let widen = |channel: u16| ((channel & 31) << 3 | (channel & 31) >> 2) as u8;
    Some(
        image
            .iter()
            .flat_map(|&word| {
                [
                    widen(word >> 10),
                    widen(word >> 5),
                    widen(word),
                    if word & 0x8000 != 0 { 255 } else { 0 },
                ]
            })
            .collect(),
    )
}

#[cfg(test)]
#[path = "hw_atlas_tests.rs"]
mod tests;
