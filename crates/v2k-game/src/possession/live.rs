//! The possessed body's live hooks: the release (`FUN_00446D70`), its static
//! contact's style hook (`FUN_00447C90`) and `FUN_00411760` deliveries, and
//! its death, whose `FUN_00447280` initializer releases it.

use super::{Possession, PossessionCustody};
use crate::class49_death::NativeExplosionSourceProfile;
use crate::class49_terminal::{
    run_possessed_class49_death, Class49TerminalFrame, Class49WorldContext,
};
use crate::damage::{DamageDeliveryRecord, DamagePacket};
use crate::entity::{EntityManager, PossessedBodyBlock, PossessedStaticContact};
use crate::entity_collision_state::{
    active_model_slot_from_state_flags, RetailRuntimeValue, DYING_STATE_BIT,
};
use crate::flying_surface_contact::resolve_null_hook_flying_surface;
use crate::gameplay_notifications::GameplayNotifications;
use crate::intro2_contacts::Intro2ContactFrame;
use crate::intro2_radial::Intro2RadialTerminalCall;
use crate::live_actor_checked_damage::{
    apply_live_actor_checked_damage_with_split, LethalSplitRequest, LiveActorDamageEntry,
    LiveActorDamageFeedback, LiveActorDamageRequest, LiveActorDeathEntry, LiveActorDeathResult,
};
use crate::native_actor_capture::pair::PlayingPlayerContact;
use crate::player_hull::PlayerHull;
use crate::resource_cache::ResourceCache;
use crate::specialized_actor_task_production::SpecializedActorTaskScheduler;
use crate::static_damage::{StaticCraterOutcome, StaticDamageOutcome, StaticDamageScheduler};
use crate::terrain_contact::PLAYER_CONTROL_TERRAIN_DAMAGE_DELIVERY;
use crate::whole_body_surface::nearest_cell_material_code;
use crate::world_fx::TerrainCollisionContext;
use crate::world_fx::WorldFx;
use std::cell::RefCell;

/// `FUN_00447C90`'s strength scale: the settings word `+40` it reads, as the
/// craft's own static hook.
const HAPTIC_SCALE_RAW: i32 = crate::terrain_contact::DEFAULT_PLAYER_TERRAIN_HAPTIC_SCALE_RAW;
/// `FUN_00447C90` destroys a touched object of this kind (`FUN_00427B20`).
const CRATER_KIND: u32 = 9;

/// The world a possessed body's hooks write.
pub struct PossessionWorld<'a> {
    pub entities: &'a mut EntityManager,
    pub tasks: &'a mut SpecializedActorTaskScheduler,
    pub world_fx: &'a mut WorldFx,
    pub retail_tick: u32,
}

/// What a possessed death's exploding alternate (class1 or class63) writes
/// besides the body: its radial reaches the static world and the player.
pub struct PossessionBlast<'a> {
    pub static_damage: &'a mut StaticDamageScheduler,
    /// The player's hull and extra lives; `None` in a cinematic walk.
    pub player: Option<(&'a mut PlayerHull, RetailRuntimeValue<u8>)>,
    /// The explosions this death is nested in.
    pub active_terminal_calls: Vec<Intro2RadialTerminalCall>,
}

fn hold_empty(entities: &EntityManager, body: u32) -> bool {
    entities
        .iter_all()
        .find(|entity| entity.id == body)
        .is_some_and(|entity| match &entity.sub_j_attachment_runtime {
            RetailRuntimeValue::Known(Some(hold)) => hold.is_empty(),
            RetailRuntimeValue::Known(None) => true,
            RetailRuntimeValue::Unresolved => false,
        })
}

/// Whether the takeover (`FUN_004480E0`) can keep `body`'s hold as the port
/// holds it: empty, or a native captor's captured body, which stays in its
/// row because the install runs no callback of the old style.
pub fn takeover_keeps_hold(entities: &EntityManager, body: u32) -> bool {
    hold_empty(entities, body) || crate::native_actor_capture::holds_captured_child(entities, body)
}

/// What the release left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Released {
    pub body: u32,
    pub craft: u32,
    /// The MindBall `FUN_00409950` left at the body, which the session
    /// follows; on its failure the session follows the craft.
    pub mind_ball: Result<u32, String>,
    /// The body's own behavior could not be reinstalled.
    pub behavior_stop: Option<String>,
}

/// `FUN_00446D70`: the craft takes Type46's behavior source and the
/// controller back (its install draws one selector word), the body its own
/// (`FUN_0040AC60` with no source: a living body's weighted choice, back in
/// its owner's custody; a dying one's alternate, `FUN_00425660`, without a
/// word), then the MindBall is born at the body. The choice never looks at
/// the hold: a body that still carries keeps its row.
pub fn release(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    custody: PossessionCustody,
) -> Released {
    release_with(world, resources, custody, None)
}

