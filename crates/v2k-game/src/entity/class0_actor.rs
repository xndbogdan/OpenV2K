//! Shared native class0 objects: common birth, C490 timer and living reselection.
//!
//! These instances use current Section12/13 records in ordinary worlds and Intro2.
//! Type52/68 quiet death, Type54 Change-Sea-Level abort and Type111 gates authenticate the
//! same constructor receipt; captured Level1 coordinates, model numbers and
//! task omissions do not. Two rows on the same constructor live in another
//! single-task program: Type50 in class36 Die When Moved, Type89 in class38
//! Change Sea Level. Type118's death leaves its allocation running the
//! class65 Geyser; Type36 lives and dies in class16 Generate Flares, and
//! Type110, the Queen, in class67.

use super::*;
use crate::{
    class0_timer::Class0TimerTaskState,
    entity_behavior::{select_initial_behavior, BehaviorWeightRule},
    entity_initializer::resolve_entity_initializer_with_selected_behavior,
};
use v2k_formats::levels::EntitySpawn;

mod autobot;
pub(super) mod cargo;
#[cfg(test)]
mod cargo_tests;
mod defender_ball;
mod live;
pub(crate) use autobot::ENTITY_TYPE as AUTOBOT_ENTITY_TYPE;
pub(crate) use defender_ball::ENTITY_TYPE as DEFENDER_BALL_ENTITY_TYPE;
mod megablast;
mod zero_record;
pub use megablast::MegablastBirth;
pub(crate) use zero_record::NativeType68ZeroRecordConstruction;
#[cfg(test)]
mod flare_tests;
#[cfg(test)]
mod later_world_tests;
#[cfg(test)]
mod queen_tests;
#[cfg(test)]
mod remote_beamer_tests;
#[cfg(test)]
mod sea_level_tests;
#[cfg(test)]
mod tests;
pub use live::{
    tick_class0_actor_owner, Class0ActorFrame, Class0ActorOutcome, Class0ActorOwner,
    Class0ActorTick, GeyserLift,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class0ActorError {
    Allocation,
    Metadata,
    Graph,
    Runtime(&'static str),
}

#[derive(Debug, Clone)]
pub(super) struct NativeClass0Runtime {
    allocation: MainBaseAbortActorLease,
    entity_type: u32,
    model_slots: [Option<usize>; 4],
    /// D4A0's post-grounding +90 copy, distinct from later current position.
    anchor_raw: [i16; 3],
    pending_prefix: bool,
    /// 416FF0's +80=self word is distinct from a SubJ/cargo attachment.
    pub(super) gate_self_relation: Option<u32>,
    /// The Autobot's Sub-D allocation (`FUN_004203D0`), which 409A80 builds.
    pub(super) autobot: Option<autobot::AutobotComponents>,
}

pub(super) fn authenticate_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> Result<(), Class0ActorError> {
    match entity_type {
        52 | 68 | 106 => {
            let profile = fresh_level_one_quiet_death_profile(entity_type)
                .ok_or(Class0ActorError::Metadata)?;
            if !quiet_death_metadata_matches(metadata, profile)
                || metadata.constructor_sound_attachment_id != RetailRuntimeValue::Known(None)
            {
                return Err(Class0ActorError::Metadata);
            }
            Ok(())
        }
        50 | 54 | 72 | 85 => {
            if crate::main_base_type54_abort::change_sea_level_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        89 => {
            if crate::main_base_type54_abort::living_change_sea_level_metadata(
                entity_type,
                metadata,
            ) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        118 => {
            if crate::main_base_type54_abort::geyser_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        36 => {
            if crate::main_base_type54_abort::flare_generator_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        74 => {
            if crate::main_base_type54_abort::remote_beamer_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        63 => {
            if crate::main_base_type54_abort::defender_ball_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        autobot::ENTITY_TYPE => autobot::authenticate_metadata(metadata),
        65 => {
            if crate::main_base_type54_abort::megablast_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        110 => {
            if crate::main_base_type54_abort::queen_metadata(entity_type, metadata) {
                Ok(())
            } else {
                Err(Class0ActorError::Metadata)
            }
        }
        111 if gate_metadata_matches(metadata) => Ok(()),
        _ => Err(Class0ActorError::Metadata),
    }
}

/// 416FF0 uses the common 104B0/C490 constructor, with only SubK allocated.
/// Model slots remain authored data and are retained by the allocation receipt.
fn gate_metadata_matches(metadata: &EntityTypeRuntimeMetadata) -> bool {
    use crate::entity_collision_state::{CommonMoverGklPayloads, CommonWorldEffectProfile};

    let Some(initializer) = &metadata.initializer else {
        return false;
    };
    let [choice] = initializer.behavior_choices.as_ref() else {
        return false;
    };
    metadata.mass_raw == 1
        && metadata.capability_flags == 0
        && metadata.initial_health_raw == Some(1)
        && metadata.damage_profile
            == Some(crate::damage::DamageProfile {
                thresholds_raw: [0; 7],
                multipliers_q8: [0; 7],
            })
        && metadata.common_world_effects
            == RetailRuntimeValue::Known(CommonWorldEffectProfile::default())
        && metadata.terrain_contact_task_lifetime_ms == RetailRuntimeValue::Known(0)
        && metadata.constructor_sound_attachment_id == RetailRuntimeValue::Known(Some(100))
        && metadata.accepted_hit_presentation_sound_id == RetailRuntimeValue::Known(None)
        && metadata.infected_model_presentation_sound_id == RetailRuntimeValue::Known(None)
        && metadata.death_sound_id == RetailRuntimeValue::Known(None)
        && metadata.target_warning_sound_id == RetailRuntimeValue::Known(None)
        && metadata.generic_hit_sound_id == RetailRuntimeValue::Known(None)
        && metadata.search_attack_optional_prelude_sound_id == RetailRuntimeValue::Known(None)
        && metadata.search_attack_aim_sound_id == RetailRuntimeValue::Known(None)
        && metadata.search_attack_aim_sound_period_raw == RetailRuntimeValue::Known(0)
        && metadata.run_away_optional_sound_id == RetailRuntimeValue::Known(None)
        && metadata.run_away_sound_period_raw == RetailRuntimeValue::Known(0)
        && metadata.sub_a_propulsion_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_b_lateral_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_c_lift_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_d_steering_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_f_swimming_descriptor == RetailRuntimeValue::Known(None)
        && metadata.projectile_emitter_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_n_payload.is_none()
        && metadata.status_component_descriptor == RetailRuntimeValue::Known(None)
        && metadata.actor_animation_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_h_external_frame_descriptor == RetailRuntimeValue::Known(None)
        && metadata.sub_j_attachment_descriptor == RetailRuntimeValue::Known(None)
        && metadata.common_mover_topology
            == RetailRuntimeValue::Known(CommonMoverComponentTopology {
                sub_k: true,
                ..CommonMoverComponentTopology::default()
            })
        && metadata.common_mover_gkl_payloads
            == RetailRuntimeValue::Known(CommonMoverGklPayloads {
                sub_g: None,
                sub_k: Some([1, 0]),
                sub_l: None,
            })
        && metadata.model_variable_count_raw == RetailRuntimeValue::Known(1)
        && initializer.initializer_state_flags_raw == 0x27285
        && initializer.common_axis_descriptor == CommonAxisDescriptor::default()
        && initializer.behavior_rule_ref == 1
        && initializer.alternate_behavior_class_ref == 2
        && choice.weight_rule_id == 1
        && choice.weight_multiplier == 1
        && choice.behavior_class_id == 0
}

/// The class of a row's singleton Always choice: class36 for Type50,
/// class38 for Type89, class16 for Type36, class59 for Type74, class67 for
/// Type110, class55 for Type65, class50 for Type63, class0 for every other
/// row.
pub(crate) fn living_class(entity_type: u32) -> u32 {
    if entity_type == autobot::ENTITY_TYPE {
        return autobot::BEHAVIOR_CLASS;
    }
    crate::main_base_type54_abort::class0_host_living_class(entity_type).unwrap_or(0)
}

/// AC60's initializer for the row's living program. Class38's 40BDC0 needs
/// the world for its burst and Primary; [`initialize_living_change_sea_level`]
/// completes it after its state edit here.
fn publish_living_graph(
    entity: &mut Entity,
    context: BehaviorContextRuntime,
    living_class: u32,
    next_random: &mut dyn FnMut() -> u32,
) {
    match living_class {
        0 => publish_class0_graph(entity, context),
        _ => {
            let program = behavior_program(living_class).expect("living program");
            entity.current_behavior_context = RetailRuntimeValue::Known(Some(context));
            let policy = initial_behavior_state_policy(program);
            entity
                .collision
                .state_flags_at_0x08
                .overwrite(policy.set_bits | policy.clear_bits, policy.set_bits);
            if living_class == 36 {
                // 40B980 clears T then S; 04A20's 01350/012E0 copies the
                // position into the Primary's record. No 06070 component runs.
                entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
                entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
                entity.actor_tasks.replace_prepared(
                    ActorTaskSlot::Primary,
                    PreparedActorTask::new(ActorTaskRuntime::DieWhenMoved(
                        crate::die_when_moved::DieWhenMovedTaskState::new(entity.position_raw()),
                    )),
                );
            }
            if living_class == 16 {
                publish_generate_flares_tasks(entity);
            }
            if living_class == 67 {
                publish_queen_tasks(entity);
            }
            if living_class == crate::megablast::BEHAVIOR_CLASS {
                // FUN_0040B140 clears T then S; FUN_00407800's Primary has no
                // timeout. A zero +88 word (the pickup's) starts empty in mode
                // 0; the deploy's births replace it with their word.
                entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
                entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
                entity.actor_tasks.replace_prepared(
                    ActorTaskSlot::Primary,
                    PreparedActorTask::new(ActorTaskRuntime::Megablast(
                        crate::megablast::MegablastTaskState::new(0),
                    )),
                );
            }
            if living_class == 50 {
                // FUN_0040B0F0 clears T then S; FUN_00407070's Primary has no
                // timeout, then one shared random word becomes the pitch.
                entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
                entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
                entity.actor_tasks.replace_prepared(
                    ActorTaskSlot::Primary,
                    PreparedActorTask::new(ActorTaskRuntime::DefenderBall),
                );
                let [heading, _, roll] = entity.rotation_heading_pitch_roll_raw();
                entity.set_rotation_heading_pitch_roll_raw([heading, next_random() as i16, roll]);
            }
            if living_class == autobot::BEHAVIOR_CLASS {
                // FUN_0040B200 clears T then S; FUN_004071F0's Primary has no
                // timeout and draws no random word.
                entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
                entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
                entity.actor_tasks.replace_prepared(
                    ActorTaskSlot::Primary,
                    PreparedActorTask::new(ActorTaskRuntime::DefenderDrone),
                );
            }
            if living_class == 59 {
                // FUN_0040C530 clears T then S and FUN_00405420 stores a Primary with no
                // timeout; the Sub-K word it charges starts at zero.
                entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
                entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
                entity.actor_tasks.replace_prepared(
                    ActorTaskSlot::Primary,
                    PreparedActorTask::new(ActorTaskRuntime::RemoteBeamer(0)),
                );
            }
        }
    }
}

/// The rest of class38's 40BDC0 on a body born into it (Type89): 440950's
/// burst at the body, the S and T clears, then 405040's Primary with the
/// `+88` word (or the derived height when it is zero) as its sea delta.
pub(super) fn initialize_living_change_sea_level(
    entity: &mut Entity,
    active_model_extent_raw: u16,
    terrain: &TerrainGrid,
    world_fx: &mut WorldFx,
    birth: crate::world_fx::ParticleBirthContext<'_>,
) -> Result<(), Class0ActorError> {
    use crate::main_base_type54_abort::{
        change_sea_level_delta_raw, MainBaseType54SeaDeltaSource, MainBaseType54SeaLevelTaskState,
    };
    let RetailRuntimeValue::Known(source) = entity.main_base_type54_sea_delta_source else {
        return Err(Class0ActorError::Runtime("sea delta source"));
    };
    if living_class(entity.entity_type) != 38
        || ActorTaskSlot::IN_RETAIL_TICK_ORDER
            .into_iter()
            .any(|slot| entity.actor_task_state(slot).is_some())
    {
        return Err(Class0ActorError::Graph);
    }
    let position_raw = entity.position_raw();
    // 40BDC0 takes 440950 for every type but 0x55 (Type85).
    world_fx.emit_scatter_surface_burst_raw(
        position_raw,
        active_model_extent_raw,
        Some((terrain.header[0] >> 8) as i16),
        entity.id,
        entity.entity_type as u8,
        birth,
    );
    entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
    entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
    let sea_delta_raw = match source {
        MainBaseType54SeaDeltaSource::DeriveFromActorModelAndSea => {
            change_sea_level_delta_raw(position_raw[1], active_model_extent_raw, terrain.header[0])
        }
        MainBaseType54SeaDeltaSource::ExplicitPreShiftWords(word) => word.wrapping_shl(8),
    };
    entity.actor_tasks.replace_prepared(
        ActorTaskSlot::Primary,
        PreparedActorTask::new(ActorTaskRuntime::ChangeSeaLevel(
            MainBaseType54SeaLevelTaskState::new(sea_delta_raw),
        )),
    );
    Ok(())
}

/// FUN_0040B8B0 clears T then S; FUN_00406300 stores a Primary with no
/// timeout or private data through 01020, without 06070's components.
fn publish_generate_flares_tasks(entity: &mut Entity) {
    entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
    entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
    entity.actor_tasks.replace_prepared(
        ActorTaskSlot::Primary,
        PreparedActorTask::new(ActorTaskRuntime::GenerateFlares),
    );
}

/// `FUN_0040D210` clears S then T and stores class67's Primary through
/// 01020: no timeout, no private data, tick `FUN_004222C0`. The Queen's
/// record stays in her Sub-K.
fn publish_queen_tasks(entity: &mut Entity) {
    entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
    entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
    entity.actor_tasks.replace_prepared(
        ActorTaskSlot::Primary,
        PreparedActorTask::new(ActorTaskRuntime::Queen),
    );
}

/// What 10C10 did to a Type36 or a Type110.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class0FlareDeath {
    /// Remote-owned or already dying: 10C10 returned at its entry.
    NoOp,
    /// The alternate, the living class again, was reinstalled on the dying
    /// body: class16 Generate Flares or class67 Queen.
    Republished,
}

impl EntityManager {
    /// 10C10 on a living Type36 or Type110: health zero and dying (no death
    /// sound or attachment), the style's null death callback, then DB80's
    /// direct alternate, the living class again. The caller owns scheduler
    /// custody.
    pub(crate) fn apply_class0_flare_death(
        &mut self,
        id: u32,
    ) -> Result<Class0FlareDeath, Class0ActorError> {
        if !self.native_class0_allocation_authenticates(id)
            || self.native_class0_has_pending_prefix(id)
        {
            return Err(Class0ActorError::Allocation);
        }
        let entity_type = self
            .entities
            .iter()
            .find(|entity| entity.id == id)
            .ok_or(Class0ActorError::Allocation)?
            .entity_type;
        if !matches!(
            entity_type,
            crate::main_base_type54_abort::TYPE36_ENTITY_TYPE
                | crate::main_base_type54_abort::TYPE110_ENTITY_TYPE
        ) {
            return Err(Class0ActorError::Metadata);
        }
        let metadata = self
            .type_metadata
            .get(entity_type as usize)
            .cloned()
            .ok_or(Class0ActorError::Metadata)?;
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .ok_or(Class0ActorError::Allocation)?;
        authenticate_metadata(entity.entity_type, &metadata)?;
        let route = classify_main_base_abort_actor(MainBaseAbortActorFacts {
            entity_id: id,
            entity_type: entity.entity_type,
            capability_flags: entity.capability_flags,
            state_flags: entity
                .collision
                .state_flags_at_0x08
                .masked(ORDINARY_DEATH_STATE_SKIP_MASK),
        });
        if route != (MainBaseAbortActorRoute::OrdinaryDeath { entity_id: id }) {
            return Err(Class0ActorError::Runtime("not an ordinary death"));
        }
        match entity
            .collision
            .state_flags_at_0x08
            .masked(REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT)
        {
            RetailRuntimeValue::Known(0) => {}
            RetailRuntimeValue::Known(_) => return Ok(Class0FlareDeath::NoOp),
            RetailRuntimeValue::Unresolved => {
                return Err(Class0ActorError::Runtime("generic death entry"))
            }
        }
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(Class0ActorError::Graph);
        };
        let living = living_class(entity_type);
        let task = if living == 67 {
            ActorTaskRuntime::Queen
        } else {
            ActorTaskRuntime::GenerateFlares
        };
        let program = behavior_program(living).ok_or(Class0ActorError::Graph)?;
        let primary = entity.actor_tasks.task_in_slot(ActorTaskSlot::Primary);
        if context.active_style().style_address() != program.initial_style.frame_address
            || context.active_style().death_callback_policy() != DeathCallbackPolicy::None
            || !primary.is_some_and(|primary| {
                entity.actor_tasks.task_state(primary) == Some(&task)
                    && entity.actor_tasks.wrapper_flags(primary)
                        == Some(crate::actor_task_owner::ActorTaskWrapperFlags {
                            alive: true,
                            in_callback: false,
                        })
            })
            || entity
                .actor_tasks
                .task_in_slot(ActorTaskSlot::Secondary)
                .is_some()
            || entity
                .actor_tasks
                .task_in_slot(ActorTaskSlot::Tertiary)
                .is_some()
        {
            return Err(Class0ActorError::Graph);
        }
        let selected = context
            .reselect_audited_type_default(program, 0, program.initial_style)
            .ok_or(Class0ActorError::Graph)?;
        entity.collision.health_raw = RetailRuntimeValue::Known(0);
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(DYING_STATE_BIT, DYING_STATE_BIT);
        entity.current_behavior_context = RetailRuntimeValue::Known(Some(selected));
        if living == 67 {
            publish_queen_tasks(entity);
        } else {
            publish_generate_flares_tasks(entity);
        }
        Ok(Class0FlareDeath::Republished)
    }
}

/// What 10C10 did to a Type118.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class0GeyserDeath {
    /// Remote-owned or already dying: 10C10 returned at its entry.
    NoOp,
    Published {
        sea_delta_raw: i32,
    },
}

impl EntityManager {
    /// 10C10 on a living Type118: health zero and dying (no death sound or
    /// attachment), class0's null death callback, then DB80's direct
    /// alternate class65. 40C500 clears T then S and 07BC0 publishes the
    /// Geyser Primary with its sea delta. The caller owns scheduler custody.
    pub(crate) fn apply_class0_geyser_death(
        &mut self,
        id: u32,
        terrain: &TerrainGrid,
    ) -> Result<Class0GeyserDeath, Class0ActorError> {
        if !self.native_class0_allocation_authenticates(id)
            || self.native_class0_has_pending_prefix(id)
        {
            return Err(Class0ActorError::Allocation);
        }
        let metadata = self
            .type_metadata
            .get(crate::main_base_type54_abort::TYPE118_ENTITY_TYPE as usize)
            .cloned()
            .ok_or(Class0ActorError::Metadata)?;
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .ok_or(Class0ActorError::Allocation)?;
        if entity.entity_type != crate::main_base_type54_abort::TYPE118_ENTITY_TYPE {
            return Err(Class0ActorError::Metadata);
        }
        authenticate_metadata(entity.entity_type, &metadata)?;
        let route = classify_main_base_abort_actor(MainBaseAbortActorFacts {
            entity_id: id,
            entity_type: entity.entity_type,
            capability_flags: entity.capability_flags,
            state_flags: entity
                .collision
                .state_flags_at_0x08
                .masked(ORDINARY_DEATH_STATE_SKIP_MASK),
        });
        if route != (MainBaseAbortActorRoute::OrdinaryDeath { entity_id: id }) {
            return Err(Class0ActorError::Runtime("not an ordinary death"));
        }
        match entity
            .collision
            .state_flags_at_0x08
            .masked(REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT)
        {
            RetailRuntimeValue::Known(0) => {}
            RetailRuntimeValue::Known(_) => return Ok(Class0GeyserDeath::NoOp),
            RetailRuntimeValue::Unresolved => {
                return Err(Class0ActorError::Runtime("generic death entry"))
            }
        }
        let RetailRuntimeValue::Known(source) = entity.main_base_type54_sea_delta_source else {
            return Err(Class0ActorError::Runtime("sea delta source"));
        };
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(Class0ActorError::Graph);
        };
        let living = behavior_program(0).ok_or(Class0ActorError::Graph)?;
        let geyser = behavior_program(65).ok_or(Class0ActorError::Graph)?;
        if context.active_style().style_address() != living.initial_style.frame_address
            || context.active_style().death_callback_policy() != DeathCallbackPolicy::None
            || !native_class0_quiet_death_tasks_are_locally_releasable(entity)
        {
            return Err(Class0ActorError::Graph);
        }
        let selected = context
            .reselect_audited_type_default(geyser, 0, geyser.initial_style)
            .ok_or(Class0ActorError::Graph)?;
        let sea_delta_raw = crate::geyser::geyser_sea_delta_raw(
            match source {
                crate::main_base_type54_abort::MainBaseType54SeaDeltaSource::ExplicitPreShiftWords(
                    word,
                ) => word,
                crate::main_base_type54_abort::MainBaseType54SeaDeltaSource::DeriveFromActorModelAndSea => 0,
            },
            entity.position_raw()[1],
            terrain.header[0],
        );
        entity.collision.health_raw = RetailRuntimeValue::Known(0);
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(DYING_STATE_BIT, DYING_STATE_BIT);
        entity.current_behavior_context = RetailRuntimeValue::Known(Some(selected));
        entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
        entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
        entity.actor_tasks.replace_prepared(
            ActorTaskSlot::Primary,
            PreparedActorTask::new(ActorTaskRuntime::Geyser(
                crate::geyser::GeyserTaskState::new(sea_delta_raw),
            )),
        );
        Ok(Class0GeyserDeath::Published { sea_delta_raw })
    }
}

fn publish_class0_graph(entity: &mut Entity, context: BehaviorContextRuntime) {
    entity.current_behavior_context = RetailRuntimeValue::Known(Some(context));
    let policy = initial_behavior_state_policy(behavior_program(0).expect("class0 program"));
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(policy.set_bits | policy.clear_bits, policy.set_bits);
    // C490 clears S then T before replacing P through 02800/05F80. There are
    // no 06070 component branches for these profiles, hence no extra RNG draw.
    entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
    entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
    entity.actor_tasks.replace_prepared(
        ActorTaskSlot::Primary,
        PreparedActorTask::new(ActorTaskRuntime::Class0Timer(Class0TimerTaskState::new())),
    );
}

pub(super) fn reselect_class0_actor(
    entity: &mut Entity,
    metadata: &EntityTypeRuntimeMetadata,
    next_random: &mut dyn FnMut() -> u32,
) -> Result<(), Class0ActorError> {
    authenticate_metadata(entity.entity_type, metadata)?;
    if entity.collision.state_flags_at_0x08.masked(DYING_STATE_BIT) != RetailRuntimeValue::Known(0)
    {
        return Err(Class0ActorError::Runtime("living selector"));
    }
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Class0ActorError::Graph);
    };
    let living = living_class(entity.entity_type);
    let program = behavior_program(living).ok_or(Class0ActorError::Metadata)?;
    let context = context
        .reselect_named_type_default(program, 0, program.initial_style)
        .ok_or(Class0ActorError::Graph)?;
    // AC60's living path draws even for the singleton Always choice. The
    // already-dying factory/MainBase class0 policy deliberately differs.
    let choices = &metadata.initializer.as_ref().unwrap().behavior_choices;
    let selected = select_initial_behavior(
        choices,
        |rule| i32::from(rule == BehaviorWeightRule::Always),
        &mut *next_random,
    )
    .map_err(|_| Class0ActorError::Metadata)?;
    debug_assert_eq!(
        selected.map(|selection| u32::from(selection.program.class_id)),
        Some(living)
    );
    publish_living_graph(entity, context, living, next_random);
    Ok(())
}

/// Inputs to the shared 104B0/D4A0/C490 birth before its caller publishes
/// the allocation. Surface bits come from that caller's proven world clock or
/// dry-terrain comparison; task and grounding semantics do not depend on scene.
#[derive(Clone, Copy)]
pub(super) enum Class0SpawnInput<'a> {
    Authored(&'a EntitySpawn),
    /// 451C00 zeros the instance record before setting its requested type.
    ZeroRecord {
        entity_type: u32,
    },
    /// Controller op `0x38` copies the player's current XYZ, velocity, and Euler.
    AtPose {
        entity_type: u32,
        position_raw: [i16; 3],
        rotation_raw: [i16; 3],
        velocity_raw: [i16; 3],
    },
}

impl Class0SpawnInput<'_> {
    fn authorizes(self, entity: &Entity) -> bool {
        match self {
            Self::Authored(spawn) => {
                entity.authored_spawn_index == Some(spawn.index)
                    && entity.entity_type == spawn.entity_type
                    && !spawn.has_animation
                    && spawn.animation.is_none()
                    && !spawn.has_config
                    && spawn.config.is_none()
            }
            Self::ZeroRecord { entity_type } => {
                entity.authored_spawn_index.is_none()
                    && entity.entity_type == entity_type
                    && entity.position_raw() == [0; 3]
                    && entity.velocity_raw() == [0; 3]
                    && entity.rotation_heading_pitch_roll_raw() == [0; 3]
            }
            Self::AtPose {
                entity_type,
                position_raw,
                rotation_raw,
                velocity_raw,
            } => {
                entity.authored_spawn_index.is_none()
                    && entity.entity_type == entity_type
                    && entity.position_raw() == position_raw
                    && entity.rotation_heading_pitch_roll_raw() == rotation_raw
                    && entity.velocity_raw() == velocity_raw
            }
        }
    }

    fn position_raw(self) -> [i16; 3] {
        match self {
            Self::Authored(spawn) => spawn.position_raw(),
            Self::ZeroRecord { .. } => [0; 3],
            Self::AtPose { position_raw, .. } => position_raw,
        }
    }

    fn param(self) -> u32 {
        match self {
            Self::Authored(spawn) => spawn.param,
            Self::ZeroRecord { .. } | Self::AtPose { .. } => 0,
        }
    }
}

pub(super) struct Class0ActorConstruction<'a> {
    pub allocation: MainBaseAbortActorLease,
    pub metadata: &'a EntityTypeRuntimeMetadata,
    pub spawn: Class0SpawnInput<'a>,
    pub resources: EntityConstructionResources<'a>,
    pub constructor_surface_bits: u32,
}

pub(super) fn construct_class0_actor(
    entity: &mut Entity,
    request: Class0ActorConstruction<'_>,
    next_random: &mut impl FnMut() -> u32,
) -> Result<NativeClass0Runtime, Class0ActorError> {
    let Class0ActorConstruction {
        allocation,
        metadata,
        spawn,
        resources,
        constructor_surface_bits,
    } = request;
    authenticate_metadata(entity.entity_type, metadata)?;
    let terrain = resources
        .terrain
        .ok_or(Class0ActorError::Runtime("constructor terrain"))?;
    if !spawn.authorizes(entity)
        || entity.current_behavior_context != RetailRuntimeValue::Unresolved
        || ActorTaskSlot::IN_RETAIL_TICK_ORDER
            .into_iter()
            .any(|slot| entity.actor_task_state(slot).is_some())
        || allocation.entity_id != entity.id
    {
        return Err(Class0ActorError::Graph);
    }
    let initializer = metadata
        .initializer
        .as_ref()
        .ok_or(Class0ActorError::Metadata)?;
    let living_class = living_class(entity.entity_type);
    let initial_selection = match entity.initial_behavior {
        RetailRuntimeValue::Known(Some(selection))
            if u32::from(selection.program.class_id) == living_class =>
        {
            selection
        }
        _ => return Err(Class0ActorError::Metadata),
    };
    let resolution = resolve_entity_initializer_with_selected_behavior(
        EntityInitializerRequest {
            metadata: Some(metadata),
            spawn_param: spawn.param(),
            authored_position_raw: spawn.position_raw(),
            terrain: Some(terrain),
            resource_domain: ResourceDomainRelation::Current,
        },
        Some(initial_selection),
    );
    let mut state = resolution.state_flags;
    state.overwrite(
        crate::entity_initializer::CONSTRUCTOR_SURFACE_STATE_MASK,
        constructor_surface_bits,
    );
    let mut grounded = spawn.position_raw();
    // D4A0's40D513 bit20 gates the entire terrain/radius/+90 block.
    // Type111 lacks it and must retain the caller's marker height.
    if initializer.initializer_state_flags_raw & 0x20 != 0 {
        let model_height = if initializer.initializer_state_flags_raw & 0x40 != 0 {
            let RetailRuntimeValue::Known(active_slot) = entity.collision.active_model_slot()
            else {
                return Err(Class0ActorError::Runtime("constructor model slot"));
            };
            let active_model = entity
                .model_slots
                .get(active_slot)
                .copied()
                .flatten()
                .ok_or(Class0ActorError::Runtime("constructor model"))?;
            resources
                .model_extent_raw
                .and_then(|lookup| lookup(active_model))
                .ok_or(Class0ActorError::Runtime("constructor model header08"))? as i16
        } else {
            0
        };
        grounded[1] = terrain
            .bilinear_height_raw(grounded[0], grounded[2])
            .wrapping_add(model_height);
    }
    let context = BehaviorContextRuntime::from_fresh_weighted_selection(initial_selection)
        .ok_or(Class0ActorError::Metadata)?;
    // Every fallible source/shape lookup precedes the singleton selector.
    let selected = select_initial_behavior(
        &initializer.behavior_choices,
        |rule| i32::from(rule == BehaviorWeightRule::Always),
        &mut *next_random,
    )
    .map_err(|_| Class0ActorError::Metadata)?;
    debug_assert_eq!(selected, Some(initial_selection));
    entity.set_position_raw(grounded);
    entity.collision.state_flags_at_0x08 = state;
    // Explicit native policy for 104B0's unwritten transient mass word.
    entity.collision.animation_offset_at_0xb2 = RetailRuntimeValue::Known(0);
    // D720/13F70 retains the spawn Euler-derived basis, including 0x38's
    // player +0xA2/+0xA4/+0xA6 copy.
    entity.apply_d720_euler_body_basis();
    publish_living_graph(entity, context, living_class, next_random);
    if matches!(entity.entity_type, 50 | 54 | 72 | 85 | 89 | 118) {
        if let Class0SpawnInput::Authored(spawn) = spawn {
            let word = i32::from_le_bytes(
                spawn.extra[8..12]
                    .try_into()
                    .expect("fixed Section-13 payload slice"),
            );
            entity.main_base_type54_sea_delta_source = RetailRuntimeValue::Known(if word == 0 {
                crate::main_base_type54_abort::MainBaseType54SeaDeltaSource::DeriveFromActorModelAndSea
            } else {
                crate::main_base_type54_abort::MainBaseType54SeaDeltaSource::ExplicitPreShiftWords(
                    word,
                )
            });
        }
    }
    Ok(NativeClass0Runtime {
        allocation,
        entity_type: entity.entity_type,
        model_slots: entity.model_slots,
        anchor_raw: grounded,
        pending_prefix: false,
        gate_self_relation: None,
        autobot: None,
    })
}

impl EntityManager {
    pub(crate) fn native_gate_self_relation(&self, id: u32) -> Option<u32> {
        self.native_class0_actors.get(&id)?.gate_self_relation
    }

    pub(crate) fn native_class0_construction_present(&self, id: u32) -> bool {
        self.native_class0_actors.contains_key(&id)
    }

    pub(crate) fn native_class0_allocation_authenticates(&self, id: u32) -> bool {
        let Some(runtime) = self.native_class0_actors.get(&id) else {
            return false;
        };
        self.entities
            .iter()
            .find(|entity| entity.id == id)
            .is_some_and(|entity| {
                observe_main_base_abort_actor(entity, self.allocation_generation).lease
                    == runtime.allocation
                    && entity.entity_type == runtime.entity_type
                    && entity.model_slots == runtime.model_slots
            })
    }

    /// `FUN_004225C0`'s `+A8` write on the Type68 the Queen holds: model
    /// slot 0, which a living body draws, and the allocation receipt.
    pub(crate) fn set_native_class0_model_slot0(
        &mut self,
        id: u32,
        model: usize,
    ) -> Result<(), Class0ActorError> {
        if !self.native_class0_allocation_authenticates(id) {
            return Err(Class0ActorError::Allocation);
        }
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .ok_or(Class0ActorError::Allocation)?;
        let RetailRuntimeValue::Known(slot) = entity.collision.active_model_slot() else {
            return Err(Class0ActorError::Runtime("active model slot"));
        };
        entity.model_slots[0] = Some(model);
        if slot == 0 {
            entity.model_index = Some(model);
        }
        let slots = entity.model_slots;
        self.native_class0_actors
            .get_mut(&id)
            .ok_or(Class0ActorError::Allocation)?
            .model_slots = slots;
        Ok(())
    }

    pub(crate) fn native_class0_has_pending_prefix(&self, id: u32) -> bool {
        self.native_class0_actors
            .get(&id)
            .is_some_and(|runtime| runtime.pending_prefix)
    }

    pub(super) fn set_native_class0_pending_prefix(&mut self, id: u32, pending: bool) -> bool {
        let Some(runtime) = self.native_class0_actors.get_mut(&id) else {
            return false;
        };
        runtime.pending_prefix = pending;
        true
    }
}
