//! Live Hive component custody, dynamic births and forced-contact publication.

use super::*;
use crate::hive_controller::{hive_wreck_retry_requested, HiveWreckPlayerContactFrame};
use crate::hive_impact::{
    evaluate_hive_impact, HiveImpactBlock, HiveImpactOutcome, HiveImpactRequest,
};

#[cfg(test)]
mod tests;

impl EntityManager {
    /// `4259F0 -> 1CE10` writes only the retained Sub-N latch. Its later
    /// component visit owns death, replacement tasks and nested effects.
    pub(crate) fn apply_live_hive_pair_impact(
        &mut self,
        hive_id: u32,
        opposite_id: u32,
    ) -> Result<Option<HiveImpactOutcome>, HiveImpactBlock> {
        let opposite = self
            .entities
            .iter()
            .find(|entity| entity.id == opposite_id)
            .ok_or(HiveImpactBlock::MissingOpposite {
                entity_id: opposite_id,
            })?;
        // The consuming people branch precedes the impact branch in 4259F0.
        if opposite.capability_flags & 0x0C00 != 0 || opposite.capability_flags & 0x2000 == 0 {
            return Ok(None);
        }
        let opposite_position_raw = opposite.position_raw();
        let opposite_velocity_raw = opposite.velocity_raw();
        let opposite_mass_raw = opposite.mass_raw;
        let index = self
            .entities
            .iter()
            .position(|entity| entity.id == hive_id)
            .ok_or(HiveImpactBlock::MissingHive { entity_id: hive_id })?;
        let hive = &self.entities[index];
        let metadata = self.type_metadata.get(hive.entity_type as usize);
        if !crate::hive_controller::live_component_authenticates(hive, metadata) {
            return Err(HiveImpactBlock::UnauthenticatedLiveHive { entity_id: hive_id });
        }
        let payload = metadata
            .and_then(|metadata| metadata.sub_n_payload)
            .ok_or(HiveImpactBlock::MissingDescriptorAttachment { entity_id: hive_id })?;
        let descriptor_attachment_raw = std::array::from_fn(|axis| {
            i16::from_le_bytes([payload[4 + axis * 2], payload[5 + axis * 2]])
        });
        let outcome = evaluate_hive_impact(HiveImpactRequest {
            hive_position_raw: hive.position_raw(),
            descriptor_attachment_raw,
            opposite_position_raw,
            opposite_velocity_raw,
            opposite_mass_raw,
        })?;
        if outcome.forced_death {
            let RetailRuntimeValue::Known(Some(runtime)) = &mut self.entities[index].sub_n_runtime
            else {
                return Err(HiveImpactBlock::UnresolvedSubN { entity_id: hive_id });
            };
            runtime.request_forced_death();
        }
        Ok(Some(outcome))
    }

    /// `425A27..425AA5`: the live Hive consumes a `0xC00` body. It emits
    /// operation 0x33 at the body's position (its remote byte the Hive's
    /// state bit 31), then `410B70` stages the body's deferred destroy (a
    /// no-op when already pending), and returns null. The position goes to
    /// the caller, which owns operation 0x33's local particle.
    pub(crate) fn consume_live_hive_pair_body(
        &mut self,
        hive_id: u32,
        opposite_id: u32,
    ) -> Result<[i16; 3], HiveImpactBlock> {
        let hive = self
            .entities
            .iter()
            .find(|entity| entity.id == hive_id)
            .ok_or(HiveImpactBlock::MissingHive { entity_id: hive_id })?;
        if !crate::hive_controller::live_component_authenticates(
            hive,
            self.type_metadata.get(hive.entity_type as usize),
        ) {
            return Err(HiveImpactBlock::UnauthenticatedLiveHive { entity_id: hive_id });
        }
        let opposite = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == opposite_id && entity.capability_flags & 0x0C00 != 0)
            .ok_or(HiveImpactBlock::MissingOpposite {
                entity_id: opposite_id,
            })?;
        let position_raw = opposite.position_raw();
        if opposite
            .collision
            .state_flags_at_0x08
            .masked(DEFERRED_DESTROY_PENDING_STATE_BIT)
            != RetailRuntimeValue::Known(DEFERRED_DESTROY_PENDING_STATE_BIT)
        {
            opposite.mark_actor_deferred_destroy_pending();
            self.queue_actor_deferred_destroy(opposite_id);
        }
        Ok(position_raw)
    }
}

