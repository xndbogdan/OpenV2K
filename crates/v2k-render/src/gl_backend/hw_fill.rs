//! Retail's Direct3D fill table (`0x00480D10`, table 1) as a pure function:
//! one queued packet into the vertices and states of its draw, clipped as
//! `0x00481570` clips. Light only brightens or darkens, textures are filtered
//! and modulated by a vertex grey, and lines draw nothing.
//!
//! Untextured faces set neither blend nor fog in retail: the batch applies
//! whatever the last textured draw left (DIVERGENCES P102, P103).

use crate::hardware::{hardware_solid_color, hardware_textured_vertex};
use crate::software::{material_flags, ClipRect, FillSlot, MaterialId, MaterialSource};

/// One corner of a draw, after clipping.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct HwVertex {
    pub position: [f32; 2],
    /// Diffuse red, green, blue and alpha.
    pub diffuse: [u8; 4],
    /// Specular alpha: 255 is clear of the fog.
    pub fog: u8,
    /// Texels of the material, whose rectangle is `0..width` by `0..height`.
    pub uv: [f32; 2],
    /// Near plane over view depth, linear across the screen; zero where the
    /// packet has no depth. Only the depth buffer extra reads it.
    pub nearness: f32,
}

/// The states of one packet's triangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HwDraw {
    pub material: Option<MaterialId>,
    /// `ONE/ONE` instead of `SRCALPHA/INVSRCALPHA`.
    pub additive: bool,
    /// Set where vertex fog is on.
    pub fog_colour: Option<[u8; 3]>,
    /// A fogged slot's packet fog colour, which a textured draw leaves in
    /// the device whether or not it fogs.
    pub fog_word: Option<[u8; 3]>,
    /// False for a sprite copied without filtering (`BltFast`).
    pub filtered: bool,
}

/// [`fill_at_depth`] without depths, as retail draws.
#[cfg(test)]
pub(super) fn fill(
    slot: FillSlot,
    packet: &[u8],
    materials: &dyn MaterialSource,
    clip: ClipRect,
    out: &mut Vec<HwVertex>,
) -> Option<HwDraw> {
    fill_at_depth(slot, packet, None, materials, clip, out)
}

/// Append the triangles of `packet` to `out`, its corners at `depth` (view
/// depths in packet corner order). `None` if the slot draws nothing or the
/// clip rectangle leaves nothing.
pub(super) fn fill_at_depth(
    slot: FillSlot,
    packet: &[u8],
    depth: Option<[i32; 4]>,
    materials: &dyn MaterialSource,
    clip: ClipRect,
    out: &mut Vec<HwVertex>,
) -> Option<HwDraw> {
    use FillSlot::*;
    let nearness = depth.map_or([0.0; 4], |depth| {
        depth.map(|depth| 64.0 / depth.max(64) as f32)
    });
    match slot {
        // `+0x1024` returns at once. No port producer queues the other three.
        Line | FadedLine | SetClip | FillRows | WordImage => None,
        Sprite => sprite(packet, materials, clip, out),
        _ => polygon(slot, packet, nearness, materials, clip, out),
    }
}

fn word(packet: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(packet[at..at + 4].try_into().expect("four bytes"))
}

fn point(packet: &[u8], at: usize) -> [f32; 2] {
    let axis = |at: usize| f32::from(i16::from_le_bytes([packet[at], packet[at + 1]]));
    [axis(at), axis(at + 2)]
}

/// A packet colour word's channels, each from the top five bits.
fn channels(word: u32) -> [u8; 3] {
    [word >> 11, word >> 6, word].map(|channel| ((channel & 31) << 3) as u8)
}

/// `+0x1030`, `0x00480A90`: a small half-additive sprite goes through the
/// textured quad; any other is a keyed copy that ignores the additive flag.
fn sprite(
    packet: &[u8],
    materials: &dyn MaterialSource,
    clip: ClipRect,
    out: &mut Vec<HwVertex>,
) -> Option<HwDraw> {
    let id = word(packet, 0);
    let material = materials.material(id);
    let blended = material.flags & material_flags::HALF_ADDITIVE != 0
        && material.width <= 256
        && material.height <= 256;
    let vertex = hardware_textured_vertex(
        if blended {
            u32::from(material.flags)
        } else {
            0
        },
        None,
        None,
    );
    let [x, y] = point(packet, 4);
    let [width, height] = [material.width, material.height].map(f32::from);
    let corners = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]].map(|uv| HwVertex {
        position: [x + uv[0], y + uv[1]],
        diffuse: [vertex.grey, vertex.grey, vertex.grey, vertex.alpha],
        fog: vertex.fog_alpha,
        uv,
        // Only 2-D screen blits queue this slot.
        nearness: 0.0,
    });
    draw_polygon(&corners, clip, out).then_some(HwDraw {
        material: Some(id),
        additive: blended && material.flags & material_flags::ADDITIVE != 0,
        fog_colour: None,
        fog_word: None,
        filtered: blended,
    })
}

