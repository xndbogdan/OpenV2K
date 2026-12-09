//! Native Type-54 construction and Change-Sea-Level abort contract.
//!
//! Ordinary loads publish class0 from the current Section-12/13 record. Retail
//! ordinary-death then selects class 38, `"Change Sea Level"`. Its initializer
//! performs visible/RNG-owning work synchronously, publishes one Primary task
//! only after its allocation and initializer succeed, and leaves the eventual
//! deferred destroy to that task's terminal callback. Spawn index 8 is Level-1
//! authorship, not the abort admission key. Captured first-world fixtures that
//! lack a native constructor receipt keep the earlier spawn-8 replay adapter.

use crate::actor_task_owner::ActorTaskId;
use crate::behavior::SeaLevelTransition;
use crate::entity::EntityManager;
use crate::entity_collision_state::{
    CommonMoverComponentTopology, CommonMoverGklPayloads, EntityTypeRuntimeMetadata,
    RetailRuntimeValue,
};
use crate::main_base_abort::{MainBaseAbortActorLease, MainBaseAbortActorObservation};
use v2k_formats::collision::{BehaviorChoice, CommonAxisDescriptor};
use v2k_formats::terrain::TerrainGrid;

pub const LEVEL_ONE_TYPE54_SPAWN_INDEX: usize = 8;
pub const LEVEL_ONE_TYPE54_ENTITY_TYPE: u32 = 54;
pub const LEVEL_ONE_TYPE54_MODEL_ID: usize = 560;
pub const LEVEL_ONE_TYPE54_MODEL_EXTENT_RAW: u16 = 256;
pub const LEVEL_ONE_TYPE54_MASS_RAW: u16 = 100;
pub const LEVEL_ONE_TYPE54_INITIAL_HEALTH_RAW: i32 = 1_000;
pub const LEVEL_ONE_TYPE54_INITIALIZER_STATE_RAW: u32 = 0x0000_4027;
pub const LEVEL_ONE_TYPE54_INITIAL_BEHAVIOR_CLASS: u8 = 0;
pub const LEVEL_ONE_TYPE54_DEATH_BEHAVIOR_CLASS: u8 = 38;
pub const LEVEL_ONE_TYPE54_INITIAL_STYLE_ADDRESS: u32 = 0x004C_7468;
pub const LEVEL_ONE_TYPE54_DEATH_STYLE_ADDRESS: u32 = 0x004C_7348;
pub const LEVEL_ONE_TYPE54_ACCEPTED_SEA_DELTA_RAW: i32 = -168_192;
pub const TYPE72_ENTITY_TYPE: u32 = 72;
pub const TYPE85_ENTITY_TYPE: u32 = 85;
pub const TYPE50_ENTITY_TYPE: u32 = 50;
pub const TYPE89_ENTITY_TYPE: u32 = 89;
pub const TYPE118_ENTITY_TYPE: u32 = 118;
pub const TYPE36_ENTITY_TYPE: u32 = 36;
pub const TYPE74_ENTITY_TYPE: u32 = 74;
pub const TYPE65_ENTITY_TYPE: u32 = crate::megablast::ENTITY_TYPE;
pub const TYPE63_ENTITY_TYPE: u32 = 63;
pub const TYPE110_ENTITY_TYPE: u32 = crate::queen::ENTITY_TYPE;

/// A row on the class0 constructor whose single program is not class0's
/// alone: class38 Change Sea Level (its alternate or its living program),
/// class65 Geyser, class16 Generate Flares, class59 Remote Beamer or
/// class67 Queen.
#[derive(Clone, Copy)]
struct Class0HostRow {
    entity_type: u32,
    model: u16,
    mass_raw: u16,
    capability_flags: u32,
    health_raw: i32,
    initializer_state_flags_raw: u32,
    behavior_rule_ref: u32,
    /// The class of the singleton Always choice.
    living_class: u32,
    alternate_class: u32,
    death_sound_id: Option<u16>,
    axis: CommonAxisDescriptor,
    /// Sub-K alone (`[0, 0]` for none), with this many model words.
    sub_k: [u8; 2],
    model_variables: u32,
}

const NO_AXIS: CommonAxisDescriptor = CommonAxisDescriptor {
    strict_axis_limit_raw: 0,
    raw_word_at_0x04: 0,
};