/// `1BEB0`'s two death branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HiveWalkDeath {
    /// A nonzero controller word with Sub-N `+44` latched (a hard pair hit)
    /// or health at or below zero (a kill since the last walk): the walk's own
    /// burst and radial. `locked`: the word was 1, which `FUN_0041D050` counts.
    Branch { forced: bool, locked: bool },
    /// A controller word already zero on a body not yet dying: `10C10`.
    Wreck,
}

impl EntityManager {
    /// The death branch this walk of a Hive takes.
    pub(crate) fn hive_walk_death_due(&self, entity_id: u32) -> Option<HiveWalkDeath> {
        let entity = self.entities.iter().find(|entity| entity.id == entity_id)?;
        let emitter = entity.authored_radial_emitter.as_ref()?;
        if !emitter.behavior_enabled() {
            return None;
        }
        if emitter.controller_state() == crate::entity_emitters::HIVE_CONTROLLER_DEAD {
            return (!emitter.dying_slot0()).then_some(HiveWalkDeath::Wreck);
        }
        let forced = matches!(entity.sub_n_runtime,
            RetailRuntimeValue::Known(Some(runtime)) if runtime.forced_death_requested());
        let dead =
            matches!(entity.collision.health_raw, RetailRuntimeValue::Known(health) if health <= 0);
        (forced || dead).then_some(HiveWalkDeath::Branch {
            forced,
            locked: emitter.controller_state() == crate::entity_emitters::HIVE_CONTROLLER_LOCKED,
        })
    }

    /// `FUN_0041D050`: with no objective hostile, every Hive still locked
    /// unlocks (its next walk announces it); with one, whether any is locked.
    pub(crate) fn release_locked_hives(&mut self, hostile: bool) -> bool {
        for emitter in self
            .entities
            .iter_mut()
            .filter(|entity| entity.capability_flags & 0x10 != 0)
            .filter_map(|entity| entity.authored_radial_emitter.as_mut())
        {
            if emitter.controller_state() == crate::entity_emitters::HIVE_CONTROLLER_LOCKED {
                if hostile {
                    return true;
                }
                emitter.release_lock();
            }
        }
        false
    }

    /// One live-list callback prefix over the caller's terrain view; each
    /// write reaches `effects` as it happens (`frame.terrain` is unread).
    pub(crate) fn advance_authored_hive_component_prefix(
        &mut self,
        entity_id: u32,
        mut frame: AuthoredHiveComponentFrame<'_>,
        mut terrain: Option<InfectionTerrainSnapshot>,
        mode: ComponentUpdateMode,
        effects: &mut impl AuthoredHiveComponentEffects,
    ) -> Result<Vec<InfectionCellWrite>, AuthoredHiveInfectionBlock> {
        self.advance_hive_component_state(entity_id, &mut frame, mode, &mut terrain, effects)?;
        terrain
            .map(InfectionTerrainSnapshot::into_writes)
            .ok_or(AuthoredHiveInfectionBlock::MissingTerrain)
    }