/// The polygon slots `+0x1038..+0x1064`, `+0x1080..+0x10AC`, `+0x10C0` and
/// `+0x10C4`.
fn polygon(
    slot: FillSlot,
    packet: &[u8],
    nearness: [f32; 4],
    materials: &dyn MaterialSource,
    clip: ClipRect,
    out: &mut Vec<HwVertex>,
) -> Option<HwDraw> {
    use FillSlot::*;
    let corners = if slot.offset() < 0x1080 { 3 } else { 4 };
    // The dword after the corners is the colour or the material; the slot's
    // own words start after it.
    let first = word(packet, 4 * corners);
    let at = 4 * corners + 4;
    let textured = !matches!(
        slot,
        FlatTriangle
            | FlatQuad
            | FogTriangle
            | FogQuad
            | TintTriangle
            | TintQuad
            | LitFogTriangle
            | LitFogQuad
            | GouraudTriangle
            | GouraudQuad
            | VertexLitFogTriangle
            | VertexLitFogQuad
    );
    // Where the shade or light dwords are, and whether each corner has one.
    let light = match slot {
        TintTriangle | TintQuad | LitFogTriangle | LitFogQuad => Some((at, false)),
        TexturedRowTriangle | TexturedRowQuad | TexturedShadeFogTriangle | TexturedShadeFogQuad => {
            Some((at, false))
        }
        GouraudTriangle | GouraudQuad | VertexLitFogTriangle | VertexLitFogQuad
        | ShadedTriangle | ShadedQuad | ShadedFogTriangle | ShadedFogQuad | MappedShadedQuad
        | MappedShadedFogQuad => Some((at, true)),
        _ => None,
    };
    // Where the fog colour dword is; the fog bytes follow it.
    let fog_at = match slot {
        FogTriangle | FogQuad => Some(at + 4),
        LitFogTriangle | LitFogQuad => Some(at + 8),
        VertexLitFogTriangle | VertexLitFogQuad => Some(at + 4 * corners + 4),
        TexturedFogTriangle | TexturedFogQuad => Some(at + 4),
        TexturedShadeFogTriangle | TexturedShadeFogQuad => Some(at + 8),
        ShadedFogTriangle | ShadedFogQuad => Some(at + 4 * corners + 4),
        MappedShadedFogQuad => Some(0x48),
        _ => None,
    };
    // Where the untextured slots keep their half flag.
    let half_at = match slot {
        FlatTriangle | FlatQuad | FogTriangle | FogQuad => Some(at),
        TintTriangle | TintQuad | LitFogTriangle | LitFogQuad => Some(at + 4),
        GouraudTriangle | GouraudQuad | VertexLitFogTriangle | VertexLitFogQuad => {
            Some(at + 4 * corners)
        }
        _ => None,
    };
    let material = textured.then(|| materials.material(first));
    let flags = material.map_or(0, |material| u32::from(material.flags));
    let mapped = matches!(slot, MappedShadedQuad | MappedShadedFogQuad);
    let vertices: [HwVertex; 4] = std::array::from_fn(|corner| {
        if corner >= corners {
            return HwVertex::default();
        }
        let row = light.map(|(at, each)| packet[at + if each { 4 * corner } else { 0 } + 3]);
        let fade = fog_at.map(|at| packet[at + 4 + corner]);
        let (diffuse, fog) = if textured {
            let vertex = hardware_textured_vertex(flags, row, fade);
            (
                [vertex.grey, vertex.grey, vertex.grey, vertex.alpha],
                vertex.fog_alpha,
            )
        } else {
            let to = fog_at.map(|at| channels(word(packet, at)));
            let [r, g, b] = hardware_solid_color(channels(first), row, fade.zip(to));
            let half = half_at.is_some_and(|at| packet[at] & 8 != 0);
            (
                [r, g, b, if half { 0x80 } else { 0xFF }],
                fade.map_or(255, |fade| 255 - fade),
            )
        };
        let uv = match material {
            None => [0.0; 2],
            Some(_) if mapped => {
                [0x28, 0x2C].map(|at| word(packet, at + 8 * corner) as i32 as f32 / 65536.0)
            }
            Some(material) => {
                let [width, height] = [material.width, material.height].map(f32::from);
                [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]][corner]
            }
        };
        HwVertex {
            position: point(packet, 4 * corner),
            diffuse,
            fog,
            uv,
            nearness: nearness[corner],
        }
    });
    let [a, b, c, d] = vertices;
    // As `0x00489DA0`: a quad that is not convex is two triangles, each
    // clipped on its own. Textured quads do the same.
    let turns_left = |a: HwVertex, b: HwVertex, c: HwVertex| {
        let [ax, ay] = a.position;
        (b.position[0] - ax) * (c.position[1] - ay) - (b.position[1] - ay) * (c.position[0] - ax)
            > 0.0
    };
    let drawn = if corners == 3 {
        draw_polygon(&[a, b, c], clip, out)
    } else if turns_left(a, b, c) != turns_left(a, c, d) {
        draw_polygon(&[a, b, c], clip, out) | draw_polygon(&[a, c, d], clip, out)
    } else {
        draw_polygon(&vertices, clip, out)
    };
    let additive = flags & u32::from(material_flags::ADDITIVE) != 0;
    let fog_word = fog_at.map(|at| channels(word(packet, at)).map(|value| value | (value >> 5)));
    drawn.then_some(HwDraw {
        material: textured.then_some(first),
        additive,
        fog_colour: fog_word.filter(|_| textured && !additive),
        fog_word,
        filtered: true,
    })
}

