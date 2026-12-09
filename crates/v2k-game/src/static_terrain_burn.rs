//! Static `4337E0` burn transitions and `427760`'s synchronous crater callback.
//!
//! `426FC5 -> 4339E0` registers the callback on the `4DC628` change list.
//! A repeated burn does not dispatch it. Kind27's authored +0C payload owns
//! the second village crater; no cinematic time or actor identity selects it.

use crate::{
    entity::EntityManager,
    resource_cache::{MainBaseAbortTerrainOutcome, ResourceCache},
    static_damage::StaticDamageScheduler,
    static_kind_catalog::static_kind_descriptor,
    terrain_crater::{
        apply_world_terrain_crater, crater_material_for_world_style, TerrainCraterRequest,
    },
    world_fx::{
        ExplodeWithRingBurstRequest, ParticleBirthContext, ParticleEnvironment,
        TerrainCollisionContext, WorldFx,
    },
};
use v2k_formats::{
    anim_frames::TerrainObjectTable,
    models::CollisionModelPool,
    terrain::{TerrainGrid, GRID_SIZE},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StaticTerrainBurnOutcome {
    pub burn_changed: bool,
    pub crater_applied: bool,
    pub burst_emitted: bool,
    pub terrain_changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaticTerrainBurnFailure {
    pub phase: &'static str,
    pub outcome: StaticTerrainBurnOutcome,
}

/// Constructor-time null-program burns use a private terrain allocation while
/// global models remain borrowed. A crater needs the mutable world owner and
/// is rejected explicitly; the common scatter suffix is shared with live burn.
pub(crate) fn apply_constructor_static_burn<P: CollisionModelPool + ?Sized>(
    cell: [u8; 2],
    terrain: &mut TerrainGrid,
    objects: &TerrainObjectTable,
    models: &P,
    world_fx: &mut WorldFx,
    level: Option<&v2k_formats::levels::LevelDescriptor>,
    retail_tick: u32,
) -> Result<(), &'static str> {
    apply_borrowed_static_burn(
        cell,
        terrain,
        objects,
        |model| {
            models
                .collision_model(usize::from(model))
                .map(|model| model.radius)
        },
        world_fx,
        level,
        retail_tick,
    )
}

/// The same null-program listener while the crater owns the mutable terrain.
/// Model extents are intrinsic asset words and may be borrowed independently
/// of terrain; no sampled position or level-specific rule enters this path.
pub(crate) fn apply_borrowed_static_burn(
    cell: [u8; 2],
    terrain: &mut TerrainGrid,
    objects: &TerrainObjectTable,
    model_extent: impl Fn(u16) -> Option<u16>,
    world_fx: &mut WorldFx,
    level: Option<&v2k_formats::levels::LevelDescriptor>,
    retail_tick: u32,
) -> Result<(), &'static str> {
    let current = *terrain
        .cell(cell[0] as usize, cell[1] as usize)
        .ok_or("burn terrain")?;
    if current.terrain_type & 8 != 0 {
        return Ok(());
    }
    if current.attribute == 0 {
        terrain.cells[cell[0] as usize * 256 + cell[1] as usize].terrain_type |= 8;
        return Ok(());
    }
    let object = objects
        .records
        .get(current.attribute as usize)
        .ok_or("burn static descriptor")?;
    let descriptor = static_kind_descriptor(object.kind_index).ok_or("burn static kind")?;
    if descriptor.burn_crater().is_some() {
        return Err("constructor crater needs mutable world owner");
    }
    terrain.cells[cell[0] as usize * 256 + cell[1] as usize].terrain_type |= 8;
    if let Some(burst) = descriptor.burn_burst() {
        let extent = model_extent(object.model_id_for(current.terrain_type | 8))
            .ok_or("burn burst model")?;
        // 440A60 classifies against the burned cell's own terrain.
        let environment = level.map_or(ParticleEnvironment::Dry, |level| {
            ParticleEnvironment::Terrain(TerrainCollisionContext::for_level(
                terrain,
                Some(objects),
                level,
            ))
        });
        emit_static_burn_burst(
            world_fx,
            burn_position_raw(cell, current.height),
            extent,
            Some(terrain.sea_level_raw()),
            burst,
            ParticleBirthContext {
                environment,
                retail_tick,
            },
        );
    }
    Ok(())
}

fn burn_position_raw(cell: [u8; 2], height: u8) -> [i16; 3] {
    [
        (u16::from(cell[0]) << 8).wrapping_add(0x80) as i16,
        i16::from(height as i8) * 32,
        (u16::from(cell[1]) << 8).wrapping_add(0x80) as i16,
    ]
}

