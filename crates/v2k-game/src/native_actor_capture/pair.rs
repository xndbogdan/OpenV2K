//! The 11AD0 pair walk, after the same subject's static contact: native
//! captor 17/122, independent 58 and bounded insect/Type66 lanes, and the
//! general visit for every other pair.
//!
//! In network play 11AD0 skips a pair of two peers' bodies and visits one with
//! a single peer's body as any other: both bodies move here, and only the
//! peer's copy takes collision damage (kind 9, to its owner).
//!
//! The intrusive next chain and actual oriented Section-8 query select contacts.
//! C910's A300 return suppresses only response/damage: the opposite behavior
//! and both freshly read A900 task chains still execute. This lane owns the
//! pairs incident to a native captor, native-Type47 versus bound-hive
//! pairs, native Type9 peers, and authenticated native insects versus owned Type66 buildings in
//! either intrusive seat. Player pairs remain with the player
//! adapter. Follow, RunAway and Class12 retain the same contact program as
//! Capture, with each participant's current callbacks. Each successful phase
//! commits immediately; a later evidence block retains and parks that prefix.
//!
//! Every other touching pair takes the same visit when [`general_pair_hold`]
//! proves it writes only what the port owns; otherwise it is held unwritten
//! and reported once a world, and the walk goes on.

use crate::intro2_type17::{Intro2Type17Block, Intro2Type17Owner};
use crate::native_actor_capture::{self as capture, carry_tasks, NativeCaptorProfile};
use crate::{
    active_pair::{
        plan_active_pair_response_and_damage_cap, ActivePairBody, ActivePairContact,
        ActivePairUnresolved,
    },
    actor_task_dispatcher::ActorTaskRuntime,
    actor_task_owner::ActorTaskSlot,
    entity::{Entity, EntityManager},
    entity_behavior::PairContactCallbackPolicy,
    entity_collision_state::{
        RetailRuntimeValue, DYING_STATE_BIT, PAIR_COLLISION_FIXED_STATE_BIT, REMOTE_OWNED_STATE_BIT,
    },
    guard_location_owner::acquisition::{
        select_guard_location_candidate, GuardLocationCandidateFilter, GuardLocationCandidateRange,
        GuardLocationCandidateRequest, GuardLocationCandidateSelection, GuardLocationSearchContext,
    },
    intro2_contacts::Intro2ContactFrame,
    intro2_radial::Intro2RadialTaskCustody,
    intro2_type8::NativeWorkerProfile,
    native_type86::NativeFourChoiceProfile,
    player_active_contact::{active_pair_body_from_entity, classify_oriented_active_pair_contact},
    type17_initial_behavior_live::fresh_type17_candidate_ref,
};

/// Controller phase at the actual call site of 4568B0, independent of actor data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureFeedbackPolicy {
    Gameplay,
    Cinematic,
}

/// Local player authorities required by a nested Playing Class49 blast.
/// An unavailable controller lives byte cannot authorize its death message.
pub struct PlayingPlayerContact<'a> {
    pub hull: &'a mut crate::player_hull::PlayerHull,
    pub extra_lives: RetailRuntimeValue<u8>,
    /// The craft whose pose and model variables the player adapter's pairs
    /// read; without one (a cinematic) the walk leaves those pairs out.
    pub craft: Option<&'a crate::player::PlayerCraft>,
}

