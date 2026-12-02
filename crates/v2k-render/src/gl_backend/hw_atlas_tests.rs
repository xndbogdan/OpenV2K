use v2k_formats::sprites::{hardware_texture, HardwareTexels};

use super::*;
use crate::software::store::OwnedMaterial;

/// A 2x2 indexed material: index 0 and three colours in row 0, others in row 28.
fn material(flags: u16) -> OwnedMaterial {
    let mut palette = vec![0u16; 29 * 16];
    palette[..4].copy_from_slice(&[0x0841, 0xF800, 0x07C0, 0x001F]);
    palette[28 * 16..28 * 16 + 4].copy_from_slice(&[0x0841, 0x001F, 0x001F, 0x001F]);
    OwnedMaterial::indexed(&[0, 1, 2, 3], 2, 2, palette, flags)
}

fn pixel(upload: &Upload, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * upload.width + x) * 4) as usize;
    upload.rgba[at..at + 4].try_into().unwrap()
}

#[test]
fn a_material_goes_up_once_with_its_border() {
    let mut store = MaterialStore::default();
    let id = store.insert(material(material_flags::KEYED));
    let mut atlas = HwAtlas::default();
    let (slot, upload) = atlas.texture(id, false, &store).unwrap();
    let upload = upload.unwrap();
    assert_eq!((slot.x, slot.y, upload.width, upload.height), (1, 1, 4, 4));
    // Keyed index 0 is clear; the border repeats the edge texels.
    assert_eq!(pixel(&upload, 0, 0), [0; 4]);
    assert_eq!(pixel(&upload, 1, 1), [0; 4]);
    assert_eq!(pixel(&upload, 3, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(&upload, 3, 3), [0, 0, 255, 255]);
    let (again, upload) = atlas.texture(id, false, &store).unwrap();
    assert!(again == slot && upload.is_none());
}

#[test]
fn flags_convert_as_retails_converters() {
    let mut store = MaterialStore::default();
    let mut atlas = HwAtlas::default();
    // Flag 4 takes palette row 28; flag 8 doubles the pre-halved texels.
    let row_28 = store.insert(material(material_flags::ROW_28));
    let upload = atlas.texture(row_28, false, &store).unwrap().1.unwrap();
    assert_eq!(pixel(&upload, 2, 1), [0, 0, 255, 255]);
    let half = store.insert(material(material_flags::HALF_ADDITIVE));
    let doubled = atlas.texture(half, false, &store).unwrap().1.unwrap();
    // The sprite's copy of the same record keeps the stored texels.
    let (slot, copy) = atlas.texture(half, true, &store).unwrap();
    let copy = copy.unwrap();
    assert_ne!(copy.rgba, doubled.rgba);
    assert_eq!(pixel(&copy, 1, 1), [8, 8, 8, 255]);
    assert_eq!(pixel(&doubled, 1, 1), [16, 16, 16, 255]);
    assert_eq!(atlas.texture(half, true, &store).unwrap().0, slot);
}

/// The atlas converts a stored record as the record's own converter does.
#[test]
fn indexed_records_match_the_formats_converter() {
    let words: Vec<u16> = vec![0x1234, 0x7FFF, 0x0421, 0x7C00];
    // The loader's 555 -> 565 words are what the store holds.
    let stored: Vec<u16> = words
        .iter()
        .map(|&word| ((word & 0x7FE0) << 1) | (word & 0x1F))
        .collect();
    let mut palette = vec![0u16; 16];
    palette[..4].copy_from_slice(&stored);
    for flags in [0, material_flags::KEYED, material_flags::HALF_ADDITIVE] {
        let retail = hardware_texture(
            u32::from(flags),
            (2, 2),
            HardwareTexels::Indexed {
                indices: &[0, 1, 2, 3],
                palette: &words,
            },
        )
        .unwrap();
        let material = OwnedMaterial::indexed(&[0, 1, 2, 3], 2, 2, palette.clone(), flags);
        let image = hardware_image(u32::from(flags), (2, 2), |x, y| {
            let index = material.view().texel_byte((y * ATLAS_STRIDE + x) as u32);
            (
                material.view().palette_word(0, u32::from(index)),
                index == 0,
            )
        })
        .unwrap();
        assert_eq!(image, retail, "{flags:#x}");
    }
}

#[test]
fn a_reused_id_goes_up_again_in_the_freed_room() {
    let mut store = MaterialStore::default();
    let mut atlas = HwAtlas::default();
    let first = store.insert(material(0));
    let (slot, _) = atlas.texture(first, false, &store).unwrap();
    store.remove(first);
    let second = store.insert(material(material_flags::KEYED));
    assert_eq!(second, first);
    let (again, upload) = atlas.texture(second, false, &store).unwrap();
    assert_eq!(again, slot);
    assert!(upload.is_some());
}

#[test]
fn full_shelves_and_pages_move_on() {
    let mut store = MaterialStore::default();
    let mut atlas = HwAtlas::default();
    let wide = |width: u32, height: u32| {
        OwnedMaterial::indexed(
            &vec![1; (width * height) as usize],
            width,
            height,
            vec![0; 16],
            0,
        )
    };
    let mut slots = Vec::new();
    for size in [(1022, 30), (1022, 30), (1022, 30), (2046, 2046), (2048, 4)] {
        let id = store.insert(wide(size.0, size.1));
        slots.push(atlas.texture(id, false, &store).unwrap().0);
    }
    let places: Vec<_> = slots.iter().map(|s| (s.page, s.x, s.y)).collect();
    assert_eq!(
        places,
        [(0, 1, 1), (0, 1025, 1), (0, 1, 33), (1, 1, 1), (2, 1, 1)]
    );
    assert_eq!(atlas.page_size(2), (2050, 2048));
}