/// Level 1's Type54, world 17's Type72 (a running callback, no retained
/// basis) and world 43's Type85 live in class0. Type50 (worlds 16 and 40)
/// lives in class36 Die When Moved; all four change the sea when they die.
/// The two Type89s of world 21 (Flood) run class38 from birth and explode
/// through class1. World 40's two Type118s live in class0 and die into the
/// class65 Geyser. The Type36s of worlds 42, 43, 46 and 47 live in class16
/// Generate Flares, their alternate too. Every row but Type74 has null sounds
/// and components and a default axis; the Remote Beamers of worlds 21, 31 and
/// 36 carry Sub-K, death cue 62 and their own axis, and explode through
/// class1. World 47's Type110 Queen lives and dies in class67, with eight
/// Sub-K words.
const CLASS0_HOST_ROWS: [Class0HostRow; 11] = [
    Class0HostRow {
        entity_type: LEVEL_ONE_TYPE54_ENTITY_TYPE,
        model: LEVEL_ONE_TYPE54_MODEL_ID as u16,
        mass_raw: LEVEL_ONE_TYPE54_MASS_RAW,
        capability_flags: 0,
        health_raw: LEVEL_ONE_TYPE54_INITIAL_HEALTH_RAW,
        initializer_state_flags_raw: LEVEL_ONE_TYPE54_INITIALIZER_STATE_RAW,
        behavior_rule_ref: 1,
        living_class: 0,
        alternate_class: 38,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE72_ENTITY_TYPE,
        model: 1104,
        mass_raw: 1,
        capability_flags: 0,
        health_raw: 1_000,
        initializer_state_flags_raw: 0x0002_0027,
        behavior_rule_ref: 1,
        living_class: 0,
        alternate_class: 38,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE85_ENTITY_TYPE,
        model: 140,
        mass_raw: 1,
        capability_flags: 2,
        health_raw: 500,
        initializer_state_flags_raw: 0x0002_4127,
        behavior_rule_ref: 3,
        living_class: 0,
        alternate_class: 38,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE50_ENTITY_TYPE,
        model: 647,
        mass_raw: 100,
        capability_flags: 0,
        health_raw: 1_000,
        initializer_state_flags_raw: 0x0000_4067,
        behavior_rule_ref: 3,
        living_class: 36,
        alternate_class: 38,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE89_ENTITY_TYPE,
        model: 0,
        mass_raw: 1_000,
        capability_flags: 0,
        health_raw: 1_000,
        initializer_state_flags_raw: 0x0000_21A7,
        behavior_rule_ref: 1,
        living_class: 38,
        alternate_class: 1,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE118_ENTITY_TYPE,
        model: 676,
        mass_raw: 1_000,
        capability_flags: 0,
        health_raw: 1_000,
        initializer_state_flags_raw: 0x0002_0027,
        behavior_rule_ref: 1,
        living_class: 0,
        alternate_class: 65,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE36_ENTITY_TYPE,
        model: 0,
        mass_raw: 1_000,
        capability_flags: 0,
        health_raw: 1_000,
        initializer_state_flags_raw: 0x0002_01A7,
        behavior_rule_ref: 1,
        living_class: 16,
        alternate_class: 16,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [0, 0],
        model_variables: 0,
    },
    Class0HostRow {
        entity_type: TYPE74_ENTITY_TYPE,
        model: 253,
        mass_raw: 10,
        capability_flags: 0x1224,
        health_raw: 50_000,
        initializer_state_flags_raw: 0x0002_6025,
        behavior_rule_ref: 1,
        living_class: 59,
        alternate_class: 1,
        death_sound_id: Some(62),
        axis: CommonAxisDescriptor {
            strict_axis_limit_raw: 512,
            raw_word_at_0x04: 8,
        },
        sub_k: [1, 0],
        model_variables: 1,
    },
    Class0HostRow {
        entity_type: TYPE110_ENTITY_TYPE,
        model: 1113,
        mass_raw: 1,
        capability_flags: 8,
        health_raw: 200,
        initializer_state_flags_raw: 0x0002_4027,
        behavior_rule_ref: 1,
        living_class: 67,
        alternate_class: 67,
        death_sound_id: None,
        axis: NO_AXIS,
        sub_k: [8, 0],
        model_variables: 8,
    },
    // The Megablast seedpod, born at the player by operation 0x39 and the
    // deploy FUN_00444400; its Sub-K binds the charge and the mode.
    Class0HostRow {
        entity_type: TYPE65_ENTITY_TYPE,
        model: 243,
        mass_raw: 1,
        capability_flags: 0x40,
        health_raw: 1,
        initializer_state_flags_raw: 0x0002_1084,
        behavior_rule_ref: 1,
        living_class: crate::megablast::BEHAVIOR_CLASS,
        alternate_class: 2,
        death_sound_id: Some(62),
        axis: CommonAxisDescriptor {
            strict_axis_limit_raw: 512,
            raw_word_at_0x04: 8,
        },
        sub_k: [1, 2],
        model_variables: 2,
    },
    // The Defender Ball, born at the player by operation 0x38 into the
    // controller's +220 list; class50 Defender Ball, alternate class2.
    Class0HostRow {
        entity_type: TYPE63_ENTITY_TYPE,
        model: 244,
        mass_raw: 10,
        capability_flags: 0x40,
        health_raw: 1,
        initializer_state_flags_raw: 0x0000_0404,
        behavior_rule_ref: 1,
        living_class: 50,
        alternate_class: 2,
        death_sound_id: Some(62),
        axis: CommonAxisDescriptor {
            strict_axis_limit_raw: 0,
            raw_word_at_0x04: 8,
        },
        sub_k: [0, 0],
        model_variables: 0,
    },
];