impl PlayingPlayerContact<'_> {
    pub(crate) fn reborrow(&mut self) -> PlayingPlayerContact<'_> {
        PlayingPlayerContact {
            hull: self.hull,
            extra_lives: self.extra_lives,
            craft: self.craft,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeCaptorPairBlock {
    Runtime(&'static str),
    /// The Main Base's conversion or a factory's intake stopped.
    Delivery(String),
    /// A Hive this contact killed stopped in its own burst and radial.
    HiveDeath(Box<crate::hive_death::HiveDeathBlastReport>),
    /// An authored meteor's death inside a pair hit did not finish.
    MeteorDeath(Box<crate::intro2_radial::Intro2MeteorDeathReport>),
    /// The possessed body's checked collision damage or its death stopped.
    PossessedDamage(String),
    /// The Autobot's checked hit or its class11 death stopped.
    AutobotPairDamage,
    Class0PairDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::class0_impact::Class0DeathBlock,
            crate::class0_impact::Class0Death,
        >,
    ),
    /// The Defender Ball's checked hit or its class2 death stopped.
    DefenderBallPairDamage,
    /// `FUN_0040CAF0` past its receiver: the Type93 or its attach stopped.
    RemoteBeam {
        beamer: u32,
        person: u32,
        reason: String,
    },
    UnresolvedBehavior {
        entity_id: u32,
        entity_type: u32,
    },
    BodyCustody {
        entity_id: u32,
    },
    Geometry(ActivePairUnresolved),
    Capture(capture::CaptureBlock),
    Task(Intro2Type17Block),
    GroundTask(crate::native_ground_actor::NativeGroundActorBlock),
    Type16Task(crate::intro2_type16::Intro2Type16Block),
    CaptureTask(carry_tasks::CaptureTaskBlock),
    Component(crate::native_actor_descriptor_contact::NativeDescriptorContactBlock),
    Damage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::intro2_common_dying::Intro2CommonDyingBlock,
            crate::intro2_common_dying::Intro2CommonDyingOwner,
        >,
    ),
    FlyingDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::native_flying_surface_contact::NativeFlyingSurfaceDeathBlock,
            crate::native_flying_surface_contact::NativeFlyingSurfaceDeathPublication,
        >,
    ),
    FactoryDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::intro2_type66::death::Intro2Type66DeathBlock,
            crate::intro2_type66::Intro2Type66Owner,
        >,
    ),
    MainBaseDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::main_base_runtime::MainBaseDeathBlock,
            crate::main_base_runtime::MainBaseOwner,
        >,
    ),
    /// Lethal ordinary Type97 active-pair Class49 delivery
    /// (`FUN_00410C10` -> BAF0 -> radial -> ring). Nonlethal checked damage
    /// completes through the same 15040 path without consulting the Playing
    /// context; only the lethal death closure requires it.
    TurretPairDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::class49_terminal::Class49TerminalBlock,
            (),
        >,
    ),
    /// A class63 carrier's or Type43's lethal pair runs BAF0, then BC90 or
    /// BAC0, through the lent player.
    TerminalPairDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::class49_terminal::Class49TerminalBlock,
            (),
        >,
    ),
    /// Lethal Type97 pair without the explicit Playing player-hull context.
    /// The checked health prefix is already committed; this preserves the
    /// cinematic fail-closed boundary instead of inventing a hull.
    MissingPlayingContext {
        entity_id: u32,
    },
    WeaponTerminal(crate::class49_terminal::Class49TerminalBlock),
    NativeWeaponPairDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::entity::DynamicRadialLiveBlockReason,
            crate::entity::DynamicRadialDeathPublication,
        >,
    ),
    WeaponPlayerDamage(crate::entity::PlayerCheckedDamageBlock),
    UnsupportedBehavior {
        entity_id: u32,
        style: u32,
    },
    HiveImpact(crate::hive_impact::HiveImpactBlock),
    /// A Rolling Boulder's pair damage or its class1/class18 death stopped.
    RollingBoulderPairDamage(
        crate::live_actor_checked_damage::LiveActorDamageError<
            crate::rolling_boulder::impact::RollingBoulderDeathProgramBlock,
            (),
        >,
    ),
    /// A Hive's impact on a body without a native owner (a Rolling Boulder
    /// among them: the Hive ram's wreck path is not ported). A Hive latch
    /// alone cannot authorize that actor's remaining 11AD0 suffix.
    UnsupportedHiveImpactCounterpart {
        entity_id: u32,
        entity_type: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCaptorPairBehaviorResult {
    Null,
    CaptureAcceptedA300,
    PowerUpUnsupportedRecipientA300,
    /// `FUN_0040CAF0` sent the person to this Type93.
    RemoteBeamA300 {
        materialiser: u32,
    },
    /// `FUN_0040C800` met another Type63: `0x004BE320`'s A300.
    DefenderBallPairA300,
    /// `FUN_00425850` delivered the worker (`FUN_00418D30`): `0x004BEAA0`.
    FactoryDeliveryA300,
    /// `FUN_00425AF0` gave the craft its pickup (`FUN_00445A90`): `0x004BEAB0`.
    PowerUpPickupA300,
    /// `FUN_004258A0` converted the body (event 1, its deferred destroy and
    /// the world style's replacement, `None` when the spawn failed), then
    /// returned null.
    Converted {
        replacement: Option<u32>,
    },
}

pub use crate::native_actor_descriptor_contact::NativeDescriptorContactOutcome as NativeCaptorPairComponentResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeCaptorPairStage {
    Sound(u16),
    Behavior {
        owner: u32,
        style: u32,
        result: NativeCaptorPairBehaviorResult,
    },
    /// 4BE328 -> 4C5070[0] -> 42E8E0 is a RET, with no sound or RNG effect.
    DispatchCaptureAccepted,
    /// 4BEAA8 shares the same single-RET vtable entry as capture's A300.
    DispatchPowerUpUnsupportedRecipient,
    /// `0x004BE330`, the beam's A300, shares capture's single-RET entry.
    DispatchRemoteBeam,
    /// `0x004BE320`, the Defender Ball's A300, shares the same RET.
    DispatchDefenderBall,
    /// `0x004BEAA0`, the factory's delivery A300, shares the same RET.
    DispatchFactoryDelivery,
    /// `0x004BEAB0`, the pickup's A300, shares the same RET.
    DispatchPowerUpPickup,
    Component {
        owner: u32,
        slot: ActorTaskSlot,
        result: NativeCaptorPairComponentResult,
    },
    Physical {
        capped_damage_raw: i32,
    },
    /// An unlisted pair touched, but the general visit cannot prove it yet:
    /// nothing was written, and the walk goes on to the next candidate.
    Held(ActivePairHoldReason),
}

/// Why the general 11AD0 visit holds a touching pair outside the family lanes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivePairHoldReason {
    /// The oriented Section-8 probe could not resolve the pair.
    Geometry(ActivePairUnresolved),
    /// A network peer's body: its callbacks run on its owner's machine.
    RemoteBody {
        entity_type: u32,
    },
    UnresolvedBehavior {
        entity_type: u32,
    },
    /// A style `+0x18` callback whose branch for this opposite body is not ported.
    UnportedBehavior {
        entity_type: u32,
        style: u32,
    },
    /// A body with live tasks but no completed native owner to run A900's hooks.
    NoTaskOwner {
        entity_type: u32,
    },
    /// 12760 would move a body that has no native owner to take the write.
    NoBodyOwner {
        entity_type: u32,
    },
    /// 14D30's collision damage would reach a body through an unported entry.
    UnportedDamage {
        entity_type: u32,
        style: u32,
    },
    /// The player adapter's pair stopped before its commit (or came after
    /// the craft's death, whose wreck's pairs the port does not model).
    PlayerPair(crate::player_active_contact::PlayerActivePairError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeCaptorPairVisit {
    pub candidate_id: u32,
    pub contact: ActivePairContact,
    pub stages: Vec<NativeCaptorPairStage>,
    pub physical_suppressed: bool,
    /// The subject's and candidate's types when the general visit, not a
    /// family lane, admitted this pair.
    pub general_types: Option<[u32; 2]>,
}

impl NativeCaptorPairOutcome {
    /// One line for each general pair held before its visit, and for a walk
    /// blocked inside a general visit. Ids stay out, so a caller can report
    /// each line once.
    pub fn general_stop_lines(&self) -> Vec<String> {
        let (visits, block) = match self {
            Self::Ineligible => return Vec::new(),
            Self::Resolved { visits } => (visits, None),
            Self::Blocked { reason, visits, .. } => (visits, Some(reason)),
        };
        let mut lines = Vec::new();
        for visit in visits {
            let Some([subject, candidate]) = visit.general_types else {
                continue;
            };
            for stage in &visit.stages {
                if let NativeCaptorPairStage::Held(reason) = stage {
                    lines.push(format!(
                        "Active pair Type{subject} x Type{candidate} stopped before its visit: {reason:?}"
                    ));
                }
            }
        }
        if let (Some(reason), Some(last)) = (block, visits.last()) {
            if let Some([subject, candidate]) = last.general_types {
                lines.push(format!(
                    "Active pair Type{subject} x Type{candidate} stopped during its visit: {reason:?}"
                ));
            }
        }
        lines
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeCaptorPairOutcome {
    Ineligible,
    Resolved {
        visits: Vec<NativeCaptorPairVisit>,
    },
    Blocked {
        reason: NativeCaptorPairBlock,
        committed_prefix: bool,
        visits: Vec<NativeCaptorPairVisit>,
    },
}

pub fn resolve_native_captor_active_contacts(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    feedback: CaptureFeedbackPolicy,
) -> NativeCaptorPairOutcome {
    resolve_native_captor_active_contacts_with_playing(frame, id, feedback, None)
}

/// Playing active-pair pass with the explicit player/controller context required
/// by lethal ordinary Type97 Class49 delivery. Cinematic callers keep the
/// `None` boundary through the wrapper above; campaign reconstruction never
/// supplies an ordinary task admission through this path.
pub fn resolve_native_captor_active_contacts_with_playing(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    feedback: CaptureFeedbackPolicy,
    playing_player: Option<PlayingPlayerContact<'_>>,
) -> NativeCaptorPairOutcome {
    let subject_entry = frame
        .entities
        .iter_all()
        .find(|entity| entity.id == id)
        .map(|entity| active_pair_body_from_entity(entity, frame.resources));
    resolve_native_actor_active_contacts_at_entry(
        frame,
        NativeActorPairRequest {
            id,
            feedback,
            playing_player,
            subject_entry: subject_entry.as_ref(),
        },
    )
}

/// The caller snapshots 11AD0's subject admission before its static prefix.
/// Only eligibility, domain, model and+70 remain latched; 12530 and callbacks
/// still read the current body, relations, basis and task slots.
pub(crate) struct NativeActorPairRequest<'a> {
    pub id: u32,
    pub feedback: CaptureFeedbackPolicy,
    pub playing_player: Option<PlayingPlayerContact<'a>>,
    pub subject_entry: Option<&'a ActivePairBody>,
}

/// The craft's pair with a Power-Up, stopped at the Power-Up's `425AF0` so
/// that the caller runs the pickup (`445A90`) at its place in the walk, then
/// [`resume_after_power_up_pickup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPowerUpPickup {
    pub subject: u32,
    pub power_up: u32,
    subject_entry: ActivePairBody,
    contact: ActivePairContact,
    /// 11AD0's successor of the Power-Up, cached before its callbacks.
    next: Option<u32>,
    /// The Power-Up is the subject: the craft's own hook runs after its.
    craft_hook_after: bool,
}

/// Finish the pair [`PendingPowerUpPickup`] stopped at (the pickup `taken`
/// or not), then the subject's later pairs.
pub fn resume_after_power_up_pickup(
    frame: &mut Intro2ContactFrame<'_>,
    pending: PendingPowerUpPickup,
    taken: bool,
    feedback: CaptureFeedbackPolicy,
    playing_player: Option<PlayingPlayerContact<'_>>,
) -> NativeCaptorPairOutcome {
    let subject_entry = pending.subject_entry.clone();
    resolve_at(
        frame,
        NativeActorPairRequest {
            id: pending.subject,
            feedback,
            playing_player,
            subject_entry: Some(&subject_entry),
        },
        Some((pending, taken)),
    )
}

pub(crate) fn resolve_native_actor_active_contacts_at_entry(
    frame: &mut Intro2ContactFrame<'_>,
    request: NativeActorPairRequest<'_>,
) -> NativeCaptorPairOutcome {
    resolve_at(frame, request, None)
}

fn resolve_at(
    frame: &mut Intro2ContactFrame<'_>,
    request: NativeActorPairRequest<'_>,
    resume: Option<(PendingPowerUpPickup, bool)>,
) -> NativeCaptorPairOutcome {
    let NativeActorPairRequest {
        id,
        feedback,
        playing_player,
        subject_entry,
    } = request;
    let mut committed = false;
    let mut visits = Vec::new();
    let mut participants = Vec::new();
    match resolve(
        frame,
        id,
        subject_entry,
        feedback,
        playing_player,
        resume,
        &mut committed,
        &mut visits,
        &mut participants,
    ) {
        Ok(false) => NativeCaptorPairOutcome::Ineligible,
        Ok(true) => NativeCaptorPairOutcome::Resolved { visits },
        Err(reason) => {
            if committed {
                for participant in participants {
                    // The exact retained owner, including Type9's linear
                    // continuations, survives a late failure on either body.
                    if !frame
                        .actor_tasks
                        .park_native_contact_prefix(frame.entities, participant)
                    {
                        frame
                            .actor_tasks
                            .park_intro2_flyer_contact_prefix(participant);
                    }
                }
            }
            NativeCaptorPairOutcome::Blocked {
                reason,
                committed_prefix: committed,
                visits,
            }
        }
    }
}

pub(crate) fn actor(manager: &EntityManager, id: u32) -> Result<&Entity, NativeCaptorPairBlock> {
    manager
        .iter_all()
        .find(|entity| entity.id == id)
        .ok_or(NativeCaptorPairBlock::Runtime("pair allocation"))
}

fn bits(entity: &Entity, mask: u32) -> Result<u32, NativeCaptorPairBlock> {
    match entity.collision.state_flags_at_0x08.masked(mask) {
        RetailRuntimeValue::Known(value) => Ok(value),
        RetailRuntimeValue::Unresolved => Err(NativeCaptorPairBlock::Runtime("pair state bits")),
    }
}

fn owns_captor_contact(entity: &Entity) -> bool {
    // Receipt presence selects this lane; the manager authentication below
    // must report a changed body rather than silently discarding its pairs.
    (entity.entity_type == 17 && entity.intro2_type17_runtime.is_some())
        || (entity.entity_type == 122 && entity.native_type122_runtime.is_some())
        || (entity.entity_type == 18 && entity.native_type18_runtime.is_some())
        || (entity.entity_type == 28 && entity.native_type28_runtime.is_some())
        || (matches!(entity.entity_type, 16 | 128) && entity.intro2_type16_runtime.is_some())
        || (entity.entity_type == 53 && entity.intro2_type53_runtime.is_some())
}

/// Independent Type58 side of an 11AD0 pair.
///
/// Bounded to native Type58 construction with manager-authenticated
/// allocation (ordinary worlds share this receipt through `intro2_type58`).
/// Unlike captors, Type58 owns no C910/J transport: its behavior callbacks
/// are the current descriptor hooks (02CA0 primary, null component slot for
/// TrashFurniture) and its A900 component slots. Admitting it as an
/// independent subject also requires the counterpart to carry valid
/// callbacks; unresolved families stay fail-closed at their existing
/// `UnresolvedBehavior`/`UnsupportedBehavior` boundaries and must not be
/// whitelisted here.
fn owns_independent_type58_contact(manager: &EntityManager, entity: &Entity) -> bool {
    entity.entity_type == 58
        && crate::intro2_type58::type58_manager_allocation_authenticates(manager, entity.id)
}

/// A peer's weapon copy has no local weapon owner: its pairs are a peer
/// body's, not the weapon lane's.
fn owns_native_weapon_contact(entity: &Entity) -> bool {
    entity.native_entity_weapon_runtime.is_some() && !entity.is_network_remote()
}

/// The player and a native shark or Type21: class69's 5E10 hook bites
/// through this lane, and Type21 rams through 12760's collision damage.
/// Other fish pairs stay with their existing subsystem.
fn is_native_shark_player_pair(manager: &EntityManager, first: &Entity, second: &Entity) -> bool {
    let player = manager.player().map(|player| player.id);
    [(first, second), (second, first)]
        .into_iter()
        .any(|(shark, other)| {
            (crate::shared_fish::is_shark(shark.entity_type)
                || crate::shared_fish::searches_and_attacks(shark.entity_type))
                && shark.shared_fish_runtime.is_some()
                && Some(other.id) == player
        })
}

/// The player and a native Type29: Mobbing's `40CF00` pair hook hits the
/// player through this lane, whatever the Type29's current style.
fn is_native_type29_player_pair(manager: &EntityManager, first: &Entity, second: &Entity) -> bool {
    let player = manager.player().map(|player| player.id);
    [(first, second), (second, first)]
        .into_iter()
        .any(|(actor, other)| {
            actor.entity_type == 29
                && actor.intro2_type10_runtime.is_some()
                && Some(other.id) == player
        })
}

/// The player and a native-owned body the player adapter does not visit
/// (its pair identity is not closed: Types 5, 10, 15, 39, 87 and more): this
/// lane visits the pair in live order, from whichever body comes first.
/// 11AD0 has no dying test, so the craft's wreck (Dying bounce, whose `+18`
/// is 447D70 too) pairs on; this lane also takes the wreck's pairs with the
/// native-owned bodies the adapter visits for the living craft.
fn is_native_player_walk_pair(manager: &EntityManager, first: &Entity, second: &Entity) -> bool {
    let player = manager.player().map(|player| player.id);
    [(first, second), (second, first)]
        .into_iter()
        .any(|(body, other)| {
            Some(other.id) == player
                && ((requires_body_custody(body)
                    && crate::player_active_contact::player_pair_left_to_walk(manager, body))
                    || (other.collision.state_flags_at_0x08.masked(DYING_STATE_BIT)
                        == RetailRuntimeValue::Known(DYING_STATE_BIT)
                        && general_body_custody(body)
                        && crate::player_active_contact::player_adapter_visits(manager, body)))
        })
}

/// The player and a body the player adapter visits: the other body's id.
fn player_adapter_pair(
    manager: &EntityManager,
    subject: &Entity,
    candidate: &Entity,
    player: Option<u32>,
) -> Option<u32> {
    let player = player?;
    let other = match (subject.id == player, candidate.id == player) {
        (true, false) => candidate,
        (false, true) => subject,
        _ => return None,
    };
    crate::player_active_contact::player_adapter_visits(manager, other).then_some(other.id)
}

/// The player and a body with no native owner that no lane visits.
fn ownerless_player_pair(
    manager: &EntityManager,
    subject: &Entity,
    candidate: &Entity,
    player: Option<u32>,
) -> Option<u32> {
    let player = player?;
    let other = match (subject.id == player, candidate.id == player) {
        (true, false) => candidate,
        (false, true) => subject,
        _ => return None,
    };
    (!requires_body_custody(other)
        && crate::player_active_contact::player_pair_unvisited(manager, other))
    .then_some(other.id)
}

/// Run the player adapter on its pair with `other` where the walk reaches it.
/// A cinematic (no craft) has no such pairs.
fn visit_player_adapter_pair(
    frame: &mut Intro2ContactFrame<'_>,
    playing_player: Option<&mut PlayingPlayerContact<'_>>,
    other: u32,
) -> Option<ActivePairHoldReason> {
    use crate::player_active_contact::{
        resolve_player_active_pair, PlayerActivePairError, PlayerActivePairFrame,
    };
    let playing = playing_player?;
    let craft = playing.craft?;
    let RetailRuntimeValue::Known(extra_lives) = playing.extra_lives else {
        return Some(ActivePairHoldReason::PlayerPair(
            PlayerActivePairError::PlayerHullStateMismatch,
        ));
    };
    resolve_player_active_pair(
        frame.entities,
        PlayerActivePairFrame {
            resources: frame.resources,
            static_damage: frame.static_damage,
            retail_tick: frame.retail_tick,
            player_craft: craft,
            player_hull: playing.hull,
            scheduler: frame.actor_tasks,
            world_fx: frame.world_fx,
            notifications: frame.notifications,
            extra_lives,
        },
        other,
    )
    .err()
    .map(ActivePairHoldReason::PlayerPair)
}

/// Native gunner side of the gunner/hive separation pair.
///
/// Bounded to native Type47 construction (ordinary worlds share this receipt
/// through `shared_type47`); the Intro2 replay cohort stays skipped because it
/// retains no native receipt. Guard/Wander, Chase/Aim and Class12 keep their
/// contact-time behavior policies; the visit below reads them live and fails
/// closed on anything unaudited.
fn owns_native_gunner_contact(manager: &EntityManager, entity: &Entity) -> bool {
    crate::shared_type47::GunnerRow::from_entity_type(entity.entity_type).is_some()
        && entity.native_type47_construction.is_some()
        && crate::shared_type47::type47_manager_allocation_authenticates(manager, entity.id)
}

/// Bound live-hive side of the gunner/hive separation pair.
///
/// Retail 11AD0 separates every live pair, but this lane can only prove the
/// bound hive: authored radial emitter, fixed body, and the installed
/// Alien-Hive pair policy (null against capability 8, which every gunner
/// carries). Dying, unbound, or re-styled hives stay skipped; the visit below
/// re-checks the live policy before any write.
fn owns_bound_hive_contact(entity: &Entity) -> bool {
    if entity.entity_type != 67 || entity.authored_radial_emitter.is_none() {
        return false;
    }
    if entity
        .collision
        .state_flags_at_0x08
        .masked(PAIR_COLLISION_FIXED_STATE_BIT)
        != RetailRuntimeValue::Known(PAIR_COLLISION_FIXED_STATE_BIT)
    {
        return false;
    }
    matches!(
        entity.current_behavior_context,
        RetailRuntimeValue::Known(Some(context))
            if context.active_style().pair_contact_callback_policy()
                == PairContactCallbackPolicy::Hive
    )
}

/// Admit a native-gunner versus bound-hive pair in either intrusive direction.
///
/// Authored Level-1 gunner spawn 11 rests ~158 raw units outside the hive
/// narrow solid with a +-1024 Guard retarget, so retail's mass-weighted
/// separation is the only thing keeping wanderers out of the mesh. Without
/// this lane a wanderer that enters the fixed hive body is never pushed out
/// and can no longer be hit, blocking the seven-hostile victory gate.
fn is_native_gunner_hive_pair(manager: &EntityManager, first: &Entity, second: &Entity) -> bool {
    (owns_native_gunner_contact(manager, first) && owns_bound_hive_contact(second))
        || (owns_native_gunner_contact(manager, second) && owns_bound_hive_contact(first))
}

fn hive_impact_counterpart(first: &Entity, second: &Entity) -> Option<u32> {
    use crate::hive_impact::{hive_pair_callback_branch, HivePairCallbackBranch};
    [(first, second), (second, first)]
        .into_iter()
        .find_map(|(hive, opposite)| {
            (owns_bound_hive_contact(hive)
                && hive_pair_callback_branch(opposite.capability_flags)
                    == HivePairCallbackBranch::Impact)
                .then_some(opposite.id)
        })
}

fn is_native_insect_factory_pair(manager: &EntityManager, first: &Entity, second: &Entity) -> bool {
    let is_factory =
        |entity: &Entity| crate::intro2_type66::intro2_type66_allocation_authenticates(entity);
    (is_factory(first)
        && crate::native_actor_descriptor_contact::native_insect_allocation_authenticates(
            manager, second.id,
        ))
        || (is_factory(second)
            && crate::native_actor_descriptor_contact::native_insect_allocation_authenticates(
                manager, first.id,
            ))
}

fn is_native_type9_peer_pair(first: &Entity, second: &Entity) -> bool {
    // Receipt presence chooses the lane; completed body custody below checks
    // each allocation and its actual living/carried/Class14 graph. A changed
    // receipt must report a contact block rather than silently lose a pair.
    [first, second].into_iter().all(|entity| {
        entity.entity_type == 9
            && (entity.ordinary_type9_native_receipt.is_some()
                || entity.intro2_type9_runtime.is_some())
    })
}

fn is_native_type40_person_pair(first: &Entity, second: &Entity) -> bool {
    // Type40 and the Type12 family own C910 with a true absent J; they are
    // not Type17/122 captors. Select by receipt, then authenticate both
    // completed body owners in resolve before geometry callbacks or physical
    // mutation.
    [(first, second), (second, first)]
        .into_iter()
        .any(|(actor, person)| {
            ((actor.entity_type == 40 && actor.native_type40_runtime.is_some())
                || (matches!(actor.entity_type, 12 | 127) && actor.native_type12_runtime.is_some()))
                && person.capability_flags & 0xc00 != 0
        })
}

/// A native Type74 still in class59 (style `4C72B8`, pair callback
/// `FUN_0040CAF0`) and a person (live capability `0xC00`), in either seat.
fn native_remote_beam_pair(
    manager: &EntityManager,
    first: &Entity,
    second: &Entity,
) -> Option<(u32, u32)> {
    [(first, second), (second, first)]
        .into_iter()
        .find(|(beamer, person)| {
            beamer.entity_type == crate::main_base_type54_abort::TYPE74_ENTITY_TYPE
                && manager.native_class0_construction_present(beamer.id)
                && matches!(beamer.current_behavior_context, RetailRuntimeValue::Known(Some(context))
                    if context.active_style().pair_contact_callback_policy()
                        == PairContactCallbackPolicy::UnknownAddress(0x0040_caf0))
                && person.capability_flags & 0xc00 != 0
        })
        .map(|(beamer, person)| (beamer.id, person.id))
}

fn resolve(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    subject_entry: Option<&ActivePairBody>,
    feedback: CaptureFeedbackPolicy,
    mut playing_player: Option<PlayingPlayerContact<'_>>,
    resume: Option<(PendingPowerUpPickup, bool)>,
    committed: &mut bool,
    visits: &mut Vec<NativeCaptorPairVisit>,
    participants: &mut Vec<u32>,
) -> Result<bool, NativeCaptorPairBlock> {
    let subject = actor(frame.entities, id)?;
    if !subject.active && resume.is_none() {
        return Ok(false);
    }
    let subject_entry = subject_entry
        .filter(|entry| entry.id == id)
        .ok_or(NativeCaptorPairBlock::Runtime("subject entry admission"))?;
    let mut candidate_cursor = match resume {
        Some((pending, taken)) => {
            let next = pending.next;
            finish_power_up_pair(
                frame,
                pending,
                taken,
                feedback,
                playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                committed,
                visits,
            )?;
            next
        }
        None => frame
            .entities
            .retail_live_successor_id(id)
            .map_err(|_| NativeCaptorPairBlock::Runtime("subject intrusive cursor"))?,
    };
    let player = frame.entities.player().map(|entity| entity.id);
    // 11AD0 begins at *subject, the next node. Earlier nodes had their own pass.
    // This lane owns pairs containing a native captor, a native-gunner
    // versus bound-hive pair, native Type9 peers, or a native Type58 participant in either seat.
    // Player-as-subject visits native weapons here; its other pairs retain
    // the player adapter. Captor-as-subject still visits the player candidate.
    // Every other pair takes the general visit. The caller visits every
    // subject in the same live order, so each unordered pair is visited
    // exactly once from its earlier participant's pass.
    while let Some(candidate_id) = candidate_cursor {
        // 11AD0 caches this candidate's successor before its callbacks. A new
        //tail can become visible through a later candidate's current next,
        //but a birth during the old terminal candidate does not extend it.
        candidate_cursor = frame
            .entities
            .retail_live_successor_id(candidate_id)
            .map_err(|_| NativeCaptorPairBlock::Runtime("candidate intrusive cursor"))?;
        let subject = actor(frame.entities, id)?;
        let candidate = actor(frame.entities, candidate_id)?;
        let (subject_peer, candidate_peer) =
            (subject.is_network_remote(), candidate.is_network_remote());
        if subject_peer && candidate_peer {
            continue;
        }
        // A pair with one peer's body takes the general visit, whatever lanes
        // its types have.
        let peer = subject_peer || candidate_peer;
        let player_pair = player.is_some_and(|player| player == id || player == candidate_id);
        // The craft's pair with a Power-Up: its `425AF0` gives the pickup
        // here, in the walk's order, through the caller.
        if player_pair
            && frame.actor_tasks.possession.is_none()
            && playing_player
                .as_ref()
                .is_some_and(|playing| playing.craft.is_some())
        {
            let craft_first = player == Some(id);
            let power_up = if craft_first { candidate } else { subject };
            if crate::player_active_contact::uses_dedicated_power_up_transaction(power_up) {
                let power_up = power_up.id;
                let contact = match classify_oriented_active_pair_contact(
                    crate::player_active_contact::OrientedActivePairContactRequest {
                        subject,
                        candidate,
                        subject_entry,
                        retail_tick: frame.retail_tick,
                    },
                    frame.resources,
                ) {
                    Ok(Some(contact)) => contact,
                    Ok(None) => continue,
                    Err(error) => return Err(NativeCaptorPairBlock::Geometry(error)),
                };
                // 11AD0 runs a peer's Power-Up copy's pair as a local one's:
                // 425AF0 has no remote test, and the pickup is this craft's.
                let mut stages = Vec::new();
                contact_sounds(frame, id, candidate_id, committed, &mut stages)?;
                if craft_first {
                    let style = style_address(actor(frame.entities, id)?)?;
                    let result = behavior(
                        frame,
                        id,
                        candidate_id,
                        feedback,
                        playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                        committed,
                    )?;
                    stages.push(NativeCaptorPairStage::Behavior {
                        owner: id,
                        style,
                        result,
                    });
                }
                visits.push(NativeCaptorPairVisit {
                    candidate_id,
                    contact,
                    stages,
                    physical_suppressed: true,
                    general_types: None,
                });
                frame.actor_tasks.pending_power_up_pickup = Some(PendingPowerUpPickup {
                    subject: id,
                    power_up,
                    subject_entry: subject_entry.clone(),
                    contact,
                    next: candidate_cursor,
                    craft_hook_after: !craft_first,
                });
                return Ok(true);
            }
        }
        if peer && player_pair {
            // A Type61's pickup is the Power-Up lane's, whoever owns the
            // Type61; a walk lent no player leaves the craft's pairs out.
            let other = if player == Some(id) {
                candidate
            } else {
                subject
            };
            if playing_player.is_none()
                || crate::player_active_contact::uses_dedicated_power_up_transaction(other)
            {
                continue;
            }
        }
        let pair_weapon = [subject, candidate]
            .into_iter()
            .any(owns_native_weapon_contact);
        let possession = frame.actor_tasks.possession.map(|custody| custody.state);
        let craft_pair = passive_craft(frame, [id, candidate_id]).is_some();
        let possessed = possession.map(|state| state.body);
        // A possessed craft's pairs take the general visit below with
        // Passive Player's `447D70`, not the player adapter (which assumes
        // the craft's own controller) nor the ownerless stop.
        // The wreck's pairs with native-owned bodies take this walk below.
        if !craft_pair && !peer {
            if let Some(other) = player_adapter_pair(frame.entities, subject, candidate, player)
                .filter(|_| !is_native_player_walk_pair(frame.entities, subject, candidate))
            {
                let types = [subject.entity_type, candidate.entity_type];
                let dying = playing_player
                    .as_ref()
                    .is_some_and(|playing| playing.hull.dying);
                let reason = if dying {
                    // The wreck against a body without a native owner (the
                    // adapter's census-only bodies): a stop where it touches.
                    matches!(
                        classify_oriented_active_pair_contact(
                            crate::player_active_contact::OrientedActivePairContactRequest {
                                subject,
                                candidate,
                                subject_entry,
                                retail_tick: frame.retail_tick,
                            },
                            frame.resources,
                        ),
                        Ok(Some(_))
                    )
                    .then_some(ActivePairHoldReason::PlayerPair(
                        crate::player_active_contact::PlayerActivePairError::ResumeAfterPlayerDeath {
                            entity_id: other,
                        },
                    ))
                } else {
                    visit_player_adapter_pair(frame, playing_player.as_mut(), other)
                };
                if let Some(reason) = reason {
                    visits.push(NativeCaptorPairVisit {
                        candidate_id,
                        contact: ActivePairContact {
                            normal_q12: [0; 3],
                            penetration_raw: 0,
                        },
                        stages: vec![NativeCaptorPairStage::Held(reason)],
                        physical_suppressed: true,
                        general_types: Some(types),
                    });
                }
                continue;
            }
        }
        if !craft_pair && !peer {
            if let Some(other) = ownerless_player_pair(frame.entities, subject, candidate, player) {
                // Retail visits it too; the port has no owner for the body's
                // callbacks, so a touching pair is a stop.
                let types = [subject.entity_type, candidate.entity_type];
                let entity_type = actor(frame.entities, other)?.entity_type;
                if let Ok(Some(contact)) = classify_oriented_active_pair_contact(
                    crate::player_active_contact::OrientedActivePairContactRequest {
                        subject,
                        candidate,
                        subject_entry,
                        retail_tick: frame.retail_tick,
                    },
                    frame.resources,
                ) {
                    visits.push(NativeCaptorPairVisit {
                        candidate_id,
                        contact,
                        stages: vec![NativeCaptorPairStage::Held(
                            ActivePairHoldReason::NoBodyOwner { entity_type },
                        )],
                        physical_suppressed: true,
                        general_types: Some(types),
                    });
                }
                continue;
            }
        }
        let player_walk = is_native_player_walk_pair(frame.entities, subject, candidate);
        let pair_shark = is_native_shark_player_pair(frame.entities, subject, candidate)
            || is_native_type29_player_pair(frame.entities, subject, candidate)
            || player_walk;
        if player == Some(id) && !pair_weapon && !pair_shark && !craft_pair && !peer {
            continue;
        }
        // A possessed captor runs Player Control: its pairs take 447D70.
        let pair_captors = [subject, candidate]
            .into_iter()
            .filter(|entity| !peer && owns_captor_contact(entity) && Some(entity.id) != possessed)
            .map(|entity| entity.id)
            .collect::<Vec<_>>();
        let pair_type58 = [subject, candidate]
            .into_iter()
            .any(|entity| owns_independent_type58_contact(frame.entities, entity));
        // The family lanes own callbacks that commit, and fail closed. Every
        // other pair takes the general visit when its preflight proves it.
        let family = !pair_captors.is_empty()
            || is_native_gunner_hive_pair(frame.entities, subject, candidate)
            || pair_type58
            || pair_weapon
            || pair_shark
            || is_native_insect_factory_pair(frame.entities, subject, candidate)
            || is_native_type9_peer_pair(subject, candidate)
            || is_native_type40_person_pair(subject, candidate)
            || hive_impact_counterpart(subject, candidate).is_some()
            || native_remote_beam_pair(frame.entities, subject, candidate).is_some();
        let listed = family && !peer;
        // The player adapter owns the player's other pairs. A possessed
        // craft's pairs belong to the general visit below instead.
        if !listed && !craft_pair && !peer && player == Some(candidate_id) {
            continue;
        }
        let (subject_type, candidate_type) = (subject.entity_type, candidate.entity_type);
        let classified = classify_oriented_active_pair_contact(
            crate::player_active_contact::OrientedActivePairContactRequest {
                subject,
                candidate,
                subject_entry,
                retail_tick: frame.retail_tick,
            },
            frame.resources,
        );
        // A player pair the adapter leaves to this walk reports its stops too.
        let general_types = (!listed || player_walk).then_some([subject_type, candidate_type]);
        let hold = |contact, reason| NativeCaptorPairVisit {
            candidate_id,
            contact,
            stages: vec![NativeCaptorPairStage::Held(reason)],
            physical_suppressed: true,
            general_types,
        };
        let contact = match classified {
            Ok(Some(contact)) => contact,
            Ok(None) => continue,
            Err(error) if !listed => {
                // No contact resolved: the visit's contact is zero.
                let none = ActivePairContact {
                    normal_q12: [0; 3],
                    penetration_raw: 0,
                };
                visits.push(hold(none, ActivePairHoldReason::Geometry(error)));
                continue;
            }
            Err(error) => return Err(NativeCaptorPairBlock::Geometry(error)),
        };
        if !listed {
            if let Some(reason) = general_pair_hold(frame, id, candidate_id, contact)? {
                visits.push(hold(contact, reason));
                continue;
            }
        }
        let subject = actor(frame.entities, id)?;
        let candidate = actor(frame.entities, candidate_id)?;
        // The body whose 447D70 returns `0x4C20C0`, which skips the other
        // hook when it is the subject and ends 11AD0 after the response: the
        // possessing craft, or a peer's wreck (a copy's 443AF0 fails).
        let ending_hook = if craft_pair {
            [(id, candidate), (candidate_id, subject)]
                .into_iter()
                .find(|&(craft, other)| {
                    passive_craft(frame, [craft, craft]).is_some() && passive_craft_ends_walk(other)
                })
                .map(|(craft, _)| craft)
        } else {
            peer.then(|| peer_ending_hook(subject, candidate)).flatten()
        };
        if let Some(counterpart) = hive_impact_counterpart(subject, candidate) {
            let opposite = actor(frame.entities, counterpart)?;
            if !general_body_custody(opposite) {
                return Err(NativeCaptorPairBlock::UnsupportedHiveImpactCounterpart {
                    entity_id: counterpart,
                    entity_type: opposite.entity_type,
                });
            }
        }
        for &captor in &pair_captors {
            if NativeCaptorProfile::authenticate(frame.entities, captor).is_err() {
                return Err(NativeCaptorPairBlock::Runtime("native pair allocation"));
            }
            // BC90 never calls A860: a class63 carrier's corpse keeps its tasks
            // until 14990, and only its Finished receipt stands in for the owner.
            if !frame
                .actor_tasks
                .prepare_native_actor_mutation(frame.entities, captor)
                && !crate::class49_death::finished_terminal_hit_authenticates(
                    frame.entities,
                    captor,
                )
            {
                return Err(NativeCaptorPairBlock::Runtime("completed pair owner"));
            }
            if !participants.contains(&captor) {
                participants.push(captor);
            }
        }
        // A null task callback and zero collision damage still allow 12760
        // to move a body. Authenticate both native task owners before any
        // callback or physical write, including a parked Class12 counterpart.
        for owner in [id, candidate_id] {
            let entity = actor(frame.entities, owner)?;
            if general_body_custody(entity)
                && !entity.is_network_remote()
                && !is_cleared_corpse(entity)?
                && !crate::native_actor_descriptor_contact::completed_contact_owner(
                    frame.entities,
                    frame.actor_tasks,
                    owner,
                )
            {
                return Err(NativeCaptorPairBlock::BodyCustody { entity_id: owner });
            }
            if general_body_custody(entity)
                && !entity.is_network_remote()
                && !participants.contains(&owner)
            {
                participants.push(owner);
            }
        }
        visits.push(NativeCaptorPairVisit {
            candidate_id,
            contact,
            stages: Vec::new(),
            physical_suppressed: false,
            general_types,
        });
        let visit = visits.last_mut().unwrap();
        contact_sounds(frame, id, candidate_id, committed, &mut visit.stages)?;
        // D780 resolves the current behavior context for each directional call.
        for (owner, opposite) in [(id, candidate_id), (candidate_id, id)] {
            let style = style_address(actor(frame.entities, owner)?)?;
            // A subject's 0x4C20C0 skips the candidate's hook.
            let result = if ending_hook == Some(id) && owner == candidate_id {
                NativeCaptorPairBehaviorResult::Null
            } else {
                behavior(
                    frame,
                    owner,
                    opposite,
                    feedback,
                    playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                    committed,
                )?
            };
            visit.stages.push(NativeCaptorPairStage::Behavior {
                owner,
                style,
                result,
            });
            match result {
                NativeCaptorPairBehaviorResult::CaptureAcceptedA300 => {
                    visit
                        .stages
                        .push(NativeCaptorPairStage::DispatchCaptureAccepted);
                    visit.physical_suppressed = true;
                }
                NativeCaptorPairBehaviorResult::RemoteBeamA300 { .. } => {
                    visit.stages.push(NativeCaptorPairStage::DispatchRemoteBeam);
                    visit.physical_suppressed = true;
                }
                NativeCaptorPairBehaviorResult::PowerUpUnsupportedRecipientA300 => {
                    visit
                        .stages
                        .push(NativeCaptorPairStage::DispatchPowerUpUnsupportedRecipient);
                    visit.physical_suppressed = true;
                }
                NativeCaptorPairBehaviorResult::DefenderBallPairA300 => {
                    visit
                        .stages
                        .push(NativeCaptorPairStage::DispatchDefenderBall);
                    visit.physical_suppressed = true;
                }
                NativeCaptorPairBehaviorResult::FactoryDeliveryA300 => {
                    visit
                        .stages
                        .push(NativeCaptorPairStage::DispatchFactoryDelivery);
                    visit.physical_suppressed = true;
                }
                NativeCaptorPairBehaviorResult::PowerUpPickupA300 => {
                    visit
                        .stages
                        .push(NativeCaptorPairStage::DispatchPowerUpPickup);
                    visit.physical_suppressed = true;
                }
                NativeCaptorPairBehaviorResult::Null
                | NativeCaptorPairBehaviorResult::Converted { .. } => {}
            }
        }
        pair_components(
            frame,
            id,
            candidate_id,
            playing_player.as_mut().map(PlayingPlayerContact::reborrow),
            committed,
            &mut visit.stages,
        )?;
        let physical_suppressed = visit.physical_suppressed;
        if !physical_suppressed {
            physical(
                frame,
                id,
                candidate_id,
                contact,
                playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                committed,
                &mut visit.stages,
            )?;
        }
        for captor in pair_captors {
            let entity = actor(frame.entities, captor)?;
            if !matches!(
                entity.actor_task_state(ActorTaskSlot::Primary),
                Some(ActorTaskRuntime::CommonDying(_))
            ) && entity.class49_death_runtime.is_none()
            {
                adopt_captor(frame, captor)?;
            }
        }
        // `0x4C20C0` ends 11AD0 after the response, and 11A80's whole pass
        // with it (the lab's pass ran 3 walks, not ~40). After a subject's
        // A300 there is no response and 11AD0 walks on past the return test.
        if ending_hook.is_some() && !physical_suppressed {
            frame.actor_tasks.possession_pair_pass_ended = true;
            break;
        }
    }
    Ok(true)
}

/// A900 for both bodies, in that order. It re-reads each slot after every
/// prior callback: ADB0 may have replaced the victim by None, and C6B0
/// installed a new captor Primary.
fn pair_components(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    candidate_id: u32,
    mut playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
    stages: &mut Vec<NativeCaptorPairStage>,
) -> Result<(), NativeCaptorPairBlock> {
    for (owner, opposite) in [(id, candidate_id), (candidate_id, id)] {
        for slot in ActorTaskSlot::IN_RETAIL_TICK_ORDER {
            let result = if crate::shared_fish::shark_contact::owns_shark_hook(frame, owner, slot) {
                let result = crate::shared_fish::shark_contact::resolve_shark_pair_hook(
                    frame,
                    owner,
                    opposite,
                    slot,
                    playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                )
                .map_err(|error| {
                    *committed |= error.committed_prefix;
                    NativeCaptorPairBlock::Component(error)
                })?;
                *committed |= matches!(result, NativeCaptorPairComponentResult::Applied { .. });
                result
            } else {
                component(frame, owner, opposite, slot, committed)?
            };
            stages.push(NativeCaptorPairStage::Component {
                owner,
                slot,
                result,
            });
        }
    }
    Ok(())
}

/// The rest of [`PendingPowerUpPickup`]'s pair after the caller's pickup:
/// the Power-Up's A300 (dispatched, no response), the craft's own hook when
/// it is the candidate, and both A900s. A pickup the caller did not take
/// (the craft's wreck in a campaign world) leaves the pair there, as before.
fn finish_power_up_pair(
    frame: &mut Intro2ContactFrame<'_>,
    pending: PendingPowerUpPickup,
    taken: bool,
    feedback: CaptureFeedbackPolicy,
    mut playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
    visits: &mut Vec<NativeCaptorPairVisit>,
) -> Result<(), NativeCaptorPairBlock> {
    let PendingPowerUpPickup {
        subject: id,
        power_up,
        contact,
        craft_hook_after,
        ..
    } = pending;
    let candidate_id = if craft_hook_after {
        frame
            .entities
            .player()
            .map(|player| player.id)
            .ok_or(NativeCaptorPairBlock::Runtime("Power-Up pair craft"))?
    } else {
        power_up
    };
    let mut stages = Vec::new();
    if taken {
        stages.push(NativeCaptorPairStage::Behavior {
            owner: power_up,
            style: style_address(actor(frame.entities, power_up)?)?,
            result: NativeCaptorPairBehaviorResult::PowerUpPickupA300,
        });
        stages.push(NativeCaptorPairStage::DispatchPowerUpPickup);
        if craft_hook_after {
            let style = style_address(actor(frame.entities, candidate_id)?)?;
            let result = behavior(
                frame,
                candidate_id,
                power_up,
                feedback,
                playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                committed,
            )?;
            stages.push(NativeCaptorPairStage::Behavior {
                owner: candidate_id,
                style,
                result,
            });
        }
        pair_components(
            frame,
            id,
            candidate_id,
            playing_player,
            committed,
            &mut stages,
        )?;
    }
    visits.push(NativeCaptorPairVisit {
        candidate_id,
        contact,
        stages,
        physical_suppressed: true,
        general_types: None,
    });
    Ok(())
}

/// The craft while a body is possessed: Passive Player's `447D70` fails
/// The first of the pair's bodies that is a craft whose controller names
/// another body: the one parked for a possession, or one the controller left
/// in the world. `FUN_00443AF0` fails in its `447D70` either way.
fn passive_craft(frame: &Intro2ContactFrame<'_>, pair: [u32; 2]) -> Option<u32> {
    let parked = frame
        .actor_tasks
        .possession
        .map(|custody| custody.state.craft);
    pair.into_iter()
        .find(|&id| parked == Some(id) || frame.entities.is_controller_less_craft(id))
}

/// `443AF0` (the controller's `+68` is the possessed body) against a body
/// without `0xC00` and returns `0x4C20C0`, which skips the other body's hook
/// when the craft is the subject and ends the walk after the response.
/// Against a body with `0xC00` it returns null: an ordinary pair.
fn passive_craft_ends_walk(other: &Entity) -> bool {
    other.capability_flags & 0xc00 == 0
}

/// A peer's dying craft (class 25) keeps `447D70`, which fails `443AF0` for
/// a copy and returns `0x4C20C0` against a body without `0xC00`.
fn peer_ending_hook(first: &Entity, second: &Entity) -> Option<u32> {
    [(first, second), (second, first)]
        .into_iter()
        .find(|(owner, opposite)| {
            owner.is_network_remote()
                && owner.capability_flags & 1 != 0
                && opposite.capability_flags & 0xc00 == 0
                && matches!(owner.current_behavior_context, RetailRuntimeValue::Known(Some(context))
                    if context.active_style().pair_contact_callback_policy()
                        == PairContactCallbackPolicy::PlayerContact)
        })
        .map(|(owner, _)| owner.id)
}

/// The D780 branches a pair with a peer's body runs. Retail calls both hooks
/// on this machine, the copy's included; those with a write the port has not
/// ported for a copy are held.
fn peer_behavior_hold(
    entity: &Entity,
    opposite: &Entity,
    local_player: bool,
) -> Result<Option<ActivePairHoldReason>, NativeCaptorPairBlock> {
    use crate::hive_impact::{hive_pair_callback_branch, HivePairCallbackBranch};
    let context = match entity.current_behavior_context {
        RetailRuntimeValue::Known(Some(context)) => context,
        RetailRuntimeValue::Known(None) => return Ok(None),
        RetailRuntimeValue::Unresolved => {
            return Ok(Some(ActivePairHoldReason::UnresolvedBehavior {
                entity_type: entity.entity_type,
            }))
        }
    };
    let ported = match context.active_style().pair_contact_callback_policy() {
        PairContactCallbackPolicy::None => true,
        // A copy's fails 443AF0; this machine's craft's is its feedback.
        PairContactCallbackPolicy::PlayerContact => entity.is_network_remote() || local_player,
        // CEF0's 10C10 returns at once on a copy; this machine's weapon runs
        // its terminal.
        PairContactCallbackPolicy::UnknownAddress(0x0040_cef0) => {
            entity.is_network_remote() || owns_native_weapon_contact(entity)
        }
        PairContactCallbackPolicy::CapturePeople => {
            opposite.capability_flags & 0xc00 == 0 || bits(opposite, DYING_STATE_BIT)? != 0
        }
        PairContactCallbackPolicy::LifterDelivery => opposite.capability_flags & 0x400 == 0,
        // 4258DD returns at once for a peer's body.
        PairContactCallbackPolicy::MainBaseConversion => {
            opposite.capability_flags & 0x800 == 0 || bits(opposite, REMOTE_OWNED_STATE_BIT)? != 0
        }
        PairContactCallbackPolicy::PowerUp => power_up_takes_nothing(opposite, None),
        PairContactCallbackPolicy::Hive => matches!(
            hive_pair_callback_branch(opposite.capability_flags),
            HivePairCallbackBranch::NoEffect
        ),
        _ => false,
    };
    Ok((!ported).then_some(ActivePairHoldReason::UnportedBehavior {
        entity_type: entity.entity_type,
        style: context.active_style().style_address(),
    }))
}

/// `447D70` on the possessed body (a body without capability bit 0): it
/// picks up (`443B50`) a body with a nonzero state word, without the dying
/// bit and with capability `0xC00`, while `18410` finds room in its hold;
/// against any other body it returns null. True for null.
fn possessed_pair_hook_is_null(
    entity: &Entity,
    opposite: &Entity,
) -> Result<bool, NativeCaptorPairBlock> {
    if entity.capability_flags & 1 != 0 {
        return Err(NativeCaptorPairBlock::Runtime("possessed body capability"));
    }
    let full = match &entity.sub_j_attachment_runtime {
        RetailRuntimeValue::Known(Some(hold)) => hold.len() >= hold.capacity(),
        RetailRuntimeValue::Known(None) => true,
        RetailRuntimeValue::Unresolved => {
            return Err(NativeCaptorPairBlock::Runtime("possessed body hold"))
        }
    };
    Ok(opposite.capability_flags & 0xc00 == 0
        || bits(opposite, DYING_STATE_BIT)? != 0
        || opposite.collision.state_flags_at_0x08.masked(u32::MAX) == RetailRuntimeValue::Known(0)
        || full)
}

/// Preflight of an unlisted pair, before any sound, callback or body write.
///
/// The general visit is the listed lanes' own: sounds, both D780 behaviours,
/// both A900 chains, then 12760 and the collision damage. It runs only when
/// both behaviours take a branch that writes nothing for this opposite body,
/// 12760 moves no body without a native owner, and every live task belongs
/// to a completed native owner. Anything else holds the pair, unwritten.
fn general_pair_hold(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    candidate_id: u32,
    contact: ActivePairContact,
) -> Result<Option<ActivePairHoldReason>, NativeCaptorPairBlock> {
    let player = frame.entities.player().map(|player| player.id);
    let peer = bits(actor(frame.entities, id)?, REMOTE_OWNED_STATE_BIT)? != 0
        || bits(actor(frame.entities, candidate_id)?, REMOTE_OWNED_STATE_BIT)? != 0;
    let parked = passive_craft(frame, [id, candidate_id]);
    for (owner, opposite) in [(id, candidate_id), (candidate_id, id)] {
        let entity = actor(frame.entities, owner)?;
        let opposite = actor(frame.entities, opposite)?;
        if peer {
            // Possession against a peer's body is not ported.
            if frame
                .actor_tasks
                .possession
                .is_some_and(|custody| [custody.state.craft, custody.state.body].contains(&owner))
            {
                return Ok(Some(ActivePairHoldReason::RemoteBody {
                    entity_type: opposite.entity_type,
                }));
            }
            if let Some(reason) = peer_behavior_hold(entity, opposite, player == Some(owner))? {
                return Ok(Some(reason));
            }
            continue;
        }
        // The possessed body's FUN_00447D70 is owned whole.
        if frame
            .actor_tasks
            .possession
            .is_some_and(|custody| custody.state.body == owner)
        {
            continue;
        }
        // The parked craft's own hook writes nothing; see
        // [`passive_craft_ends_walk`].
        if let Some(craft) = parked {
            if owner == craft {
                continue;
            }
            // Only a subject craft's 0x4C20C0 skips the other hook; a
            // candidate craft's comes after the subject's own.
            if opposite.id == craft && craft == id && passive_craft_ends_walk(entity) {
                continue;
            }
        }
        if let Some(reason) = general_behavior_hold(entity, opposite, parked)? {
            return Ok(Some(reason));
        }
    }
    // A Power-Up's A300 or a possessed body's pickup cancels 12760, so no
    // body moves.
    let possessed_body = frame
        .actor_tasks
        .possession
        .map(|custody| custody.state.body);
    let suppressed = [(id, candidate_id), (candidate_id, id)]
        .into_iter()
        .map(|(owner, opposite)| {
            let entity = actor(frame.entities, owner)?;
            let opposite = actor(frame.entities, opposite)?;
            Ok(power_up_cancels_response(entity, opposite, parked)
                || (possessed_body == Some(owner)
                    && !possessed_pair_hook_is_null(entity, opposite)?))
        })
        .collect::<Result<Vec<_>, NativeCaptorPairBlock>>()?
        .contains(&true);
    let plan = match plan_active_pair_response_and_damage_cap(
        active_pair_body_from_entity(actor(frame.entities, id)?, frame.resources),
        active_pair_body_from_entity(actor(frame.entities, candidate_id)?, frame.resources),
        contact,
    ) {
        Ok(plan) => plan,
        Err(error) => return Ok(Some(ActivePairHoldReason::Geometry(error))),
    };
    // 14D30's damage reaches a turret only through its audited styles.
    if !suppressed && plan.capped_pair_damage_raw != 0 {
        for target in [id, candidate_id] {
            let entity = actor(frame.entities, target)?;
            if peer {
                // Only the copy takes damage; 15040's modifier on a copy
                // (types 73, 109 and 110) is not ported.
                if entity.is_network_remote()
                    && entity.collision.pair_callbacks.damage_modifier_address
                        != RetailRuntimeValue::Known(None)
                {
                    return Ok(Some(ActivePairHoldReason::UnportedDamage {
                        entity_type: entity.entity_type,
                        style: style_address(entity)?,
                    }));
                }
            } else if crate::intro2_gun_turret::is_native_ordinary_gun_turret(entity)
                && turret_pair_damage_block(frame.entities, target)?.is_some()
            {
                return Ok(Some(ActivePairHoldReason::UnportedDamage {
                    entity_type: entity.entity_type,
                    style: style_address(entity)?,
                }));
            }
        }
    }
    let possessed = frame
        .actor_tasks
        .possession
        .map(|custody| custody.state.body);
    for body in [&plan.subject, &plan.candidate] {
        let current = actor(frame.entities, body.id)?;
        if !suppressed
            && (current.position_raw() != body.position_raw
                || current.velocity_raw() != body.velocity_raw)
            && !general_body_custody(current)
            && !owned_materialiser(frame.entities, current.id)
            // Killed earlier in the walk (a meteor by an earlier pair's hit):
            // 11AD0 has no dying test, so 12760 still moves the corpse.
            && !is_cleared_corpse(current)?
            && Some(current.id) != possessed
            && passive_craft(frame, [current.id, current.id]).is_none()
            // A copy needs no owner; a peer pair lends the craft, and so
            // does a pair with a craft the controller left.
            && !current.is_network_remote()
            && !((peer || parked.is_some()) && Some(current.id) == player)
        {
            return Ok(Some(ActivePairHoldReason::NoBodyOwner {
                entity_type: current.entity_type,
            }));
        }
    }
    for owner in [id, candidate_id] {
        let entity = actor(frame.entities, owner)?;
        let entity_type = entity.entity_type;
        // An owned body lends its completed owner; any other body's tasks
        // must all keep a null contact hook, which A900 skips. The Main Base's
        // null-hook Primary still needs its completed owner, as in A900.
        if ActorTaskSlot::IN_RETAIL_TICK_ORDER.into_iter().any(|slot| {
            peer && crate::shared_fish::shark_contact::owns_shark_hook(frame, owner, slot)
        }) {
            return Ok(Some(ActivePairHoldReason::NoTaskOwner { entity_type }));
        }
        let entity = actor(frame.entities, owner)?;
        let owned = if entity.is_network_remote() {
            ActorTaskSlot::IN_RETAIL_TICK_ORDER.into_iter().all(|slot| {
                crate::native_actor_descriptor_contact::peer_slot_contact_ported(
                    frame.entities,
                    owner,
                    slot,
                )
            })
        } else if !is_cleared_corpse(entity)?
            && (general_body_custody(entity)
                || crate::main_base_runtime::main_base_manager_allocation_authenticates(
                    frame.entities,
                    owner,
                ))
        {
            crate::native_actor_descriptor_contact::completed_contact_owner(
                frame.entities,
                frame.actor_tasks,
                owner,
            )
        } else {
            ActorTaskSlot::IN_RETAIL_TICK_ORDER.into_iter().all(|slot| {
                crate::native_actor_descriptor_contact::slot_contact_needs_no_owner(entity, slot)
            })
        };
        if !owned {
            return Ok(Some(ActivePairHoldReason::NoTaskOwner { entity_type }));
        }
    }
    Ok(None)
}

fn power_up_cancels_response(entity: &Entity, opposite: &Entity, parked: Option<u32>) -> bool {
    matches!(entity.current_behavior_context, RetailRuntimeValue::Known(Some(context))
        if context.active_style().pair_contact_callback_policy() == PairContactCallbackPolicy::PowerUp)
        && power_up_takes_nothing(opposite, parked)
}

/// `425AF0` writes nothing and returns its A300 for a body without capability
/// bit 0; for a craft whose style has no pickup, since Type46's `40DB20` calls
/// the style's `+30`; and where the pickup (`445A90`) fails `443AF0`: a peer's
/// craft, and the `parked` craft of a possession. An unresolved style is not
/// claimed, so the pair holds.
fn power_up_takes_nothing(opposite: &Entity, parked: Option<u32>) -> bool {
    opposite.capability_flags & 1 == 0
        || opposite.is_network_remote()
        || parked == Some(opposite.id)
        || (opposite.entity_type == crate::intro2_flyers_live::TYPE46_ENTITY_TYPE
            && match opposite.current_behavior_context {
                RetailRuntimeValue::Known(Some(context)) => {
                    !style_has_pickup(context.active_style().style_address())
                }
                RetailRuntimeValue::Known(None) => true,
                RetailRuntimeValue::Unresolved => false,
            })
}

/// Only the six player styles, Passive Player `4CD8F8` and Player Control's
/// frames 0..4 (`4CD940`..`4CDA60`, `0x48` apart), hold `445A90` at `+30`;
/// every other style's is null, the attract craft's Move styles and the
/// Dying bounce included.
fn style_has_pickup(style: u32) -> bool {
    (0x004c_d8f8..=0x004c_da60).contains(&style) && (style - 0x004c_d8f8) % 0x48 == 0
}

/// The D780 branches of [`behavior`] the general visit admits: those that
/// write nothing for this opposite body, and the few it ports.
fn general_behavior_hold(
    entity: &Entity,
    opposite: &Entity,
    parked: Option<u32>,
) -> Result<Option<ActivePairHoldReason>, NativeCaptorPairBlock> {
    use crate::hive_impact::{hive_pair_callback_branch, HivePairCallbackBranch};
    let context = match entity.current_behavior_context {
        RetailRuntimeValue::Known(Some(context)) => context,
        RetailRuntimeValue::Known(None) => return Ok(None),
        RetailRuntimeValue::Unresolved => {
            return Ok(Some(ActivePairHoldReason::UnresolvedBehavior {
                entity_type: entity.entity_type,
            }))
        }
    };
    let null = match context.active_style().pair_contact_callback_policy() {
        PairContactCallbackPolicy::None => true,
        PairContactCallbackPolicy::CapturePeople => {
            opposite.capability_flags & 0xc00 == 0
                || bits(opposite, DYING_STATE_BIT)? != 0
                || opposite.collision.state_flags_at_0x08.masked(u32::MAX)
                    == RetailRuntimeValue::Known(0)
                // Type94's row has no Sub-J: 18410 reports it full, so C910
                // kills a native-owned person ([`behavior`]'s absent-J branch).
                || (entity.entity_type == 94
                    && entity.intro2_type94_runtime.is_some()
                    && context.active_style().style_address() == 0x004c_8038
                    && entity.sub_j_attachment_runtime == RetailRuntimeValue::Known(None)
                    && requires_body_custody(opposite))
        }
        // 425850's intake and 4258A0's conversion run in [`behavior`].
        PairContactCallbackPolicy::LifterDelivery
        | PairContactCallbackPolicy::MainBaseConversion => true,
        // The consuming branch stages a native-owned body's deferred destroy.
        PairContactCallbackPolicy::Hive => {
            match hive_pair_callback_branch(opposite.capability_flags) {
                HivePairCallbackBranch::NoEffect => true,
                HivePairCallbackBranch::Consume => requires_body_custody(opposite),
                HivePairCallbackBranch::Impact => false,
            }
        }
        // 40CAF0, the Remote Beamer's, reads only a person.
        PairContactCallbackPolicy::UnknownAddress(0x0040_caf0) => {
            opposite.capability_flags & 0xc00 == 0
        }
        // 425AF0's A300: a RET, then no 12760.
        PairContactCallbackPolicy::PowerUp => power_up_takes_nothing(opposite, parked),
        // Phase 4's wreck: 447D70 writes nothing ([`behavior`]).
        PairContactCallbackPolicy::PlayerContact => entity.is_attract_craft(),
        // 40CF00 (both Mobbing styles) hits only a capability-bit0 body; the
        // attract craft takes it through its own 15040 ([`behavior`]).
        PairContactCallbackPolicy::UnknownAddress(0x0040_cf00) => {
            crate::intro2_type10::mobbing::is_type29(entity)
                && (opposite.capability_flags & 1 == 0 || opposite.is_attract_craft())
        }
        // 40C800: another ball takes the A300; any other body its checked
        // hit, which needs that body's native owner (a Hive has its death, a
        // boulder its own; a Power-Up outlives it).
        PairContactCallbackPolicy::UnknownAddress(0x0040_c800) => {
            is_native_defender_ball(entity)
                && (matches!(
                    opposite.entity_type,
                    DEFENDER_BALL
                        | crate::hive_controller::HIVE_ENTITY_TYPE
                        | crate::main_base_type61_abort::LEVEL_ONE_TYPE61_ENTITY_TYPE
                ) || general_body_custody(opposite))
        }
        // 40C730, a resting boulder's +18: C6B0 wakes it under its owner,
        // whatever the opposite body.
        PairContactCallbackPolicy::UnknownAddress(0x0040_c730) => {
            crate::rolling_boulder::rolling_boulder_allocation_authenticates(entity)
        }
        _ => false,
    };
    Ok((!null).then_some(ActivePairHoldReason::UnportedBehavior {
        entity_type: entity.entity_type,
        style: context.active_style().style_address(),
    }))
}

pub(crate) fn style_address(entity: &Entity) -> Result<u32, NativeCaptorPairBlock> {
    match entity.current_behavior_context {
        RetailRuntimeValue::Known(Some(context)) => Ok(context.active_style().style_address()),
        RetailRuntimeValue::Known(None) => Ok(0),
        _ => Err(NativeCaptorPairBlock::UnresolvedBehavior {
            entity_id: entity.id,
            entity_type: entity.entity_type,
        }),
    }
}

fn contact_sounds(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    candidate: u32,
    committed: &mut bool,
    stages: &mut Vec<NativeCaptorPairStage>,
) -> Result<(), NativeCaptorPairBlock> {
    let entity = actor(frame.entities, id)?;
    let row = frame
        .resources
        .global_entity_type(entity.entity_type as usize)
        .ok_or(NativeCaptorPairBlock::Runtime("pair sound metadata"))?;
    let position = entity.position_raw();
    let target_flags = actor(frame.entities, candidate)?.capability_flags;
    for (offset, mask) in [(0x8e, 4), (0x8c, 8)] {
        let sound = u16::from_le_bytes([row.raw_header[offset], row.raw_header[offset + 1]]);
        if sound != 0 && target_flags & mask != 0 {
            frame
                .world_fx
                .queue_fixed_positional_sound_raw(sound, position);
            *committed = true;
            stages.push(NativeCaptorPairStage::Sound(sound));
        }
    }
    Ok(())
}

fn behavior(
    frame: &mut Intro2ContactFrame<'_>,
    owner: u32,
    opposite: u32,
    feedback: CaptureFeedbackPolicy,
    playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<NativeCaptorPairBehaviorResult, NativeCaptorPairBlock> {
    let entity = actor(frame.entities, owner)?;
    // A copy's admitted hooks ([`peer_behavior_hold`]) write nothing here.
    if entity.is_network_remote() {
        return Ok(NativeCaptorPairBehaviorResult::Null);
    }
    // Passive Player's `447D70` while a body is possessed writes nothing and
    // gives no feedback ([`passive_craft_ends_walk`]).
    if passive_craft(frame, [owner, owner]).is_some() {
        return Ok(NativeCaptorPairBehaviorResult::Null);
    }
    // Phase 4's wreck: 447D70 returns null against a 0xC00 body; otherwise
    // the controller lookup passes and the pad feedback is a PC no-op.
    if entity.is_attract_craft()
        && matches!(entity.current_behavior_context, RetailRuntimeValue::Known(Some(context))
            if context.active_style().pair_contact_callback_policy()
                == PairContactCallbackPolicy::PlayerContact)
    {
        return Ok(NativeCaptorPairBehaviorResult::Null);
    }
    if frame
        .entities
        .player()
        .is_some_and(|player| player.id == owner)
        && (actor(frame.entities, opposite)?.is_network_remote()
            || owns_native_weapon_contact(actor(frame.entities, opposite)?)
            || is_native_shark_player_pair(
                frame.entities,
                entity,
                actor(frame.entities, opposite)?,
            )
            || is_native_type29_player_pair(
                frame.entities,
                entity,
                actor(frame.entities, opposite)?,
            )
            || is_native_player_walk_pair(frame.entities, entity, actor(frame.entities, opposite)?)
            || crate::player_active_contact::uses_dedicated_power_up_transaction(actor(
                frame.entities,
                opposite,
            )?))
    {
        // 447D70: the actual local controller bound to this player satisfies
        // 43AF0. A body without capability c00 leaves the two bodies'
        //relative-speed feedback; a c00 body returns null with none. It neither
        //changes body/task state nor returns an A300 suppression.
        let body = actor(frame.entities, opposite)?;
        if playing_player.is_none() || entity.capability_flags & 1 == 0 {
            return Err(NativeCaptorPairBlock::Runtime(
                "local player weapon pair controller",
            ));
        }
        if body.capability_flags & 0xc00 == 0 {
            if let Some(strength_raw) = crate::pad_vibration::pair_contact_strength(
                entity.velocity_raw(),
                body.velocity_raw(),
            ) {
                crate::pad_vibration::submit(strength_raw);
            }
        }
        return Ok(NativeCaptorPairBehaviorResult::Null);
    }
    if frame
        .actor_tasks
        .possession
        .is_some_and(|custody| custody.state.body == owner)
    {
        if possessed_pair_hook_is_null(entity, actor(frame.entities, opposite)?)? {
            return Ok(NativeCaptorPairBehaviorResult::Null);
        }
        // 443B50, then 4C20D0: the A300 that cancels 12760.
        let result = capture::pick_up_child(
            frame.entities,
            owner,
            opposite,
            &mut capture::CaptureContext {
                resources: Some(&*frame.resources),
                tasks: frame.actor_tasks,
                world_fx: frame.world_fx,
                notifications: frame.notifications,
                retail_tick: frame.retail_tick,
                result_screen:
                    crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
                hive_dying: Default::default(),
            },
        );
        if let Err(error) = result {
            *committed |= error.committed_prefix;
            return Err(NativeCaptorPairBlock::Capture(error));
        }
        *committed = true;
        return Ok(NativeCaptorPairBehaviorResult::CaptureAcceptedA300);
    }
    let context = match entity.current_behavior_context {
        RetailRuntimeValue::Known(Some(context)) => context,
        RetailRuntimeValue::Known(None) => return Ok(NativeCaptorPairBehaviorResult::Null),
        RetailRuntimeValue::Unresolved => {
            return Err(NativeCaptorPairBlock::UnresolvedBehavior {
                entity_id: entity.id,
                entity_type: entity.entity_type,
            })
        }
    };
    let style = context.active_style().style_address();
    match context.active_style().pair_contact_callback_policy() {
        PairContactCallbackPolicy::None => Ok(NativeCaptorPairBehaviorResult::Null),
        // 40CAF0 beams a body with live capability 0xC00 to its receiver.
        PairContactCallbackPolicy::UnknownAddress(0x0040_caf0)
            if entity.entity_type == crate::main_base_type54_abort::TYPE74_ENTITY_TYPE
                && frame.entities.native_class0_construction_present(owner) =>
        {
            if actor(frame.entities, opposite)?.capability_flags & 0xc00 == 0 {
                return Ok(NativeCaptorPairBehaviorResult::Null);
            }
            let terrain = frame
                .resources
                .level_terrain()
                .ok_or(NativeCaptorPairBlock::Runtime("remote beam terrain"))?;
            let beam = frame.entities.beam_person_to_receiver(
                owner,
                opposite,
                crate::entity::RemoteBeamFrame {
                    scheduler: frame.actor_tasks,
                    world_fx: frame.world_fx,
                    notifications: frame.notifications,
                    retail_tick: frame.retail_tick,
                    terrain,
                },
            );
            match beam {
                Ok(None) => Ok(NativeCaptorPairBehaviorResult::Null),
                Ok(Some(materialiser)) => {
                    *committed = true;
                    Ok(NativeCaptorPairBehaviorResult::RemoteBeamA300 { materialiser })
                }
                Err(reason) => {
                    *committed = true;
                    Err(NativeCaptorPairBlock::RemoteBeam {
                        beamer: owner,
                        person: opposite,
                        reason,
                    })
                }
            }
        }
        PairContactCallbackPolicy::UnknownAddress(0x0040_cef0)
            if owns_native_weapon_contact(entity) =>
        {
            if !entity
                .native_entity_weapon_runtime
                .is_some_and(|runtime| runtime.kind.is_living_style(style))
                    || !crate::native_actor_descriptor_contact::native_weapon_contact_owner_authenticates(
                        frame.entities, frame.actor_tasks, owner)
                {
                    return Err(NativeCaptorPairBlock::BodyCustody { entity_id: owner });
                }
            *committed = true;
            run_weapon_pair_terminal(frame, owner, playing_player)?;
            //CEF0 always discards 10C10's result and returns null. The
            //opposing D780 call, both current A900 chains and 12760 remain.
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        // C910 rejects a non-person before reading any captor state. Other
        // actor profiles using Class9 share this no-op against the captor.
        PairContactCallbackPolicy::CapturePeople
            if actor(frame.entities, opposite)?.capability_flags & 0xc00 == 0
                || bits(actor(frame.entities, opposite)?, DYING_STATE_BIT)? != 0
                || actor(frame.entities, opposite)?
                    .collision
                    .state_flags_at_0x08
                    .masked(u32::MAX)
                    == RetailRuntimeValue::Known(0) =>
        {
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        PairContactCallbackPolicy::CapturePeople
            if matches!(entity.entity_type, 40 | 12 | 127 | 94) =>
        {
            let custody = if entity.entity_type == 40 {
                crate::native_type40::manager_allocation_authenticates(frame.entities, owner)
                    && crate::native_type40::Type40Owner::adopt(frame.entities, owner).is_ok()
            } else if entity.entity_type == 94 {
                // Type94's row has no Sub-J descriptor either.
                crate::intro2_type94::type94_manager_allocation_authenticates(frame.entities, owner)
                    && crate::intro2_type94::Intro2Type94Owner::adopt(frame.entities, owner).is_ok()
            } else {
                crate::native_type12::manager_allocation_authenticates(frame.entities, owner)
                    && crate::native_type12::Type12FamilyOwner::adopt(frame.entities, owner).is_ok()
            };
            if !custody
                || style != 0x4c8038
                || entity.sub_j_attachment_runtime != RetailRuntimeValue::Known(None)
            {
                return Err(NativeCaptorPairBlock::BodyCustody { entity_id: owner });
            }
            // 418410 (FUN_00418410, the Sub-J full test) returns full for the
            // genuine null J. C910 invokes the
            // contact person's10C10 and discards it at 40CAC5: no attachment,
            // transport task or A300 return. Opposing behavior/components and
            // the 12760 physical suffix still execute after this null result.
            let result = capture::kill_capture_contact(
                frame.entities,
                opposite,
                &mut capture::CaptureContext {
                    resources: Some(&*frame.resources),
                    tasks: frame.actor_tasks,
                    world_fx: frame.world_fx,
                    notifications: frame.notifications,
                    retail_tick: frame.retail_tick,
                    result_screen:
                        crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
                    hive_dying: Default::default(),
                },
            );
            if let Err(error) = result {
                *committed |= error.committed_prefix;
                return Err(NativeCaptorPairBlock::Capture(error));
            }
            *committed = true;
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        PairContactCallbackPolicy::CapturePeople
            if matches!(entity.entity_type, 17 | 122 | 18 | 28 | 16 | 128 | 53) =>
        {
            let RetailRuntimeValue::Known(Some(rows)) = &entity.sub_j_attachment_runtime else {
                return Err(NativeCaptorPairBlock::Runtime("capture capacity"));
            };
            let full = rows.len() >= rows.capacity();
            let result = {
                let mut context = capture::CaptureContext {
                    resources: Some(&*frame.resources),
                    tasks: frame.actor_tasks,
                    world_fx: frame.world_fx,
                    notifications: frame.notifications,
                    retail_tick: frame.retail_tick,
                    result_screen:
                        crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
                    hive_dying: Default::default(),
                };
                if full {
                    capture::kill_capture_contact(frame.entities, opposite, &mut context)
                } else {
                    capture::attach_capture_child(frame.entities, owner, opposite, &mut context)
                }
            };
            if let Err(error) = result {
                *committed |= error.committed_prefix;
                return Err(NativeCaptorPairBlock::Capture(error));
            }
            *committed = true;
            if full {
                return Ok(NativeCaptorPairBehaviorResult::Null);
            }
            if feedback == CaptureFeedbackPolicy::Gameplay
                && bits(actor(frame.entities, owner)?, 0x0400_0000)? != 0
            {
                frame
                    .notifications
                    .queue_spider_capture(frame.retail_tick as i32);
            }
            finish_capture_selection(frame, owner)?;
            Ok(NativeCaptorPairBehaviorResult::CaptureAcceptedA300)
        }
        // Mobbing's approach and dive: 40CF00 hits a capability-bit0 body
        // (the player) with a checked {1, 6000} of this row's kind, then
        // returns zero. Any other body is untouched.
        PairContactCallbackPolicy::UnknownAddress(0x0040_cf00)
            if crate::intro2_type10::mobbing::is_type29(entity) =>
        {
            let target = actor(frame.entities, opposite)?;
            if target.capability_flags & 1 == 0 {
                return Ok(NativeCaptorPairBehaviorResult::Null);
            }
            let delivery = crate::damage::DamageDeliveryRecord {
                packet: crate::intro2_type10::mobbing::pair_hit_packet(),
                source_entity_type_raw: 29,
                owner_handle: owner,
            };
            *committed = true;
            if frame.entities.player().map(|player| player.id) == Some(opposite) {
                apply_native_pair_checked_damage(
                    frame,
                    opposite,
                    delivery,
                    playing_player,
                    committed,
                )?;
            } else if target.is_attract_craft() {
                // 40CF00 has no player test: the attract craft takes the
                // same checked hit, through its own 15040.
                apply_pair_checked_damage(frame, opposite, delivery, playing_player, committed)?;
            } else {
                return Err(NativeCaptorPairBlock::Runtime(
                    "Mobbing hit on a non-player",
                ));
            }
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        PairContactCallbackPolicy::UnknownAddress(0x0040_cd50) if entity.entity_type == 30 => {
            if style != 0x004c7930
                || entity.capability_flags != 8
                || !crate::native_type30::manager_allocation_authenticates(frame.entities, owner)
                || crate::native_type30::Type30FamilyOwner::adopt(frame.entities, owner).is_err()
            {
                return Err(NativeCaptorPairBlock::BodyCustody { entity_id: owner });
            }
            //CD50 forwards selector1 to CD70. The callback reads its owner's
            //capabilities, not the opposite actor's: native Type30 has neither
            //C00 nor 1000, so both branches reach CE62's zero return. No task,
            //component, body or process-RNG mutation precedes that return.
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        PairContactCallbackPolicy::UnknownAddress(0x0040_d0b0)
            if matches!(entity.entity_type, 17 | 122 | 18 | 28 | 16 | 128 | 53) =>
        {
            let result = capture::execute_capture_delivery(
                frame.entities,
                owner,
                opposite,
                &mut capture::CaptureContext {
                    resources: Some(&*frame.resources),
                    tasks: frame.actor_tasks,
                    world_fx: frame.world_fx,
                    notifications: frame.notifications,
                    retail_tick: frame.retail_tick,
                    result_screen:
                        crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
                    hive_dying: Default::default(),
                },
            );
            match result {
                Ok(result) => {
                    *committed = true; // 235D0 is before D0B0's target lookup/filter.
                    if let Some(owner) = result.common_dying_owner {
                        frame.actor_tasks.register_intro2_common_dying(owner);
                    } else {
                        adopt_captor(frame, owner)?;
                    }
                    Ok(NativeCaptorPairBehaviorResult::Null)
                }
                Err(error) => {
                    *committed |= error.committed_prefix;
                    Err(NativeCaptorPairBlock::Capture(error))
                }
            }
        }
        // 259F0 reads the opposing capability words before any hive-owned state.
        // Its consuming operation 33/deferred-destroy branch stays explicit;
        // it must never fall through to 1CE10 when both masks match.
        PairContactCallbackPolicy::Hive => {
            use crate::hive_impact::{hive_pair_callback_branch, HivePairCallbackBranch};
            let counterpart = actor(frame.entities, opposite)?;
            match hive_pair_callback_branch(counterpart.capability_flags) {
                HivePairCallbackBranch::NoEffect => Ok(NativeCaptorPairBehaviorResult::Null),
                // Operation 0x33 and 410B70, then null: the visit goes on.
                HivePairCallbackBranch::Consume => {
                    if bits(entity, REMOTE_OWNED_STATE_BIT)? != 0
                        || !requires_body_custody(counterpart)
                        || !frame
                            .actor_tasks
                            .prepare_native_actor_mutation(frame.entities, opposite)
                    {
                        return Err(NativeCaptorPairBlock::UnsupportedBehavior {
                            entity_id: owner,
                            style,
                        });
                    }
                    let position_raw = frame
                        .entities
                        .consume_live_hive_pair_body(owner, opposite)
                        .map_err(NativeCaptorPairBlock::HiveImpact)?;
                    *committed = true;
                    frame.world_fx.queue_cargo_transfer_particle(
                        crate::entity::raw_position_world(position_raw),
                        Some(owner),
                    );
                    Ok(NativeCaptorPairBehaviorResult::Null)
                }
                HivePairCallbackBranch::Impact => {
                    if !general_body_custody(counterpart) {
                        return Err(NativeCaptorPairBlock::UnsupportedHiveImpactCounterpart {
                            entity_id: opposite,
                            entity_type: counterpart.entity_type,
                        });
                    }
                    let outcome = frame
                        .entities
                        .apply_live_hive_pair_impact(owner, opposite)
                        .map_err(NativeCaptorPairBlock::HiveImpact)?;
                    *committed |= outcome.is_some_and(|impact| impact.forced_death);
                    Ok(NativeCaptorPairBehaviorResult::Null)
                }
            }
        }
        // 425850/4258A0 reject these capability words before reading the
        // destination's resource, relation or factory task state.
        PairContactCallbackPolicy::LifterDelivery
            if actor(frame.entities, opposite)?.capability_flags & 0x400 == 0 =>
        {
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        PairContactCallbackPolicy::MainBaseConversion
            if actor(frame.entities, opposite)?.capability_flags & 0x800 == 0 =>
        {
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        // 425850 -> 418D30: a worker the factory takes (its event, staffing
        // and deferred destroy) returns `0x4BEAA0`'s A300; a refused one
        // (a full or dying factory, a dying worker) returns null.
        PairContactCallbackPolicy::LifterDelivery => {
            let delivered = frame
                .actor_tasks
                .deliver_factory_pair_in_walk(
                    frame.entities,
                    frame.world_fx,
                    frame.notifications,
                    owner,
                    opposite,
                    frame.retail_tick,
                )
                .map_err(NativeCaptorPairBlock::Delivery)?;
            *committed |= delivered;
            Ok(if delivered {
                NativeCaptorPairBehaviorResult::FactoryDeliveryA300
            } else {
                NativeCaptorPairBehaviorResult::Null
            })
        }
        // 4258A0: event 1, the body's deferred destroy and the world style's
        // replacement at its place (`+60` the Base), then null: the pair's
        // components and response go on.
        PairContactCallbackPolicy::MainBaseConversion => {
            let converted =
                crate::main_base_conversion_live::convert_in_pair_walk(frame, owner, opposite)
                    .map_err(|error| NativeCaptorPairBlock::Delivery(format!("{error:?}")))?;
            *committed |= converted.is_some();
            Ok(
                converted.map_or(NativeCaptorPairBehaviorResult::Null, |replacement| {
                    NativeCaptorPairBehaviorResult::Converted { replacement }
                }),
            )
        }
        PairContactCallbackPolicy::PowerUp
            if power_up_takes_nothing(
                actor(frame.entities, opposite)?,
                passive_craft(frame, [opposite, opposite]),
            ) =>
        {
            Ok(NativeCaptorPairBehaviorResult::PowerUpUnsupportedRecipientA300)
        }
        // 40C800: another Type63 returns 4BE320's A300; any other body takes
        // a checked {1, 40000} attributed to the ball, then it returns zero.
        PairContactCallbackPolicy::UnknownAddress(0x0040_c800)
            if is_native_defender_ball(entity) =>
        {
            if actor(frame.entities, opposite)?.entity_type == DEFENDER_BALL {
                return Ok(NativeCaptorPairBehaviorResult::DefenderBallPairA300);
            }
            *committed = true;
            apply_pair_checked_damage(
                frame,
                opposite,
                crate::damage::DamageDeliveryRecord {
                    packet: crate::damage::DamagePacket {
                        channels: [1, 0],
                        amounts_raw: [40_000, 0],
                    },
                    source_entity_type_raw: DEFENDER_BALL,
                    owner_handle: owner,
                },
                playing_player,
                committed,
            )?;
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        // 40C730 -> C6B0(0): reinstall rolling style0 and its Primary under
        // the boulder's completed owner, then return null. The opposite body
        // is never read.
        PairContactCallbackPolicy::UnknownAddress(0x0040_c730)
            if crate::rolling_boulder::rolling_boulder_manager_allocation_authenticates(
                frame.entities,
                owner,
            ) =>
        {
            if !frame
                .actor_tasks
                .prepare_native_actor_mutation(frame.entities, owner)
            {
                return Err(NativeCaptorPairBlock::BodyCustody { entity_id: owner });
            }
            let woken = crate::rolling_boulder::wake_resting_boulder(
                frame.entities.entity_mut(owner).unwrap(),
            )
            .map_err(|_| NativeCaptorPairBlock::Runtime("rolling boulder pair wake"))?;
            if woken {
                *committed = true;
                let replaced =
                    crate::rolling_boulder::RollingBoulderOwner::adopt(frame.entities, owner)
                        .map_err(|_| NativeCaptorPairBlock::Runtime("rolling boulder owner"))?;
                frame.actor_tasks.register_rolling_boulder(replaced);
            }
            Ok(NativeCaptorPairBehaviorResult::Null)
        }
        _ => Err(NativeCaptorPairBlock::UnsupportedBehavior {
            entity_id: owner,
            style,
        }),
    }
}

fn finish_capture_selection(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
) -> Result<(), NativeCaptorPairBlock> {
    let entity = frame
        .entities
        .entity_mut(id)
        .ok_or(NativeCaptorPairBlock::Runtime("capture allocation"))?;
    let RetailRuntimeValue::Known(mut axis) = entity.actor_common_axis_descriptor else {
        return Err(NativeCaptorPairBlock::Runtime("capture destination axis"));
    };
    axis.raw_word_at_0x04 = 0x10;
    entity.actor_common_axis_descriptor = RetailRuntimeValue::Known(axis);
    let mut owner = fresh_type17_candidate_ref(entity);
    owner.attached_entity_handle = entity.collision.recent_relation_id_at_0x60;
    let candidates = frame
        .entities
        .retail_live_order_ids()
        .map(|candidate| {
            fresh_type17_candidate_ref(
                actor(frame.entities, candidate).expect("live order allocation"),
            )
        })
        .collect::<Vec<_>>();
    let selected = select_guard_location_candidate(GuardLocationCandidateRequest {
        owner,
        candidates_in_intrusive_order: &candidates,
        search_context: GuardLocationSearchContext::new(
            GuardLocationCandidateRange::from_raw(axis.strict_axis_limit_raw),
            GuardLocationCandidateFilter::from_raw(axis.raw_word_at_0x04),
        ),
    })
    .map_err(|_| NativeCaptorPairBlock::Runtime("capture destination query"))?;
    let (variant, target) = match selected {
        GuardLocationCandidateSelection::Selected(destination) => (
            2,
            carry_tasks::CaptureTargetWrite::Set(Some(destination.id)),
        ),
        GuardLocationCandidateSelection::TaggedNoCandidate { .. } => {
            (3, carry_tasks::CaptureTargetWrite::Preserve)
        }
    };
    carry_tasks::publish_style(frame.entities, id, variant, target, frame.world_fx)
        .map_err(NativeCaptorPairBlock::CaptureTask)?;
    // The behavior callback has completed its replacement before the same
    // pair's A900 walk reaches the new task. Transfer custody at this boundary.
    adopt_captor(frame, id)?;
    Ok(())
}

fn adopt_captor(frame: &mut Intro2ContactFrame<'_>, id: u32) -> Result<(), NativeCaptorPairBlock> {
    match NativeCaptorProfile::authenticate(frame.entities, id)
        .map_err(NativeCaptorPairBlock::Capture)?
    {
        NativeCaptorProfile::Type17 => {
            let owner = Intro2Type17Owner::adopt(frame.entities, id)
                .map_err(NativeCaptorPairBlock::Task)?;
            frame.actor_tasks.register_intro2_type17(owner);
        }
        NativeCaptorProfile::Type53 => {
            let owner = crate::intro2_type53::Intro2Type53Owner::adopt(frame.entities, id)
                .map_err(NativeCaptorPairBlock::GroundTask)?;
            frame.actor_tasks.register_intro2_type53(owner);
        }
        NativeCaptorProfile::Type122 => {
            let owner = crate::native_type122::Type122Owner::adopt(frame.entities, id)
                .map_err(NativeCaptorPairBlock::GroundTask)?;
            frame.actor_tasks.register_type122(owner);
        }
        NativeCaptorProfile::Type18 => {
            let owner = crate::native_type18::Type18Owner::adopt(frame.entities, id)
                .map_err(NativeCaptorPairBlock::GroundTask)?;
            frame.actor_tasks.register_type18(owner);
        }
        NativeCaptorProfile::Type28 => {
            let owner = crate::native_type28::Type28Owner::adopt(frame.entities, id)
                .map_err(NativeCaptorPairBlock::GroundTask)?;
            frame.actor_tasks.register_type28(owner);
        }
        NativeCaptorProfile::Type16 | NativeCaptorProfile::Type128 => {
            let owner = crate::intro2_type16::Intro2Type16Owner::adopt(frame.entities, id)
                .map_err(NativeCaptorPairBlock::Type16Task)?;
            frame.actor_tasks.register_intro2_type16(owner);
        }
    }
    Ok(())
}

fn component(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    opposite: u32,
    slot: ActorTaskSlot,
    committed: &mut bool,
) -> Result<NativeCaptorPairComponentResult, NativeCaptorPairBlock> {
    let result = crate::native_actor_descriptor_contact::resolve_native_actor_descriptor_contact(
        frame, id, opposite, slot,
    )
    .map_err(|error| {
        *committed |= error.committed_prefix;
        NativeCaptorPairBlock::Component(error)
    })?;
    *committed |= matches!(result, NativeCaptorPairComponentResult::Applied { .. });
    Ok(result)
}
fn physical(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    candidate: u32,
    contact: ActivePairContact,
    mut playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
    stages: &mut Vec<NativeCaptorPairStage>,
) -> Result<(), NativeCaptorPairBlock> {
    let weapon_pair = [id, candidate]
        .into_iter()
        .any(|id| actor(frame.entities, id).is_ok_and(owns_native_weapon_contact));
    let peer = [id, candidate]
        .into_iter()
        .any(|id| actor(frame.entities, id).is_ok_and(Entity::is_network_remote));
    // The shark lane's player is lent with the Playing world like a weapon's.
    let shark_pair = is_native_shark_player_pair(
        frame.entities,
        actor(frame.entities, id)?,
        actor(frame.entities, candidate)?,
    ) || is_native_type29_player_pair(
        frame.entities,
        actor(frame.entities, id)?,
        actor(frame.entities, candidate)?,
    ) || is_native_player_walk_pair(
        frame.entities,
        actor(frame.entities, id)?,
        actor(frame.entities, candidate)?,
    );
    let plan = plan_active_pair_response_and_damage_cap(
        active_pair_body_from_entity(actor(frame.entities, id)?, frame.resources),
        active_pair_body_from_entity(actor(frame.entities, candidate)?, frame.resources),
        contact,
    )
    .map_err(NativeCaptorPairBlock::Geometry)?;
    let possessed = frame
        .actor_tasks
        .possession
        .map(|custody| custody.state.body);
    for body in [&plan.subject, &plan.candidate] {
        let current = actor(frame.entities, body.id)?;
        if (current.position_raw() != body.position_raw
            || current.velocity_raw() != body.velocity_raw)
            && !general_body_custody(current)
            && !owned_materialiser(frame.entities, current.id)
            // Killed by a hook's hit within this visit: 12760 still moves it.
            && !is_cleared_corpse(current)?
            && Some(current.id) != possessed
            && passive_craft(frame, [current.id, current.id]).is_none()
            && !current.is_network_remote()
            && !((weapon_pair
                || shark_pair
                || peer
                || passive_craft(frame, [id, candidate]).is_some())
                && frame
                    .entities
                    .player()
                    .is_some_and(|player| player.id == body.id)
                && playing_player.is_some())
        {
            return Err(NativeCaptorPairBlock::BodyCustody { entity_id: body.id });
        }
    }
    for body in [&plan.subject, &plan.candidate] {
        frame
            .entities
            .entity_mut(body.id)
            .unwrap()
            .set_pair_motion_raw(body.position_raw, body.velocity_raw);
    }
    *committed = true;
    stages.push(NativeCaptorPairStage::Physical {
        capped_damage_raw: plan.capped_pair_damage_raw,
    });
    if plan.capped_pair_damage_raw != 0 {
        for (target, source) in [(id, candidate), (candidate, id)] {
            // 11AD0 tests the SOURCE sign immediately before each directional
            // 15040 call; the first damage callback can change the next gate.
            if bits(actor(frame.entities, source)?, REMOTE_OWNED_STATE_BIT)? != 0 {
                continue;
            }
            let source_type = actor(frame.entities, source)?.entity_type;
            let delivery = crate::damage::DamageDeliveryRecord {
                packet: crate::damage::DamagePacket::collision(plan.capped_pair_damage_raw),
                source_entity_type_raw: source_type,
                owner_handle: source,
            };
            if bits(actor(frame.entities, target)?, REMOTE_OWNED_STATE_BIT)? != 0 {
                forward_pair_damage(frame, target, delivery)?;
            } else if Some(target) == possessed {
                let player = playing_player
                    .as_mut()
                    .map(|player| (&mut *player.hull, player.extra_lives));
                crate::possession::live::possessed_pair_damage(frame, delivery, player).map_err(
                    |block| {
                        *committed = true;
                        NativeCaptorPairBlock::PossessedDamage(format!("{block:?}"))
                    },
                )?;
            } else if weapon_pair || shark_pair || passive_craft(frame, [target, target]).is_some()
            {
                // A possessed craft's own damage takes the player path, as
                // every other player-involved general pair does.
                apply_native_pair_checked_damage(
                    frame,
                    target,
                    delivery,
                    playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                    committed,
                )?;
            } else {
                apply_pair_checked_damage(
                    frame,
                    target,
                    delivery,
                    playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                    committed,
                )?;
            }
        }
    }
    Ok(())
}

fn run_weapon_pair_terminal(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    playing_player: Option<PlayingPlayerContact<'_>>,
) -> Result<bool, NativeCaptorPairBlock> {
    use crate::class49_terminal::{
        run_class49_standard_death, Class49TerminalFrame, Class49WorldContext,
    };
    let world = match playing_player {
        Some(player) => Class49WorldContext::Playing {
            scheduler: frame.actor_tasks,
            player_hull: player.hull,
            extra_lives: player.extra_lives,
            active_terminal_calls: Vec::new(),
        },
        None => Class49WorldContext::Cinematic {
            actor_tasks: frame.actor_tasks,
            active_terminal_calls: Vec::new(),
        },
    };
    run_class49_standard_death(
        Class49TerminalFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            static_damage: frame.static_damage,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
            world,
        },
        id,
    )
    .map(|result| result.returned_nonzero)
    .map_err(NativeCaptorPairBlock::WeaponTerminal)
}

/// A class0-host body's 15040, then its row's 10C10 alternate.
fn apply_class0_pair_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
    playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<(), NativeCaptorPairBlock> {
    let player = playing_player.map(|player| (player.hull, player.extra_lives));
    crate::live_actor_checked_damage::apply_live_actor_checked_damage(
        frame.entities,
        frame.world_fx,
        crate::live_actor_checked_damage::LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications: &mut *frame.notifications,
                retail_tick: frame.retail_tick,
            }),
        },
        |manager, world_fx, feedback| {
            crate::class0_impact::class0_death(
                crate::class0_impact::Class0DeathWorld {
                    manager,
                    world_fx,
                    resources: &mut *frame.resources,
                    scheduler: &mut *frame.actor_tasks,
                    static_damage: &mut *frame.static_damage,
                    player,
                    retail_tick: frame.retail_tick,
                },
                feedback,
                target,
            )
        },
    )
    .map(|_| ())
    .map_err(|error| {
        *committed |= error.committed_prefix;
        NativeCaptorPairBlock::Class0PairDamage(error)
    })
}

// 12760's directional 15040 delivery has no particle/impact prefix. Native
// terminals receive the actual enclosing Playing or Cinematic world custody.
fn apply_native_pair_checked_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
    playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<(), NativeCaptorPairBlock> {
    if frame
        .entities
        .player()
        .is_some_and(|player| player.id == target)
    {
        let player = playing_player
            .ok_or(NativeCaptorPairBlock::MissingPlayingContext { entity_id: target })?;
        let RetailRuntimeValue::Known(extra_lives) = player.extra_lives else {
            return Err(NativeCaptorPairBlock::Runtime("weapon pair player lives"));
        };
        return match frame.entities.apply_player_checked_damage(
            crate::entity::PlayerCheckedDamageRequest {
                entry: crate::entity::PlayerDamageEntry::Checked,
                target_id: target,
                delivery,
                ratio_numerator: 0,
                ratio_denominator: 0,
            },
            crate::entity::PlayerCheckedDamageFrame {
                tasks: frame.actor_tasks,
                hull: player.hull,
                resources: frame.resources,
                world_fx: frame.world_fx,
                retail_tick: frame.retail_tick,
                notifications: frame.notifications,
                extra_lives,
            },
        ) {
            crate::entity::PlayerCheckedDamageOutcome::Applied { .. }
            | crate::entity::PlayerCheckedDamageOutcome::FilteredOut
            | crate::entity::PlayerCheckedDamageOutcome::Ineligible => Ok(()),
            crate::entity::PlayerCheckedDamageOutcome::Blocked(reason) => {
                Err(NativeCaptorPairBlock::WeaponPlayerDamage(reason))
            }
            crate::entity::PlayerCheckedDamageOutcome::NotPlayer => {
                Err(NativeCaptorPairBlock::Runtime("weapon pair player target"))
            }
        };
    }
    // A craft or weapon pair's class0 body takes its own death route too.
    if is_class0_pair_body(actor(frame.entities, target)?)
        && frame
            .entities
            .native_class0_allocation_authenticates(target)
    {
        return apply_class0_pair_damage(frame, target, delivery, playing_player, committed);
    }
    let request = crate::live_actor_checked_damage::LiveActorDamageRequest {
        entity_id: target,
        delivery,
        entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
        ratio_numerator: 0,
        ratio_denominator: 0,
        feedback: None,
    };
    let result = match playing_player {
        Some(player) => crate::native_checked_damage::apply_native_actor_checked_damage(
            frame.entities, request, crate::native_checked_damage::NativeCheckedDamageContext {
                world_fx: frame.world_fx, retail_tick: frame.retail_tick, notifications: frame.notifications,
                callbacks: &mut crate::specialized_actor_task_production::playing_radial::PlayingNativeCallbacks {
                    scheduler: frame.actor_tasks, resources: frame.resources, static_damage: frame.static_damage,
                    player_hull: player.hull, extra_lives: player.extra_lives, active_terminal_calls: &[],
                },
            }),
        None => crate::native_checked_damage::apply_native_actor_checked_damage(
            frame.entities, request, crate::native_checked_damage::NativeCheckedDamageContext {
                world_fx: frame.world_fx, retail_tick: frame.retail_tick, notifications: frame.notifications,
                callbacks: &mut crate::intro2_radial::Intro2RadialCallbacks {
                    actor_tasks: frame.actor_tasks, resources: frame.resources,
                    static_damage: frame.static_damage, active_terminal_calls: &[],
                },
            }),
    };
    result.map(|_| ()).map_err(|error| {
        *committed |= error.committed_prefix;
        NativeCaptorPairBlock::NativeWeaponPairDamage(error)
    })
}

/// 15040 on a peer's copy: 14E90's first branch sends the filtered damage to
/// the owner (kind 9) before any health or death.
fn forward_pair_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
) -> Result<(), NativeCaptorPairBlock> {
    use crate::live_actor_checked_damage as checked;
    checked::apply_live_actor_checked_damage(
        frame.entities,
        frame.world_fx,
        checked::LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: checked::LiveActorDamageEntry::Checked,
            feedback: Some(checked::LiveActorDamageFeedback {
                notifications: &mut *frame.notifications,
                retail_tick: frame.retail_tick,
            }),
        },
        |_, _, _| -> Result<checked::LiveActorDeathResult<()>, ()> { Err(()) },
    )
    .map(|_| ())
    .map_err(|_| NativeCaptorPairBlock::Runtime("peer pair damage"))
}

const DEFENDER_BALL: u32 = crate::main_base_type54_abort::TYPE63_ENTITY_TYPE;

/// A Type63 on its class50 Primary, which reads its body from the entity.
fn is_native_defender_ball(entity: &Entity) -> bool {
    entity.entity_type == DEFENDER_BALL
        && matches!(
            entity.actor_task_state(ActorTaskSlot::Primary),
            Some(ActorTaskRuntime::DefenderBall)
        )
}

/// A Type64 on its class53 Primary or class11 tumble, both on the class0 host.
fn is_native_autobot(entity: &Entity) -> bool {
    entity.entity_type == crate::entity::AUTOBOT_ENTITY_TYPE
        && matches!(
            entity.actor_task_state(ActorTaskSlot::Primary),
            Some(ActorTaskRuntime::DefenderDrone | ActorTaskRuntime::TumbleOutOfSky(_))
        )
}

/// The Queen on her class67 Primary, on the class0 host.
fn is_native_queen(entity: &Entity) -> bool {
    entity.entity_type == 110
        && matches!(
            entity.actor_task_state(ActorTaskSlot::Primary),
            Some(ActorTaskRuntime::Queen)
        )
}

/// A body whose owner takes a pair visit's response and collision damage:
/// the native owners, and a native Rolling Boulder, whose 15040 runs its own
/// class1 or class18 death. The Hive's impact only reads the opposite body
/// (4259F0 -> 41CE10), so it asks this too; a ball's hit still asks
/// [`requires_body_custody`].
/// A quiet death's corpse has no task and no owner until 14990, and retail's
/// walk still visits it.
fn is_cleared_corpse(entity: &Entity) -> Result<bool, NativeCaptorPairBlock> {
    Ok(bits(entity, DYING_STATE_BIT)? != 0
        && ActorTaskSlot::IN_RETAIL_TICK_ORDER
            .into_iter()
            .all(|slot| entity.actor_tasks.task_in_slot(slot).is_none()))
}

/// A native Type93 materialiser: its cargo-drop owner holds the body, so
/// 12760 may move it (the Main Base pushes it out of its own).
fn owned_materialiser(entities: &EntityManager, id: u32) -> bool {
    entities.native_materialiser_ids().contains(&id)
}

fn general_body_custody(entity: &Entity) -> bool {
    requires_body_custody(entity)
        || crate::rolling_boulder::rolling_boulder_allocation_authenticates(entity)
        || authored_intro2_meteor(entity)
}

/// An authored Intro2 meteor (Type34, class19): its owner holds the body, so
/// 12760 may move it, and its 15040 runs its own class1 death.
fn authored_intro2_meteor(entity: &Entity) -> bool {
    entity.native_entity_weapon_runtime.is_none()
        && crate::intro2_meteors::Intro2MeteorOwner::adopt_published(entity).is_ok()
}

fn requires_body_custody(entity: &Entity) -> bool {
    is_native_defender_ball(entity)
        || is_native_autobot(entity)
        || is_native_queen(entity)
        || owns_native_weapon_contact(entity)
        || entity.intro2_type66_runtime.is_some()
        || entity.intro2_type26_sub_d_runtime.is_some()
        || entity.intro2_type13_common_mover_runtime.is_some()
        || entity.intro2_flyer_frame_owner.is_some()
        || entity.intro2_type10_runtime.is_some()
        || entity.intro2_type57_runtime.is_some()
        || entity.intro2_type17_runtime.is_some()
        || entity.intro2_gun_turret_runtime.is_some()
        || entity.native_type43_runtime.is_some()
        || entity.native_type38_runtime.is_some()
        || entity.native_type12_runtime.is_some()
        || crate::intro2_type16::intro2_type16_allocation_authenticates(entity)
        || entity.shared_fish_runtime.is_some()
        || entity.cleansing_vehicle_runtime.is_some()
        || entity.intro2_type8_runtime.is_some()
        || entity.native_type86_runtime.is_some()
        || entity.native_type123_runtime.is_some()
        || entity.ordinary_type9_native_receipt.is_some()
        || crate::intro2_type9::intro2_type9_allocation_authenticates(entity)
        || entity.native_type47_construction.is_some()
        || crate::intro2_type47_live::intro2_type47_cohort_runtime_authenticates(entity)
        || crate::intro2_type53::intro2_type53_allocation_authenticates(entity)
        || crate::intro2_type58::intro2_type58_allocation_authenticates(entity)
        || crate::native_type122::type122_allocation_authenticates(entity)
        || crate::native_type18::allocation_authenticates(entity)
        || crate::native_type28::allocation_authenticates(entity)
        || crate::native_type76::allocation_authenticates(entity)
        || crate::native_type30::allocation_authenticates(entity)
        || crate::native_type40::allocation_authenticates(entity)
        || crate::native_type56::allocation_authenticates(entity)
        || crate::native_type31::allocation_authenticates(entity)
        || crate::intro2_type94::intro2_type94_allocation_authenticates(entity)
        || crate::main_base_runtime::main_base_allocation_authenticates(entity)
        || crate::portable_radar::allocation_authenticates(entity)
        || matches!(
            entity.actor_task_state(ActorTaskSlot::Primary),
            Some(ActorTaskRuntime::CommonDying(_))
        )
        || is_class0_pair_body(entity)
}

/// A flag, weight, grock, plug, beamer or geyser trigger on the class0 host,
/// or its Change Sea Level death. 12760 moves it and 15040 damages it.
fn is_class0_pair_body(entity: &Entity) -> bool {
    matches!(
        entity.actor_task_state(ActorTaskSlot::Primary),
        Some(
            ActorTaskRuntime::Class0Timer(_)
                | ActorTaskRuntime::DieWhenMoved(_)
                | ActorTaskRuntime::ChangeSeaLevel(_)
                | ActorTaskRuntime::RemoteBeamer(_)
                | ActorTaskRuntime::Geyser(_)
        )
    )
}

/// An authored meteor's 15040 (threshold 2000, multiplier 256). A lethal hit
/// runs its 10C10 death inside this hit, as retail's Intro2 lab run shows:
/// class1's BAF0 effects and sound 62, the radial (which reaches the meteor
/// and the body it hit), then BAC0's deferred destroy.
fn apply_intro2_meteor_pair_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
    committed: &mut bool,
) -> Result<(), NativeCaptorPairBlock> {
    let owner = frame
        .actor_tasks
        .intro2_meteor_owner(target)
        .filter(|owner| {
            actor(frame.entities, target).is_ok_and(|entity| {
                crate::intro2_meteors::Intro2MeteorOwner::adopt_published(entity) == Ok(*owner)
            })
        })
        .ok_or(NativeCaptorPairBlock::Runtime("Intro2 meteor owner"))?;
    let resources = &*frame.resources;
    let outcome = crate::live_actor_checked_damage::apply_live_actor_checked_damage(
        frame.entities,
        frame.world_fx,
        crate::live_actor_checked_damage::LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications: &mut *frame.notifications,
                retail_tick: frame.retail_tick,
            }),
        },
        |manager, world_fx, _| -> Result<_, NativeCaptorPairBlock> {
            let entity = manager
                .entity_mut(target)
                .ok_or(NativeCaptorPairBlock::Runtime("Intro2 meteor"))?;
            Ok(crate::live_actor_checked_damage::LiveActorDeathResult {
                returned_nonzero: true,
                publication: Some(crate::intro2_meteors::begin_meteor_death(
                    entity,
                    resources,
                    world_fx,
                    None,
                    frame.retail_tick,
                )),
            })
        },
    )
    .map_err(|error| {
        *committed |= error.committed_prefix;
        NativeCaptorPairBlock::Runtime("Intro2 meteor checked damage")
    })?;
    let Some(receipt) = outcome.death_publication else {
        return Ok(());
    };
    *committed = true;
    let report = crate::intro2_radial::complete_intro2_meteor_death(
        crate::intro2_radial::Intro2RadialFrame {
            active_terminal_calls: Vec::new(),
            entities: &mut *frame.entities,
            resources: &mut *frame.resources,
            world_fx: &mut *frame.world_fx,
            static_damage: &mut *frame.static_damage,
            notifications: &mut *frame.notifications,
            retail_tick: frame.retail_tick,
            actor_tasks: &mut *frame.actor_tasks,
        },
        receipt,
    );
    if !matches!(
        report,
        crate::intro2_radial::Intro2MeteorDeathReport::Applied {
            finalized: true,
            ..
        }
    ) {
        return Err(NativeCaptorPairBlock::MeteorDeath(Box::new(report)));
    }
    frame.actor_tasks.retire_intro2_meteor(owner);
    Ok(())
}

pub(crate) fn apply_pair_checked_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
    playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<(), NativeCaptorPairBlock> {
    let kind = actor(frame.entities, target)?.entity_type;
    if kind == crate::intro2_meteors::INTRO2_METEOR_TYPE
        && authored_intro2_meteor(actor(frame.entities, target)?)
    {
        return apply_intro2_meteor_pair_damage(frame, target, delivery, committed);
    }
    // A boulder's 15040 is the player pair's: class1 for a Type3, class18's
    // split for a Type27. Both deaths need the Playing world's craft.
    if let Some(runtime) = actor(frame.entities, target)?
        .rolling_boulder_runtime
        .filter(|_| {
            crate::rolling_boulder::rolling_boulder_manager_allocation_authenticates(
                frame.entities,
                target,
            )
        })
    {
        let player = playing_player
            .ok_or(NativeCaptorPairBlock::MissingPlayingContext { entity_id: target })?;
        return crate::rolling_boulder::death::apply_rolling_boulder_pair_damage(
            frame.entities,
            target,
            delivery,
            runtime.profile,
            crate::rolling_boulder::death::RollingBoulderPairDeathWorld {
                resources: frame.resources,
                static_damage: frame.static_damage,
                world_fx: frame.world_fx,
                notifications: frame.notifications,
                scheduler: frame.actor_tasks,
                player_hull: player.hull,
                extra_lives: player.extra_lives,
                retail_tick: frame.retail_tick,
            },
        )
        .map(|_| ())
        .map_err(|error| {
            *committed |= error.committed_prefix;
            NativeCaptorPairBlock::RollingBoulderPairDamage(error)
        });
    }
    if (kind == 40
        && crate::native_type40::manager_allocation_authenticates(frame.entities, target))
        || (kind == 56
            && crate::native_type56::manager_allocation_authenticates(frame.entities, target))
        || (matches!(kind, 31 | 105 | 73 | 109)
            && crate::native_type31::manager_allocation_authenticates(frame.entities, target))
    {
        return apply_native_pair_checked_damage(
            frame,
            target,
            delivery,
            playing_player,
            committed,
        );
    }
    // The Autobot's 15040, its 10C10 death class11; its class0 owner holds
    // the tumbling one.
    if kind == crate::entity::AUTOBOT_ENTITY_TYPE
        && frame
            .entities
            .native_class0_allocation_authenticates(target)
    {
        return crate::live_actor_checked_damage::apply_live_actor_checked_damage(
            frame.entities,
            frame.world_fx,
            crate::live_actor_checked_damage::LiveActorDamageRequest {
                ratio_numerator: 0,
                ratio_denominator: 0,
                entity_id: target,
                delivery,
                entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
                feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                    notifications: &mut *frame.notifications,
                    retail_tick: frame.retail_tick,
                }),
            },
            |manager, world_fx, _| {
                manager.apply_autobot_death(target, world_fx).map(|()| {
                    crate::live_actor_checked_damage::LiveActorDeathResult {
                        returned_nonzero: true,
                        publication: Some(()),
                    }
                })
            },
        )
        .map(|_| ())
        .map_err(|error| {
            *committed |= error.committed_prefix;
            NativeCaptorPairBlock::AutobotPairDamage
        });
    }
    if is_class0_pair_body(actor(frame.entities, target)?)
        && frame
            .entities
            .native_class0_allocation_authenticates(target)
    {
        return apply_class0_pair_damage(frame, target, delivery, playing_player, committed);
    }
    // The Defender Ball's 15040 (health 1), its 10C10 death class2.
    if kind == DEFENDER_BALL && frame.entities.defender_ball_hit_ready(target) {
        return crate::live_actor_checked_damage::apply_live_actor_checked_damage(
            frame.entities,
            frame.world_fx,
            crate::live_actor_checked_damage::LiveActorDamageRequest {
                ratio_numerator: 0,
                ratio_denominator: 0,
                entity_id: target,
                delivery,
                entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
                feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                    notifications: &mut *frame.notifications,
                    retail_tick: frame.retail_tick,
                }),
            },
            |manager, world_fx, _| {
                manager.apply_megablast_death(target, world_fx).map(|()| {
                    crate::live_actor_checked_damage::LiveActorDeathResult {
                        returned_nonzero: true,
                        publication: Some(()),
                    }
                })
            },
        )
        .map(|_| ())
        .map_err(|error| {
            *committed |= error.committed_prefix;
            NativeCaptorPairBlock::DefenderBallPairDamage
        });
    }
    // The Main Base's 15040, its 10C10 death the revival 19750.
    if kind == 6
        && crate::main_base_runtime::main_base_manager_allocation_authenticates(
            frame.entities,
            target,
        )
    {
        let result = crate::live_actor_checked_damage::apply_live_actor_checked_damage(
            frame.entities,
            frame.world_fx,
            crate::live_actor_checked_damage::LiveActorDamageRequest {
                ratio_numerator: 0,
                ratio_denominator: 0,
                entity_id: target,
                delivery,
                entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
                feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                    notifications: &mut *frame.notifications,
                    retail_tick: frame.retail_tick,
                }),
            },
            |manager, world_fx, _| {
                crate::main_base_runtime::publish_main_base_standard_death(
                    manager, target, world_fx,
                )
                .map(|death| {
                    crate::live_actor_checked_damage::LiveActorDeathResult {
                        returned_nonzero: death.returned_nonzero,
                        publication: death.owner,
                    }
                })
            },
        );
        let publication = match &result {
            Ok(result) => result.death_publication,
            Err(error) => error.death_publication,
        };
        if let Some(owner) = publication {
            frame.actor_tasks.register_main_base(owner);
        }
        return result.map(|_| ()).map_err(|error| {
            *committed |= error.committed_prefix;
            NativeCaptorPairBlock::MainBaseDamage(error)
        });
    }
    if crate::intro2_type66::is_working_factory_type(kind)
        && crate::intro2_type66::intro2_type66_allocation_authenticates(actor(
            frame.entities,
            target,
        )?)
    {
        let result = crate::live_actor_checked_damage::apply_live_actor_checked_damage(
            frame.entities,
            frame.world_fx,
            crate::live_actor_checked_damage::LiveActorDamageRequest {
                ratio_numerator: 0,
                ratio_denominator: 0,
                entity_id: target,
                delivery,
                entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
                feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                    notifications: &mut *frame.notifications,
                    retail_tick: frame.retail_tick,
                }),
            },
            |manager, world_fx, _| {
                crate::intro2_type66::death::publish_intro2_type66_standard_death(
                    manager, target, world_fx,
                )
                .map(|death| {
                    crate::live_actor_checked_damage::LiveActorDeathResult {
                        returned_nonzero: death.returned_nonzero,
                        publication: death.owner,
                    }
                })
            },
        );
        match result {
            Ok(result) => {
                if let Some(owner) = result.death_publication {
                    frame.actor_tasks.register_intro2_type66(owner);
                }
            }
            Err(error) => {
                *committed |= error.committed_prefix;
                if let Some(owner) = error.death_publication {
                    frame.actor_tasks.register_intro2_type66(owner);
                }
                return Err(NativeCaptorPairBlock::FactoryDamage(error));
            }
        }
        return Ok(());
    }
    if matches!(
        kind,
        13 | 14 | 15 | 39 | 41 | 87 | 108 | 10 | 5 | 80 | 126 | 55 | 81 | 29 | 11 | 57
    ) || actor(frame.entities, target)?.is_attract_craft()
    {
        let result = crate::live_actor_checked_damage::apply_live_actor_checked_damage(
            frame.entities,
            frame.world_fx,
            crate::live_actor_checked_damage::LiveActorDamageRequest {
                ratio_numerator: 0,
                ratio_denominator: 0,
                entity_id: target,
                delivery,
                entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
                feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                    notifications: &mut *frame.notifications,
                    retail_tick: frame.retail_tick,
                }),
            },
            |manager, world_fx, feedback| {
                crate::native_flying_surface_contact::run_native_flying_standard_death(
                    crate::class49_terminal::Class49TerminalFrame {
                        entities: manager,
                        resources: frame.resources,
                        world_fx,
                        static_damage: frame.static_damage,
                        notifications: crate::live_actor_checked_damage::death_sink(feedback),
                        retail_tick: frame.retail_tick,
                        // A death's class1/49 radial reaches Playing's player.
                        world: crate::class49_terminal::Class49WorldContext::for_contact(
                            frame.actor_tasks,
                            playing_player,
                        ),
                    },
                    target,
                )
            },
        );
        match result {
            Ok(result) => {
                if let Some(owner) = result.death_publication {
                    crate::native_flying_surface_contact::register_native_flying_death(
                        frame.actor_tasks,
                        owner,
                    );
                }
            }
            Err(error) => {
                *committed |= error.committed_prefix;
                if let Some(owner) = error.death_publication {
                    crate::native_flying_surface_contact::register_native_flying_death(
                        frame.actor_tasks,
                        owner,
                    );
                }
                return Err(NativeCaptorPairBlock::FlyingDamage(error));
            }
        }
        return Ok(());
    }
    if kind == 67 {
        let resources = &mut *frame.resources;
        let static_damage = &mut *frame.static_damage;
        let scheduler = &mut *frame.actor_tasks;
        let retail_tick = frame.retail_tick;
        let sea_level_raw = resources
            .terrain()
            .and_then(|terrain| terrain.water_enabled().then(|| terrain.sea_level_raw()));
        crate::live_actor_checked_damage::apply_live_actor_checked_damage(
            frame.entities,
            frame.world_fx,
            crate::live_actor_checked_damage::LiveActorDamageRequest {
                ratio_numerator: 0,
                ratio_denominator: 0,
                entity_id: target,
                delivery,
                entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
                feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                    notifications: frame.notifications,
                    retail_tick: frame.retail_tick,
                }),
            },
            |manager, world_fx, feedback| {
                let dying_model = manager
                    .entity_mut(target)
                    .and_then(|entity| entity.apply_hive_dying_initializer())
                    .ok_or(NativeCaptorPairBlock::Runtime("hive dying initializer"))?;
                // 425F60 bursts and runs the Hive's own radial within this hit.
                if let Some(player) = playing_player {
                    let position_raw = actor(manager, target)?.position_raw();
                    let report = crate::hive_death::apply_hive_death_burst_and_radial(
                        crate::hive_death::HiveDeathBlastFrame {
                            entities: manager,
                            cache: resources,
                            world_fx,
                            static_damage,
                            player_hull: player.hull,
                            extra_lives: player.extra_lives,
                            actor_tasks: scheduler,
                            notifications: crate::live_actor_checked_damage::death_sink(feedback),
                            retail_tick,
                            active_terminal_calls: Vec::new(),
                        },
                        crate::hive_death::HiveDeathBlast {
                            target_id: target,
                            position_raw,
                            model_after: dying_model,
                        },
                    );
                    if report.static_outcomes.is_err() || report.dynamic.blocked.is_some() {
                        return Err(NativeCaptorPairBlock::HiveDeath(Box::new(report)));
                    }
                    return Ok(crate::live_actor_checked_damage::LiveActorDeathResult {
                        returned_nonzero: true,
                        publication: None::<()>,
                    });
                }
                let extent = resources
                    .global_model(dying_model)
                    .map(|model| model.radius)
                    .unwrap_or(0);
                crate::hive_death::emit_hive_dying_surface_burst_for_entity(
                    manager,
                    world_fx,
                    target,
                    extent,
                    sea_level_raw,
                    crate::world_fx::ParticleBirthContext::current_level(resources, retail_tick),
                );
                Ok(crate::live_actor_checked_damage::LiveActorDeathResult {
                    returned_nonzero: true,
                    publication: None::<()>,
                })
            },
        )
        .map_err(|error| {
            *committed |= error.committed_prefix;
            match error.reason {
                crate::live_actor_checked_damage::LiveActorDamageBlock::Death(block) => block,
                _ => NativeCaptorPairBlock::Runtime("hive checked damage"),
            }
        })?;
        return Ok(());
    }
    if matches!(kind, 9 | 17 | 122 | 18 | 28 | 16 | 123 | 53)
        || NativeWorkerProfile::from_entity_type(kind).is_some()
        || NativeFourChoiceProfile::from_entity_type(kind).is_some()
    {
        let completion = capture::apply_capture_pair_checked_damage(
            frame.entities,
            target,
            delivery,
            &mut capture::CaptureContext {
                resources: Some(&*frame.resources),
                tasks: frame.actor_tasks,
                world_fx: frame.world_fx,
                notifications: frame.notifications,
                retail_tick: frame.retail_tick,
                result_screen:
                    crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
                hive_dying: Default::default(),
            },
        )
        .map_err(NativeCaptorPairBlock::Capture)?;
        if let Some(owner) = completion.common_dying_owner {
            frame.actor_tasks.register_intro2_common_dying(owner);
        }
        return Ok(());
    }
    // Type128's alternate is class63 (BC90), Type43's class1 (BAC0) and the
    // Portable Radar's class49: shared BAF0 terminals with no living
    // replacement owner.
    if frame.entities.iter_all().any(|entity| {
        entity.id == target
            && ((entity.entity_type == 128
                && crate::class49_death::source_profile(entity).is_some_and(|profile| {
                    profile.policy() == crate::class49_death::NativeExplosionPolicy::Class63
                }))
                || (entity.entity_type == crate::native_type43::ENTITY_TYPE
                    && crate::native_type43::allocation_authenticates(entity))
                || crate::native_type38::type38_row(entity).is_some()
                || crate::native_type12::type12_row(entity).is_some()
                || crate::portable_radar::allocation_authenticates(entity)
                // Type71's alternate is class63 too (BC90, then its Type61).
                || crate::class49_death::source_profile(entity)
                    == Some(crate::class49_death::NativeExplosionSourceProfile::Type71Gunner))
    }) {
        return apply_terminal_pair_checked_damage(
            frame,
            target,
            delivery,
            playing_player,
            committed,
        );
    }
    if frame.entities.iter_all().any(|entity| {
        entity.id == target && crate::intro2_gun_turret::is_native_ordinary_gun_turret(entity)
    }) {
        return apply_native_turret_pair_checked_damage(
            frame,
            target,
            delivery,
            playing_player,
            committed,
        );
    }
    // A fish's own 10C10 deaths, as a blast reaches them.
    if actor(frame.entities, target)?.shared_fish_runtime.is_some() {
        return apply_native_pair_checked_damage(
            frame,
            target,
            delivery,
            playing_player,
            committed,
        );
    }
    if matches!(kind, 47 | 71)
        && !frame
            .actor_tasks
            .prepare_native_actor_mutation(frame.entities, target)
    {
        return Err(NativeCaptorPairBlock::Runtime(
            "completed gunner damage owner",
        ));
    }
    // The generic admission/filter/surviving-health path is independent of a
    // projectile. On lethal damage the existing common Class12 owner must
    // authenticate this allocation; other death programs remain explicit
    // errors, preserving the committed health prefix.
    let checked = crate::live_actor_checked_damage::apply_live_actor_checked_damage(
        frame.entities,
        frame.world_fx,
        crate::live_actor_checked_damage::LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications: frame.notifications,
                retail_tick: frame.retail_tick,
            }),
        },
        |manager, world_fx, _| {
            crate::intro2_common_dying::publish_intro2_common_standard_death(
                manager, target, world_fx,
            )
            .map(
                |owner| crate::live_actor_checked_damage::LiveActorDeathResult {
                    returned_nonzero: owner.is_some(),
                    publication: owner,
                },
            )
        },
    )
    .map_err(|error| {
        *committed |= error.committed_prefix;
        if let Some(owner) = error.death_publication {
            frame.actor_tasks.register_intro2_common_dying(owner);
        }
        if matches!(kind, 47 | 71) && error.committed_prefix {
            frame.actor_tasks.park_native_type47_external_prefix(target);
        }
        NativeCaptorPairBlock::Damage(error)
    })?;
    if let Some(owner) = checked.death_publication {
        frame.actor_tasks.register_intro2_common_dying(owner);
    }
    Ok(())
}

