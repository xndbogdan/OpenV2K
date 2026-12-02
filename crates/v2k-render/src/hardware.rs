//! Retail's Direct3D ("Hardware") renderer, which the OpenGL backend follows.
//! Its textures come from `v2k_formats::sprites::hardware_texture`.

/// Table 0x4D5CA0: the vertex grey of a shade row.
pub const HARDWARE_GREY: [u8; 32] = [
    0x00, 0x0B, 0x16, 0x22, 0x2D, 0x39, 0x44, 0x50, 0x57, 0x5E, 0x65, 0x6D, 0x74, 0x7B, 0x83, 0x8A,
    0x91, 0x98, 0xA0, 0xA7, 0xAE, 0xB6, 0xBD, 0xC4, 0xCB, 0xD3, 0xDA, 0xE1, 0xE9, 0xF0, 0xF7, 0xFF,
];

/// The vertex grey of one shade row.
pub fn grey(row: u8) -> f32 {
    f32::from(HARDWARE_GREY[usize::from(row.min(31))]) / 255.0
}

/// What a textured fill slot puts in a vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareVertex {
    /// Every colour channel of the diffuse.
    pub grey: u8,
    pub alpha: u8,
    /// Specular alpha: 255 is clear of the fog.
    pub fog_alpha: u8,
}

/// The textured slots (0x484C20..0x492A10). `flags` are the material's
/// (`0x10` additive, `0x08` half), `row` the shade row (`None` for the
/// unshaded slots) and `fog` the corner's fog byte (`None` for the unfogged
/// slots). A fogged additive face fades in its colour, not in the fog.
pub fn hardware_textured_vertex(flags: u32, row: Option<u8>, fog: Option<u8>) -> HardwareVertex {
    let additive = flags & 0x10 != 0;
    let grey = match (row, fog.filter(|_| additive)) {
        (None, Some(fog)) => 255 - fog,
        (Some(row), Some(fog)) => {
            let up = u32::from(fog) + u32::from(fog >> 7);
            ((u32::from(row.min(31)) << 3) * (256 - up) >> 8) as u8
        }
        (None, None) => 255,
        (Some(row), None) => HARDWARE_GREY[usize::from(row.min(31))],
    };
    HardwareVertex {
        grey,
        alpha: if flags & 8 != 0 && !additive {
            0x80
        } else {
            0xFF
        },
        fog_alpha: fog.filter(|_| !additive).map_or(255, |fog| 255 - fog),
    }
}

/// The untextured fill slots (0x483030..0x48B460). `base` is the packet
/// colour's channels, `row` a lit corner's shade row and `fog` the corner's
/// fog byte with the fog colour. Light only brightens or darkens, and fog is
/// mixed here on the CPU.
pub fn hardware_solid_color(base: [u8; 3], row: Option<u8>, fog: Option<(u8, [u8; 3])>) -> [u8; 3] {
    let light = row.map(|row| {
        let grey = u32::from(HARDWARE_GREY[usize::from(row.min(31))]);
        grey + (grey >> 7)
    });
    std::array::from_fn(|axis| {
        let source = u32::from(base[axis]);
        let value = match (light, fog) {
            (None, None) => source | (source >> 5),
            (Some(light), None) => (source * light) >> 8,
            (light, Some((fade, colour))) => {
                let up = u32::from(fade) + u32::from(fade >> 7);
                let to = u32::from(colour[axis]);
                match light {
                    None => (source * (256 - up) + to * up) >> 8,
                    Some(light) => (source * light * (256 - up) + (to << 8) * up) >> 16,
                }
            }
        };
        value as u8
    })
}