    pub(super) fn advance_hive_component_state(
        &mut self,
        entity_id: u32,
        frame: &mut AuthoredHiveComponentFrame<'_>,
        mode: ComponentUpdateMode,
        infection_terrain: &mut Option<InfectionTerrainSnapshot>,
        effects: &mut impl AuthoredHiveComponentEffects,
    ) -> Result<(), AuthoredHiveInfectionBlock> {
        let Some(index) = self.entities.iter().position(|entity| {
            entity.id == entity_id && entity.active && entity.authored_radial_emitter.is_some()
        }) else {
            return Ok(());
        };
        let branch = matches!(
            self.hive_walk_death_due(entity_id),
            Some(HiveWalkDeath::Branch { .. })
        );
        if !self.entities[index]
            .authored_radial_emitter
            .as_ref()
            .unwrap()
            .dying_slot0()
        {
            crate::hive_controller::live_health_inputs(
                &self.entities[index],
                self.type_metadata
                    .get(self.entities[index].entity_type as usize),
            )?;
        }
        let elapsed_us = frame.elapsed_us;
        let objective_hostile_present = objective_hostile_present(&self.entities).map_err(
            |ObjectivePredicateBlock::UnresolvedObjectiveState { entity_id }| {
                AuthoredHiveInfectionBlock::UnresolvedObjectiveState { entity_id }
            },
        );
        let entity = &mut self.entities[index];
        let position_raw = entity.position_raw();
        let source_id = entity.id;
        let dying = entity
            .authored_radial_emitter
            .as_ref()
            .unwrap()
            .dying_slot0();
        let (mut health_raw, authored_health_raw) = if dying {
            (0, 0)
        } else {
            crate::hive_controller::live_health_inputs(
                entity,
                self.type_metadata.get(entity.entity_type as usize),
            )
            .expect("live inputs preflighted before the shared component pass")
        };
        if let Some(emitter) = entity.authored_radial_emitter.as_mut() {
            match (objective_hostile_present, infection_terrain.as_mut()) {
                (Ok(objective_hostile_present), Some(infection_terrain)) => {
                    emitter.advance_component(
                        crate::entity_emitters::HiveComponentVisit {
                            objective_hostile_present,
                            mode,
                            source_position_raw: position_raw,
                            source_id,
                            health: if branch {
                                health_raw = 0;
                                HiveComponentHealth::Forced
                            } else if dying {
                                HiveComponentHealth::Dying
                            } else {
                                let RetailRuntimeValue::Known(Some(sub_n)) =
                                    &mut entity.sub_n_runtime
                                else {
                                    unreachable!("validated Sub-N")
                                };
                                HiveComponentHealth::Live(HiveLiveHealth {
                                    health_raw: &mut health_raw,
                                    authored_health_raw,
                                    grace_timer_us: sub_n.live_grace_timer_us_mut(),
                                })
                            },
                        },
                        frame,
                        infection_terrain,
                        effects,
                    );
                }
                _ => {
                    if !emitter.dying_slot0() {
                        emitter.advance_sub_k(elapsed_us, mode);
                    }
                    emitter.advance_wreck_timer(elapsed_us);
                    emitter.advance_radial(elapsed_us, mode, position_raw, source_id, |emission| {
                        effects.emit_authored_radial(emission)
                    });
                }
            }
        }
        if !dying {
            entity.collision.health_raw = RetailRuntimeValue::Known(health_raw);
        }
        objective_hostile_present.map(|_| ())
    }

    /// DCA0 follows every component phase, including creature/ejection RNG.
    pub(crate) fn finish_authored_hive_component(
        &mut self,
        entity_id: u32,
        elapsed_us: u32,
        mode: ComponentUpdateMode,
        effects: &mut impl AuthoredHiveComponentEffects,
    ) {
        if let Some(emitter) = self
            .entity_mut(entity_id)
            .and_then(|entity| entity.authored_radial_emitter.as_mut())
        {
            if emitter.dying_slot0() {
                emitter.advance_sub_k(elapsed_us, mode);
            }
        }
        let Some(entity) = self
            .entities
            .iter()
            .find(|entity| entity.id == entity_id && entity.active)
        else {
            return;
        };
        // 12DA0 -> DCA0 runs its descriptor sound gate after the complete
        // task cursor, including the Hive's Sub-N/K work. This is a
        // visible-actor stochastic cue, not a projectile or camera event.
        if mode == ComponentUpdateMode::Detailed
            && entity
                .authored_radial_emitter
                .as_ref()
                .is_some_and(|emitter| emitter.behavior_enabled())
        {
            match (
                self.type_metadata
                    .get(entity.entity_type as usize)
                    .map(|metadata| metadata.detailed_sound_policy),
                entity.collision.health_raw,
                entity.collision.state_flags_at_0x08.masked(0x800),
            ) {
                (
                    Some(RetailRuntimeValue::Known(policy)),
                    RetailRuntimeValue::Known(health),
                    RetailRuntimeValue::Known(visible),
                ) => {
                    if let Some(sound_id) =
                        policy.plan(health, visible != 0, elapsed_us, &mut || {
                            u32::from(effects.next_shared_random_u16())
                        })
                    {
                        effects.queue_hive_detailed_sound(sound_id, entity.position_raw());
                    }
                }
                _ => eprintln!(
                    "Hive entity{}: unresolved DCA0 sound policy/state; cue skipped",
                    entity.id
                ),
            }
        }
    }
}