/// [`release`] from a death, whose dying alternate may explode.
fn release_with(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    custody: PossessionCustody,
    blast: Option<(&mut GameplayNotifications, PossessionBlast<'_>)>,
) -> Released {
    let PossessionCustody {
        state: Possession { body, craft, .. },
        native_owner,
        previous_context,
    } = custody;
    // Player Control's context leaves before the reinstall reads it (retail
    // clears the body's `+D0` to its type's list): the body's own context
    // from before the takeover returns, whose target and auxiliary words the
    // port's Player Control never writes.
    if let Some(entity) = world.entities.entity_mut(body) {
        entity.current_behavior_context = RetailRuntimeValue::Known(Some(previous_context));
    }
    world.world_fx.next_shared_retail_random_u16();
    let dying = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .map(|entity| entity.collision.state_flags_at_0x08.masked(DYING_STATE_BIT))
        == Some(RetailRuntimeValue::Known(DYING_STATE_BIT));
    let alternate = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .map(|entity| {
            (
                crate::native_type31::type31_row(entity).map(|row| row.alternate_behavior_class()),
                crate::native_type40::allocation_authenticates(entity),
            )
        })
        .unwrap_or_default();
    let explodes = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .and_then(crate::class49_death::source_profile)
        .is_some_and(|profile| {
            matches!(
                profile,
                NativeExplosionSourceProfile::Type38Family(_)
                    | NativeExplosionSourceProfile::Type12Family(_)
                    | NativeExplosionSourceProfile::Type16Carrier(_)
                    | NativeExplosionSourceProfile::Type71Gunner
                    // 19 and 20 take class1, 117 class63.
                    | NativeExplosionSourceProfile::ExplodingFish(_)
                    // 80, 81 and 126 take class63; 13, 14 and 39 class1.
                    | NativeExplosionSourceProfile::Type10Carrier(_)
                    | NativeExplosionSourceProfile::Intro2Type13
                    | NativeExplosionSourceProfile::ExplodingFlyer(_)
                    | NativeExplosionSourceProfile::Type43
            )
        });
    let entity_type = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .map(|entity| entity.entity_type);
    let swimmer = world.entities.iter_all().any(|entity| {
        entity.id == body && crate::shared_fish::is_hostile_swimmer(entity.entity_type)
    });
    let behavior_stop = if dying && explodes {
        match blast {
            Some((notifications, blast)) => {
                // The body is no longer the controller's when its radial runs.
                world.tasks.possession = None;
                let frame = Class49TerminalFrame {
                    entities: &mut *world.entities,
                    resources: &mut *resources,
                    world_fx: &mut *world.world_fx,
                    static_damage: blast.static_damage,
                    notifications,
                    retail_tick: world.retail_tick,
                    world: match blast.player {
                        Some((player_hull, extra_lives)) => Class49WorldContext::Playing {
                            scheduler: &mut *world.tasks,
                            player_hull,
                            extra_lives,
                            active_terminal_calls: blast.active_terminal_calls,
                        },
                        None => Class49WorldContext::Cinematic {
                            actor_tasks: &mut *world.tasks,
                            active_terminal_calls: blast.active_terminal_calls,
                        },
                    },
                };
                run_possessed_class49_death(frame, body)
                    .err()
                    .map(|block| format!("dying alternate: {block:?}"))
            }
            None => Some("dying alternate: an explosion outside a death".to_owned()),
        }
    } else if dying
        && matches!(
            entity_type,
            Some(5 | 10 | 11 | 29 | 55 | 57 | 15 | 87 | 108 | 41)
        )
    {
        publish_flyer_alternate(world, body, entity_type.unwrap_or_default())
            .err()
            .map(|block| format!("dying alternate: {block}"))
    } else if dying && swimmer {
        // 21, 25 and 37 flip over and die (class12) under their fish owner.
        crate::shared_fish::publish_possessed_shark_alternate(world.entities, body, world.world_fx)
            .map(|()| world.tasks.retire_shared_fish(world.entities, body))
            .err()
            .map(|block| format!("dying alternate: {block:?}"))
    } else if dying && alternate.0 == Some(18) {
        crate::native_type31::death::publish_split_dying_alternate(
            world.entities,
            body,
            crate::native_type31::death::Type31Class18Frame {
                resources,
                world_fx: world.world_fx,
                retail_tick: world.retail_tick,
                tasks: &mut *world.tasks,
            },
        )
        .err()
        .map(|block| format!("dying alternate: {block:?}"))
    } else if dying && alternate.1 {
        crate::native_type40::death::publish_split_dying_alternate(
            world.entities,
            body,
            crate::native_type40::death::Type40Class18Frame {
                resources,
                world_fx: world.world_fx,
                retail_tick: world.retail_tick,
                tasks: &mut *world.tasks,
            },
        )
        .err()
        .map(|block| format!("dying alternate: {block:?}"))
    } else if dying && entity_type == Some(56) {
        crate::native_type56::death::publish_quiet_dying_alternate(world.entities, body)
            .err()
            .map(|block| format!("dying alternate: {block:?}"))
    } else if dying && alternate.0.is_some() {
        crate::native_type31::death::publish_quiet_dying_alternate(world.entities, body)
            .err()
            .map(|block| format!("dying alternate: {block:?}"))
    } else if dying && native_owner {
        match crate::intro2_common_dying::publish_intro2_common_dying_alternate(
            world.entities,
            body,
            world.world_fx,
        ) {
            Ok(Some(owner)) => {
                world.tasks.register_intro2_common_dying(owner);
                None
            }
            Ok(None) => None,
            Err(block) => Some(format!("dying alternate: {block:?}")),
        }
    } else if dying {
        // The fresh Level-1 Type17's class-12 owner.
        match world
            .entities
            .type_runtime_metadata(17)
            .cloned()
            .map(|metadata| {
                crate::actor_standard_death_live::publish_fresh_level_one_type17_dying_alternate(
                    world.entities,
                    body,
                    &metadata,
                    world.world_fx,
                )
            }) {
            Some(Ok(owner)) => world
                .tasks
                .register_type17_common_dying(owner)
                .err()
                .map(|failure| format!("dying owner: {:?}", failure.conflict)),
            Some(Err(error)) => Some(format!("dying alternate: {error:?}")),
            None => Some("dying alternate: Type17 metadata".to_owned()),
        }
    } else if native_owner {
        world
            .tasks
            .release_possessed_native(
                world.entities,
                resources,
                body,
                world.retail_tick,
                world.world_fx,
            )
            .err()
    } else {
        match world
            .entities
            .release_possessed_type17(body, world.retail_tick, world.world_fx)
        {
            Ok(crate::type17_impact_reselection::Type17ImpactInstallDecision::FollowBeaconsAcquiring) => {
                world.tasks.adopt_released_type17(world.entities, body);
                None
            }
            // Capture People and Run Away stay out of custody, as their
            // births do.
            Ok(_) => None,
            Err(block) => Some(format!("{block:?}")),
        }
    };
    let at = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .map(|entity| entity.position_raw());
    let mind_ball = match at {
        Some(at) => world
            .entities
            .construct_mind_ball(at, resources, world.world_fx, world.retail_tick)
            .map_err(|block| format!("{block:?}")),
        None => Err("the body is gone".to_owned()),
    };
    Released {
        body,
        craft,
        mind_ball,
        behavior_stop,
    }
}

/// A released flyer's dying alternate under its own owner: class11's tumble
/// (5, 10, 11, 29, 55, 57), class2's quiet end (15, 87, 108) or class12 (41).
fn publish_flyer_alternate(
    world: &mut PossessionWorld<'_>,
    body: u32,
    entity_type: u32,
) -> Result<(), String> {
    match entity_type {
        57 => {
            let owner = crate::intro2_type57::death::publish_tumble(
                world.entities,
                body,
                world.world_fx,
                true,
            )
            .map_err(|block| format!("{block:?}"))?
            .ok_or("remote body")?;
            world.tasks.register_intro2_type57_tumble(owner);
        }
        41 => {
            let owner = crate::intro2_flyers_live::publish_type41_dying(
                world.entities,
                body,
                world.world_fx,
                true,
            )?
            .publication
            .ok_or("no class12 owner")?;
            world.tasks.register_intro2_flyer(owner);
        }
        15 | 87 | 108 => {
            let allocation =
                crate::native_flying_surface_contact::publish_native_flyer_quiet_death(
                    world.entities,
                    body,
                    world.world_fx,
                    true,
                )
                .map_err(|block| format!("{block:?}"))?
                .ok_or("remote body")?;
            world.tasks.retire_native_flyer_quiet_death(allocation);
        }
        _ => {
            let owner = crate::intro2_type10::death::publish_tumble(
                world.entities,
                body,
                world.world_fx,
                true,
            )
            .map_err(|block| format!("{block:?}"))?
            .ok_or("remote body")?;
            world.tasks.register_intro2_type10_tumble(owner);
        }
    }
    Ok(())
}

/// Why a possessed body's static contact or death stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PossessedContactBlock {
    UnsupportedCraterKind,
    StaticLookup(String),
    UnsupportedStaticKind(u32),
    Damage(String),
    Death(&'static str),
    /// The hold has a row that is not a captor's own.
    Cargo,
    /// The static contact's scan or response.
    Static(PossessedBodyBlock),
}

/// `FUN_00411AD0`'s phases before the pairs for a possessed body, in retail's
/// order: ground and water for a body that keeps state `0x10000` (the flyers
/// and swimmers; walkers lack it), then buildings and objects
/// (`FUN_00412CF0`). Both Player Control styles hold `FUN_00448280` at `+10`
/// (force feedback and the selector-7 ground's damage) and nothing at `+14`.
///
/// A death releases the body: the release is returned for the session's
/// MindBall. `FUN_00411AD0` never rereads the body, so after a ground death its
/// water phase, building contact (with the walk's entry model) and, in the
/// caller, its pairs still run on it, under the style the release installed.
/// The flag says whether the static phase found a contact.
pub fn resolve_possessed_contact(
    frame: &mut Intro2ContactFrame<'_>,
    custody: PossessionCustody,
    mut player: PlayingPlayerContact<'_>,
) -> Result<(Option<Released>, bool), PossessedContactBlock> {
    let id = custody.state.body;
    let entity = frame
        .entities
        .iter_all()
        .find(|entity| entity.id == id && entity.active)
        .ok_or(PossessedContactBlock::Death("allocation"))?;
    let RetailRuntimeValue::Known(state) = entity.collision.state_flags_at_0x08.masked(u32::MAX)
    else {
        return Err(PossessedContactBlock::Death("state"));
    };
    if state & 0x8000 == 0
        || state & 0x8800_1000 != 0
        || entity.collision.subject_scan_gate_at_0x70 != RetailRuntimeValue::Known(0)
    {
        return Ok((None, false));
    }
    let entity_type = entity.entity_type as usize;
    let model_id = entity
        .model_in_slot(active_model_slot_from_state_flags(state))
        .ok_or(PossessedContactBlock::Death("model"))?;
    if frame
        .resources
        .global_model(model_id)
        .is_none_or(|model| model.collision_radius_raw == 0)
    {
        return Ok((None, false));
    }
    let surface_death = if state & 0x1_0000 != 0 {
        surface_contact(frame, custody, player.reborrow(), entity_type, model_id)?
    } else {
        None
    };
    if surface_death.is_some() && dying_tumble(frame.entities, id) {
        // A class11 body's static contact is its tumble's own, whose +1C hook
        // explodes it.
        let found = tumble_static_contact(frame, id, entity_type, model_id, player)?;
        return Ok((surface_death, found));
    }
    let Some(contact) = frame
        .entities
        .possessed_static_contact(id, model_id, frame.resources, frame.retail_tick)
        .map_err(PossessedContactBlock::Static)?
    else {
        return Ok((surface_death, false));
    };
    let released = deliver_static_contact(
        &mut PossessionWorld {
            entities: &mut *frame.entities,
            tasks: &mut *frame.actor_tasks,
            world_fx: &mut *frame.world_fx,
            retail_tick: frame.retail_tick,
        },
        &mut *frame.resources,
        PossessionBlast {
            static_damage: &mut *frame.static_damage,
            player: Some((player.hull, player.extra_lives)),
            active_terminal_calls: Vec::new(),
        },
        &mut *frame.notifications,
        contact,
        custody,
        surface_death.is_none(),
    )?;
    Ok((surface_death.or(released), true))
}

/// Whether `id` now holds a class11 tumble style, falling or finished.
fn dying_tumble(entities: &EntityManager, id: u32) -> bool {
    entities.iter_all().any(|entity| {
        entity.id == id
            && matches!(entity.current_behavior_context,
                RetailRuntimeValue::Known(Some(context))
                    if matches!(context.active_style().style_address(), 0x4c7f60 | 0x4c7fa8))
    })
}

fn tumble_static_contact(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    entity_type: usize,
    model_id: usize,
    player: PlayingPlayerContact<'_>,
) -> Result<bool, PossessedContactBlock> {
    let blocked =
        |reason: String| PossessedContactBlock::Damage(format!("dying static contact: {reason}"));
    if entity_type == 57 {
        use crate::intro2_type57::contact::{
            resolve_intro2_type57_tumble_static_continuation_with_playing as resume,
            Intro2Type57ContactOutcome as Outcome,
        };
        match resume(frame, id, model_id, Some(player)) {
            Outcome::Applied(report) => Ok(report.static_contact.is_some()),
            other => Err(blocked(format!("{other:?}"))),
        }
    } else {
        use crate::intro2_type10::contact::{
            resolve_intro2_type10_tumble_static_continuation_with_playing as resume,
            Intro2Type10ContactOutcome as Outcome,
        };
        match resume(frame, id, model_id, Some(player)) {
            Outcome::Applied(report) => Ok(report.static_contact.is_some()),
            other => Err(blocked(format!("{other:?}"))),
        }
    }
}

/// The water phase's `+14` hook after a ground death: only the tumble's, which
/// explodes the body. Player Control and the other dying styles hold null.
fn dying_water_hook(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<(), PossessedContactBlock> {
    if !dying_tumble(frame.entities, id) {
        return Ok(());
    }
    let blocked =
        |reason: String| PossessedContactBlock::Damage(format!("dying water hook: {reason}"));
    let mut player = player;
    let type57 = frame
        .entities
        .iter_all()
        .any(|entity| entity.id == id && entity.entity_type == 57);
    if type57 {
        use crate::intro2_type57::{contact, death};
        let owner = death::Intro2Type57TumbleOwner::adopt(frame.entities, id)
            .map_err(|block| blocked(format!("{block:?}")))?;
        contact::terminal_callback(
            frame,
            id,
            owner,
            death::Intro2Type57TumbleContact::Water,
            &mut Default::default(),
            &mut player,
            committed,
        )
        .map_err(|block| blocked(format!("{block:?}")))
    } else {
        use crate::intro2_type10::{contact, death};
        let owner = death::Intro2Type10TumbleOwner::adopt(frame.entities, id)
            .map_err(|block| blocked(format!("{block:?}")))?;
        contact::terminal_callback(
            frame,
            id,
            owner,
            death::Intro2Type10TumbleContact::Water,
            &mut Default::default(),
            &mut player,
            committed,
        )
        .map_err(|block| blocked(format!("{block:?}")))
    }
}

/// `FUN_00412870` and `FUN_004129B0` for the possessed body.
fn surface_contact(
    frame: &mut Intro2ContactFrame<'_>,
    custody: PossessionCustody,
    player: PlayingPlayerContact<'_>,
    entity_type: usize,
    model_id: usize,
) -> Result<Option<Released>, PossessedContactBlock> {
    let id = custody.state.body;
    let record = frame
        .resources
        .global_entity_type(entity_type)
        .ok_or(PossessedContactBlock::Death("type record"))?;
    let sound = |at| u16::from_le_bytes([record.raw_header[at], record.raw_header[at + 1]]);
    let (solid_sound, water_sound) = (sound(0x86), sound(0x88));
    // A death inside either damage call.
    let released = RefCell::new(None);
    let outcome = resolve_null_hook_flying_surface::<PossessedContactBlock, ()>(
        frame,
        id,
        model_id,
        solid_sound,
        water_sound,
        Some(player),
        &mut false,
        |death| {
            let Class49WorldContext::Playing {
                scheduler,
                player_hull,
                extra_lives,
                active_terminal_calls,
            } = death.world
            else {
                return Err(PossessedContactBlock::Death("Playing world"));
            };
            *released.borrow_mut() = Some(die(
                &mut PossessionWorld {
                    entities: death.entities,
                    tasks: scheduler,
                    world_fx: death.world_fx,
                    retail_tick: death.retail_tick,
                },
                death.resources,
                death.notifications,
                custody,
                PossessionBlast {
                    static_damage: death.static_damage,
                    player: Some((player_hull, extra_lives)),
                    active_terminal_calls,
                },
            )?);
            Ok(LiveActorDeathResult {
                returned_nonzero: true,
                publication: None,
            })
        },
        |_, _| {},
        dying_water_hook,
        |frame, id, normal_q12, player, _| {
            let player = player.ok_or(PossessedContactBlock::Death("Playing world"))?;
            let entity = frame
                .entities
                .iter_all()
                .find(|entity| entity.id == id)
                .ok_or(PossessedContactBlock::Death("allocation"))?;
            let position = entity.position_raw();
            let (_, haptic) = crate::player_contact_style::player_contact_haptic(
                normal_q12,
                entity.velocity_raw(),
                HAPTIC_SCALE_RAW,
            );
            if let Some(haptic) = haptic {
                crate::pad_vibration::submit(haptic.strength_raw);
            }
            let context = TerrainCollisionContext::from_current_level_cache(frame.resources)
                .ok_or(PossessedContactBlock::Death("terrain"))?;
            let material = nearest_cell_material_code(context.terrain, position[0], position[2]);
            // A body already released by an earlier hit is no longer the
            // controller's (FUN_00443AF0).
            if context.ground_response_selectors[usize::from(material)] != 7
                || released.borrow().is_some()
            {
                return Ok(());
            }
            let (death, _) = checked_damage(
                &mut PossessionWorld {
                    entities: &mut *frame.entities,
                    tasks: &mut *frame.actor_tasks,
                    world_fx: &mut *frame.world_fx,
                    retail_tick: frame.retail_tick,
                },
                &mut *frame.resources,
                &mut *frame.notifications,
                PLAYER_CONTROL_TERRAIN_DAMAGE_DELIVERY,
                custody,
                PossessionBlast {
                    static_damage: &mut *frame.static_damage,
                    player: Some((player.hull, player.extra_lives)),
                    active_terminal_calls: Vec::new(),
                },
            )?;
            if death.is_some() {
                *released.borrow_mut() = death;
            }
            Ok(())
        },
    );
    match outcome {
        Err(reason) => Err(PossessedContactBlock::Damage(format!(
            "surface contact: {reason:?}"
        ))),
        Ok(_) => Ok(released.into_inner()),
    }
}

/// The static contact's tail in `FUN_00412CF0`'s order: the style's `+1C`
/// hook (`FUN_00447C90`: the controller's force feedback for an inward speed
/// over `0x200`, and `FUN_00427B20`'s destruction of a kind-9 object), then
/// `FUN_00411760`'s collision packet, first to the touched object's cell and
/// then to the body (`FUN_00415040`). A lethal hit runs the body's death,
/// whose initializer releases it: the returned release. A body already
/// released (`player_control` false) holds a dying style with a null `+1C`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn deliver_static_contact(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    blast: PossessionBlast<'_>,
    notifications: &mut GameplayNotifications,
    contact: PossessedStaticContact,
    custody: PossessionCustody,
    player_control: bool,
) -> Result<Option<Released>, PossessedContactBlock> {
    let static_damage = &mut *blast.static_damage;
    if let Some((sound, position)) = contact.contact_sound {
        world
            .world_fx
            .queue_fixed_positional_sound_raw(sound, position);
    }
    let (_, haptic) = crate::player_contact_style::player_contact_haptic(
        contact.contact.normal_q12,
        contact.velocity_before_raw,
        HAPTIC_SCALE_RAW,
    );
    if let Some(haptic) = haptic.filter(|_| player_control) {
        crate::pad_vibration::submit(haptic.strength_raw);
    }
    if contact.crush {
        // FUN_0040D9B0: 40,000 on channel 1 to the touched cell, ahead of
        // the style hook.
        hit_static_cell(
            world,
            resources,
            static_damage,
            contact.contact.cell,
            DamagePacket {
                channels: [1, 0],
                amounts_raw: [40_000, 0],
            },
        )?;
    }
    if player_control
        && contact.contact.kind_index == CRATER_KIND
        && matches!(
            static_damage.submit_crater_destruction(contact.contact.cell, CRATER_KIND),
            StaticCraterOutcome::UnsupportedKind { .. }
        )
    {
        return Err(PossessedContactBlock::UnsupportedCraterKind);
    }
    if contact.impact_raw == 0 {
        return Ok(None);
    }
    let body = custody.state.body;
    let entity_type = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .map_or(0, |entity| entity.entity_type);
    let delivery = DamageDeliveryRecord {
        packet: DamagePacket::collision(contact.impact_raw),
        source_entity_type_raw: entity_type,
        owner_handle: body,
    };
    hit_static_cell(
        world,
        resources,
        static_damage,
        contact.contact.cell,
        delivery.packet,
    )?;
    checked_damage(world, resources, notifications, delivery, custody, blast)
        .map(|(released, _)| released)
}

/// A packet to the static object in `cell`, if one still stands there.
fn hit_static_cell(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    static_damage: &mut StaticDamageScheduler,
    cell: [u8; 2],
    packet: DamagePacket,
) -> Result<(), PossessedContactBlock> {
    let Some(target) =
        crate::static_damage_live::resolve_current_static_damage_target(resources, cell)
            .map_err(|error| PossessedContactBlock::StaticLookup(format!("{error:?}")))?
    else {
        return Ok(());
    };
    match static_damage.submit_hit(target, packet, &mut || {
        world.world_fx.next_shared_retail_random_u16()
    }) {
        StaticDamageOutcome::UnsupportedKind { kind_index } => {
            return Err(PossessedContactBlock::UnsupportedStaticKind(kind_index))
        }
        StaticDamageOutcome::BurnedKind10Transition { cell, .. } => {
            resources.apply_burned_kind_10_transition(cell);
        }
        StaticDamageOutcome::ImmediateBurn { cell, .. } => {
            crate::static_terrain_burn::apply_immediate_static_burn(
                cell,
                resources,
                world.world_fx,
                world.retail_tick,
            )
            .map_err(|error| PossessedContactBlock::StaticLookup(format!("{error:?}")))?;
        }
        _ => {}
    }
    Ok(())
}

/// `FUN_00418500` on the possessed body's hold, from the drop key
/// (`FUN_00446D30`) or the death (`FUN_00447590`): the last row's callback
/// runs. A captor's captured body takes CAD0 (`FUN_0040CAD0`, `16750` with
/// the captor) and is set down where it hangs; one the possessed body picked
/// up takes `FUN_00443D30`, a Type93 drop. The released body, or `None` for
/// an empty hold.
pub fn drop_cargo(
    world: &mut PossessionWorld<'_>,
    resources: &ResourceCache,
    notifications: &mut GameplayNotifications,
    body: u32,
) -> Result<Option<u32>, PossessedContactBlock> {
    if hold_empty(world.entities, body) {
        return Ok(None);
    }
    if !crate::native_actor_capture::holds_captured_child(world.entities, body) {
        return Err(PossessedContactBlock::Cargo);
    }
    crate::native_actor_capture::drop_possessed_captured_child(
        world.entities,
        body,
        &mut crate::native_actor_capture::CaptureContext {
            resources: Some(resources),
            tasks: &mut *world.tasks,
            world_fx: &mut *world.world_fx,
            notifications,
            retail_tick: world.retail_tick,
            result_screen: crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
            hive_dying: Default::default(),
        },
    )
    .map_err(|block| PossessedContactBlock::Damage(format!("cargo drop: {}", block.reason)))
}

/// `FUN_00410C10` on the possessed body: health 0, the dying bit and the
/// type's death sound; `FUN_0040DB80` finds no cleanup in the Player Control
/// style and installs the body's Type46 source while dying, whose alternate
/// initializer `FUN_00447280` drops the body's cargo (`FUN_00447590`), bursts
/// it (`FUN_004475F0`) and, the craft waiting at `+6C`, releases it.
pub fn die(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    notifications: &mut GameplayNotifications,
    custody: PossessionCustody,
    blast: PossessionBlast<'_>,
) -> Result<Released, PossessedContactBlock> {
    let body = custody.state.body;
    let entity = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .ok_or(PossessedContactBlock::Death("allocation"))?;
    let metadata = world
        .entities
        .type_runtime_metadata(entity.entity_type)
        .ok_or(PossessedContactBlock::Death("metadata"))?;
    let RetailRuntimeValue::Known(death_sound) = metadata.death_sound_id else {
        return Err(PossessedContactBlock::Death("death sound"));
    };
    if entity.collision.constructor_sound_attachment_id_at_0x8c == RetailRuntimeValue::Unresolved {
        return Err(PossessedContactBlock::Death("sound attachment"));
    }
    let entity = world.entities.entity_mut(body).expect("found above");
    // 10C10 first stops the body's attached sound (15, 87 and 108 hold 11).
    entity.collision.constructor_sound_attachment_id_at_0x8c = RetailRuntimeValue::Known(None);
    entity.collision.health_raw = RetailRuntimeValue::Known(0);
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(DYING_STATE_BIT, DYING_STATE_BIT);
    let position = entity.position_raw();
    let body_type = entity.entity_type as u8;
    if let Some(sound) = death_sound {
        world
            .world_fx
            .queue_networked_positional_sound_raw(sound, position);
    }
    // FUN_00447590: every row of the hold through FUN_00418500.
    while drop_cargo(world, resources, notifications, body)?.is_some() {}
    let entity = world.entities.entity_mut(body).expect("found above");
    // FUN_004475F0: the burst sized by half the radius of the model the
    // dying state selects, and sound 0x3E.
    let RetailRuntimeValue::Known(flags) = entity.collision.state_flags_at_0x08.masked(u32::MAX)
    else {
        return Err(PossessedContactBlock::Death("state"));
    };
    let extent = entity
        .model_in_slot(crate::entity_collision_state::active_model_slot_from_state_flags(flags))
        .and_then(|model| resources.global_model(model))
        .map(|model| model.radius >> 1)
        .ok_or(PossessedContactBlock::Death("dying model"))?;
    let sea_level = resources
        .terrain()
        .and_then(|terrain| terrain.water_enabled().then(|| terrain.sea_level_raw()));
    world.world_fx.emit_player_wreck_burst_raw(
        position,
        extent,
        sea_level,
        body,
        body_type,
        crate::world_fx::ParticleBirthContext::current_level(resources, world.retail_tick),
    );
    Ok(release_with(
        world,
        resources,
        custody,
        Some((notifications, blast)),
    ))
}

/// A particle reaching the possessed body: `FUN_00410EB0` (a primary hit
/// stamps the last-hit tick `+34`), or `FUN_00411250`/`FUN_00411320` (the
/// infect or cure model switch), then the common vtable `0x4C8A30`'s
/// `FUN_0040DAC0`/`FUN_0040DA00`/`FUN_0040DA60`, whose style hooks (`+28`,
/// `+20`, `+24`) are null in every Player Control style; then
/// `FUN_00411030`'s impulse and `FUN_00415040`'s checked damage, whose lethal
/// hit runs the body's death and so its release; and the primary hit's
/// suffix (the accepted-hit sound unless dying, and capability bit 3's class
/// 5 particle).
pub fn hit_by_particle(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    notifications: &mut GameplayNotifications,
    impact: crate::world_fx::ParticleEntityImpact,
    custody: PossessionCustody,
    blast: PossessionBlast<'_>,
) -> Result<Option<Released>, PossessedContactBlock> {
    use crate::damage::EntityHitEntry;
    use crate::impact_reaction::{
        apply_impact_reaction, ImpactReactionBody, IMPACT_REACTION_ENABLED_STATE_BIT,
        IMPACT_REACTION_NETWORKED_STATE_BIT, IMPACT_REACTION_SUPPRESSED_STATE_BIT,
    };
    let id = custody.state.body;
    let delivery = impact
        .packet_delivery()
        .map_err(|()| PossessedContactBlock::Damage("particle provenance".to_owned()))?;
    let entry = impact.entity_hit_entry();
    let primary = !matches!(entry, EntityHitEntry::Infected | EntityHitEntry::Cured);
    if primary {
        world
            .entities
            .entity_mut(id)
            .ok_or(PossessedContactBlock::Death("allocation"))?
            .collision
            .last_hit_presentation_tick_at_0x34 = RetailRuntimeValue::Known(world.retail_tick);
        if crate::shared_actor_impact::static_route_hit(&impact) {
            crate::shared_actor_impact::play_static_route_cue(world.entities, world.world_fx, id)
                .map_err(|reason| PossessedContactBlock::Damage(reason.to_owned()))?;
        }
    } else {
        let applied = world
            .entities
            .apply_model_switch_particle_hit_prefix(id, entry)
            .ok_or(PossessedContactBlock::Damage(
                "model-switch prefix".to_owned(),
            ))?;
        if let Some(sound) = applied.sound_id {
            world
                .world_fx
                .queue_fixed_positional_sound_raw(sound, applied.position_raw);
        }
    }
    let Some(delivery) = delivery else {
        return Ok(None);
    };
    let entity = world.entities.entity_mut(id).expect("found above");
    let RetailRuntimeValue::Known(flags) = entity.collision.state_flags_at_0x08.masked(
        IMPACT_REACTION_ENABLED_STATE_BIT
            | IMPACT_REACTION_SUPPRESSED_STATE_BIT
            | IMPACT_REACTION_NETWORKED_STATE_BIT,
    ) else {
        return Err(PossessedContactBlock::Death("state"));
    };
    if flags & IMPACT_REACTION_NETWORKED_STATE_BIT != 0 {
        return Err(PossessedContactBlock::Damage("network impact".to_owned()));
    }
    let mut body = ImpactReactionBody {
        state_flags_at_0x08: flags,
        mass_raw_at_0xb0: entity.mass_raw,
        linear_velocity_xyz_raw: entity.velocity_raw(),
        angular_heading_pitch_roll_raw: entity.rotation_heading_pitch_roll_raw(),
    };
    let fx = &mut *world.world_fx;
    apply_impact_reaction(
        &mut body,
        id,
        crate::shared_actor_impact::impact_strength(&impact, delivery.packet.impact_sum_raw()),
        impact.velocity_raw,
        || u32::from(fx.next_shared_retail_random_u16()),
    )
    .map_err(|_| PossessedContactBlock::Damage("zero impact mass".to_owned()))?;
    entity.set_velocity_raw(body.linear_velocity_xyz_raw);
    entity.set_rotation_heading_pitch_roll_raw(body.angular_heading_pitch_roll_raw);
    let entity_type = entity.entity_type;
    let (released, filtered) =
        checked_damage(world, resources, notifications, delivery, custody, blast)?;
    if primary && !crate::shared_actor_impact::static_route_hit(&impact) && filtered != 0 {
        let metadata = world
            .entities
            .type_runtime_metadata(entity_type)
            .ok_or(PossessedContactBlock::Death("metadata"))?;
        let RetailRuntimeValue::Known(sound) = metadata.accepted_hit_presentation_sound_id else {
            return Err(PossessedContactBlock::Damage(
                "accepted-hit sound".to_owned(),
            ));
        };
        let entity = world.entities.entity_mut(id).expect("found above");
        let RetailRuntimeValue::Known(flags) = entity
            .collision
            .state_flags_at_0x08
            .masked(DYING_STATE_BIT | 0x2000 | 0x4000 | 0x8000_0000)
        else {
            return Err(PossessedContactBlock::Death("state"));
        };
        if flags & DYING_STATE_BIT == 0 {
            if let Some(sound) = sound {
                world
                    .world_fx
                    .queue_fixed_positional_sound_raw(sound, entity.position_raw());
            }
        }
        if entity.capability_flags & 8 != 0 {
            let slot = active_model_slot_from_state_flags(flags);
            let model = entity.model_slots[slot].ok_or(PossessedContactBlock::Death("model"))?;
            let extent = resources
                .global_model(model)
                .ok_or(PossessedContactBlock::Death("model"))?
                .radius;
            let mut position = entity.position_raw();
            position[2] = position[2].wrapping_sub(extent as i16);
            world.world_fx.emit_primary_hit_capability_follow_up_raw(
                crate::primary_hit::PrimaryHitCapabilityEmission {
                    target_handle: id,
                    target_allocation_identity: u64::from(id),
                    selected_model_slot: slot,
                    selected_global_model_id: model as u16,
                    position_raw: position,
                    particle_class: 5,
                    particle_scale_raw: 0x800,
                    owner_sign: flags >> 31,
                },
                crate::world_fx::ParticleBirthContext::current_level(resources, world.retail_tick),
            );
        }
    }
    Ok(released)
}

/// `FUN_00415040` on the possessed body with `delivery`: a lethal hit runs
/// its death, which releases it. Returns the release and the filtered damage.
fn checked_damage(
    world: &mut PossessionWorld<'_>,
    resources: &mut ResourceCache,
    notifications: &mut GameplayNotifications,
    delivery: DamageDeliveryRecord,
    custody: PossessionCustody,
    blast: PossessionBlast<'_>,
) -> Result<(Option<Released>, i32), PossessedContactBlock> {
    let mut released = None;
    let mut blast = Some(blast);
    let tasks = &mut *world.tasks;
    let retail_tick = world.retail_tick;
    let result = apply_live_actor_checked_damage_with_split(
        world.entities,
        world.world_fx,
        LiveActorDamageRequest {
            entity_id: custody.state.body,
            delivery,
            entry: LiveActorDamageEntry::Checked,
            ratio_numerator: 0,
            ratio_denominator: 0,
            feedback: Some(LiveActorDamageFeedback {
                notifications,
                retail_tick,
            }),
        },
        // A possessed Type73 keeps its 416820 modifier.
        true,
        |entities, world_fx, feedback, entry| {
            let mut world = PossessionWorld {
                entities,
                tasks,
                world_fx,
                retail_tick,
            };
            let feedback = feedback.ok_or(PossessedContactBlock::Death("feedback"))?;
            if let LiveActorDeathEntry::LethalSplit(split) = entry {
                split_before_death(
                    &mut world,
                    resources,
                    feedback.notifications,
                    custody.state.body,
                    split,
                )?;
            }
            let blast = blast
                .take()
                .ok_or(PossessedContactBlock::Death("second death"))?;
            released = Some(die(
                &mut world,
                resources,
                feedback.notifications,
                custody,
                blast,
            )?);
            Ok::<_, PossessedContactBlock>(LiveActorDeathResult {
                returned_nonzero: true,
                publication: None::<()>,
            })
        },
    )
    .map_err(|error| PossessedContactBlock::Damage(format!("{error:?}")))?;
    Ok((released, result.filtered_damage_raw))
}

/// `FUN_00416820` ahead of a possessed split body's death.
fn split_before_death(
    world: &mut PossessionWorld<'_>,
    resources: &ResourceCache,
    notifications: &mut GameplayNotifications,
    body: u32,
    split: LethalSplitRequest,
) -> Result<(), PossessedContactBlock> {
    let row = world
        .entities
        .iter_all()
        .find(|entity| entity.id == body)
        .and_then(crate::native_type31::type31_row)
        .ok_or(PossessedContactBlock::Death("split body"))?;
    crate::native_type31::split::lethal_split_prefix(
        row,
        world.entities,
        body,
        resources,
        world.world_fx,
        world.retail_tick,
        world.tasks,
        split,
        Some(notifications),
    )
    .map_err(|block| PossessedContactBlock::Damage(format!("lethal split: {block:?}")))
}

/// What a shot did to the possessed body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PossessedHitOutcome {
    /// True when the hit killed and so released the body.
    Applied(bool),
    Blocked(PossessedContactBlock),
}

