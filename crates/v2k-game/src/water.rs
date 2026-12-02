//! Level water shoreline frame set: resolves the 5 marching-squares shape
//! sprites from the global sprite pool and uploads them as one GPU texture.
//!
//! The engine computes the shoreline base once per level load
//! (`FUN_00433180`): `DAT_004db26c = terrain_sprite_base + 120 + 5`, where the
//! base is the Section 13 descriptor field +0x4C (a GLOBAL sprite-pool index) and
//! 120 is the constant count of D4-canonical 5-level corner configurations
//! (the interior-tile set `[base .. +119]` used by the opaque pass-1
//! surface, which the port does not draw yet). The five frames at
//! `base + 125 ..= +129` are the pass-2 shoreline shapes consumed by
//! the 16-entry table at 0x4CACC8 (see `v2k_render::water`).

use v2k_render::terrain_tiles::scan_dimensions;
use v2k_render::water::{WaterFrames, SHORELINE_BASE_OFFSET};
use v2k_render::Renderer;

use crate::resource_cache::ResourceCache;
use crate::terrain_render::{hardware_rgba, pack_hardware_atlas, primary_shade_rows};

/// Build the water shoreline frame set for the currently loaded level.
///
/// Returns `None` (and the water pass falls back to flat color) when the
/// level is dry, the descriptor is missing, or the sprites are not resolvable
/// from any loaded layer. The caller owns the texture and must
/// `destroy_texture` it on level unload.
pub fn build_water_frames(
    cache: &ResourceCache,
    renderer: &mut dyn Renderer,
) -> Option<WaterFrames> {
    let terrain = cache.terrain()?;
    if !terrain.water_enabled() {
        return None;
    }
    let desc = cache.level_desc()?;
    let shade_rows = primary_shade_rows(cache)?;
    let (scan_columns, scan_rows) = scan_dimensions(desc.terrain_draw_depth);
    let base = desc
        .terrain_sprite_base
        .checked_add(SHORELINE_BASE_OFFSET)?;

    let mut sprites = Vec::with_capacity(5);
    for k in 0..5u32 {
        let gid = u16::try_from(base + k).ok()?;
        let (atlas, entry) = cache.global_sprite(gid)?;
        match atlas.hardware_texture(entry) {
            Ok(texture) => sprites.push(hardware_rgba(texture)),
            Err(e) => {
                eprintln!("water: failed to decode shoreline sprite {gid}: {e}");
                return None;
            }
        }
    }
    let (rgba, width, height, uvs) = pack_hardware_atlas(&sprites, 5)?;
    let frame_uvs = uvs.try_into().ok()?;
    let texture = renderer.create_hardware_texture(&rgba, width, height)?;
    Some(WaterFrames {
        texture,
        frame_uvs,
        shade_rows,
        scan_columns,
        scan_rows,
    })
}