#[cfg(test)]
#[path = "pair_people_tests.rs"]
mod people_tests;

/// The turret's own gates on 15040 pair damage, before its owner's custody.
fn turret_pair_damage_block(
    entities: &EntityManager,
    target: u32,
) -> Result<Option<&'static str>, NativeCaptorPairBlock> {
    let entity = actor(entities, target)?;
    // Ordinary 104B0 turrets only; Intro2 Type92/102 retain their cinematic
    // owners and campaign E/L reconstruction is a distinct origin.
    if !crate::intro2_gun_turret::is_native_ordinary_gun_turret(entity) {
        return Ok(Some("turret pair origin"));
    }
    if !crate::intro2_gun_turret::intro2_gun_turret_manager_allocation_authenticates(
        entities, target,
    ) {
        return Ok(Some("native turret pair allocation"));
    }
    // 4C8230 is the living Class29 style with a null pair slot; a flower's
    // class0 wait (4C7468) has a null one too; 4C71E0 and 4C7150 are the
    // finished Class49 and Class1 continuations retained for re-hits. Anything
    // else is an unaudited hit slot, matching the particle-hit style gate.
    let finished = crate::class49_death::finished_terminal_hit_authenticates(entities, target);
    let style = style_address(entity)?;
    let flower = entity
        .intro2_gun_turret_runtime
        .is_some_and(|runtime| runtime.profile.is_flower());
    let living = style == 0x004c_8230 || (flower && style == 0x004c_7468);
    if if finished {
        !matches!(style, 0x004c_71e0 | 0x004c_7150)
    } else {
        !living
    } {
        return Ok(Some("unaudited turret pair style"));
    }
    Ok(None)
}