/// [`hit_by_particle`] from the Playing particle visit; a release goes to
/// the scheduler for the session's MindBall.
pub(crate) fn possessed_particle_hit(
    frame: crate::shared_actor_impact::PlayingActorImpactFrame<'_>,
    impact: crate::world_fx::ParticleEntityImpact,
    custody: super::PossessionCustody,
) -> PossessedHitOutcome {
    let result = hit_by_particle(
        &mut PossessionWorld {
            entities: frame.entities,
            tasks: frame.scheduler,
            world_fx: frame.world_fx,
            retail_tick: frame.retail_tick,
        },
        frame.resources,
        frame.notifications,
        impact,
        custody,
        PossessionBlast {
            static_damage: frame.static_damage,
            player: Some((frame.player_hull, frame.extra_lives)),
            active_terminal_calls: Vec::new(),
        },
    );
    match result {
        Ok(released) => {
            let died = released.is_some();
            if released.is_some() {
                frame.scheduler.possession = None;
                frame.scheduler.possession_released = released;
            }
            PossessedHitOutcome::Applied(died)
        }
        Err(block) => PossessedHitOutcome::Blocked(block),
    }
}

/// `FUN_00414AE0`'s visit of the possessed body: the blast's admission,
/// impulse and checked damage are the common ones (no behavior hook), and a
/// lethal hit runs its death, which releases it inside the damage call.
pub(crate) struct PossessedRadialCallbacks<'a> {
    pub scheduler: &'a mut SpecializedActorTaskScheduler,
    pub resources: &'a mut ResourceCache,
    pub static_damage: &'a mut StaticDamageScheduler,
    pub player_hull: &'a mut PlayerHull,
    pub extra_lives: RetailRuntimeValue<u8>,
    pub active_terminal_calls: &'a [Intro2RadialTerminalCall],
    pub custody: super::PossessionCustody,
    pub released: Option<Released>,
}

