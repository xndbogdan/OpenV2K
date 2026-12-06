//! Post-task DCA0/E870 phases and the enclosing 12DA0 motion suffix.

use super::*;
use crate::{
    common_mover::type9_attitude::*,
    entity::{
        apply_common_gravity_and_underwater_raw, apply_common_no_wind_drag_raw,
        common_environment_surface_raw, CommonEnvironmentPhysics, CommonUnderwaterFrame,
        EntityManager,
    },
    entity_collision_state::BODY_BASIS_REBUILT_STATE_BIT,
};

pub(super) fn effective_flags(entity: &Entity) -> Result<u32, Intro2Type94Block> {
    use Intro2Type94Block as Block;
    if entity.collision.default_state_flags_at_0xc8 != RetailRuntimeValue::Known(0x439) {
        return Err(Block::Runtime("default flags"));
    }
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Block::Graph);
    };
    // Follow/Capture have zero masks. Search clears 21080 or 80;
    // all admitted styles preserve Type94's authored C8=439.
    if !matches!(
        context.active_style().style_address(),
        0x4c7b28 | 0x4c7b70 | 0x4c7a50 | 0x4c7a98 | 0x4c7ff0 | 0x4c8038
    ) {
        return Err(Block::Runtime("effective style flags"));
    }
    Ok(0x439)
}

pub(super) fn finish(
    manager: &mut EntityManager,
    id: u32,
    metadata: &EntityTypeRuntimeMetadata,
    frame: &mut Intro2Type94Frame<'_>,
    dt: u32,
    entry_state: u32,
    effective_flags: u32,
    death: &mut Option<crate::intro2_common_dying::Intro2CommonDyingOwner>,
) -> Result<(), Intro2Type94Block> {
    use Intro2Type94Block as Block;
    let environment = manager.intro2_type13_environment();
    let waves_enabled = manager.common_environment_physics().waves_enabled;
    if environment.0 != 0 {
        return Err(Block::Runtime("wind mode"));
    }
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    if entry_state & crate::entity_scheduler::SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT != 0 {
        let record = frame
            .resources
            .global_entity_type(94)
            .ok_or(Block::Metadata)?;
        let RetailRuntimeValue::Known(health) = entity.collision.health_raw else {
            return Err(Block::Runtime("detailed sound health"));
        };
        let visible = super::live::bits(entity, 0x800)? != 0;
        if let Some(sound) = crate::actor_detailed_sound::plan_actor_detailed_sound(
            crate::actor_detailed_sound::ActorDetailedSoundFrame {
                type_record: record,
                health_raw: health,
                visible,
                callback_elapsed_micros: dt,
            },
            &mut || u32::from(frame.world_fx.next_shared_retail_random_u16()),
        ) {
            frame
                .world_fx
                .queue_networked_positional_sound_raw(sound, entity.position_raw());
        }
    }
    let terrain = frame
        .resources
        .level_terrain()
        .ok_or(Block::Runtime("terrain"))?;
    let model = entity
        .model_index
        .and_then(|id| frame.resources.global_model(id))
        .ok_or(Block::Runtime("active model"))?;
    let RetailRuntimeValue::Known(Some(sub_c)) = metadata.sub_c_lift_descriptor else {
        return Err(Block::Metadata);
    };
    if sub_c.surface_mode_raw != 1 {
        return Err(Block::Runtime("Sub-C surface mode"));
    }
    let RetailRuntimeValue::Known(basis) = entity.physical_body_basis_q31() else {
        return Err(Block::Runtime("physical basis"));
    };
    let [heading, pitch, roll] = entity.rotation_heading_pitch_roll_raw();
    let attitude = plan_type9_terrain_attitude_raw(Type9TerrainAttitudeInput {
        terrain,
        position_raw: entity.position_raw(),
        pitch_raw: pitch,
        roll_raw: roll,
        lateral_basis_q31: basis.lateral,
        forward_basis_q31: basis.forward,
        state_flags: super::live::bits(entity, TERRAIN_ATTITUDE_BILINEAR_STATE_BIT)?,
        effective_flags,
        active_model_extent_raw: model.radius,
        resolved_surface_mode_raw: sub_c.surface_mode_raw,
        water_enabled: waves_enabled,
        wave_tick_50hz: frame.retail_tick as i32,
        effective_elapsed_micros: dt,
    });
    entity.set_rotation_heading_pitch_roll_raw([heading, attitude.pitch_raw, attitude.roll_raw]);
    entity.physical_body_basis_q31 =
        RetailRuntimeValue::Known(attitude.rebuild_body_basis(heading));
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(BODY_BASIS_REBUILT_STATE_BIT, BODY_BASIS_REBUILT_STATE_BIT);
    let mut velocity = entity.velocity_raw();
    let position = entity.position_raw();
    // 439 has gravity/drag, no ground-snap bit2; E100 reads C+0c, so a
    // submerged body takes the buoyancy and water damping.
    apply_common_gravity_and_underwater_raw(
        &mut velocity,
        dt,
        CommonUnderwaterFrame {
            effective_environment_flags: effective_flags,
            water_response_enabled: sub_c.surface_mode_raw != 0,
            position_y_raw: position[1],
            solid_or_sea_y_raw: common_environment_surface_raw(terrain, position[0], position[2]),
            self_mass_raw: entity.mass_raw,
            attached_cargo_mass: 0,
        },
    );
    apply_common_no_wind_drag_raw(
        &mut velocity,
        dt,
        effective_flags,
        CommonEnvironmentPhysics {
            runtime_wind_mode: environment.0,
            drag_strength: environment.1,
            ..CommonEnvironmentPhysics::default()
        },
        entity.mass_raw,
    );
    entity.set_velocity_raw(velocity);
    crate::intro2_common_dying::run_living_actor_surface(
        manager,
        id,
        crate::intro2_common_dying::Intro2ActorSurfaceFrame {
            metadata,
            terrain,
            active_model_extent_raw: model.radius,
            elapsed_micros: dt,
            retail_tick: frame.retail_tick,
            particle_environment: crate::world_fx::ParticleEnvironment::Terrain(
                crate::world_fx::TerrainCollisionContext::from_current_level_cache(frame.resources)
                    .ok_or(Block::Runtime("particle terrain context"))?,
            ),
        },
        frame.world_fx,
        death,
    )
    .map_err(Block::Surface)?;
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    super::live::commit_motion(entity, dt)?;
    // 12DA0 returns after master motion. 44FFA0 later calls 11A80, whose
    // intrusive walk owns 11AD0 terrain/static/pair contacts after particles.
    // A missing contact adapter must not freeze this earlier actor callback.
    Ok(())
}