fn emit_static_burn_burst(
    world_fx: &mut WorldFx,
    position_raw: [i16; 3],
    source_extent_raw: u16,
    sea_level_raw: Option<i16>,
    burst: crate::static_kind_catalog::StaticBurnBurst,
    birth: ParticleBirthContext<'_>,
) {
    // 427760 passes network byte 1 on a network client, else 0.
    let emit = if world_fx.is_network_client() {
        WorldFx::emit_client_explode_with_ring_burst_raw
    } else {
        WorldFx::emit_explode_with_ring_burst_raw
    };
    emit(
        world_fx,
        ExplodeWithRingBurstRequest {
            position_raw,
            source_extent_raw,
            sea_level_raw,
            logical_owner_entity_id: 0,
            logical_owner_entity_type: 0,
            scatter_count: i32::from(burst.scatter_count),
            scatter_classes: [burst.particle_class; 2],
            suppresses_impact_damage: false,
        },
        birth,
    );
}

/// `27950`'s null-program branch still enters `4337E0 -> 427760`.
/// These descriptors have no crater, so particle/contact/radial callers need
/// no entity-manager borrow. The changed bit, burned model selection, cached
/// cell centre and scatter/sound suffix are the same as a timed opcode10.
pub fn apply_immediate_static_burn(
    cell: [u8; 2],
    resources: &mut ResourceCache,
    world_fx: &mut WorldFx,
    retail_tick: u32,
) -> Result<StaticTerrainBurnOutcome, StaticTerrainBurnFailure> {
    let mut outcome = StaticTerrainBurnOutcome::default();
    let failure = |phase, outcome| StaticTerrainBurnFailure { phase, outcome };
    let current = *resources
        .level_terrain()
        .and_then(|terrain| terrain.cell(usize::from(cell[0]), usize::from(cell[1])))
        .ok_or_else(|| failure("burn terrain", outcome))?;
    if current.terrain_type & 8 != 0 {
        return Ok(outcome);
    }
    resources.or_level_terrain_type_bits(cell, 8);
    outcome.burn_changed = true;
    outcome.terrain_changed = true;
    if current.attribute == 0 {
        return Ok(outcome);
    }
    let object = resources
        .terrain_objects()
        .and_then(|objects| objects.records.get(usize::from(current.attribute)))
        .ok_or_else(|| failure("burn static descriptor", outcome))?;
    let descriptor = static_kind_descriptor(object.kind_index)
        .ok_or_else(|| failure("burn static kind", outcome))?;
    if descriptor.burn_crater().is_some() {
        return Err(failure("immediate burn cannot own a crater", outcome));
    }
    if let Some(burst) = descriptor.burn_burst() {
        let source_extent_raw = resources
            .global_model(usize::from(object.model_id_for(current.terrain_type | 8)))
            .ok_or_else(|| failure("burn burst model", outcome))?
            .radius;
        emit_static_burn_burst(
            world_fx,
            burn_position_raw(cell, current.height),
            source_extent_raw,
            resources
                .level_terrain()
                .map(|terrain| terrain.sea_level_raw()),
            burst,
            ParticleBirthContext::current_level(resources, retail_tick),
        );
        outcome.burst_emitted = true;
    }
    Ok(outcome)
}

/// Retail FUN_00427760: the burn-change listener's crater and scatter suffix.
/// Apply one opcode10 burn while its source node remains registered. Crater
/// child programs use the same scheduler and cannot restart the in-flight cell.
/// The caller must apply this before the next action in that source program.
/// `4DC9B4` suppresses presentation only inside serialized-terrain application
/// (`437910`/`437B60`); ordinary scheduler callbacks run outside that scope.
pub fn apply_static_terrain_burn(
    cell: [u8; 2],
    resources: &mut ResourceCache,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    scheduler: &mut StaticDamageScheduler,
    retail_tick: u32,
) -> Result<StaticTerrainBurnOutcome, StaticTerrainBurnFailure> {
    apply_terrain_burn(
        cell,
        resources,
        manager,
        world_fx,
        scheduler,
        true,
        retail_tick,
    )
}