impl crate::entity::DynamicRadialLiveCallbacks for PossessedRadialCallbacks<'_> {
    fn hive_dying_burst_model_extent_raw(&self, model_id: usize) -> Option<u16> {
        self.resources
            .global_model(model_id)
            .map(|model| model.radius)
    }
    // 440950 compares the loaded map's sea word whether or not the level
    // renders water.
    fn hive_dying_burst_sea_level_raw(&self) -> Option<i16> {
        self.resources
            .terrain()
            .map(|terrain| terrain.sea_level_raw())
    }
    fn hive_dying_burst_environment(&self) -> crate::world_fx::ParticleEnvironment<'_> {
        crate::world_fx::ParticleEnvironment::current_level(self.resources)
    }
    fn before_native_actor_mutation(&mut self, _: &EntityManager, _: u32) -> bool {
        true
    }

    fn lethal_split_custody(&self) -> bool {
        true
    }

    fn lethal_split(
        &mut self,
        manager: &mut EntityManager,
        id: u32,
        world_fx: &mut WorldFx,
        retail_tick: u32,
        notifications: &mut GameplayNotifications,
        split: LethalSplitRequest,
    ) -> Option<
        Result<
            LiveActorDeathResult<crate::entity::DynamicRadialDeathPublication>,
            crate::entity::DynamicRadialLiveBlockReason,
        >,
    > {
        let prefix = split_before_death(
            &mut PossessionWorld {
                entities: manager,
                tasks: self.scheduler,
                world_fx,
                retail_tick,
            },
            self.resources,
            notifications,
            id,
            split,
        );
        if let Err(block) = prefix {
            return Some(Err(crate::entity::DynamicRadialLiveBlockReason::Possessed(
                block,
            )));
        }
        self.standard_death(manager, id, 0, world_fx, retail_tick, notifications)
    }

    fn standard_death(
        &mut self,
        manager: &mut EntityManager,
        _id: u32,
        _kind: u32,
        world_fx: &mut WorldFx,
        retail_tick: u32,
        notifications: &mut GameplayNotifications,
    ) -> Option<
        Result<
            LiveActorDeathResult<crate::entity::DynamicRadialDeathPublication>,
            crate::entity::DynamicRadialLiveBlockReason,
        >,
    > {
        let result = die(
            &mut PossessionWorld {
                entities: manager,
                tasks: self.scheduler,
                world_fx,
                retail_tick,
            },
            self.resources,
            notifications,
            self.custody,
            PossessionBlast {
                static_damage: self.static_damage,
                player: Some((self.player_hull, self.extra_lives)),
                active_terminal_calls: self.active_terminal_calls.to_vec(),
            },
        );
        Some(match result {
            Ok(released) => {
                self.released = Some(released);
                Ok(LiveActorDeathResult {
                    returned_nonzero: true,
                    publication: None,
                })
            }
            Err(block) => Err(crate::entity::DynamicRadialLiveBlockReason::Possessed(
                block,
            )),
        })
    }
}

/// A pair's collision damage (`FUN_00414D30` -> `FUN_00415040`) on the
/// possessed body: the checked damage of any body, whose lethal hit runs its
/// death and so its release inside the walk; the release goes to the
/// scheduler for the session's MindBall.
pub(crate) fn possessed_pair_damage(
    frame: &mut crate::intro2_contacts::Intro2ContactFrame<'_>,
    delivery: DamageDeliveryRecord,
    player: Option<(&mut PlayerHull, RetailRuntimeValue<u8>)>,
) -> Result<(), PossessedContactBlock> {
    let custody = frame
        .actor_tasks
        .possession
        .ok_or(PossessedContactBlock::Death("possession"))?;
    let (released, _) = checked_damage(
        &mut PossessionWorld {
            entities: frame.entities,
            tasks: frame.actor_tasks,
            world_fx: frame.world_fx,
            retail_tick: frame.retail_tick,
        },
        frame.resources,
        frame.notifications,
        delivery,
        custody,
        PossessionBlast {
            static_damage: frame.static_damage,
            player,
            active_terminal_calls: Vec::new(),
        },
    )?;
    if released.is_some() {
        frame.actor_tasks.possession = None;
        frame.actor_tasks.possession_released = released;
    }
    Ok(())
}
