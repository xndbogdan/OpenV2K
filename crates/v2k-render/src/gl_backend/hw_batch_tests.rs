use super::*;
use crate::software::material_flags;
use crate::software::store::OwnedMaterial;

const CLIP: ClipRect = ClipRect {
    x0: 0,
    y0: 0,
    x1: 640,
    y1: 480,
};

fn put(packet: &mut [u8], at: usize, value: u32) {
    packet[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// A triangle's three corners, then one dword (colour or material).
fn triangle(word: u32) -> [u8; 0x60] {
    let mut packet = [0u8; 0x60];
    for (index, [x, y]) in [[10i16, 10], [50, 10], [10, 50]].iter().enumerate() {
        packet[4 * index..4 * index + 2].copy_from_slice(&x.to_le_bytes());
        packet[4 * index + 2..4 * index + 4].copy_from_slice(&y.to_le_bytes());
    }
    put(&mut packet, 12, word);
    packet
}

fn material(width: u32, flags: u16) -> OwnedMaterial {
    OwnedMaterial::indexed(
        &vec![1; width as usize * 4],
        width,
        4,
        vec![0xFFFF; 16],
        flags,
    )
}

#[test]
fn untextured_draws_join_runs_and_only_a_new_page_starts_one() {
    let mut store = MaterialStore::default();
    let small = store.insert(material(4, 0));
    // As wide as a page plus its border: it takes a page of its own.
    let wide = store.insert(material(2048, 0));
    let mut stream = Stream::default();
    let solid = triangle(0xF800_F800);
    let draw = |stream: &mut Stream, slot, word: u32| {
        stream.push(slot, &triangle(word), &store, CLIP).is_some()
    };
    assert!(stream
        .push(FillSlot::FlatTriangle, &solid, &store, CLIP)
        .is_none());
    assert!(draw(&mut stream, FillSlot::TexturedTriangle, small));
    assert!(stream
        .push(FillSlot::FlatTriangle, &solid, &store, CLIP)
        .is_none());
    assert!(!draw(&mut stream, FillSlot::TexturedTriangle, small));
    assert!(draw(&mut stream, FillSlot::TexturedTriangle, wide));
    assert!(stream
        .push(FillSlot::FlatTriangle, &solid, &store, CLIP)
        .is_none());
    assert_eq!(
        stream.runs,
        [
            Run {
                depth: Depth::Off,
                page: Some(0),
                start: 0,
                end: 12
            },
            Run {
                depth: Depth::Off,
                page: Some(1),
                start: 12,
                end: 18
            },
        ]
    );
    let textured = stream.vertices[3];
    assert_eq!(textured.mode, [255, 0, 0, 0]);
    // The material's texels start inside its border at the page corner.
    assert_eq!(textured.uv, [1.0, 1.0]);
    assert_eq!(textured.position, [10.5, 10.5]);
    assert_eq!(stream.vertices[0].mode, [0; 4]);
    assert_eq!(stream.vertices[0].fog[3], 255);
}

#[test]
fn noted_depths_test_and_only_opaque_draws_write() {
    let mut store = MaterialStore::default();
    let glow = store.insert(material(4, material_flags::ADDITIVE));
    let mut stream = Stream::default();
    for (depth, slot, word) in [
        (Some([64, 128, 256, 0]), FillSlot::FlatTriangle, 0xF800_F800),
        (Some([128; 4]), FillSlot::TexturedTriangle, glow),
        (None, FillSlot::FlatTriangle, 0xF800_F800),
    ] {
        stream.corner_depth = depth;
        stream.push(slot, &triangle(word), &store, CLIP);
    }
    assert_eq!(
        stream.runs.iter().map(|run| run.depth).collect::<Vec<_>>(),
        [Depth::Write, Depth::Test, Depth::Off]
    );
    // Near plane -1, farther corners toward 1.
    let z: Vec<f32> = stream.vertices.iter().map(|vertex| vertex.z).collect();
    assert_eq!(z, [-1.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn an_additive_texture_says_so() {
    let mut store = MaterialStore::default();
    let glow = store.insert(material(4, material_flags::ADDITIVE));
    let mut stream = Stream::default();
    stream.push(FillSlot::TexturedTriangle, &triangle(glow), &store, CLIP);
    assert_eq!(stream.vertices[0].mode, [255, 255, 0, 0]);
    stream.clear();
    assert!(stream.vertices.is_empty() && stream.runs.is_empty());
}