/// Ordinary Type97 active-pair checked damage through the shared 15040 path.
///
/// The physical cap enters 15040 directly after both participants'
/// displacement/velocity writes. It does not execute 10EB0's hit-tick,
/// impact reaction or infected reselection, nor DAC0/DA00 accepted-hit
/// presentation. Nonlethal damage only writes health/buffer through the
/// authenticated allocation; lethal damage finishes the Playing Class49
/// terminal (BAF0 -> static/dynamic radial -> A860 -> Type60 ring ->
/// deferred removal) with the explicit world/player context. Campaign
/// zero-record reconstruction never borrows this ordinary task admission.
fn apply_native_turret_pair_checked_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
    mut playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<(), NativeCaptorPairBlock> {
    use crate::live_actor_checked_damage::{
        apply_live_actor_checked_damage, LiveActorDamageEntry, LiveActorDamageRequest,
    };
    if let Some(reason) = turret_pair_damage_block(frame.entities, target)? {
        return Err(NativeCaptorPairBlock::Runtime(reason));
    }
    // A finished death keeps no task to hold: the hit that killed it came
    // earlier in this visit.
    if !crate::class49_death::finished_terminal_hit_authenticates(frame.entities, target)
        && !frame
            .actor_tasks
            .prepare_native_actor_mutation(frame.entities, target)
    {
        return Err(NativeCaptorPairBlock::Runtime(
            "completed turret damage owner",
        ));
    }
    let had_playing_context = playing_player.is_some();
    let crate::intro2_contacts::Intro2ContactFrame {
        entities,
        resources,
        world_fx,
        static_damage,
        notifications,
        retail_tick,
        actor_tasks,
    } = &mut *frame;
    let retail_tick = *retail_tick;
    let result = apply_live_actor_checked_damage(
        entities,
        world_fx,
        LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: LiveActorDamageEntry::Checked,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications,
                retail_tick,
            }),
        },
        |manager, world_fx, feedback| {
            let Some(player) = playing_player.as_mut() else {
                // Lethal without the explicit Playing context: preserve the
                // committed health prefix and report the cinematic boundary
                // through the caller's MissingPlayingContext mapping below.
                return Err(
                    crate::class49_terminal::Class49TerminalBlock::PlayingPlayerContextUnavailable,
                );
            };
            // 15040's death reborrows the current feedback context for
            // synchronous child callbacks, like the capture path; the outer
            // notification borrow is already held by the request above.
            let feedback = feedback.expect("pair request retains its notification context");
            crate::class49_terminal::run_class49_standard_death(
                crate::class49_terminal::Class49TerminalFrame {
                    entities: manager,
                    resources,
                    world_fx,
                    static_damage,
                    notifications: feedback.notifications,
                    retail_tick: feedback.retail_tick,
                    world: crate::class49_terminal::Class49WorldContext::Playing {
                        scheduler: actor_tasks,
                        player_hull: player.hull,
                        extra_lives: player.extra_lives,
                        active_terminal_calls: Vec::new(),
                    },
                },
                target,
            )
            .map(
                |result| crate::live_actor_checked_damage::LiveActorDeathResult {
                    returned_nonzero: result.returned_nonzero,
                    publication: None,
                },
            )
        },
    );
    match result {
        Ok(_) => Ok(()),
        Err(error) => {
            *committed |= error.committed_prefix;
            // The terminal parks its own Class49 receipt on failure; the
            // turret's external task prefix also parks like the particle path
            // so a later visit does not replay time, selection or RNG.
            if error.committed_prefix {
                if let Ok(owner) =
                    crate::intro2_gun_turret::Intro2GunTurretOwner::adopt_blocked_prefix(
                        entities, target,
                    )
                {
                    actor_tasks.register_intro2_gun_turret(owner);
                }
                actor_tasks.park_intro2_gun_turret_external_prefix(target);
            }
            if !had_playing_context
                && matches!(
                    &error.reason,
                    crate::live_actor_checked_damage::LiveActorDamageBlock::Death(
                        crate::class49_terminal::Class49TerminalBlock::PlayingPlayerContextUnavailable
                    )
                )
            {
                return Err(NativeCaptorPairBlock::MissingPlayingContext { entity_id: target });
            }
            Err(NativeCaptorPairBlock::TurretPairDamage(error))
        }
    }
}