/// A row whose death enters class38 Change Sea Level.
pub(crate) fn is_change_sea_level_type(entity_type: u32) -> bool {
    CLASS0_HOST_ROWS
        .iter()
        .any(|row| row.entity_type == entity_type && row.alternate_class == 38)
}

/// Authenticate a row whose alternate is class38. Model extent is Section-8
/// data and is supplied and checked separately at the live call site.
pub(crate) fn change_sea_level_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.alternate_class == 38)
}

/// Authenticate Type89's row, which runs class38 from birth.
pub(crate) fn living_change_sea_level_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.living_class == 38)
}

/// Authenticate Type118's row, whose alternate is the class65 Geyser.
pub(crate) fn geyser_metadata(entity_type: u32, metadata: &EntityTypeRuntimeMetadata) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.alternate_class == 65)
}

/// Authenticate Type36's row: class16 living and alternate.
pub(crate) fn flare_generator_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.living_class == 16)
}

/// Authenticate a row whose alternate is class1 (Type89, Type74).
pub(crate) fn class0_host_class1_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.alternate_class == 1)
}

/// Authenticate Type74's row: class59 Remote Beamer, alternate class1.
pub(crate) fn remote_beamer_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.living_class == 59)
}

/// Authenticate Type65's row: class55 Megablast, alternate class2.
pub(crate) fn megablast_metadata(entity_type: u32, metadata: &EntityTypeRuntimeMetadata) -> bool {
    class0_host_row_metadata(entity_type, metadata)
        .is_some_and(|row| row.living_class == crate::megablast::BEHAVIOR_CLASS)
}

/// Authenticate Type63's row: class50 Defender Ball, alternate class2.
pub(crate) fn defender_ball_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.living_class == 50)
}

/// Authenticate Type110's row: class67 Queen, living and alternate.
pub(crate) fn queen_metadata(entity_type: u32, metadata: &EntityTypeRuntimeMetadata) -> bool {
    class0_host_row_metadata(entity_type, metadata).is_some_and(|row| row.living_class == 67)
}

/// The living class of an authenticated row: 0, 16, 36, 38, 59 or 67.
pub(crate) fn class0_host_living_class(entity_type: u32) -> Option<u32> {
    CLASS0_HOST_ROWS
        .iter()
        .find(|row| row.entity_type == entity_type)
        .map(|row| row.living_class)
}

fn class0_host_row_metadata(
    entity_type: u32,
    metadata: &EntityTypeRuntimeMetadata,
) -> Option<Class0HostRow> {
    let row = *CLASS0_HOST_ROWS
        .iter()
        .find(|row| row.entity_type == entity_type)?;
    let initializer = metadata.initializer.as_ref()?;
    (initializer.behavior_choices.as_ref()
        == [BehaviorChoice {
            weight_rule_id: 1,
            weight_multiplier: 1,
            behavior_class_id: row.living_class,
        }]
        && initializer.behavior_rule_ref == row.behavior_rule_ref
        && initializer.alternate_behavior_class_ref == row.alternate_class
        && initializer.initializer_state_flags_raw == row.initializer_state_flags_raw
        && metadata.model_slots == [row.model; 4]
        && metadata.mass_raw == row.mass_raw
        && metadata.capability_flags == row.capability_flags
        && metadata.initial_health_raw == Some(row.health_raw)
        && metadata.accepted_hit_presentation_sound_id == RetailRuntimeValue::Known(None)
        && metadata.death_sound_id == RetailRuntimeValue::Known(row.death_sound_id)
        && metadata.constructor_sound_attachment_id == RetailRuntimeValue::Known(None)
        && metadata.generic_hit_sound_id == RetailRuntimeValue::Known(None)
        && metadata.common_mover_topology
            == RetailRuntimeValue::Known(CommonMoverComponentTopology {
                sub_k: row.sub_k != [0, 0],
                ..CommonMoverComponentTopology::default()
            })
        && (row.sub_k == [0, 0]
            || (metadata.model_variable_count_raw
                == RetailRuntimeValue::Known(row.model_variables)
                && metadata.common_mover_gkl_payloads
                    == RetailRuntimeValue::Known(CommonMoverGklPayloads {
                        sub_g: None,
                        sub_k: Some(row.sub_k),
                        sub_l: None,
                    })))
        && initializer.common_axis_descriptor == row.axis)
        .then_some(row)
}