impl EntityManager {
    /// `FUN_0041BEB0`'s wreck suction on the craft, in the Hive's own mouth
    /// walk (its clock already advanced in the same visit). No RNG. Returns
    /// `FUN_00456D10`'s interior request without selecting an authored
    /// marker; the campaign selector owns the retained arrival and
    /// current-world retry.
    pub fn apply_hive_wreck_player_contact(
        &mut self,
        hive_id: u32,
        frame: HiveWreckPlayerContactFrame,
    ) -> bool {
        let Some(player) = self
            .player()
            .filter(|player| hive_wreck_player_contact_eligible(player))
        else {
            return false;
        };
        let player_position_raw = player.position_raw();
        let Some(entity) = self
            .entities
            .iter()
            .find(|entity| entity.id == hive_id && entity.active)
        else {
            return false;
        };
        let (Some(origin), Some(emitter)) = (
            hive_wreck_contact_origin(entity),
            entity.authored_radial_emitter.as_ref(),
        ) else {
            return false;
        };
        let Some(velocity) = emitter.apply_wreck_suction(
            frame.elapsed_us,
            origin,
            player_position_raw,
            player.velocity_raw(),
        ) else {
            return false;
        };
        // Source admits only a dead/null Hive to the retry branch.
        // Retained task custody alone cannot forge that body state.
        let state = entity.collision.state_flags_at_0x08;
        let hive_dead = state.masked(0x4000) == RetailRuntimeValue::Known(0x4000)
            || state.masked(u32::MAX) == RetailRuntimeValue::Known(0);
        let retry_requested = hive_dead
            && hive_wreck_retry_requested(origin, player_position_raw, frame.session_aborted);
        if let Some(player) = self.player_mut() {
            player.set_velocity_raw(velocity);
        }
        retry_requested
    }
}

/// One body `FUN_0041BEB0`'s mouth walk takes into a dying Hive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiveMouthSwallow {
    /// The controller's body: `FUN_00448760` releases it on its next Player
    /// Control visit.
    Controlled(u32),
    /// Any other body: staged for the deferred sweep (`FUN_00410B70`).
    Staged(u32),
}

/// `FUN_0041BEB0`'s mouth walk takes a body this far below the mouth.
const HIVE_MOUTH_DEPTH_RAW: i32 = -0x20;
/// ... and within this squared horizontal radius of it.
const HIVE_MOUTH_RADIUS_SQUARED: i32 = 0x24000;
/// The walk's outer octagonal bound, as the wreck's suction.
const HIVE_MOUTH_REACH_RAW: i32 = 8_000;