/// A burn bit a network record writes (`FUN_004379C0`, `FUN_00437B60`,
/// `FUN_00437CB0`): `4337E0` and its `427760` callback, whose burst runs
/// only outside a host's record (`004DC9B4` clear). A clear reaches
/// `427760` only for kind 10, which has neither crater nor burst.
pub fn apply_network_terrain_burn(
    cell: [u8; 2],
    burned: bool,
    host_record: bool,
    resources: &mut ResourceCache,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    scheduler: &mut StaticDamageScheduler,
    retail_tick: u32,
) -> Result<StaticTerrainBurnOutcome, StaticTerrainBurnFailure> {
    if !burned {
        let changed = resources.clear_level_terrain_burn(cell);
        if changed {
            radar_cell_listener(cell, resources, world_fx).map_err(|phase| {
                StaticTerrainBurnFailure {
                    phase,
                    outcome: StaticTerrainBurnOutcome {
                        burn_changed: true,
                        terrain_changed: true,
                        ..StaticTerrainBurnOutcome::default()
                    },
                }
            })?;
        }
        return Ok(StaticTerrainBurnOutcome {
            burn_changed: changed,
            terrain_changed: changed,
            ..StaticTerrainBurnOutcome::default()
        });
    }
    apply_terrain_burn(
        cell,
        resources,
        manager,
        world_fx,
        scheduler,
        !host_record,
        retail_tick,
    )
}

/// Retail `FUN_00433E30`, the abort's one-shot pass over the live Section-10
/// allocation, X outer. A cell whose attribute names an active-biome object of
/// any kind but 8 burns through `4337E0` and its listeners; kind 10 then draws
/// one word and repeats that burn `word % 6` times (a set bit notifies
/// nothing). A lit cell then loses five light steps (floor 0) and `44A890`
/// redraws its radar pixel. `None`: no level terrain, or it already ran.
pub fn apply_abort_terrain_transform(
    resources: &mut ResourceCache,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    scheduler: &mut StaticDamageScheduler,
    retail_tick: u32,
) -> Result<Option<MainBaseAbortTerrainOutcome>, StaticTerrainBurnFailure> {
    if !resources.claim_main_base_abort_terrain_transform() {
        return Ok(None);
    }
    let mut outcome = MainBaseAbortTerrainOutcome {
        darkened_light_cells: 0,
        newly_activated_object_cells: 0,
        object_activation_calls: 0,
        kind_10_rng_draws: 0,
    };
    let failure = |phase| StaticTerrainBurnFailure {
        phase,
        outcome: StaticTerrainBurnOutcome::default(),
    };
    for index in 0..GRID_SIZE * GRID_SIZE {
        let cell = [(index / GRID_SIZE) as u8, (index % GRID_SIZE) as u8];
        let attribute = resources
            .level_terrain()
            .and_then(|terrain| terrain.cells.get(index))
            .ok_or_else(|| failure("abort terrain"))?
            .attribute;
        let kind = (attribute != 0)
            .then(|| resources.terrain_objects())
            .flatten()
            .and_then(|objects| objects.records.get(usize::from(attribute)))
            .map(|object| object.kind_index);
        if let Some(kind) = kind.filter(|&kind| kind != 8) {
            let burn = apply_static_terrain_burn(
                cell,
                resources,
                manager,
                world_fx,
                scheduler,
                retail_tick,
            )?;
            outcome.object_activation_calls += 1;
            outcome.newly_activated_object_cells += usize::from(burn.burn_changed);
            if kind == 10 {
                outcome.kind_10_rng_draws += 1;
                for _ in 0..world_fx.next_shared_retail_random_u16() % 6 {
                    apply_static_terrain_burn(
                        cell,
                        resources,
                        manager,
                        world_fx,
                        scheduler,
                        retail_tick,
                    )?;
                    outcome.object_activation_calls += 1;
                }
            }
        }
        let terrain_cell = &mut resources
            .level_terrain_mut()
            .ok_or_else(|| failure("abort terrain"))?
            .cells[index];
        let light = terrain_cell.terrain_type >> 5;
        if light == 0 {
            continue;
        }
        terrain_cell.terrain_type =
            (light.saturating_sub(5) << 5) | (terrain_cell.terrain_type & 0x1f);
        outcome.darkened_light_cells += 1;
        // A world without a raster has no pixel to redraw.
        if resources.level_terrain_radar().is_some() {
            resources
                .refresh_level_terrain_radar(
                    &[[
                        (u16::from(cell[0]) << 8) as i16,
                        (u16::from(cell[1]) << 8) as i16,
                    ]],
                    &mut || world_fx.next_shared_retail_random_u16(),
                )
                .map_err(|_| failure("abort radar refresh"))?;
        }
    }
    Ok(Some(outcome))
}

