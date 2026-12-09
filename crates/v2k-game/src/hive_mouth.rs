//! A Hive's mouth: `FUN_0041BEB0`'s walk from `41C54C` over the live list,
//! on a Hive whose Sub-N `+4C` marker gate is set. Each body in the mouth
//! ([`EntityManager::body_in_hive_mouth`]) is swallowed by a dying Hive
//! ([`EntityManager::apply_hive_mouth_swallows`]); on a live Hive it dies
//! first if it lacks capability bit 3 (`FUN_00410C10`: the player's craft
//! among them, which starts the player's death, and phase 4's, which dies
//! the same way), and then every one of them
//! is thrown back out of the mouth (`FUN_0041C830`, the ejection a newborn
//! takes): recorded in one of the Hive's two slots for half a second without
//! `0x8000`, set beside the mouth on the terrain and launched upward. The
//! same walk pulls the craft into a wreck
//! ([`EntityManager::apply_hive_wreck_player_contact`]).
//!
//! The walk is the tail of the Hive's own visit in `FUN_00413500`, after its
//! creature rows and before its final `FUN_0041CA90`, which then ages a new
//! launch: bodies earlier in the live list have moved this tick, later ones
//! not, and its draws fall at the Hive's place in the shared stream.

use crate::entity::{
    EntityConstructionResources, EntityManager, HiveBirthManagerContext, HiveBirthManagerHost,
    HiveMouthSwallow, PlayerCheckedDamageBlock, PlayerCheckedDamageFrame,
};
use crate::entity_collision_state::{RetailRuntimeValue, DYING_STATE_BIT, REMOTE_OWNED_STATE_BIT};
use crate::gameplay_notifications::GameplayNotifications;
use crate::hive_birth::{HiveEjectionOutcome, HiveEjectionRequest};
use crate::hive_controller::HiveWreckPlayerContactFrame;
use crate::main_base_abort_production::{run_generic_death, GenericDeathBlock, GenericDeathFrame};
use crate::player_hull::PlayerHull;
use crate::resource_cache::ResourceCache;
use crate::specialized_actor_task_production::SpecializedActorTaskScheduler;
use crate::static_damage::StaticDamageScheduler;
use crate::world_fx::WorldFx;

/// `FUN_0041BEB0` kills only a body without this capability bit.
const SPARED_CAPABILITY_BIT: u32 = 8;

/// The world a Hive's mouth walk writes; the scheduler holds every owner.
pub struct HiveMouthFrame<'a> {
    pub entities: &'a mut EntityManager,
    pub resources: &'a mut ResourceCache,
    pub static_damage: &'a mut StaticDamageScheduler,
    pub player_hull: &'a mut PlayerHull,
    pub world_fx: &'a mut WorldFx,
    pub scheduler: &'a mut SpecializedActorTaskScheduler,
    pub notifications: &'a mut GameplayNotifications,
    pub retail_tick: u32,
    /// The Hive visit's microseconds, which the wreck's pull scales by.
    pub elapsed_us: u32,
    pub extra_lives: u8,
    /// Session `+0x28F` (`FUN_00456CB0`), which admits the wreck's retry.
    pub session_aborted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HiveMouthEvent {
    /// A dying Hive took the body.
    Swallowed(HiveMouthSwallow),
    /// `FUN_00410C10` ran on the body (it does nothing to a dying or remote
    /// one, which is not listed).
    Killed { hive: u32, body: u32 },
    Ejected {
        hive: u32,
        body: u32,
        outcome: HiveEjectionOutcome,
    },
    Blocked {
        hive: u32,
        body: u32,
        block: LiveHiveMouthBlock,
    },
}

/// Why a step of the live mouth could not run; the walk goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveHiveMouthBlock {
    StateUnresolved,
    PlayerDeath(PlayerCheckedDamageBlock),
    Death(GenericDeathBlock),
    /// The Hive has no ejection slots: its creature rows failed to decode.
    NoEjectionSlots,
    Ejection(String),
    /// A death in the walk killed the Hive; retail's walk would go on with
    /// the dying Hive's swallow for the bodies after this one.
    HiveDiedInWalk,
    /// A death removed the body from the live list before its successor.
    LiveListLost,
}

#[derive(Debug, Default)]
pub struct HiveMouthPass {
    pub events: Vec<HiveMouthEvent>,
    pub terrain_changed: bool,
    /// `FUN_00456D10`'s interior request from the wreck's pull.
    pub interior_request: bool,
}

