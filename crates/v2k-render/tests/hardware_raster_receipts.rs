//! Retail's Direct3D ("Hardware") renderer, which OpenGL reproduces.
//!
//! `fixtures/hardware_raster/` records what the retail converters and fill
//! slots computed for generated inputs (private RE tooling running the
//! original instructions): synthetic inputs, computed numbers and digests.

use serde_json::Value;
use v2k_formats::sprites::{hardware_texture, HardwareTexels};
use v2k_render::hardware::{hardware_solid_color, hardware_textured_vertex, HARDWARE_GREY};

fn cases(fixture: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(fixture).unwrap()["cases"]
        .as_array()
        .unwrap()
        .clone()
}

fn mix(seed: u32, index: u32) -> u32 {
    let mut x = seed
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(index.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(0x632B_E5AB);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}

fn digest(words: &[u16]) -> String {
    let mut digest = 0xCBF2_9CE4_8422_2325u64;
    for byte in words.iter().flat_map(|word| word.to_le_bytes()) {
        digest = (digest ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    format!("{digest:016x}")
}

#[test]
fn direct3d_textures_match_the_retail_converters() {
    for case in cases(include_str!("fixtures/hardware_raster/converters.json")) {
        let number = |key: &str| case[key].as_u64().unwrap() as u32;
        let (flags, colours, seed) = (number("flags"), number("colours"), number("seed"));
        let size = (number("width") as usize, number("height") as usize);
        let mask = if flags & 8 != 0 { 0xBDEF } else { 0xFFFF };
        let words = |seed: u32, count: u32| -> Vec<u16> {
            (0..count)
                .map(|i| match mix(seed, i) % 11 {
                    0 => 0,
                    _ => (mix(seed, i + 7919) & mask) as u16,
                })
                .collect()
        };
        let count = (size.0 * size.1) as u32;
        let image = if flags & 2 != 0 {
            let texels = words(seed, count);
            hardware_texture(flags, size, HardwareTexels::Rgb555(&texels))
        } else {
            let mut indices: Vec<u8> = (0..count)
                .map(|i| (mix(seed ^ 0x3333, i) % colours) as u8)
                .collect();
            indices[0] = 0;
            let palette = words(seed ^ 0xA5A5, colours.max(0x200));
            hardware_texture(
                flags,
                size,
                HardwareTexels::Indexed {
                    indices: &indices,
                    palette: &palette,
                },
            )
        }
        .unwrap();
        assert_eq!(
            digest(&image),
            case["digest"].as_str().unwrap(),
            "flags {flags:#x} colours {colours} size {size:?} seed {seed:#x}"
        );
    }
}

#[test]
fn textured_vertices_match_the_retail_fill_slots() {
    let fixture = include_str!("fixtures/hardware_raster/vertices.json");
    let grey = &serde_json::from_str::<Value>(fixture).unwrap()["grey"];
    for (row, &level) in HARDWARE_GREY.iter().enumerate() {
        assert_eq!(
            grey[row].as_u64().unwrap() & 0xFF,
            u64::from(level),
            "row {row}"
        );
    }
    let mut checked = 0;
    for case in cases(fixture) {
        let kind = case["kind"].as_str().unwrap();
        if !kind.starts_with("textured") && !kind.starts_with("mapped") {
            continue;
        }
        let flags = case["flags"].as_u64().unwrap() as u32;
        let fogged = kind.ends_with("_fog");
        let corners = case["diffuse"].as_array().unwrap().len();
        for corner in 0..corners {
            let light = |index: usize| (case["light"][index].as_u64().unwrap() >> 24) as u8;
            let row = if kind.contains("_shaded") {
                Some(light(corner))
            } else if kind.contains("_row") {
                Some(light(0))
            } else {
                None
            };
            let fog = fogged.then(|| case["fog"][corner].as_u64().unwrap() as u8);
            let vertex = hardware_textured_vertex(flags, row, fog);
            assert_eq!(
                (
                    u64::from(vertex.alpha) << 24 | u64::from(vertex.grey) * 0x01_0101,
                    u64::from(vertex.fog_alpha) << 24,
                ),
                (
                    case["diffuse"][corner].as_u64().unwrap(),
                    case["specular"][corner].as_u64().unwrap(),
                ),
                "{kind} slot {} flags {flags:#x} corner {corner}",
                case["slot"]
            );
            checked += 1;
        }
    }
    assert!(checked > 900, "{checked}");
}

#[test]
fn untextured_vertices_match_the_retail_fill_slots() {
    let mut checked = 0;
    for case in cases(include_str!("fixtures/hardware_raster/vertices.json")) {
        let kind = case["kind"].as_str().unwrap();
        if kind.starts_with("textured") || kind.starts_with("mapped") {
            continue;
        }
        // Top five bits of each channel of an RGB565 packet word.
        let channels = |word: u64| {
            [(word >> 11) << 3, ((word >> 6) & 31) << 3, (word & 31) << 3].map(|v| v as u8)
        };
        let base = channels(case["colour_word"].as_u64().unwrap());
        let to = channels(case["fog_word"].as_u64().unwrap());
        let alpha: u64 = if case["half"].as_bool().unwrap() {
            0x80
        } else {
            0xFF
        };
        let lit = !matches!(kind, "flat" | "fog");
        for corner in 0..case["diffuse"].as_array().unwrap().len() {
            let light = if matches!(kind, "tinted" | "lit_fog") {
                0
            } else {
                corner
            };
            let row = lit.then(|| (case["light"][light].as_u64().unwrap() >> 24) as u8);
            let fade = case["fog"][corner].as_u64().unwrap() as u8;
            let fog = kind.ends_with("fog").then_some((fade, to));
            let [r, g, b] = hardware_solid_color(base, row, fog).map(u64::from);
            let fog_alpha = fog.map_or(255, |(fade, _)| u64::from(255 - fade));
            assert_eq!(
                (alpha << 24 | r << 16 | g << 8 | b, fog_alpha << 24),
                (
                    case["diffuse"][corner].as_u64().unwrap(),
                    case["specular"][corner].as_u64().unwrap(),
                ),
                "{kind} slot {} corner {corner}",
                case["slot"]
            );
            checked += 1;
        }
    }
    assert!(checked > 400, "{checked}");
}
