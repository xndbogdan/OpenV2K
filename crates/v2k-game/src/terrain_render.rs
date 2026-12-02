//! Per-level terrain transition sprite upload.

use std::collections::HashMap;
use std::sync::Arc;
use v2k_formats::palette::SHADE_LEVELS;

use v2k_render::terrain_tiles::{
    build_lookup, scan_dimensions, NativeSpriteRef, NativeTerrainMaterials, TerrainFrames,
    CANONICAL_FRAME_COUNT, INFECTION_BASE_OFFSET, INFECTION_FRAME_COUNT,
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

/// Resolve the 120 D4-canonical opaque terrain sprites beginning at Section
/// 13 +0x4C and upload their Direct3D textures as a compact atlas.
/// Returns `None` when any frame is unavailable, preserving the renderer's
/// diagnostic fallback.
pub fn build_terrain_frames(
    cache: &ResourceCache,
    renderer: &mut dyn Renderer,
) -> Option<TerrainFrames> {
    upload_terrain_frames(prepare_terrain_frames(cache)?, cache, renderer)
}

/// The decoded atlases of [`build_terrain_frames`], before any renderer
/// call: built from the cache alone, so a load can build them on a worker.
pub struct PreparedTerrainFrames {
    base: u32,
    rgba: Vec<u8>,
    atlas_w: u32,
    atlas_h: u32,
    infection_rgba: Vec<u8>,
    infection_width: u32,
    infection_height: u32,
    infection_frame_uvs: [[f32; 4]; INFECTION_FRAME_COUNT],
    frame_uvs: Vec<[f32; 4]>,
    shade_rows: [u8; 8],
    scan_columns: u32,
    scan_rows: u32,
}

/// The CPU half of [`build_terrain_frames`].
pub fn prepare_terrain_frames(cache: &ResourceCache) -> Option<PreparedTerrainFrames> {
    let descriptor = cache.level_desc()?;
    let shade_rows = primary_shade_rows(cache)?;
    let base = descriptor.terrain_sprite_base;
    let (scan_columns, scan_rows) = scan_dimensions(descriptor.terrain_draw_depth);
    let record = |offset: u32| -> Option<HardwareRgba> {
        let gid = u16::try_from(base.checked_add(offset)?).ok()?;
        let (atlas, entry) = cache.global_sprite(gid)?;
        match atlas.hardware_texture(entry) {
            Ok(texture) => Some(hardware_rgba(texture)),
            Err(error) => {
                eprintln!("terrain: failed to decode transition sprite {gid}: {error}");
                None
            }
        }
    };
    let sprites = (0..CANONICAL_FRAME_COUNT as u32)
        .map(record)
        .collect::<Option<Vec<_>>>()?;
    let (rgba, atlas_w, atlas_h, frame_uvs) = pack_hardware_atlas(&sprites, 12)?;

    // `FUN_00430430` overlays one of these five marching-square shapes when
    // terrain byte 2 carries infection bit 0x10. Their authored flag 0x04
    // fixes the palette at row 28; frames 0..3 additionally key index zero,
    // while the all-four-corners frame is deliberately opaque.
    let infection_sprites = (0..INFECTION_FRAME_COUNT as u32)
        .map(|offset| record(INFECTION_BASE_OFFSET + offset))
        .collect::<Option<Vec<_>>>()?;
    let (infection_rgba, infection_width, infection_height, infection_uvs) =
        pack_hardware_atlas(&infection_sprites, INFECTION_FRAME_COUNT as u32)?;
    let infection_frame_uvs = infection_uvs.try_into().ok()?;

    Some(PreparedTerrainFrames {
        base,
        rgba,
        atlas_w,
        atlas_h,
        infection_rgba,
        infection_width,
        infection_height,
        infection_frame_uvs,
        frame_uvs,
        shade_rows,
        scan_columns,
        scan_rows,
    })
}

/// The renderer half of [`build_terrain_frames`].
pub fn upload_terrain_frames(
    prepared: PreparedTerrainFrames,
    cache: &ResourceCache,
    renderer: &mut dyn Renderer,
) -> Option<TerrainFrames> {
    let PreparedTerrainFrames {
        base,
        rgba,
        atlas_w,
        atlas_h,
        infection_rgba,
        infection_width,
        infection_height,
        infection_frame_uvs,
        frame_uvs,
        shade_rows,
        scan_columns,
        scan_rows,
    } = prepared;
    let texture = renderer.create_hardware_texture(&rgba, atlas_w, atlas_h)?;
    let Some(infection_texture) =
        renderer.create_hardware_texture(&infection_rgba, infection_width, infection_height)
    else {
        renderer.destroy_texture(texture);
        return None;
    };
    let native = native_terrain_materials(cache, renderer, base);
    Some(TerrainFrames {
        texture,
        infection_texture,
        infection_frame_uvs,
        frame_uvs,
        lookup: build_lookup(),
        shade_rows,
        scan_columns,
        scan_rows,
        native,
    })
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
    for offset in 0..count {
        let gid = u16::try_from(base.checked_add(offset)?).ok()?;
        let (atlas, entry) = cache.global_sprite(gid)?;
        if entry.pal_size & 0x02 != 0 {
            return None;
        }
        let indices = atlas.decode_indices(entry).ok()?.indices;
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
            texels: NativeTexels::Indexed {
                indices: &indices,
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

/// A Direct3D texture as RGBA: the record size and the bordered texels.
pub(crate) type HardwareRgba = (u32, u32, Vec<u8>);

/// ARGB1555 -> RGBA in the port's 5-bit-times-8 colours.
pub(crate) fn hardware_rgba((width, height, texels): (u16, u16, Vec<u16>)) -> HardwareRgba {
    let rgba = texels
        .iter()
        .flat_map(|&texel| {
            if texel & 0x8000 == 0 {
                return [0; 4];
            }
            let channel = |shift: u16| (((texel >> shift) & 0x1F) << 3) as u8;
            [channel(10), channel(5), channel(0), 255]
        })
        .collect();
    (u32::from(width), u32::from(height), rgba)
}

/// Pack bordered textures into an atlas of `columns`. Each UV rect covers the
/// record inside its duplicated border, as retail's `u0..u1` do, so
/// filtering at an edge reads the edge texel again.
pub(crate) fn pack_hardware_atlas(
    sprites: &[HardwareRgba],
    columns: u32,
) -> Option<(Vec<u8>, u32, u32, Vec<[f32; 4]>)> {
    let cell_w = sprites.iter().map(|sprite| sprite.0 + 2).max()?;
    let cell_h = sprites.iter().map(|sprite| sprite.1 + 2).max()?;
    let atlas_w = cell_w * columns;
    let atlas_h = cell_h * (sprites.len() as u32).div_ceil(columns);
    let mut rgba = vec![0; (atlas_w * atlas_h * 4) as usize];
    let mut uvs = Vec::with_capacity(sprites.len());
    for (frame, (width, height, texels)) in sprites.iter().enumerate() {
        let x0 = frame as u32 % columns * cell_w;
        let y0 = frame as u32 / columns * cell_h;
        let row = ((width + 2) * 4) as usize;
        for (y, source) in texels.chunks_exact(row).enumerate() {
            let at = (((y0 + y as u32) * atlas_w + x0) * 4) as usize;
            rgba[at..at + row].copy_from_slice(source);
        }
        uvs.push([
            (x0 + 1) as f32 / atlas_w as f32,
            (y0 + 1) as f32 / atlas_h as f32,
            (x0 + 1 + width) as f32 / atlas_w as f32,
            (y0 + 1 + height) as f32 / atlas_h as f32,
        ]);
    }
    Some((rgba, atlas_w, atlas_h, uvs))
}