/// One Hive's mouth walk, body by body in live order.
pub fn apply_hive_mouth(hive: u32, frame: HiveMouthFrame<'_>) -> HiveMouthPass {
    let HiveMouthFrame {
        entities,
        resources,
        static_damage,
        player_hull,
        world_fx,
        scheduler,
        notifications,
        retail_tick,
        elapsed_us,
        extra_lives,
        session_aborted,
    } = frame;
    let mut pass = HiveMouthPass::default();
    // A dying Hive swallows; the possessed body is released.
    let controlled = scheduler.possession.map(|custody| custody.state.body);
    for swallow in entities.apply_hive_mouth_swallows(hive, controlled) {
        match swallow {
            HiveMouthSwallow::Controlled(_) => {
                if let Some(custody) = scheduler.possession.as_mut() {
                    custody.state.swallowed();
                }
            }
            HiveMouthSwallow::Staged(id) => scheduler.retire_swallowed_body(id),
        }
        pass.events.push(HiveMouthEvent::Swallowed(swallow));
    }
    // A live Hive kills and throws out.
    let mut cursor = entities
        .live_hive_mouth(hive)
        .and_then(|_| entities.retail_live_order_ids().next());
    while let Some(body) = cursor {
        let blocked = |block| HiveMouthEvent::Blocked { hive, body, block };
        let Some(mouth) = entities.live_hive_mouth(hive) else {
            pass.events
                .push(blocked(LiveHiveMouthBlock::HiveDiedInWalk));
            break;
        };
        if entities.body_in_hive_mouth(mouth, body) {
            let entity = entities
                .iter_all()
                .find(|entity| entity.id == body)
                .expect("tested in the mouth");
            if entity.capability_flags & SPARED_CAPABILITY_BIT == 0 {
                match entity
                    .collision
                    .state_flags_at_0x08
                    .masked(REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT)
                {
                    RetailRuntimeValue::Unresolved => pass
                        .events
                        .push(blocked(LiveHiveMouthBlock::StateUnresolved)),
                    // FUN_00410C10's entry: nothing for a remote or dying body.
                    RetailRuntimeValue::Known(0) => {
                        let player = entities.player().is_some_and(|p| p.id == body);
                        let killed = if player || entities.attract_craft_id() == Some(body) {
                            let frame = PlayerCheckedDamageFrame {
                                tasks: &mut *scheduler,
                                hull: &mut *player_hull,
                                resources: &*resources,
                                world_fx: &mut *world_fx,
                                retail_tick,
                                notifications: &mut *notifications,
                                extra_lives,
                            };
                            // Phase 4's craft dies the same death.
                            if player {
                                kill_craft(entities, frame)
                            } else {
                                entities.kill_attract_craft(body, frame)
                            }
                            .map_err(LiveHiveMouthBlock::PlayerDeath)
                        } else {
                            run_generic_death(
                                body,
                                GenericDeathFrame {
                                    entities: &mut *entities,
                                    resources: &mut *resources,
                                    static_damage: &mut *static_damage,
                                    player_hull: &mut *player_hull,
                                    world_fx: &mut *world_fx,
                                    scheduler: &mut *scheduler,
                                    notifications: &mut *notifications,
                                    retail_tick,
                                    extra_lives: RetailRuntimeValue::Known(extra_lives),
                                },
                            )
                            .map(|terrain_changed| pass.terrain_changed |= terrain_changed)
                            .map_err(LiveHiveMouthBlock::Death)
                        };
                        pass.events.push(match killed {
                            Ok(()) => HiveMouthEvent::Killed { hive, body },
                            Err(block) => blocked(block),
                        });
                    }
                    RetailRuntimeValue::Known(_) => {}
                }
            }
            pass.events.push(eject(
                entities,
                resources,
                world_fx,
                retail_tick,
                hive,
                body,
            ));
        }
        cursor = match entities.retail_live_successor_id(body) {
            Ok(next) => next,
            Err(()) => {
                pass.events.push(blocked(LiveHiveMouthBlock::LiveListLost));
                break;
            }
        };
    }
    // The wreck's pull: only on bodies a dying Hive never swallows.
    pass.interior_request = entities.apply_hive_wreck_player_contact(
        hive,
        HiveWreckPlayerContactFrame {
            elapsed_us,
            session_aborted,
        },
    );
    pass
}

/// `FUN_00410C10` on the craft: the hull's lethal state, then its death's
/// constructor, as a physical hull death runs it.
fn kill_craft(
    entities: &mut EntityManager,
    frame: PlayerCheckedDamageFrame<'_>,
) -> Result<(), PlayerCheckedDamageBlock> {
    frame.hull.health_raw = 0;
    frame.hull.dying = true;
    entities.sync_player_hull_collision_state(frame.hull);
    entities.begin_player_dying(frame).map(|_| ())
}

fn eject(
    entities: &mut EntityManager,
    resources: &ResourceCache,
    world_fx: &mut WorldFx,
    retail_tick: u32,
    hive: u32,
    body: u32,
) -> HiveMouthEvent {
    let blocked = |block| HiveMouthEvent::Blocked { hive, body, block };
    let Some(mut runtime) = entities
        .entity_mut(hive)
        .and_then(|entity| entity.authored_radial_emitter.as_mut())
        .and_then(|emitter| emitter.take_birth_runtime())
    else {
        return blocked(LiveHiveMouthBlock::NoEjectionSlots);
    };
    let model_extent = |id| resources.global_model(id).map(|model| model.radius);
    let mut host = HiveBirthManagerHost::new(
        entities,
        HiveBirthManagerContext {
            resources: EntityConstructionResources {
                terrain: resources.level_terrain(),
                terrain_objects: resources.terrain_objects(),
                model_extent_raw: Some(&model_extent),
            },
            retail_tick,
            // Only a birth reads the wave policy.
            waves_enabled: RetailRuntimeValue::Unresolved,
        },
        world_fx,
    );
    let outcome = runtime.eject_child(
        HiveEjectionRequest {
            source_id: hive,
            child_handle: body,
        },
        &mut host,
    );
    entities
        .entity_mut(hive)
        .and_then(|entity| entity.authored_radial_emitter.as_mut())
        .expect("taken above")
        .restore_birth_runtime(runtime);
    match outcome {
        Ok(outcome) => HiveMouthEvent::Ejected {
            hive,
            body,
            outcome,
        },
        Err(block) => blocked(LiveHiveMouthBlock::Ejection(format!("{block:?}"))),
    }
}

#[cfg(test)]
mod tests;