/// Type128's lethal pair: 15040's death is AC60's direct class63, so BAF0's
/// radial and BC90's Type61 drop finish inside this pair callback. Its
/// finished corpse stays pairable until 14990 without replaying the terminal.
fn apply_terminal_pair_checked_damage(
    frame: &mut Intro2ContactFrame<'_>,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
    mut playing_player: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<(), NativeCaptorPairBlock> {
    use crate::live_actor_checked_damage::{
        apply_live_actor_checked_damage, LiveActorDamageEntry, LiveActorDamageRequest,
    };
    if !crate::class49_death::finished_terminal_hit_authenticates(frame.entities, target)
        && !frame
            .actor_tasks
            .prepare_native_actor_mutation(frame.entities, target)
    {
        return Err(NativeCaptorPairBlock::Runtime(
            "completed terminal damage owner",
        ));
    }
    let crate::intro2_contacts::Intro2ContactFrame {
        entities,
        resources,
        world_fx,
        static_damage,
        notifications,
        retail_tick,
        actor_tasks,
    } = &mut *frame;
    let retail_tick = *retail_tick;
    apply_live_actor_checked_damage(
        entities,
        world_fx,
        LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: LiveActorDamageEntry::Checked,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications,
                retail_tick,
            }),
        },
        |manager, world_fx, feedback| {
            let feedback = feedback.expect("pair request retains its notification context");
            crate::class49_terminal::run_class49_standard_death(
                crate::class49_terminal::Class49TerminalFrame {
                    entities: manager,
                    resources,
                    world_fx,
                    static_damage,
                    notifications: feedback.notifications,
                    retail_tick: feedback.retail_tick,
                    world: crate::class49_terminal::Class49WorldContext::for_contact(
                        actor_tasks,
                        playing_player.as_mut().map(PlayingPlayerContact::reborrow),
                    ),
                },
                target,
            )
            .map(
                |result| crate::live_actor_checked_damage::LiveActorDeathResult {
                    returned_nonzero: result.returned_nonzero,
                    publication: None,
                },
            )
        },
    )
    .map(|_| ())
    .map_err(|error| {
        *committed |= error.committed_prefix;
        NativeCaptorPairBlock::TerminalPairDamage(error)
    })
}

#[cfg(test)]
#[path = "pair_insect_factory_tests.rs"]
mod insect_factory_tests;

#[cfg(test)]
#[path = "pair_hive_impact_tests.rs"]
mod hive_impact_tests;

#[cfg(test)]
#[path = "pair_type38_tests.rs"]
mod type38_tests;

#[cfg(test)]
#[path = "pair_ground_damage_tests.rs"]
mod ground_damage_tests;

#[cfg(test)]
#[path = "pair_general_tests.rs"]
mod general_tests;
