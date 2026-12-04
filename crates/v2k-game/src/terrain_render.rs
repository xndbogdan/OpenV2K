//! Per-level terrain sprite registration.

use std::collections::HashMap;
use std::sync::Arc;
use v2k_formats::palette::SHADE_LEVELS;

use v2k_render::terrain_tiles::{
    build_lookup, scan_dimensions, NativeSpriteRef, NativeTerrainMaterials, TerrainFrames,
    CANONICAL_FRAME_COUNT, INFECTION_BASE_OFFSET,
};
use v2k_render::{NativePalette, NativeSprite, NativeTexels, Renderer};

use crate::resource_cache::ResourceCache;

/// The first eight Section-6 dwords are the render context's primary colour
/// table. Terrain shade byte 0..7 indexes them directly; their high byte is
/// the true 0..31 row in a Section-3 palette.
pub fn primary_shade_rows(cache: &ResourceCache) -> Option<[u8; 8]> {
    let entries = cache.fog_gradient()?.get(..8)?;
    let mut rows = [0_u8; 8];
    for (row, entry) in rows.iter_mut().zip(entries) {
        if usize::from(entry.shade_level) >= SHADE_LEVELS {
            return None;
        }
        *row = entry.shade_level;
    }
    Some(rows)
}

/// Register the 120 D4-canonical opaque terrain sprites beginning at Section
/// 13 +0x4C and the infection shapes. Returns `None` without a level.
pub fn build_terrain_frames(
    cache: &ResourceCache,
    renderer: &mut dyn Renderer,
) -> Option<TerrainFrames> {
    let prepared = prepare_terrain_frames(cache)?;
    Some(upload_terrain_frames(prepared, cache, renderer))
}

/// What [`build_terrain_frames`] reads from the cache alone, so a load can
/// do it on a worker.
pub struct PreparedTerrainFrames {
    base: u32,
    scan_columns: u32,
    scan_rows: u32,
}

/// The CPU half of [`build_terrain_frames`].
pub fn prepare_terrain_frames(cache: &ResourceCache) -> Option<PreparedTerrainFrames> {
    let descriptor = cache.level_desc()?;
    let (scan_columns, scan_rows) = scan_dimensions(descriptor.terrain_draw_depth);
    Some(PreparedTerrainFrames {
        base: descriptor.terrain_sprite_base,
        scan_columns,
        scan_rows,
    })
}

/// The renderer half of [`build_terrain_frames`].
pub fn upload_terrain_frames(
    prepared: PreparedTerrainFrames,
    cache: &ResourceCache,
    renderer: &mut dyn Renderer,
) -> TerrainFrames {
    TerrainFrames {
        lookup: build_lookup(),
        scan_columns: prepared.scan_columns,
        scan_rows: prepared.scan_rows,
        native: native_terrain_materials(cache, renderer, prepared.base),
    }
}

/// Register the 120 canonical frames and five infection shapes as native
/// Section-3 records for backends that run the retail ground producer, with
/// the first eight Section-6 dwords. `None` when the backend keeps no
/// native materials or a record is not indexed.
fn native_terrain_materials(
    cache: &ResourceCache,
    renderer: &mut dyn Renderer,
    base: u32,
) -> Option<NativeTerrainMaterials> {
    let gradient = cache.fog_gradient()?;
    let shade_words: [u32; 8] = std::array::from_fn(|index| {
        gradient.get(index).map_or(0, |entry| {
            u32::from_le_bytes([entry.r, entry.g, entry.b, entry.shade_level])
        })
    });
    // One display-format palette block per Section-3 atlas, shared by its
    // records so palette overshoot reads the neighbouring palettes.
    let mut blocks: HashMap<*const v2k_formats::sprites::SpriteAtlas, Arc<[u16]>> = HashMap::new();
    let count = v2k_render::water::SHORELINE_BASE_OFFSET + v2k_render::water::SHORELINE_FRAME_COUNT;
    let mut sprites = Vec::with_capacity(count as usize);
    // The ground fillers step just past a tile's edge, into its neighbours.
    let pool = cache.software_texel_pool();
    for offset in 0..count {
        let gid = u16::try_from(base.checked_add(offset)?).ok()?;
        let (atlas, entry) = cache.global_sprite(gid)?;
        if entry.pal_size & 0x02 != 0 {
            return None;
        }
        let block = blocks
            .entry(atlas as *const _)
            .or_insert_with(|| Arc::from(atlas.display_palette_words()))
            .clone();
        // Record +0x10/+0x12, which the UV setup reads.
        let width = entry.flags as u16;
        let height = (entry.flags >> 16) as u16;
        let id = renderer.create_native_sprite(NativeSprite {
            flags: entry.pal_size & 0xFF,
            shade_count: entry.shade_count,
            width,
            height,
            texels: NativeTexels::Pooled {
                pool: pool.clone(),
                origin: entry.tex_offset as usize,
                palette: NativePalette {
                    block,
                    start: entry.pal_offset as usize / 2,
                },
            },
        })?;
        sprites.push(NativeSpriteRef { id, width, height });
    }
    debug_assert_eq!(INFECTION_BASE_OFFSET, CANONICAL_FRAME_COUNT as u32);
    let cap_colour = cache
        .master_color_palette()
        .and_then(|palette| palette.get(11))
        .map_or(0, |entry| {
            u32::from(((entry.rgb555 & 0x7FE0) << 1) | (entry.rgb555 & 0x1F))
        });
    Some(NativeTerrainMaterials {
        tile_base: base,
        sprites,
        shade_words,
        cap_colour,
    })
}