/// `FUN_0044AA50`, the radar's listener on the burn bit (`FUN_004337E0`) and
/// the attribute byte (`FUN_00433860`, `FUN_00433900`), run after the write
/// and before the list's later listeners: when the cell's current attribute
/// is a radar (static kind 8), `FUN_0044A8D0(x, z, -1)` takes its coverage
/// back, redrawing every cell under it with the shared random stream. A
/// world without a radar has no coverage to take.
pub fn radar_cell_listener(
    cell: [u8; 2],
    resources: &mut ResourceCache,
    world_fx: &mut WorldFx,
) -> Result<(), &'static str> {
    let attribute = resources
        .level_terrain()
        .and_then(|terrain| terrain.cell(usize::from(cell[0]), usize::from(cell[1])))
        .ok_or("radar listener terrain")?
        .attribute;
    if attribute == 0 || resources.level_terrain_radar().is_none() {
        return Ok(());
    }
    let kind = resources
        .terrain_objects()
        .and_then(|objects| objects.records.get(usize::from(attribute)))
        .ok_or("radar listener static descriptor")?
        .kind_index;
    if kind != 8 {
        return Ok(());
    }
    resources
        .mutate_level_terrain_radar_coverage(
            [
                (u16::from(cell[0]) << 8) as i16,
                (u16::from(cell[1]) << 8) as i16,
            ],
            crate::gameplay_radar::RadarCoverageChange::Remove,
            &mut || world_fx.next_shared_retail_random_u16(),
        )
        .map(|_| ())
        .map_err(|_| "radar listener coverage")
}

fn apply_terrain_burn(
    cell: [u8; 2],
    resources: &mut ResourceCache,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    scheduler: &mut StaticDamageScheduler,
    allow_burst: bool,
    retail_tick: u32,
) -> Result<StaticTerrainBurnOutcome, StaticTerrainBurnFailure> {
    let mut outcome = StaticTerrainBurnOutcome::default();
    let failure = |phase, outcome| StaticTerrainBurnFailure { phase, outcome };
    let current = *resources
        .level_terrain()
        .and_then(|terrain| terrain.cell(usize::from(cell[0]), usize::from(cell[1])))
        .ok_or_else(|| failure("burn terrain", outcome))?;
    if current.terrain_type & 0x08 != 0 {
        return Ok(outcome);
    }
    // 4337E0 commits the bit before invoking any subscriber (FUN_004337A0
    // calls each listener of the list in turn): the radar's 44AA50, then
    // 427760 below.
    resources.or_level_terrain_type_bits(cell, 0x08);
    outcome.burn_changed = true;
    outcome.terrain_changed = true;
    radar_cell_listener(cell, resources, world_fx).map_err(|phase| failure(phase, outcome))?;
    if current.attribute == 0 {
        return Ok(outcome);
    }
    let static_object = resources
        .terrain_objects()
        .and_then(|objects| objects.records.get(usize::from(current.attribute)))
        .ok_or_else(|| failure("burn static descriptor", outcome))?;
    let kind = static_object.kind_index;
    let burned_model_id = static_object.model_id_for(current.terrain_type | 0x08);
    let descriptor =
        static_kind_descriptor(kind).ok_or_else(|| failure("burn static kind", outcome))?;
    // 427845..42787A aligns BOTH coordinates to cell centre. This differs
    // from the timed program's base, whose Z retains the north cell edge.
    let position_raw = burn_position_raw(cell, current.height);
    if let Some(crater) = descriptor.burn_crater() {
        let world_style = resources
            .level_desc()
            .ok_or_else(|| failure("crater world", outcome))?
            .world_style;
        apply_world_terrain_crater(
            manager,
            resources,
            world_fx,
            scheduler,
            TerrainCraterRequest {
                position_raw,
                radius_raw: crater.radius_raw,
                depth_height_units: crater.depth_height_units,
                replacement_material: crater_material_for_world_style(world_style),
            },
            retail_tick,
        )
        .map_err(|error| failure(error.phase, outcome))?;
        outcome.crater_applied = true;
    }
    if let Some(burst) = descriptor.burn_burst().filter(|_| allow_burst) {
        let source_extent_raw = resources
            .global_model(usize::from(burned_model_id))
            .ok_or_else(|| failure("burn burst model", outcome))?
            .radius;
        // 42789C follows the crater, retaining its cached pre-crater origin
        // and burned model slot. DAT4DCA00 is the known zero owner; A60's
        // failed lookup gives the known zero source-type byte as well.
        emit_static_burn_burst(
            world_fx,
            position_raw,
            source_extent_raw,
            resources
                .level_terrain()
                .map(|terrain| terrain.sea_level_raw()),
            burst,
            ParticleBirthContext::current_level(resources, retail_tick),
        );
        outcome.burst_emitted = true;
    }
    Ok(outcome)
}

#[cfg(test)]
#[path = "static_terrain_burn_tests.rs"]
mod tests;