impl EntityManager {
    /// `FUN_0041BEB0`'s mouth walk on a dying Hive whose Sub-N `+4C` marker
    /// gate is set: a body in its mouth ([`Self::body_in_hive_mouth`])
    /// without capability bit 0 and without the carried bit `0x1000` is
    /// swallowed: the controller's body (`FUN_00443AF0`) other than a Type98
    /// is released (`FUN_00448760`), any other is staged for the sweep
    /// (`FUN_00410B70`), which this commits. A live Hive's mouth is
    /// [`crate::hive_mouth`]'s.
    pub fn apply_hive_mouth_swallows(
        &mut self,
        hive_id: u32,
        controlled_body: Option<u32>,
    ) -> Vec<HiveMouthSwallow> {
        let mut swallows = Vec::new();
        let Some(hive) = self.entities.iter().find(|entity| entity.id == hive_id) else {
            return swallows;
        };
        if hive.collision.state_flags_at_0x08.masked(DYING_STATE_BIT)
            != RetailRuntimeValue::Known(DYING_STATE_BIT)
        {
            return swallows;
        }
        let Some(mouth) = hive_wreck_contact_origin(hive) else {
            return swallows;
        };
        for body in &self.entities {
            if !in_hive_mouth(mouth, body) {
                continue;
            }
            if body.capability_flags & 1 != 0
                || body.collision.state_flags_at_0x08.masked(0x1000) != RetailRuntimeValue::Known(0)
            {
                continue;
            }
            swallows.push(if controlled_body == Some(body.id) {
                HiveMouthSwallow::Controlled(body.id)
            } else {
                HiveMouthSwallow::Staged(body.id)
            });
        }
        for swallow in &swallows {
            let HiveMouthSwallow::Staged(id) = *swallow else {
                continue;
            };
            let Some(entity) = self.entities.iter_mut().find(|entity| entity.id == id) else {
                continue;
            };
            // FUN_00410B70 stages a body once.
            if entity
                .collision
                .state_flags_at_0x08
                .masked(crate::entity_collision_state::DEFERRED_DESTROY_PENDING_STATE_BIT)
                == RetailRuntimeValue::Known(0)
            {
                entity.mark_actor_deferred_destroy_pending();
                self.queue_actor_deferred_destroy(id);
            }
        }
        swallows
    }

    /// Whether the Hive walks its mouth at all: Sub-N `+4C` set.
    pub(crate) fn hive_has_mouth(&self, hive_id: u32) -> bool {
        self.entities
            .iter()
            .find(|entity| entity.id == hive_id)
            .and_then(hive_wreck_contact_origin)
            .is_some()
    }

    /// Whether any body lies in the Hive's mouth.
    pub(crate) fn hive_mouth_occupied(&self, hive_id: u32) -> bool {
        self.entities
            .iter()
            .find(|entity| entity.id == hive_id)
            .and_then(hive_wreck_contact_origin)
            .is_some_and(|mouth| self.entities.iter().any(|body| in_hive_mouth(mouth, body)))
    }

    /// The mouth of a live Hive: Sub-N `+4C` set and the dying bit clear.
    pub(crate) fn live_hive_mouth(&self, hive_id: u32) -> Option<[i16; 3]> {
        let hive = self.entities.iter().find(|entity| entity.id == hive_id)?;
        (hive.collision.state_flags_at_0x08.masked(DYING_STATE_BIT) == RetailRuntimeValue::Known(0))
            .then(|| hive_wreck_contact_origin(hive))
            .flatten()
    }

    /// Whether `body_id` lies in `mouth` as the walk tests it.
    pub(crate) fn body_in_hive_mouth(&self, mouth: [i16; 3], body_id: u32) -> bool {
        self.entities
            .iter()
            .find(|entity| entity.id == body_id)
            .is_some_and(|body| in_hive_mouth(mouth, body))
    }
}

/// `FUN_0041BEB0`'s mouth test: an admitted (`0x8000`) body within the outer
/// bound whose offset from the mouth (Sub-N `+54`) lies more than `0x20`
/// below it and within `0x24000` squared horizontally.
fn in_hive_mouth(mouth: [i16; 3], body: &Entity) -> bool {
    if body.collision.state_flags_at_0x08.masked(0x8000) != RetailRuntimeValue::Known(0x8000) {
        return false;
    }
    let at = body.position_raw();
    if crate::radial_damage::radial_distance_raw(mouth, at) >= HIVE_MOUTH_REACH_RAW {
        return false;
    }
    let [dx, dy, dz] =
        std::array::from_fn::<i32, 3, _>(|axis| i32::from(at[axis].wrapping_sub(mouth[axis])));
    dy < HIVE_MOUTH_DEPTH_RAW
        && dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz)) < HIVE_MOUTH_RADIUS_SQUARED
}

