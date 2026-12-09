//! Native Type94 hits: 10EB0/11250/11320 -> DAC0/DA00/DA60 -> 11030 -> 15040.
//!
//! The native allocation uses common vtable4C8A30 (+14 DAC0, +18 DA00,
//! +30 null). Each admitted style's +20/+24/+28 words is authenticated below;
//! Follow33, Search7 and Capture acquiring/pursuit use C690 at both hit slots;
//! attached Capture retains its null/D040 asymmetry. Search completion, class12
//! and initializer fallback are null. An unaudited hook retains the prefix.

use super::{intro2_type94_allocation_authenticates, Intro2Type94Block, Intro2Type94Owner};
use crate::{
    entity::{Entity, EntityManager},
    entity_behavior::{ActiveBehaviorStyle, ImpactCallbackPolicy},
    entity_collision_state::{
        active_model_slot_from_state_flags, RetailRuntimeValue, DYING_STATE_BIT,
    },
    impact_reaction::{
        apply_impact_reaction, ImpactReactionBody, IMPACT_REACTION_ENABLED_STATE_BIT,
        IMPACT_REACTION_NETWORKED_STATE_BIT, IMPACT_REACTION_SUPPRESSED_STATE_BIT,
    },
    intro2_common_dying::{
        publish_intro2_common_standard_death, Intro2CommonDyingBlock, Intro2CommonDyingOwner,
    },
    live_actor_checked_damage::{
        apply_live_actor_checked_damage, LiveActorDamageEntry, LiveActorDamageError,
        LiveActorDamageOutcome, LiveActorDamageRequest, LiveActorDeathResult,
    },
    primary_hit::PrimaryHitCapabilityEmission,
    resource_cache::ResourceCache,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    world_fx::{ParticleEntityImpact, WorldFx},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intro2Type94ImpactBlock {
    Runtime(&'static str),
    Callback(ImpactCallbackPolicy),
    Behavior(Intro2Type94Block),
    Damage(LiveActorDamageError<Intro2CommonDyingBlock, Intro2CommonDyingOwner>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intro2Type94ImpactOutcome {
    NotApplicable,
    Applied(LiveActorDamageOutcome<Intro2CommonDyingOwner>),
    Blocked {
        reason: Intro2Type94ImpactBlock,
        committed_prefix: bool,
    },
}

#[derive(Debug, Clone, Copy)]
enum HitEntry {
    Primary,
    Infected,
    Cured,
}

fn callback_policy(style: ActiveBehaviorStyle, entry: HitEntry) -> Option<ImpactCallbackPolicy> {
    // Exact executable words (style, +20 infected, +24 cured, +28 primary). In particular,
    // class12 and the unnamed initializer fallback have null hooks at both
    // offsets. The primary policy accessor alone cannot authenticate +20.
    let (_, infected, cured, primary) = [
        (0x004C_7B28, 0x0040_C690, 0x0040_C690, 0x0040_C690), // Follow acquiring
        (0x004C_7B70, 0x0040_C690, 0x0040_C690, 0x0040_C690), // Follow wandering
        (0x004C_7A50, 0x0040_C690, 0x0040_C690, 0x0040_C690), // Search acquiring
        (0x004C_7A98, 0x0040_C690, 0x0040_C690, 0x0040_C690), // Search Chase/Aim
        (0x004C_7FF0, 0x0040_C690, 0x0040_C690, 0x0040_C690), // Capture acquiring
        (0x004C_8038, 0x0040_C690, 0x0040_C690, 0x0040_C690), // Capture pursuit
        (0x004C_8080, 0, 0x0040_D040, 0x0040_D040),           // attached Capture variants
        (0x004C_80C8, 0, 0x0040_D040, 0x0040_D040),
        (0x004C_8110, 0, 0x0040_D040, 0x0040_D040),
        (0x004C_8158, 0, 0x0040_D040, 0x0040_D040),
        (0x004C_7AE0, 0, 0, 0), // Search completion
        (0x004C_7ED0, 0, 0, 0), // common class12
        (0x004C_7F18, 0, 0, 0), // common class12 completion
        (0x004C_74F8, 0, 0, 0), // initializer fallback
    ]
    .into_iter()
    .find(|(address, _, _, _)| *address == style.style_address())?;
    match match entry {
        HitEntry::Primary => primary,
        HitEntry::Infected => infected,
        HitEntry::Cured => cured,
    } {
        0 => Some(ImpactCallbackPolicy::None),
        0x0040_C690 => Some(ImpactCallbackPolicy::ReselectBehavior),
        0x0040_D040 => Some(ImpactCallbackPolicy::CapturePeopleCleanup),
        _ => unreachable!("the authenticated executable table is closed"),
    }
}

pub(crate) fn apply_intro2_type94_particle_hit(
    manager: &mut EntityManager,
    resources: &ResourceCache,
    world_fx: &mut WorldFx,
    scheduler: &mut SpecializedActorTaskScheduler,
    notifications: &mut crate::gameplay_notifications::GameplayNotifications,
    impact: ParticleEntityImpact,
    retail_tick: u32,
) -> Intro2Type94ImpactOutcome {
    if !manager
        .iter_all()
        .any(|entity| entity.id == impact.target_entity_id && entity.entity_type == 94)
    {
        return Intro2Type94ImpactOutcome::NotApplicable;
    }
    let mut committed = false;
    match run(
        manager,
        resources,
        world_fx,
        scheduler,
        notifications,
        impact,
        retail_tick,
        &mut committed,
    ) {
        Ok(result) => Intro2Type94ImpactOutcome::Applied(result),
        Err(reason) => Intro2Type94ImpactOutcome::Blocked {
            reason,
            committed_prefix: committed,
        },
    }
}

fn state_bits(entity: &Entity, mask: u32) -> Result<u32, Intro2Type94ImpactBlock> {
    match entity.collision.state_flags_at_0x08.masked(mask) {
        RetailRuntimeValue::Known(bits) => Ok(bits),
        _ => Err(Intro2Type94ImpactBlock::Runtime("state bits")),
    }
}

fn run(
    manager: &mut EntityManager,
    resources: &ResourceCache,
    world_fx: &mut WorldFx,
    scheduler: &mut SpecializedActorTaskScheduler,
    notifications: &mut crate::gameplay_notifications::GameplayNotifications,
    impact: ParticleEntityImpact,
    retail_tick: u32,
    committed: &mut bool,
) -> Result<LiveActorDamageOutcome<Intro2CommonDyingOwner>, Intro2Type94ImpactBlock> {
    use Intro2Type94ImpactBlock as Block;
    let id = impact.target_entity_id;
    let delivery = impact
        .packet_delivery()
        .map_err(|()| Block::Runtime("particle provenance"))?;
    let metadata = manager
        .type_runtime_metadata(94)
        .cloned()
        .ok_or(Block::Runtime("metadata"))?;
    super::native::authenticate_metadata(&metadata).map_err(|_| Block::Runtime("metadata"))?;
    let entity = manager.entity_mut(id).unwrap();
    if !intro2_type94_allocation_authenticates(entity) {
        return Err(Block::Runtime("native allocation"));
    }
    // An unresolved actor callback already owns its committed task/body prefix.
    // No hit entry may replace that custody or commit its own prefix.
    if scheduler.intro2_type94_has_pending_prefix(id) {
        return Err(Block::Runtime("pending actor prefix"));
    }
    let hit_entry = impact.entity_hit_entry();
    let infected = hit_entry == crate::damage::EntityHitEntry::Infected;
    let cured = hit_entry == crate::damage::EntityHitEntry::Cured;
    if infected || cured {
        // 11250/11320 apply their distinct model/cue prefixes before
        // DA00/DA60. Both packets retain zero static provenance.
        let applied = manager
            .apply_model_switch_particle_hit_prefix(id, hit_entry)
            .ok_or(Block::Runtime("model-switch prefix"))?;
        *committed = true;
        if let Some(sound) = applied.sound_id {
            world_fx.queue_fixed_positional_sound_raw(sound, applied.position_raw);
        }
    } else {
        entity.collision.last_hit_presentation_tick_at_0x34 =
            RetailRuntimeValue::Known(retail_tick);
        *committed = true;
        if crate::shared_actor_impact::static_route_hit(&impact) {
            crate::shared_actor_impact::play_static_route_cue(manager, world_fx, id)
                .map_err(Block::Runtime)?;
        }
    }
    let entity = manager.entity_mut(id).unwrap();
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Block::Runtime("current style"));
    };
    let entry = if cured {
        HitEntry::Cured
    } else if infected {
        HitEntry::Infected
    } else {
        HitEntry::Primary
    };
    match callback_policy(context.active_style(), entry)
        .ok_or(Block::Runtime("unaudited style hit slot"))?
    {
        ImpactCallbackPolicy::None => {}
        ImpactCallbackPolicy::ReselectBehavior => {
            if let Err(reason) = super::behavior::reselect(
                manager,
                id,
                world_fx,
                super::behavior::ReselectionEntry::DirectCallback,
            ) {
                // Unknown constructor evidence is not a retail failure result.
                // Retain its committed graph pending, including consumed RNG.
                if let Ok(owner) = Intro2Type94Owner::adopt_blocked_prefix(manager, id) {
                    scheduler.register_intro2_type94(owner);
                }
                return Err(Block::Behavior(reason));
            }
            let owner = Intro2Type94Owner::adopt(manager, id).map_err(Block::Behavior)?;
            scheduler.register_intro2_type94(owner);
        }
        other => return Err(Block::Callback(other)),
    }

    let entity = manager.entity_mut(id).unwrap();
    // A no-packet infect or cure skips 11030 and 15040.
    let Some(delivery) = delivery else {
        return Ok(crate::live_actor_checked_damage::LiveActorDamageOutcome::no_packet());
    };
    let flags = state_bits(
        entity,
        IMPACT_REACTION_ENABLED_STATE_BIT
            | IMPACT_REACTION_SUPPRESSED_STATE_BIT
            | IMPACT_REACTION_NETWORKED_STATE_BIT,
    )?;
    if flags & IMPACT_REACTION_NETWORKED_STATE_BIT != 0 {
        return Err(Block::Runtime("network impact"));
    }
    let mut body = ImpactReactionBody {
        state_flags_at_0x08: flags,
        mass_raw_at_0xb0: entity.mass_raw,
        linear_velocity_xyz_raw: entity.velocity_raw(),
        angular_heading_pitch_roll_raw: entity.rotation_heading_pitch_roll_raw(),
    };
    apply_impact_reaction(
        &mut body,
        id,
        crate::shared_actor_impact::impact_strength(&impact, delivery.packet.impact_sum_raw()),
        impact.velocity_raw,
        || u32::from(world_fx.next_shared_retail_random_u16()),
    )
    .map_err(|_| Block::Runtime("zero impact mass"))?;
    entity.set_velocity_raw(body.linear_velocity_xyz_raw);
    entity.set_rotation_heading_pitch_roll_raw(body.angular_heading_pitch_roll_raw);
    let checked = apply_live_actor_checked_damage(
        manager,
        world_fx,
        LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications: notifications,
                retail_tick: retail_tick,
            }),
            entity_id: id,
            delivery,
            entry: LiveActorDamageEntry::Checked,
        },
        |manager, world_fx, _feedback| {
            publish_intro2_common_standard_death(manager, id, world_fx).map(|owner| {
                LiveActorDeathResult {
                    returned_nonzero: owner.is_some(),
                    publication: owner,
                }
            })
        },
    )
    .map_err(|error| {
        *committed |= error.committed_prefix;
        if let Some(owner) = error.death_publication {
            scheduler.register_intro2_common_dying(owner);
        }
        Block::Damage(error)
    })?;
    if let Some(owner) = checked.death_publication {
        scheduler.register_intro2_common_dying(owner);
    }

    // 10EB0 tests the signed nonzero 15040 return, before buffer absorption.
    // Dying suppresses +80 sound only; capability8's class5 suffix still runs.
    // 11250/11320 never execute this primary-only suffix and never stamps +34.
    if !infected
        && !cured
        && !crate::shared_actor_impact::static_route_hit(&impact)
        && checked.filtered_damage_raw != 0
    {
        let entity = manager.entity_mut(id).unwrap();
        let flags = state_bits(entity, DYING_STATE_BIT | 0x2000 | 0x4000 | 0x8000_0000)?;
        if flags & DYING_STATE_BIT == 0 {
            let RetailRuntimeValue::Known(sound) = metadata.accepted_hit_presentation_sound_id
            else {
                return Err(Block::Runtime("accepted-hit sound"));
            };
            if let Some(sound) = sound {
                world_fx.queue_fixed_positional_sound_raw(sound, entity.position_raw());
            }
        }
        if entity.capability_flags & 8 != 0 {
            let slot = active_model_slot_from_state_flags(flags);
            let model = entity.model_slots[slot].ok_or(Block::Runtime("accepted-hit model"))?;
            let extent = resources
                .global_model(model)
                .ok_or(Block::Runtime("accepted-hit model extent"))?
                .radius;
            let mut position = entity.position_raw();
            position[2] = position[2].wrapping_sub(extent as i16);
            world_fx.emit_primary_hit_capability_follow_up_raw(
                PrimaryHitCapabilityEmission {
                    target_handle: id,
                    target_allocation_identity: u64::from(id),
                    selected_model_slot: slot,
                    selected_global_model_id: model as u16,
                    position_raw: position,
                    particle_class: 5,
                    particle_scale_raw: 0x800,
                    owner_sign: flags >> 31,
                },
                crate::world_fx::ParticleBirthContext::current_level(resources, retail_tick),
            );
        }
    }
    Ok(checked)
}

#[cfg(test)]
mod tests;
