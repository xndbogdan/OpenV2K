//! DCA0/E870 detail sound, retained basis policy, E100/E370, then master motion.

use super::*;
use crate::{
    common_mover::{
        type9_attitude::Type9BodyBasis,
        type9_surface::{decay_actor_surface_timer_ms, ACTOR_SURFACE_OWNER_DISABLED_STATE_BIT},
    },
    entity::{apply_effective8_flyer_environment, EntityManager},
    entity_collision_state::{
        CommonWorldEffectProfile, EntityTypeRuntimeMetadata, BODY_BASIS_REBUILT_STATE_BIT,
    },
};

pub(super) fn effective_flags(entity: &Entity) -> Result<u32, Intro2Type10Block> {
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Intro2Type10Block::Graph);
    };
    if entity.collision.default_state_flags_at_0xc8 != RetailRuntimeValue::Known(8)
        || !matches!(
            context.active_style().style_address(),
            0x4c7a50
                | 0x4c7a98
                | 0x4c7bb8
                | 0x4c7c00
                | 0x4c7c48
                | 0x4c7c90
                | 0x4c7cd8
                | 0x4c7618
                | 0x4c7660
                | 0x4c7f60
                | 0x4c7fa8
        )
    {
        return Err(Intro2Type10Block::Runtime("effective style flags"));
    }
    // Class7's clears 21080/80 and class11's clears 95/11 all preserve
    // authored bit8; Guard's, Mobbing's and Run Away's styles clear nothing
    // (their +34/+38 are zero). Every one of these
    // styles has a zero enable mask.
    Ok(8)
}

pub(super) fn finish(
    manager: &mut EntityManager,
    id: u32,
    metadata: &EntityTypeRuntimeMetadata,
    frame: &mut Intro2Type10Frame<'_>,
    dt: u32,
    entry_state: u32,
    entry_effective_flags: u32,
) -> Result<(), Intro2Type10Block> {
    use Intro2Type10Block as Block;
    let physics = manager.common_environment_physics();
    if metadata.common_world_effects
        != RetailRuntimeValue::Known(CommonWorldEffectProfile::default())
    {
        return Err(Block::Metadata);
    }
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    if entry_state & crate::entity_scheduler::SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT != 0 {
        let record = frame
            .resources
            .global_entity_type(entity.entity_type as usize)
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
    // Both wrappers retain entry flags for 13F70, then E100 rereads the style.
    if entry_effective_flags != 8 {
        return Err(Block::Runtime("entry basis policy"));
    }
    let [heading, pitch, roll] = entity.rotation_heading_pitch_roll_raw();
    entity.physical_body_basis_q31 =
        RetailRuntimeValue::Known(Type9BodyBasis::from_angle_words(heading, pitch, roll));
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(BODY_BASIS_REBUILT_STATE_BIT, BODY_BASIS_REBUILT_STATE_BIT);
    effective_flags(entity)?;
    // Effective 8 keeps drag bit8: a nonzero wind mode takes EC60's
    // current-wind branch with the basis F70 just rebuilt above. Type 10 is
    // admitted without Sub-C, so E100 has no water response.
    apply_effective8_flyer_environment(
        entity,
        physics,
        frame.resources.level_terrain(),
        false,
        0,
        dt,
    )
    .map_err(Block::Runtime)?;
    // Type10 has no surface selectors or lifetime: E370 only decays +48.
    if super::live::bits(entity, ACTOR_SURFACE_OWNER_DISABLED_STATE_BIT)? == 0 {
        let RetailRuntimeValue::Known(timer) = entity.surface_lifetime_timer_ms_at_0x48 else {
            return Err(Block::Runtime("surface timer"));
        };
        entity.surface_lifetime_timer_ms_at_0x48 =
            RetailRuntimeValue::Known(decay_actor_surface_timer_ms(timer, dt));
    }
    super::live::commit_motion(entity, dt)
}