/// Clip a polygon and append it as a triangle fan.
fn draw_polygon(corners: &[HwVertex], clip: ClipRect, out: &mut Vec<HwVertex>) -> bool {
    let mut polygon = corners.to_vec();
    let mut next = Vec::new();
    // Top, left, bottom, right; the rectangle's edges are inside.
    for (axis, edge, low) in [
        (1, clip.y0, true),
        (0, clip.x0, true),
        (1, clip.y1, false),
        (0, clip.x1, false),
    ] {
        let edge = f32::from(edge);
        let inside = |vertex: &HwVertex| {
            if low {
                vertex.position[axis] >= edge
            } else {
                vertex.position[axis] <= edge
            }
        };
        next.clear();
        for (index, from) in polygon.iter().enumerate() {
            let to = &polygon[(index + 1) % polygon.len()];
            let leaving = inside(from);
            if leaving {
                next.push(*from);
            }
            // A crossing from a corner on the edge adds nothing.
            let kept = if leaving { from } else { to };
            if leaving != inside(to) && kept.position[axis] != edge {
                next.push(crossing(from, to, axis, edge, leaving));
            }
        }
        std::mem::swap(&mut polygon, &mut next);
    }
    for index in 2..polygon.len() {
        out.extend([polygon[0], polygon[index - 1], polygon[index]]);
    }
    polygon.len() >= 3
}

/// `0x00481C80`: the corner where `from -> to` crosses the edge. Colours
/// truncate. An entering crossing rounds its parameter to a float first,
/// a leaving one keeps it on the FPU stack.
fn crossing(from: &HwVertex, to: &HwVertex, axis: usize, edge: f32, leaving: bool) -> HwVertex {
    let mut t =
        f64::from(edge - from.position[axis]) / f64::from(to.position[axis] - from.position[axis]);
    if !leaving {
        t = f64::from(t as f32);
    }
    let lerp =
        |from: f32, to: f32| (f64::from(from) + (f64::from(to) - f64::from(from)) * t) as f32;
    let byte = |from: u8, to: u8| {
        (i32::from(from) + (f64::from(i32::from(to) - i32::from(from)) * t) as i32) as u8
    };
    let mut position: [f32; 2] =
        std::array::from_fn(|axis| lerp(from.position[axis], to.position[axis]));
    position[axis] = edge;
    HwVertex {
        position,
        diffuse: std::array::from_fn(|index| byte(from.diffuse[index], to.diffuse[index])),
        fog: byte(from.fog, to.fog),
        uv: std::array::from_fn(|index| lerp(from.uv[index], to.uv[index])),
        nearness: lerp(from.nearness, to.nearness),
    }
}

#[cfg(test)]
#[path = "hw_fill_tests.rs"]
mod tests;