/// Authenticate the cumulative Section-12 row used by the bounded adapter.
pub(crate) fn exact_level_one_type54_metadata(metadata: &EntityTypeRuntimeMetadata) -> bool {
    change_sea_level_metadata(LEVEL_ONE_TYPE54_ENTITY_TYPE, metadata)
}

/// Runtime networking fact needed by the synchronous scatter helper.
///
/// Retail always constructs request kind 2, but the accepted solo session has
/// networking disabled, making its `FUN_00469200(1, 2, request)` call an exact
/// no-op.  Other states remain unsupported rather than silently dropping a
/// packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseType54NetworkSession {
    SoloNetworkingDisabled,
    NetworkingEnabled,
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseType54NetworkDisposition {
    Kind2SuppressedBySoloSession,
}

/// Provenance of the class-38 `FUN_00405040` sea-level payload.
///
/// Retail tests the entity dword at `+0x88`: zero derives the payload from
/// live actor/model/sea inputs, while a nonzero dword supplies a different
/// authored path. The exact fresh Level-1 spawn-8 constructor publishes only
/// the proven derived source; explicit values remain represented so the
/// bounded adapter can reject them without conflating them with missing data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseType54SeaDeltaSource {
    DeriveFromActorModelAndSea,
    ExplicitPreShiftWords(i32),
}

/// Inner state published into the actor's Primary slot by `FUN_00405040`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainBaseType54SeaLevelTaskState {
    transition: SeaLevelTransition,
    elapsed_ms: u32,
    next_tick_sequence: u64,
}

impl MainBaseType54SeaLevelTaskState {
    pub(crate) fn new(delta_raw: i32) -> Self {
        Self {
            transition: SeaLevelTransition::new(delta_raw),
            elapsed_ms: 0,
            next_tick_sequence: 1,
        }
    }

    pub fn remaining_delta_raw(&self) -> i32 {
        self.transition.remaining()
    }

    pub const fn elapsed_ms(&self) -> u32 {
        self.elapsed_ms
    }

    pub(crate) const fn next_tick_sequence(&self) -> u64 {
        self.next_tick_sequence
    }

    /// Scheduler-owned `FUN_00401120` prefix, before the wrapper enters its
    /// callback phase.
    pub(crate) fn accumulate_elapsed_prefix(&mut self, elapsed_micros: u32) -> u32 {
        self.elapsed_ms = self.elapsed_ms.wrapping_add(elapsed_micros / 1_000);
        self.elapsed_ms
    }

    /// Terrain-owning `FUN_00405160` callback body. The actor-task wrapper must
    /// already have `in_callback == true` when this is invoked.
    pub(crate) fn tick_transition(
        &mut self,
        terrain: &mut TerrainGrid,
        elapsed_micros: u32,
    ) -> bool {
        self.transition.tick(terrain, elapsed_micros as i32)
    }

    pub(crate) fn advance_tick_sequence(&mut self) {
        self.next_tick_sequence = self
            .next_tick_sequence
            .checked_add(1)
            .expect("Type-54 sea-level task receipt space exhausted");
    }
}

/// Allocation + exact Primary-wrapper identity for one live sea-level task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MainBaseType54SeaLevelTaskLease {
    actor: MainBaseAbortActorLease,
    task_id: ActorTaskId,
}

impl MainBaseType54SeaLevelTaskLease {
    pub const fn actor(&self) -> MainBaseAbortActorLease {
        self.actor
    }

    pub(crate) const fn task_id(&self) -> ActorTaskId {
        self.task_id
    }
}

/// Linear authority for exactly one callback of the published Primary task.
///
/// This deliberately implements neither `Clone` nor `Copy`.  A continuing
/// callback consumes it and issues the next sequence; terminal completion
/// consumes it without replacement.
#[derive(Debug, PartialEq, Eq)]
pub struct MainBaseType54SeaLevelTickReceipt {
    lease: MainBaseType54SeaLevelTaskLease,
    sequence: u64,
}

