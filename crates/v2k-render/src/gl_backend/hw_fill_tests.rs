//! Packets built as `software/slots.rs` reads them, against what retail's
//! Direct3D slots drew (`tests/fixtures/hardware_raster/`).

use serde_json::Value;

use super::*;
use crate::software::MaterialView;

const FULL: ClipRect = ClipRect {
    x0: 0,
    y0: 0,
    x1: 640,
    y1: 480,
};
const CORNERS: [[i32; 2]; 4] = [[10, 20], [110, 24], [104, 120], [14, 116]];

fn cases(fixture: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(fixture).unwrap()["cases"]
        .as_array()
        .unwrap()
        .clone()
}

fn material(flags: u16, width: u16, height: u16) -> Vec<MaterialView<'static>> {
    vec![MaterialView {
        flags,
        shade_count: 1,
        width,
        height,
        atlas: &[],
        origin: 0,
        palette: &[],
    }]
}

fn number(value: &Value) -> u32 {
    value.as_u64().unwrap() as u32
}

fn slot_of(case: &Value) -> FillSlot {
    let offset = number(&case["slot"]) as u16;
    FillSlot::ALL
        .into_iter()
        .find(|slot| slot.offset() == offset)
        .unwrap()
}

/// The packet of a fixture case, with material 0.
fn packet(case: &Value, corners: &[[i32; 2]]) -> [u8; 0x60] {
    let kind = case["kind"].as_str().unwrap();
    let count = corners.len();
    let mut packet = [0u8; 0x60];
    for (index, [x, y]) in corners.iter().enumerate() {
        packet[4 * index..4 * index + 2].copy_from_slice(&(*x as i16).to_le_bytes());
        packet[4 * index + 2..4 * index + 4].copy_from_slice(&(*y as i16).to_le_bytes());
    }
    let put = |packet: &mut [u8; 0x60], at: usize, value: u32| {
        packet[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    if !(kind.starts_with("textured") || kind.starts_with("mapped")) {
        let word = number(&case["colour_word"]) * 0x1_0001;
        put(&mut packet, 4 * count, word);
    }
    let at = 4 * count + 4;
    let lights = |packet: &mut [u8; 0x60], n: usize| {
        for index in 0..n {
            put(packet, at + 4 * index, number(&case["light"][index]));
        }
    };
    let fog = |packet: &mut [u8; 0x60], colour: usize, bytes: usize| {
        put(packet, colour, number(&case["fog_word"]) * 0x1_0001);
        for index in 0..count {
            packet[bytes + index] = number(&case["fog"][index]) as u8;
        }
    };
    let half = if case["half"].as_bool() == Some(true) {
        8
    } else {
        0
    };
    match kind {
        "flat" => packet[at] = half,
        "tinted" => {
            lights(&mut packet, 1);
            packet[at + 4] = half;
        }
        "fog" => {
            packet[at] = half;
            fog(&mut packet, at + 4, at + 8);
        }
        "lit_fog" | "vertex_lit_fog" => {
            let n = if kind == "lit_fog" { 1 } else { count };
            lights(&mut packet, n);
            packet[at + 4 * n] = half;
            fog(&mut packet, at + 4 * n + 4, at + 4 * n + 8);
        }
        "gouraud" => {
            lights(&mut packet, count);
            packet[at + 4 * count] = half;
        }
        "textured" => {}
        "textured_row" => lights(&mut packet, 1),
        "textured_fog" => fog(&mut packet, at + 4, at + 8),
        "textured_row_fog" => {
            lights(&mut packet, 1);
            fog(&mut packet, at + 8, at + 12);
        }
        _ => {
            lights(&mut packet, count);
            if kind == "textured_shaded_fog" {
                fog(&mut packet, at + 4 * count + 4, at + 4 * count + 8);
            }
            if kind.starts_with("mapped") {
                for (index, [u, v]) in [[0, 0], [32, 16], [24, 64], [8, 48]].iter().enumerate() {
                    put(&mut packet, 0x28 + 8 * index, u << 16);
                    put(&mut packet, 0x2C + 8 * index, v << 16);
                }
                if kind == "mapped_shaded_fog" {
                    fog(&mut packet, 0x48, 0x4C);
                }
            }
        }
    }
    packet
}

fn run(case: &Value, corners: &[[i32; 2]], clip: ClipRect) -> (Option<HwDraw>, Vec<HwVertex>) {
    let flags = case["flags"].as_u64().unwrap_or(0) as u16;
    let mut out = Vec::new();
    let draw = fill(
        slot_of(case),
        &packet(case, corners),
        &material(flags, 32, 64),
        clip,
        &mut out,
    );
    (draw, out)
}

fn argb([r, g, b, a]: [u8; 4]) -> u64 {
    u64::from(u32::from_be_bytes([a, r, g, b]))
}

#[test]
fn every_polygon_slot_draws_retails_colours() {
    let mut checked = 0;
    for case in cases(include_str!(
        "../../tests/fixtures/hardware_raster/vertices.json"
    )) {
        let count = case["diffuse"].as_array().unwrap().len();
        let (draw, out) = run(&case, &CORNERS[..count], FULL);
        let draw = draw.unwrap();
        assert_eq!(out.len(), 3 * (count - 2), "{case}");
        // The fan's own order: 0 1 2, 0 2 3.
        for (corner, at) in [0, 1, 2, 5].into_iter().take(count).enumerate() {
            let vertex = out[at];
            assert_eq!(vertex.position, CORNERS[corner].map(|v| v as f32));
            assert_eq!(
                (argb(vertex.diffuse), u64::from(vertex.fog) << 24),
                (
                    case["diffuse"][corner].as_u64().unwrap(),
                    case["specular"][corner].as_u64().unwrap()
                ),
                "{case} corner {corner}"
            );
            checked += 1;
        }
        if let Some([r, g, b]) = draw.fog_colour {
            assert_eq!(
                Some(u64::from(u32::from_be_bytes([0, r, g, b]))),
                case["fog_colour"].as_u64(),
                "{case}"
            );
        }
    }
    assert!(checked > 1300, "{checked}");
}

#[test]
fn textured_slots_set_retails_blend_and_fog() {
    let mut checked = 0;
    for mut case in cases(include_str!(
        "../../tests/fixtures/hardware_raster/states.json"
    )) {
        if case["flags"].is_null() || case["modulate_alpha"] != Value::Bool(true) {
            continue;
        }
        let count = if number(&case["slot"]) < 0x1080 { 3 } else { 4 };
        case["light"] = serde_json::json!([0, 0, 0, 0]);
        case["fog"] = serde_json::json!([0, 0, 0, 0]);
        case["fog_word"] = serde_json::json!(0);
        let (draw, out) = run(&case, &CORNERS[..count], FULL);
        let draw = draw.unwrap();
        let state = |id: u64| {
            case["states"]
                .as_array()
                .unwrap()
                .iter()
                .find(|state| state[0] == id)
                .map(|state| state[1].as_u64().unwrap())
                .unwrap()
        };
        assert_eq!(draw.additive, state(19) == 2 && state(20) == 2, "{case}");
        assert_eq!(draw.fog_colour.is_some(), state(28) == 1, "{case}");
        assert_eq!(
            u64::from(out[0].diffuse[3]),
            case["vertex_alpha"].as_u64().unwrap(),
            "{case}"
        );
        checked += 1;
    }
    assert!(checked > 100, "{checked}");
}

#[test]
fn clipped_and_split_draws_match_retail() {
    let (mut checked, mut split) = (0, 0);
    for case in cases(include_str!(
        "../../tests/fixtures/hardware_raster/clip.json"
    )) {
        let corners: Vec<[i32; 2]> = case["corners"]
            .as_array()
            .unwrap()
            .iter()
            .map(|point| [0, 1].map(|axis| point[axis].as_i64().unwrap() as i32))
            .collect();
        let edge = |index: usize| number(&case["clip"][index]) as i16;
        let clip = ClipRect {
            x0: edge(0),
            y0: edge(1),
            x1: edge(2),
            y1: edge(3),
        };
        let (draw, out) = run(&case, &corners, clip);
        let draws = case["draws"].as_array().unwrap();
        split += usize::from(draws.len() == 2);
        let mut expected = Vec::new();
        for fan in draws {
            let fan = fan.as_array().unwrap();
            for index in 2..fan.len() {
                expected.extend([&fan[0], &fan[index - 1], &fan[index]]);
            }
        }
        assert_eq!(draw.is_some(), !expected.is_empty(), "{case}");
        assert_eq!(out.len(), expected.len(), "{case}");
        for (vertex, retail) in out.iter().zip(expected) {
            let float = |index: usize| retail[index].as_f64().unwrap() as f32;
            let near = |a: f32, b: f32| (a - b).abs() < 1.0 / 1024.0;
            assert!(
                near(vertex.position[0], float(0))
                    && near(vertex.position[1], float(1))
                    && near(vertex.uv[0], float(4))
                    && near(vertex.uv[1], float(5)),
                "{vertex:?} {retail} {case}"
            );
            assert_eq!(
                (argb(vertex.diffuse), u64::from(vertex.fog) << 24),
                (retail[2].as_u64().unwrap(), retail[3].as_u64().unwrap()),
                "{case}"
            );
            checked += 1;
        }
    }
    assert!(checked > 1000 && split > 40, "{checked} {split}");
}

#[test]
fn lines_draw_nothing() {
    let mut out = Vec::new();
    for slot in [FillSlot::Line, FillSlot::FadedLine] {
        assert_eq!(fill(slot, &[1; 0x20], &Vec::new(), FULL, &mut out), None);
    }
    assert!(out.is_empty());
}

#[test]
fn only_a_small_half_additive_sprite_is_filtered() {
    let mut packet = [0u8; 8];
    packet[4..6].copy_from_slice(&600i16.to_le_bytes());
    packet[6..8].copy_from_slice(&20i16.to_le_bytes());
    let draw = |flags, width| {
        let mut out = Vec::new();
        let materials = material(flags, width, 16);
        let draw = fill(FillSlot::Sprite, &packet, &materials, FULL, &mut out).unwrap();
        (draw, out)
    };
    let half = material_flags::HALF_ADDITIVE;
    let (small, out) = draw(half, 64);
    assert!(small.filtered && !small.additive);
    assert_eq!(out[0].diffuse, [255, 255, 255, 0x80]);
    // Clipped at the right edge: 40 of its 64 texels.
    assert_eq!((out[1].position, out[1].uv), ([640.0, 20.0], [40.0, 0.0]));
    for flags in [0, material_flags::ADDITIVE, material_flags::KEYED] {
        let (copy, out) = draw(flags, 64);
        assert!(!copy.filtered && !copy.additive, "{flags:#x}");
        assert_eq!(out[0].diffuse, [255; 4]);
    }
    assert!(!draw(half, 257).0.filtered);
}