/// Why `FUN_00410C10` could not run on a Hive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiveGenericDeathBlock {
    EntityMissing,
    WrongEntityType,
    StateUnresolved,
    /// The death callback is `FUN_00425790` only in the Hive's live style.
    UnauthenticatedLiveStyle,
    DyingModelUnavailable,
    DeathSoundUnresolved,
    SoundAttachmentUnresolved,
}

/// A Hive's `10C10`, waiting for `FUN_00425F60`'s burst and radial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiveGenericDeath {
    pub blast: crate::hive_death::HiveDeathBlast,
}

impl EntityManager {
    /// `FUN_00410C10` on a Hive: health 0 and the dying bit (the active model
    /// moves to its pair's dying slot), the type's death sound and the `+8C`
    /// sound record released, then the live style's `FUN_00425790`: slots 2
    /// and 1 cleared and `FUN_00425F60`'s dying slot 0. The caller runs 25F60's
    /// burst and radial. A remote or dying Hive is 10C10's no-op.
    pub(crate) fn apply_hive_generic_death(
        &mut self,
        id: u32,
        world_fx: &mut WorldFx,
    ) -> Result<Option<HiveGenericDeath>, HiveGenericDeathBlock> {
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .ok_or(HiveGenericDeathBlock::EntityMissing)?;
        if entity.entity_type != crate::hive_controller::HIVE_ENTITY_TYPE {
            return Err(HiveGenericDeathBlock::WrongEntityType);
        }
        let RetailRuntimeValue::Known(state) = entity
            .collision
            .state_flags_at_0x08
            .masked(REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT | ACTIVE_MODEL_SLOT_HIGH_STATE_BIT)
        else {
            return Err(HiveGenericDeathBlock::StateUnresolved);
        };
        if state & (REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT) != 0 {
            return Ok(None);
        }
        let live_style = audited_behavior_style(46, 0).expect("Alien Hive initial style");
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(HiveGenericDeathBlock::UnauthenticatedLiveStyle);
        };
        if context.active_style().audited() != Some(*live_style) {
            return Err(HiveGenericDeathBlock::UnauthenticatedLiveStyle);
        }
        let RetailRuntimeValue::Known(death_sound) = entity.collision.death_sound_id else {
            return Err(HiveGenericDeathBlock::DeathSoundUnresolved);
        };
        let RetailRuntimeValue::Known(attachment) =
            entity.collision.constructor_sound_attachment_id_at_0x8c
        else {
            return Err(HiveGenericDeathBlock::SoundAttachmentUnresolved);
        };
        let dying_slot = crate::entity_collision_state::active_model_slot_from_state_flags(
            state | DYING_STATE_BIT,
        );
        let model_after = entity
            .model_in_slot(dying_slot)
            .ok_or(HiveGenericDeathBlock::DyingModelUnavailable)?;
        let position_raw = entity.position_raw();
        entity.collision.health_raw = RetailRuntimeValue::Known(0);
        entity.select_active_model_slot(dying_slot);
        if let Some(sound_id) = death_sound {
            world_fx.queue_networked_positional_sound_raw(sound_id, position_raw);
        }
        if attachment.is_some() {
            entity.collision.constructor_sound_attachment_id_at_0x8c =
                RetailRuntimeValue::Known(None);
        }
        entity.publish_hive_radial_slot0(HiveRadialTaskState::dying());
        if let Some(emitter) = entity.authored_radial_emitter.as_mut() {
            emitter.enter_dying_slot0();
        }
        Ok(Some(HiveGenericDeath {
            blast: crate::hive_death::HiveDeathBlast {
                target_id: id,
                position_raw,
                model_after,
            },
        }))
    }
}