impl MainBaseType54SeaLevelTickReceipt {
    pub const fn lease(&self) -> MainBaseType54SeaLevelTaskLease {
        self.lease
    }

    pub const fn sequence(&self) -> u64 {
        self.sequence
    }

    pub(crate) const fn issue(
        actor: MainBaseAbortActorLease,
        task_id: ActorTaskId,
        sequence: u64,
    ) -> Self {
        Self {
            lease: MainBaseType54SeaLevelTaskLease { actor, task_id },
            sequence,
        }
    }

    pub(crate) const fn into_parts(self) -> (MainBaseType54SeaLevelTaskLease, u64) {
        (self.lease, self.sequence)
    }

    /// Duplicate linear custody only for the isolated Main Base abort
    /// transaction.  The enclosing scheduler transaction keeps the original
    /// receipt inaccessible and commits or drops the coherent manager/owner
    /// fork as one unit.
    pub(crate) const fn fork_for_main_base_abort_transaction(&self) -> Self {
        Self {
            lease: self.lease,
            sequence: self.sequence,
        }
    }

    #[cfg(test)]
    pub(crate) const fn duplicate_for_test(&self) -> Self {
        Self {
            lease: self.lease,
            sequence: self.sequence,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MainBaseType54DeathOutcome {
    RemoteOwnedNoOp {
        entity_id: u32,
        entity_type: u32,
    },
    AlreadyDyingNoOp {
        entity_id: u32,
        entity_type: u32,
    },
    SeaLevelTaskPublished {
        entity_id: u32,
        sea_delta_raw: i32,
        network: MainBaseType54NetworkDisposition,
        tick_receipt: MainBaseType54SeaLevelTickReceipt,
    },
    /// The class-38 prefix and effects committed before Primary allocation.
    /// Its nonzero result then made the outer installer publish the unnamed
    /// fallback and clear Secondary, Tertiary, and Primary.  Generic death
    /// still returns to the Main Base sweep, so this is an acknowledged actor
    /// outcome rather than a retryable adapter error.
    InitializerFallbackAfterTaskAllocationFailure {
        entity_id: u32,
        sea_delta_raw: i32,
        network: MainBaseType54NetworkDisposition,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum MainBaseType54DeathAdvance {
    Advanced {
        outcome: MainBaseType54DeathOutcome,
        next_actor: Option<MainBaseAbortActorObservation>,
    },
    SuccessorUnavailableAfterCommit {
        outcome: MainBaseType54DeathOutcome,
    },
}

/// Missing evidence or custody before generic death's first mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseType54DeathBlock {
    EntityMissing,
    ActorLeaseMismatch {
        expected: MainBaseAbortActorLease,
        actual: MainBaseAbortActorLease,
    },
    NotOrdinaryRoute(crate::main_base_abort::MainBaseAbortActorRoute),
    NotFreshNewGameFirstWorld,
    NativeConstructorReceiptMismatch,
    PendingNativePrefix,
    UnsupportedEntityType {
        actual: u32,
    },
    UnauthenticatedSpawn {
        actual: Option<usize>,
    },
    TypeMetadataUnavailable,
    TypeMetadataMismatch,
    ActiveModelMismatch,
    InitialBehaviorMismatch,
    CurrentBehaviorContextAbsent,
    CurrentBehaviorContextMismatch,
    UnexpectedPublishedTask,
    RemoteOwnershipUnresolved,
    DyingStateUnresolved,
    ActiveModelExtentMismatch {
        actual: u16,
    },
    SeaDeltaSourceUnsupported(RetailRuntimeValue<MainBaseType54SeaDeltaSource>),
    NetworkSessionUnsupported(MainBaseType54NetworkSession),
    DeferredDestroyStateUnresolved,
    DeferredDestroyAlreadyPending,
    DeferredDestroyAlreadyQueued,
    /// Type85's meteors need the world's cache and tick.
    Type85WorldUnavailable,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MainBaseType54SeaLevelTickOutcome {
    Continuing {
        entity_id: u32,
        elapsed_ms: u32,
        remaining_delta_raw: i32,
        next_receipt: MainBaseType54SeaLevelTickReceipt,
    },
    DeferredDestroyStaged {
        entity_id: u32,
        elapsed_ms: u32,
        final_sea_level_raw: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseType54SeaLevelTickBlock {
    EntityMissing,
    ActorLeaseMismatch {
        expected: MainBaseAbortActorLease,
        actual: MainBaseAbortActorLease,
    },
    PrimaryTaskMissingOrReplaced,
    WrongTaskFamily,
    ReceiptSequenceMismatch {
        expected: u64,
        actual: u64,
    },
    DeferredDestroyStateUnresolved,
    DeferredDestroyAlreadyPending,
    DeferredDestroyAlreadyQueued,
    TaskVisitUnavailable,
}

#[derive(Debug, PartialEq, Eq)]
pub struct MainBaseType54SeaLevelTickFailure {
    pub receipt: MainBaseType54SeaLevelTickReceipt,
    pub error: MainBaseType54SeaLevelTickBlock,
}

/// Receipt-free observation of one Change-Sea-Level owner visit.
///
/// The next linear receipt is deliberately excluded from this public report.
/// A heterogeneous scheduler must keep that authority in private custody and
/// may publish only this copyable observation to its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseType54SeaLevelProductionOutcome {
    Continuing {
        entity_id: u32,
        elapsed_ms: u32,
        remaining_delta_raw: i32,
    },
    DeferredDestroyStaged {
        entity_id: u32,
        elapsed_ms: u32,
        final_sea_level_raw: i32,
    },
    Blocked {
        entity_id: u32,
        reason: MainBaseType54SeaLevelTickBlock,
    },
    Dropped {
        entity_id: u32,
        reason: MainBaseType54SeaLevelTickBlock,
    },
}

/// One exact Type-54 receipt visit, detached from manager traversal.
///
/// `retained_receipt` is the sole authority for a later callback. Continuing
/// visits replace the consumed receipt with the next sequence, retryable
/// evidence blocks return the unchanged receipt, and terminal or stale visits
/// return no authority.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MainBaseType54SeaLevelOwnerTick {
    pub(crate) outcome: MainBaseType54SeaLevelProductionOutcome,
    pub(crate) retained_receipt: Option<MainBaseType54SeaLevelTickReceipt>,
}

/// Tick one authenticated Change-Sea-Level owner at the live-list position
/// selected by an outer heterogeneous scheduler.
///
/// The authoritative terrain allocation is borrowed mutably only for this
/// visit. This callback consumes no process RNG and performs no manager-wide
/// traversal or deferred-destroy cleanup.
pub(crate) fn tick_main_base_type54_sea_level_owner(
    manager: &mut EntityManager,
    receipt: MainBaseType54SeaLevelTickReceipt,
    terrain: &mut TerrainGrid,
    elapsed_micros: u32,
) -> MainBaseType54SeaLevelOwnerTick {
    let entity_id = receipt.lease().actor().entity_id;
    match manager.tick_main_base_abort_type54_sea_level(receipt, terrain, elapsed_micros) {
        Ok(MainBaseType54SeaLevelTickOutcome::Continuing {
            entity_id,
            elapsed_ms,
            remaining_delta_raw,
            next_receipt,
        }) => MainBaseType54SeaLevelOwnerTick {
            outcome: MainBaseType54SeaLevelProductionOutcome::Continuing {
                entity_id,
                elapsed_ms,
                remaining_delta_raw,
            },
            retained_receipt: Some(next_receipt),
        },
        Ok(MainBaseType54SeaLevelTickOutcome::DeferredDestroyStaged {
            entity_id,
            elapsed_ms,
            final_sea_level_raw,
        }) => MainBaseType54SeaLevelOwnerTick {
            outcome: MainBaseType54SeaLevelProductionOutcome::DeferredDestroyStaged {
                entity_id,
                elapsed_ms,
                final_sea_level_raw,
            },
            retained_receipt: None,
        },
        Err(MainBaseType54SeaLevelTickFailure { receipt, error }) => {
            if type54_sea_level_tick_block_retains_receipt(error) {
                MainBaseType54SeaLevelOwnerTick {
                    outcome: MainBaseType54SeaLevelProductionOutcome::Blocked {
                        entity_id,
                        reason: error,
                    },
                    retained_receipt: Some(receipt),
                }
            } else {
                MainBaseType54SeaLevelOwnerTick {
                    outcome: MainBaseType54SeaLevelProductionOutcome::Dropped {
                        entity_id,
                        reason: error,
                    },
                    retained_receipt: None,
                }
            }
        }
    }
}

const fn type54_sea_level_tick_block_retains_receipt(
    reason: MainBaseType54SeaLevelTickBlock,
) -> bool {
    matches!(
        reason,
        MainBaseType54SeaLevelTickBlock::DeferredDestroyStateUnresolved
            | MainBaseType54SeaLevelTickBlock::TaskVisitUnavailable
    )
}

/// Exact class-38 Primary payload computed before task allocation.
pub fn change_sea_level_delta_raw(
    position_y_raw: i16,
    active_model_extent_raw: u16,
    terrain_header_sea_raw: i32,
) -> i32 {
    // FUN_00405040 performs a logical shift and then truncates through a
    // signed 16-bit temporary before subtracting it from the actor words.
    let sea_whole_raw = ((terrain_header_sea_raw as u32 >> 8) as u16) as i16 as i32;
    (position_y_raw as i32)
        .wrapping_sub(active_model_extent_raw as i32)
        .wrapping_sub(sea_whole_raw)
        .wrapping_shl(8)
}

#[cfg(test)]
pub(crate) use tests::{
    exact_type54_sea_level_owner_fixture, issue_exact_type54_sea_level_owner_receipt,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor_task_dispatcher::ActorTaskRuntime;
    use crate::actor_task_owner::{ActorTaskSlot, PreparedActorTask};
    use crate::entity::{Entity, EntityKind};
    use crate::entity_collision_state::RetailStateWord;

    /// Exact task-only input for sibling composite-scheduler tests.
    ///
    /// Allocation identity belongs to the manager containing this entity, so
    /// the paired receipt must be issued with
    /// [`issue_exact_type54_sea_level_owner_receipt`] after all mixed-family
    /// entities have been assembled.
    pub(crate) fn exact_type54_sea_level_owner_fixture(
        entity_id: u32,
        remaining_delta_raw: i32,
    ) -> (Entity, ActorTaskId) {
        let mut entity = Entity::unresolved_port_entity(
            entity_id,
            EntityKind::Enemy,
            LEVEL_ONE_TYPE54_ENTITY_TYPE,
        );
        entity.collision.state_flags_at_0x08 = RetailStateWord::exact(0);
        entity.collision.zero_scheduler_words_in_view();
        let task_id = entity.actor_tasks.replace_prepared(
            ActorTaskSlot::Primary,
            PreparedActorTask::new(ActorTaskRuntime::ChangeSeaLevel(
                MainBaseType54SeaLevelTaskState::new(remaining_delta_raw),
            )),
        );
        (entity, task_id)
    }

    /// Bind a task-only fixture to the allocation generation of its assembled
    /// manager and issue the first linear callback receipt.
    pub(crate) fn issue_exact_type54_sea_level_owner_receipt(
        manager: &EntityManager,
        entity_id: u32,
        task_id: ActorTaskId,
    ) -> MainBaseType54SeaLevelTickReceipt {
        let actor = manager
            .main_base_abort_actor_observation(entity_id)
            .expect("the exact Type-54 fixture must be live");
        MainBaseType54SeaLevelTickReceipt::issue(actor.lease, task_id, 1)
    }

    fn owner_fixture(
        remaining_delta_raw: i32,
    ) -> (EntityManager, MainBaseType54SeaLevelTickReceipt) {
        let (entity, task_id) =
            super::exact_type54_sea_level_owner_fixture(54, remaining_delta_raw);
        let manager = EntityManager::from_entities_for_test(vec![entity]);
        let receipt = super::issue_exact_type54_sea_level_owner_receipt(&manager, 54, task_id);
        (manager, receipt)
    }

    fn terrain(sea_level_raw: i32) -> TerrainGrid {
        TerrainGrid {
            header: [sea_level_raw, 0, 0, 0, 0],
            cells: Vec::new(),
        }
    }

    #[test]
    fn exact_level_one_payload_matches_static_retail_value() {
        assert_eq!(
            change_sea_level_delta_raw(-1_248, 256, -216_832),
            LEVEL_ONE_TYPE54_ACCEPTED_SEA_DELTA_RAW
        );
    }

    #[test]
    fn payload_truncates_logically_shifted_sea_dword_through_signed_word() {
        assert_eq!(change_sea_level_delta_raw(5, 2, 0x0100_0000), 3 << 8);
    }

    #[test]
    fn one_owner_tick_replaces_consumed_receipt_with_next_sequence() {
        let (mut manager, receipt) = owner_fixture(-1_000);
        let expected_lease = receipt.lease();
        let mut terrain = terrain(10_000);

        let tick =
            tick_main_base_type54_sea_level_owner(&mut manager, receipt, &mut terrain, 0x1_0000);

        assert_eq!(
            tick.outcome,
            MainBaseType54SeaLevelProductionOutcome::Continuing {
                entity_id: 54,
                elapsed_ms: 65,
                remaining_delta_raw: -200,
            }
        );
        let next_receipt = tick
            .retained_receipt
            .expect("a continuing callback must return only its next sequence");
        assert_eq!(next_receipt.lease(), expected_lease);
        assert_eq!(next_receipt.sequence(), 2);
        assert_eq!(terrain.header[0], 9_200);
        assert!(manager.pending_actor_deferred_destroy_ids().is_empty());
    }

    #[test]
    fn one_owner_terminal_tick_releases_receipt_before_later_sweep() {
        let (mut manager, receipt) = owner_fixture(-123);
        let mut terrain = terrain(10_000);

        let tick =
            tick_main_base_type54_sea_level_owner(&mut manager, receipt, &mut terrain, 0x1_0000);

        assert_eq!(
            tick,
            MainBaseType54SeaLevelOwnerTick {
                outcome: MainBaseType54SeaLevelProductionOutcome::DeferredDestroyStaged {
                    entity_id: 54,
                    elapsed_ms: 65,
                    final_sea_level_raw: 9_877,
                },
                retained_receipt: None,
            }
        );
        assert_eq!(manager.pending_actor_deferred_destroy_ids(), [54]);
        assert!(manager
            .retail_live_order_ids()
            .any(|entity_id| entity_id == 54));
    }

    #[test]
    fn one_owner_unresolved_deferred_state_blocks_and_retains_receipt() {
        let (mut manager, receipt) = owner_fixture(-123);
        let expected_lease = receipt.lease();
        manager
            .entity_mut_for_test(54)
            .unwrap()
            .collision
            .state_flags_at_0x08 = RetailStateWord::unknown();
        let mut terrain = terrain(10_000);

        let tick =
            tick_main_base_type54_sea_level_owner(&mut manager, receipt, &mut terrain, 0x1_0000);

        assert_eq!(
            tick.outcome,
            MainBaseType54SeaLevelProductionOutcome::Blocked {
                entity_id: 54,
                reason: MainBaseType54SeaLevelTickBlock::DeferredDestroyStateUnresolved,
            }
        );
        let retained = tick
            .retained_receipt
            .expect("an evidence block must preserve linear authority");
        assert_eq!(retained.lease(), expected_lease);
        assert_eq!(retained.sequence(), 1);
        assert_eq!(terrain.header[0], 10_000);
    }

    #[test]
    fn one_owner_replaced_task_drops_stale_receipt_without_mutating_terrain() {
        let (mut manager, receipt) = owner_fixture(-123);
        manager
            .entity_mut_for_test(54)
            .unwrap()
            .actor_tasks
            .replace_prepared(
                ActorTaskSlot::Primary,
                PreparedActorTask::new(ActorTaskRuntime::ChangeSeaLevel(
                    MainBaseType54SeaLevelTaskState::new(-123),
                )),
            );
        let mut terrain = terrain(10_000);

        let tick =
            tick_main_base_type54_sea_level_owner(&mut manager, receipt, &mut terrain, 0x1_0000);

        assert_eq!(
            tick,
            MainBaseType54SeaLevelOwnerTick {
                outcome: MainBaseType54SeaLevelProductionOutcome::Dropped {
                    entity_id: 54,
                    reason: MainBaseType54SeaLevelTickBlock::PrimaryTaskMissingOrReplaced,
                },
                retained_receipt: None,
            }
        );
        assert_eq!(terrain.header[0], 10_000);
        assert!(manager.pending_actor_deferred_destroy_ids().is_empty());
    }

    #[test]
    fn only_genuinely_retryable_blocks_retain_linear_authority() {
        assert!(type54_sea_level_tick_block_retains_receipt(
            MainBaseType54SeaLevelTickBlock::DeferredDestroyStateUnresolved
        ));
        assert!(type54_sea_level_tick_block_retains_receipt(
            MainBaseType54SeaLevelTickBlock::TaskVisitUnavailable
        ));

        for stale in [
            MainBaseType54SeaLevelTickBlock::EntityMissing,
            MainBaseType54SeaLevelTickBlock::ActorLeaseMismatch {
                expected: MainBaseAbortActorLease {
                    entity_id: 54,
                    allocation_identity: 1,
                },
                actual: MainBaseAbortActorLease {
                    entity_id: 54,
                    allocation_identity: 2,
                },
            },
            MainBaseType54SeaLevelTickBlock::PrimaryTaskMissingOrReplaced,
            MainBaseType54SeaLevelTickBlock::WrongTaskFamily,
            MainBaseType54SeaLevelTickBlock::ReceiptSequenceMismatch {
                expected: 2,
                actual: 1,
            },
            MainBaseType54SeaLevelTickBlock::DeferredDestroyAlreadyPending,
            MainBaseType54SeaLevelTickBlock::DeferredDestroyAlreadyQueued,
        ] {
            assert!(!type54_sea_level_tick_block_retains_receipt(stale));
        }
    }
}
