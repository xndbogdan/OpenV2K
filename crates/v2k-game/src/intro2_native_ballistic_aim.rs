//! Native Intro2 ballistic Aim and presentation-time projectile FIFO.
//!
//! The shared 2300/24650 transaction owns the action order. Unlike the flyer
//! adapter, cadence belongs to the allocation's native Sub-E; this host keeps
//! only immutable descriptor custody, queued 1EFD0 commands and transaction IDs.

use v2k_formats::collision::ProjectileEmitterDescriptor;

use crate::actor_task_dispatcher::ActorTaskRuntime;
use crate::actor_task_owner::{ActorTaskSlot, ActorTaskVisit};
use crate::aim_and_fire::{
    aim_and_fire_after_unwind, AimAndFireCallbackResult, AimAndFireFrameRequest,
    AimAndFireFrameResolution, AimAndFireTargetRuntimeState, AIM_AND_FIRE_DYING_STATE_BIT,
};
use crate::aim_and_fire_transaction::{
    AimAndFireEmitterAction, AimAndFireEmitterBlock, AimAndFireEmitterLease,
    AimAndFireEmitterMachine, AimAndFireEmitterPhase, AimAndFireEmitterPoll,
    AimAndFireEmitterProtocolError, AimAndFireEmitterResume, AimAndFireEmitterStartError,
    AimAndFireEmitterTransactionId,
};
use crate::common_mover::component_dispatch::CommonMoverDispatchMode;
use crate::common_mover::type9_attitude::Type9BodyBasis;
use crate::entity::Entity;
use crate::entity_collision_state::{EntityTypeRuntimeMetadata, RetailRuntimeValue};
use crate::generic_projectile_emitter::{
    GenericEmitterAction, GenericEmitterAppendRequest, GenericEmitterEntitySnapshot,
    GenericEmitterResume, GenericEmitterRuntime, GenericEmitterSourceRefreshPoint,
    GenericEmitterSpeedField, GenericEmitterTransactionId,
};
use crate::ordinary_type47_shot_math::{
    drain_intro2_flyer_transient_request, drain_type13_transient_request,
    evaluate_type47_aim_error, evaluate_type47_forward_half_space, resolve_ballistic_target_launch,
    Type47ShotMathError,
};
use crate::projectile_emitter::projectile_class_row;
use crate::world_fx::{
    Class38ParticleRequest, DescriptorParticleRequest, ParticleEnvironment, ParticleOwnerAtBirth,
    WorldFx,
};

const IMPACT_SUPPRESSION_STATE_BIT: u32 = 0x8000_0000;

/// Source-equivalent target emitter profiles; the FIFO records its allocation's
/// profile independently of descriptor equality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeBallisticProfileId {
    Type10,
    /// Ordinary Type5 rows on the Type10 owner: method 10 at table speed.
    Type5,
    /// Ordinary Type80/126 carriers on the Type10 owner: Type10's override.
    Type80,
    Type126,
    /// Ordinary Type55 guards and Type81 carriers: method 10 at table speed.
    Type55,
    Type81,
    /// Hive-born Type11: Type81's emitter with sound 81.
    Type11,
    /// Ordinary emitter-only Type43 shooters: method 10 at Type10's override.
    Type43,
    /// Ordinary Type35 meteor launchers: method 11 births a Type34 actor.
    Type35,
    /// World 47's Type2 walkers: method 25 births a Type69 tractor beam.
    Type2,
    /// Type107 (world 31) and Type121 (worlds 26/31/40): methods 18 and 13 at
    /// their 2000 override, each primary followed by E +17's method-15
    /// auxiliary command. Their E joints bind bank words 3 and 4.
    Type107,
    Type121,
    /// Ordinary Type38 ground shooters, the silent Type129 carriers and the
    /// Type119 walkers.
    Type38,
    Type129,
    Type119,
    /// World 32's Type32 walkers: Type119's emitter.
    Type32,
    Type16,
    /// Ordinary Type128 carriers on the Type16 owner: a silent emitter.
    Type128,
    Type58,
    Type94,
    Type57,
    Type122,
    Type30,
    /// Ordinary Type33 on the Type30 owner: method24 at the row's 1500.
    Type33,
    /// Ordinary Type29 on the Type10 owner: method24 at table speed.
    Type29,
    /// The Type21 swimmer on the fish owner: method24 at table speed.
    Type21,
    /// Types 19 and 117 on the fish owner, fired only when possessed.
    Type19,
    Type117,
    Type56,
    Type40,
    /// Types 31, 105 and 109 on the Type31 owner, fired only when possessed.
    Type31,
    Type105,
    Type109,
    Type18,
    Type76,
    Type77,
    /// Ordinary Type12 building-trashers and the Type127 carriers: method24
    /// at the row's 1500 override.
    Type12,
    Type127,
}

impl NativeBallisticProfileId {
    const fn method(self) -> u32 {
        match self {
            Self::Type10
            | Self::Type5
            | Self::Type80
            | Self::Type126
            | Self::Type55
            | Self::Type81
            | Self::Type11
            | Self::Type43
            | Self::Type38
            | Self::Type129
            | Self::Type119
            | Self::Type32 => 10,
            Self::Type16
            | Self::Type128
            | Self::Type58
            | Self::Type94
            | Self::Type30
            | Self::Type19
            | Self::Type117
            | Self::Type18 => 20,
            Self::Type57
            | Self::Type122
            | Self::Type76
            | Self::Type12
            | Self::Type127
            | Self::Type33
            | Self::Type29
            | Self::Type21 => 24,
            Self::Type56 | Self::Type77 | Self::Type31 | Self::Type105 => 30,
            Self::Type109 => 16,
            Self::Type40 => 1,
            Self::Type35 => 11,
            Self::Type2 => 25,
            Self::Type107 => 18,
            Self::Type121 => 13,
        }
    }
    const fn speed_override(self) -> i16 {
        match self {
            Self::Type10
            | Self::Type80
            | Self::Type126
            | Self::Type43
            | Self::Type38
            | Self::Type129
            | Self::Type119
            | Self::Type32
            | Self::Type12
            | Self::Type127
            | Self::Type33
            | Self::Type31
            | Self::Type105 => 1500,
            Self::Type107 | Self::Type121 => 2000,
            Self::Type5
            | Self::Type55
            | Self::Type81
            | Self::Type11
            | Self::Type16
            | Self::Type128
            | Self::Type58
            | Self::Type94
            | Self::Type57
            | Self::Type122
            | Self::Type30
            | Self::Type56
            | Self::Type40
            | Self::Type109
            | Self::Type18
            | Self::Type76
            | Self::Type77
            | Self::Type29
            | Self::Type21
            | Self::Type19
            | Self::Type117
            | Self::Type35
            | Self::Type2 => 0,
        }
    }
    fn table_speed(self) -> i16 {
        projectile_class_row(self.method())
            .expect("native ballistic method has a retail table row")
            .speed_raw as i16
    }
    fn launch_speed(self) -> i16 {
        match self.speed_override() {
            0 => self.table_speed(),
            speed => speed,
        }
    }
    fn particle_class(self) -> u8 {
        projectile_class_row(self.method())
            .expect("native ballistic method has a retail table row")
            .particle_class
    }
    const fn sound(self) -> u16 {
        match self {
            Self::Type40 | Self::Type128 | Self::Type81 | Self::Type35 => 0,
            Self::Type2 => 8,
            Self::Type107 => 88,
            Self::Type121 => 77,
            Self::Type10 | Self::Type5 | Self::Type80 | Self::Type55 | Self::Type11 => 81,
            Self::Type126 => 82,
            Self::Type43 => 68,
            Self::Type38 => 82,
            Self::Type129 => 0,
            Self::Type119 | Self::Type32 => 82,
            Self::Type16 => 81,
            Self::Type58 => 70,
            Self::Type94 => 69,
            Self::Type57 => 93,
            Self::Type122 | Self::Type56 => 70,
            Self::Type30 => 75,
            Self::Type33 | Self::Type31 | Self::Type105 => 105,
            Self::Type109 => 64,
            Self::Type29 => 70,
            Self::Type21 => 40,
            Self::Type19 => 70,
            Self::Type117 => 0,
            Self::Type18 => 69,
            Self::Type76 | Self::Type77 => 70,
            Self::Type12 | Self::Type127 => 82,
        }
    }
    const fn source_magic(self) -> u64 {
        match self {
            Self::Type10 => 0x5459_5031_3053_5243,
            Self::Type5 => 0x5459_5030_3553_5243,
            Self::Type80 => 0x5459_5038_3053_5243,
            Self::Type126 => 0x5459_3132_3653_5243,
            Self::Type55 => 0x5459_5035_3553_5243,
            Self::Type81 => 0x5459_5038_3153_5243,
            Self::Type11 => 0x5459_5031_3153_5243,
            Self::Type43 => 0x5459_5034_3353_5243,
            Self::Type35 => 0x5459_5033_3553_5243,
            Self::Type2 => 0x5459_5030_3253_5243,
            Self::Type107 => 0x5459_3130_3753_5243,
            Self::Type121 => 0x5459_3132_3153_5243,
            Self::Type38 => 0x5459_5033_3853_5243,
            Self::Type129 => 0x5459_3132_3953_5243,
            Self::Type119 => 0x5459_3131_3953_5243,
            Self::Type32 => 0x5459_5033_3253_5243,
            Self::Type16 => 0x5459_5031_3653_5243,
            Self::Type128 => 0x5459_3132_3853_5243,
            Self::Type58 => 0x5459_5035_3853_5243,
            Self::Type94 => 0x5459_5039_3453_5243,
            Self::Type57 => 0x5459_5035_3753_5243,
            Self::Type122 => 0x5459_3132_3253_5243,
            Self::Type56 => 0x5459_5035_3653_5243,
            Self::Type40 => 0x5459_5034_3053_5243,
            Self::Type31 => 0x5459_5033_3153_5243,
            Self::Type105 => 0x5459_3130_3553_5243,
            Self::Type109 => 0x5459_3130_3953_5243,
            Self::Type30 => 0x5459_5033_3053_5243,
            Self::Type33 => 0x5459_5033_3353_5243,
            Self::Type29 => 0x5459_5032_3953_5243,
            Self::Type21 => 0x5459_5032_3153_5243,
            Self::Type19 => 0x5459_5031_3953_5243,
            Self::Type117 => 0x5459_3131_3753_5243,
            Self::Type18 => 0x5459_5031_3853_5243,
            Self::Type76 => 0x5459_5037_3653_5243,
            Self::Type12 => 0x5459_5031_3253_5243,
            Self::Type127 => 0x5459_3132_3753_5243,
            Self::Type77 => 0x5459_5037_3753_5243,
        }
    }
    const fn target_magic(self) -> u64 {
        match self {
            Self::Type10 => 0x5459_5031_3054_4754,
            Self::Type5 => 0x5459_5030_3554_4754,
            Self::Type80 => 0x5459_5038_3054_4754,
            Self::Type126 => 0x5459_3132_3654_4754,
            Self::Type55 => 0x5459_5035_3554_4754,
            Self::Type81 => 0x5459_5038_3154_4754,
            Self::Type11 => 0x5459_5031_3154_4754,
            Self::Type43 => 0x5459_5034_3354_4754,
            Self::Type35 => 0x5459_5033_3554_4754,
            Self::Type2 => 0x5459_5030_3254_4754,
            Self::Type107 => 0x5459_3130_3754_4754,
            Self::Type121 => 0x5459_3132_3154_4754,
            Self::Type38 => 0x5459_5033_3854_4754,
            Self::Type129 => 0x5459_3132_3954_4754,
            Self::Type119 => 0x5459_3131_3954_4754,
            Self::Type32 => 0x5459_5033_3254_4754,
            Self::Type16 => 0x5459_5031_3654_4754,
            Self::Type128 => 0x5459_3132_3854_4754,
            Self::Type58 => 0x5459_5035_3854_4754,
            Self::Type94 => 0x5459_5039_3454_4754,
            Self::Type57 => 0x5459_5035_3754_4754,
            Self::Type122 => 0x5459_3132_3254_4754,
            Self::Type56 => 0x5459_5035_3654_4754,
            Self::Type40 => 0x5459_5034_3054_4754,
            Self::Type31 => 0x5459_5033_3154_4754,
            Self::Type105 => 0x5459_3130_3554_4754,
            Self::Type109 => 0x5459_3130_3954_4754,
            Self::Type30 => 0x5459_5033_3054_4754,
            Self::Type33 => 0x5459_5033_3354_4754,
            Self::Type29 => 0x5459_5032_3954_4754,
            Self::Type21 => 0x5459_5032_3154_4754,
            Self::Type19 => 0x5459_5031_3954_4754,
            Self::Type117 => 0x5459_3131_3754_4754,
            Self::Type18 => 0x5459_5031_3854_4754,
            Self::Type76 => 0x5459_5037_3654_4754,
            Self::Type12 => 0x5459_5031_3254_4754,
            Self::Type127 => 0x5459_3132_3754_4754,
            Self::Type77 => 0x5459_5037_3754_4754,
        }
    }
    fn accepts(self, descriptor: ProjectileEmitterDescriptor) -> bool {
        let (interval, spread, raw_word, threshold, axis) = match self {
            Self::Type10 => (300_000, 128, 44, 12_000, 3840),
            Self::Type5 => (300_000, 512, 48, 40_000, 5120),
            Self::Type80 | Self::Type126 => (300_000, 128, 44, 24_000, 5120),
            Self::Type55 => (600_000, 256, 46, 24_000, 5120),
            Self::Type81 | Self::Type11 => (600_000, 256, 46, 24_000, 7680),
            Self::Type43 => (300_000, 1024, 0, 65_535, 7680),
            Self::Type35 => (600_000, 65_535, 0, 65_535, 7680),
            Self::Type2 => (400_000, 256, 0, 30_000, 3072),
            Self::Type107 => (500_000, 4000, 16, 4000, 2560),
            Self::Type121 => (500_000, 4000, 8, 4000, 2560),
            Self::Type38 | Self::Type129 => (600_000, 256, 122, 4000, 5120),
            Self::Type119 | Self::Type32 => (800_000, 256, 48, 8000, 3840),
            Self::Type16 | Self::Type128 => (300_000, 100, 158, 16_000, 2560),
            Self::Type58 => (400_000, 256, 150, 16_000, 2560),
            Self::Type94 => (700_000, 256, 102, 12_000, 2304),
            Self::Type57 => (600_000, 256, 42, 16_000, 7680),
            Self::Type122 => (400_000, 100, 150, 12_000, 2560),
            Self::Type56 => (300_000, 64, 96, 32_000, 2560),
            Self::Type40 => (600_000, 256, 0, 16_000, 5120),
            Self::Type31 => (1_000_000, 256, 0, 4000, 2560),
            Self::Type105 => (600_000, 256, 0, 4000, 2560),
            Self::Type109 => (1_500_000, 100, 0, 20_000, 3072),
            Self::Type30 => (500_000, 512, 50, 25_000, 3840),
            Self::Type33 => (400_000, 256, 48, 12_000, 3072),
            Self::Type29 => (300_000, 200, 44, 8000, 3840),
            Self::Type21 => (1_200_000, 100, 38, 4000, 3072),
            Self::Type19 | Self::Type117 => (100_000, 200, 0, 8000, 3072),
            Self::Type18 => (500_000, 100, 156, 30_000, 3072),
            Self::Type76 => (150_000, 256, 114, 8000, 5120),
            Self::Type12 | Self::Type127 => (200_000, 256, 56, 4000, 3072),
            Self::Type77 => (300_000, 256, 168, 8000, 2560),
        };
        descriptor.projectile_method == self.method()
            && descriptor.sound_id == self.sound()
            && descriptor.random_interval_us == interval
            && descriptor.spread_raw == spread
            && descriptor.aim_threshold_raw == threshold
            && descriptor.target_axis_tolerance_raw == axis
            && descriptor.raw_word_at_0x12 == raw_word
            && descriptor.stochastic_gate_mode == 0
            && descriptor.variable_bindings == self.variable_bindings()
            && descriptor.alternate_emitter_raw == 0
            && descriptor.auxiliary_command == u8::from(self.auxiliary())
            && descriptor.speed_override_raw == self.speed_override()
    }
    /// E +17: a method-15 auxiliary command follows each primary.
    const fn auxiliary(self) -> bool {
        matches!(self, Self::Type107 | Self::Type121)
    }
    /// E +18..+1B, the bank words 09A80 binds to runtime +08/+00/+04/+0C.
    const fn variable_bindings(self) -> [u8; 4] {
        match self {
            Self::Type107 | Self::Type121 => [2, 3, 4, 0],
            _ => [0; 4],
        }
    }
    /// Runtime dwords +00/+04: authored bytes +19 and +1A.
    const fn joint_bindings(self) -> [Option<u64>; 2] {
        match self {
            Self::Type107 | Self::Type121 => [Some(3), Some(4)],
            _ => [None; 2],
        }
    }
}

pub(crate) mod sealed {
    pub trait Sealed {}
}

/// Implemented only by the actor-owned facades, which can access their private
/// native component receipt. No live cadence is reconstructed by this host.
pub(crate) trait NativeBallisticProfile: sealed::Sealed {
    const ID: NativeBallisticProfileId;
    fn allocation_authenticates(entity: &Entity) -> bool;
    fn graph_authenticates(entity: &Entity) -> bool;
    fn metadata_authenticates(metadata: &EntityTypeRuntimeMetadata) -> bool;
    fn emitter(entity: &Entity) -> Option<&GenericEmitterRuntime>;
    fn emitter_mut(entity: &mut Entity) -> Option<&mut GenericEmitterRuntime>;
    fn queue(entity: &Entity) -> Option<&NativeBallisticAimRuntime>;
    fn queue_slot_mut(entity: &mut Entity) -> &mut Option<NativeBallisticAimRuntime>;
}

/// Allocation-owned transient FIFO. Native Sub-E remains the sole cadence owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeBallisticAimRuntime {
    profile: NativeBallisticProfileId,
    projectile_descriptor: ProjectileEmitterDescriptor,
    transient_shots: Vec<GenericEmitterAppendRequest>,
    next_transaction_id: u64,
}

impl NativeBallisticAimRuntime {
    fn from_descriptor(
        profile: NativeBallisticProfileId,
        descriptor: ProjectileEmitterDescriptor,
    ) -> Option<Self> {
        if !profile.accepts(descriptor) {
            return None;
        }
        Some(Self {
            profile,
            projectile_descriptor: descriptor,
            transient_shots: Vec::new(),
            next_transaction_id: 1,
        })
    }

    pub const fn projectile_descriptor(&self) -> ProjectileEmitterDescriptor {
        self.projectile_descriptor
    }

    pub fn queued_shot_count(&self) -> usize {
        self.transient_shots.len()
    }

    pub fn transient_shots(&self) -> &[GenericEmitterAppendRequest] {
        &self.transient_shots
    }

    /// The gun-turret task's `4147A0` appends on the same E queue.
    pub(crate) fn transient_shots_mut(&mut self) -> &mut Vec<GenericEmitterAppendRequest> {
        &mut self.transient_shots
    }

    fn take_transaction_pair(
        &mut self,
    ) -> (AimAndFireEmitterTransactionId, GenericEmitterTransactionId) {
        let parent = self.next_transaction_id.max(1);
        let child = parent.wrapping_add(1).max(1);
        self.next_transaction_id = child.wrapping_add(1).max(1);
        (
            AimAndFireEmitterTransactionId::new(parent).expect("parent id is nonzero"),
            GenericEmitterTransactionId::new(child).expect("child id is nonzero"),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeBallisticAimError {
    EntityUnavailable,
    GraphMismatch,
    VisitUnavailable,
    TargetStateUnresolved,
    DescriptorMismatch,
    RuntimeUnavailable,
    RuntimeContractMismatch,
    BodyBasisUnresolved,
    TaskLeaseMismatch,
    MachineStart(AimAndFireEmitterStartError),
    MachineProtocol(AimAndFireEmitterProtocolError),
    MachineBlocked(AimAndFireEmitterBlock),
    ShotMath(Type47ShotMathError),
    ActionContractMismatch,
    CallbackWrapperDidNotSurvive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeBallisticAimTickOutcome {
    pub resolution: AimAndFireFrameResolution,
    pub queued_shots_added: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeBallisticShotDrainError {
    EntityUnavailable,
    RuntimeUnavailable,
    RuntimeContractMismatch,
    MalformedTransientRequest {
        index: usize,
    },
    ShotMath(Type47ShotMathError),
    ImpactSuppressionStateUnresolved,
    /// Method 11 births actors; its owner drains through its own constructor.
    ActorBirthMethod,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeBallisticShotDrainOutcome {
    pub consumed_requests: usize,
    pub materialized_particle_classes: Vec<u8>,
}

/// One possessed fire visit's words: the reader's held-fire time, the frame,
/// slot 0's repeat interval and budget, and the body's forward axis.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PossessedFire {
    pub fire_micros: u32,
    pub elapsed_micros: u32,
    pub interval_micros: u32,
    pub budget: i32,
    pub direction_raw: [i32; 3],
}

pub(crate) fn ensure_native_aim_runtime<P: NativeBallisticProfile>(
    entity: &mut Entity,
    metadata: Option<&EntityTypeRuntimeMetadata>,
) -> Result<(), NativeBallisticAimError> {
    let Some(metadata) = metadata else {
        return Err(NativeBallisticAimError::DescriptorMismatch);
    };
    let RetailRuntimeValue::Known(Some(descriptor)) = metadata.projectile_emitter_descriptor else {
        return Err(NativeBallisticAimError::DescriptorMismatch);
    };
    if !P::allocation_authenticates(entity) {
        return Err(NativeBallisticAimError::GraphMismatch);
    }
    if !P::metadata_authenticates(metadata) {
        return Err(NativeBallisticAimError::DescriptorMismatch);
    }
    if !native_emitter_shape::<P>(entity) {
        return Err(NativeBallisticAimError::RuntimeContractMismatch);
    }
    if let Some(runtime) = P::queue(entity) {
        return if runtime.profile == P::ID
            && runtime.projectile_descriptor == descriptor
            && P::ID.accepts(descriptor)
        {
            Ok(())
        } else {
            Err(NativeBallisticAimError::RuntimeContractMismatch)
        };
    }
    *P::queue_slot_mut(entity) = Some(
        NativeBallisticAimRuntime::from_descriptor(P::ID, descriptor)
            .ok_or(NativeBallisticAimError::DescriptorMismatch)?,
    );
    Ok(())
}

pub(crate) fn tick_native_aim<P: NativeBallisticProfile>(
    dispatch_mode: CommonMoverDispatchMode,
    manager: &mut crate::entity::EntityManager,
    world_fx: &mut WorldFx,
    entity_id: u32,
    elapsed_micros: u32,
    metadata: Option<&EntityTypeRuntimeMetadata>,
) -> Result<NativeBallisticAimTickOutcome, NativeBallisticAimError> {
    // E870 passes mode 1: the generic wrapper still ages Aim, but 2300
    // returns before reading its target or any projectile/emitter state.
    if dispatch_mode == CommonMoverDispatchMode::Restricted {
        let entity = manager
            .entity_mut(entity_id)
            .ok_or(NativeBallisticAimError::EntityUnavailable)?;
        authenticate_aim_owner::<P>(entity, false)?;
        let task_id = entity
            .actor_tasks
            .task_in_slot(ActorTaskSlot::Tertiary)
            .ok_or(NativeBallisticAimError::VisitUnavailable)?;
        let visit = ActorTaskVisit {
            slot: ActorTaskSlot::Tertiary,
            task_id,
        };
        let prefix = entity
            .actor_tasks
            .begin_exact_visit_with(visit, |task| {
                let ActorTaskRuntime::AimAndFire(task) = task else {
                    unreachable!("authenticated native Tertiary is AimAndFire");
                };
                task.before_callback(elapsed_micros)
            })
            .ok_or(NativeBallisticAimError::VisitUnavailable)?;
        if !entity.actor_tasks.finish_exact_visit(visit) {
            return Err(NativeBallisticAimError::CallbackWrapperDidNotSurvive);
        }
        return Ok(NativeBallisticAimTickOutcome {
            resolution: aim_and_fire_after_unwind(prefix, AimAndFireCallbackResult::Zero),
            queued_shots_added: 0,
        });
    }
    let (
        task_visit,
        target_entity_id,
        owner_position_raw,
        descriptor,
        emitter_runtime,
        queued_before,
        parent_id,
        child_id,
        prefix,
        private_state,
        source_allocation_identity,
        target_allocation_identity,
    ) = {
        let Some(entity) = manager.entity_mut(entity_id) else {
            return Err(NativeBallisticAimError::EntityUnavailable);
        };
        authenticate_aim_owner::<P>(entity, false)?;
        ensure_native_aim_runtime::<P>(entity, metadata)?;
        let Some(task_id) = entity.actor_tasks.task_in_slot(ActorTaskSlot::Tertiary) else {
            return Err(NativeBallisticAimError::VisitUnavailable);
        };
        let task_visit = ActorTaskVisit {
            slot: ActorTaskSlot::Tertiary,
            task_id,
        };
        let Some(ActorTaskRuntime::AimAndFire(state)) =
            entity.actor_task_state(ActorTaskSlot::Tertiary)
        else {
            return Err(NativeBallisticAimError::GraphMismatch);
        };
        let target_entity_id = state.private_state().target_entity_id();
        let owner_position_raw = entity.position_raw();
        let runtime = P::queue_slot_mut(entity)
            .as_mut()
            .ok_or(NativeBallisticAimError::RuntimeUnavailable)?;
        if runtime.profile != P::ID || !P::ID.accepts(runtime.projectile_descriptor) {
            return Err(NativeBallisticAimError::RuntimeContractMismatch);
        }
        let (parent_id, child_id) = runtime.take_transaction_pair();
        let descriptor = runtime.projectile_descriptor;
        let queued_before = runtime.transient_shots.len();
        let emitter_runtime =
            *P::emitter(entity).ok_or(NativeBallisticAimError::RuntimeUnavailable)?;
        let source_allocation_identity = transaction_scoped_allocation_identity(
            parent_id.get(),
            entity_id,
            P::ID.source_magic(),
        );
        let target_allocation_identity = transaction_scoped_allocation_identity(
            child_id.get(),
            target_entity_id,
            P::ID.target_magic(),
        );
        let (prefix, private_state) = entity
            .actor_tasks
            .begin_exact_visit_with(task_visit, |task| {
                let ActorTaskRuntime::AimAndFire(task) = task else {
                    unreachable!("authenticated native Tertiary is AimAndFire");
                };
                let private_state = task.private_state();
                (task.before_callback(elapsed_micros), private_state)
            })
            .ok_or(NativeBallisticAimError::VisitUnavailable)?;
        (
            task_visit,
            target_entity_id,
            owner_position_raw,
            descriptor,
            emitter_runtime,
            queued_before,
            parent_id,
            child_id,
            prefix,
            private_state,
            source_allocation_identity,
            target_allocation_identity,
        )
    };

    let callback = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let target_state = aim_target_runtime_state(manager, target_entity_id)?;
        let lease = AimAndFireEmitterLease {
            owner_entity_id: entity_id,
            task_visit,
        };
        let mut machine = AimAndFireEmitterMachine::start(
            parent_id,
            child_id,
            lease,
            prefix,
            private_state,
            AimAndFireFrameRequest {
                owner_entity_id: entity_id,
                elapsed_micros,
                scheduler_mode: 0,
                target_state,
                owner_sound_position_raw: Some(owner_position_raw),
                sub_e_descriptor: Some(descriptor),
                emitter_runtime,
            },
        )
        .map_err(NativeBallisticAimError::MachineStart)?;
        drive_aim_machine::<P>(
            &mut machine,
            manager,
            world_fx,
            entity_id,
            task_visit,
            child_id,
            source_allocation_identity,
            target_allocation_identity,
        )
    }));

    let survived = manager
        .entity_mut(entity_id)
        .is_some_and(|entity| entity.actor_tasks.finish_exact_visit(task_visit));
    let completion = match callback {
        Ok(result) => result?,
        Err(payload) => std::panic::resume_unwind(payload),
    };
    if !survived {
        return Err(NativeBallisticAimError::CallbackWrapperDidNotSurvive);
    }
    let queued_after = manager
        .iter_all()
        .find(|entity| entity.id == entity_id)
        .and_then(|entity| P::queue(entity))
        .map(|runtime| runtime.transient_shots.len())
        .unwrap_or(queued_before);
    Ok(NativeBallisticAimTickOutcome {
        resolution: aim_and_fire_after_unwind(
            completion.committed_prefix,
            completion.callback_result,
        ),
        queued_shots_added: queued_after.saturating_sub(queued_before),
    })
}

/// Drain the entity-owned FIFO and materialize the authored projectile class.
///
/// `FUN_00411400` consumes every queued command even when `FUN_00440A60`
/// rejects a birth. Style, task wrappers, and later C690
/// graphs are irrelevant once the transient exists. The source allocation
/// retains its own descriptor and cadence across task replacement.
pub(crate) fn drain_native_shots<P: NativeBallisticProfile>(
    manager: &mut crate::entity::EntityManager,
    world_fx: &mut WorldFx,
    source_entity_id: u32,
    environment: ParticleEnvironment<'_>,
    retail_tick: u32,
) -> Result<NativeBallisticShotDrainOutcome, NativeBallisticShotDrainError> {
    if matches!(
        P::ID,
        NativeBallisticProfileId::Type35 | NativeBallisticProfileId::Type2
    ) {
        return Err(NativeBallisticShotDrainError::ActorBirthMethod);
    }
    let NativeShotSolutions {
        solutions,
        auxiliary,
        suppresses_impact_damage,
        owner_entity_type,
    } = take_native_shot_solutions::<P>(manager, source_entity_id)?;
    let consumed_requests = solutions.len();
    let mut materialized_particle_classes = Vec::with_capacity(solutions.len());
    for (solution, auxiliary) in solutions.into_iter().zip(auxiliary) {
        let particle_class = match P::ID {
            // 4E770 sends methods 13, 15 and 18 through 410B0.
            NativeBallisticProfileId::Type107 | NativeBallisticProfileId::Type121 => world_fx
                .materialize_combat_projectile_410b0(
                    DescriptorParticleRequest {
                        source_class: if auxiliary {
                            projectile_class_row(
                                crate::generic_projectile_emitter::GENERIC_PROJECTILE_AUXILIARY_METHOD,
                            )
                            .expect("method 15 is an authored row")
                            .particle_class
                        } else {
                            P::ID.particle_class()
                        },
                        position_raw: solution.position_raw,
                        velocity_raw: solution.velocity_raw,
                        owner: Some(ParticleOwnerAtBirth {
                            entity_id: source_entity_id,
                            entity_type: owner_entity_type,
                        }),
                        suppresses_impact_damage,
                    },
                    environment,
                    retail_tick,
                )
                .map(|birth| birth.particle_class),
            // 410B0 precedes 40A60 for method 10. At/below the sea plane
            // it substitutes class 46 and subtracts 100 from the 40A60
            // input; class46's +0x28 bias restores those units.
            NativeBallisticProfileId::Type10
            | NativeBallisticProfileId::Type5
            | NativeBallisticProfileId::Type80
            | NativeBallisticProfileId::Type126
            | NativeBallisticProfileId::Type55
            | NativeBallisticProfileId::Type81
            | NativeBallisticProfileId::Type11
            | NativeBallisticProfileId::Type43
            | NativeBallisticProfileId::Type38
            | NativeBallisticProfileId::Type129
            | NativeBallisticProfileId::Type119
            | NativeBallisticProfileId::Type32 => world_fx
                .materialize_class_38_request(
                    Class38ParticleRequest {
                        position_raw: solution.position_raw,
                        velocity_raw: solution.velocity_raw,
                        owner_entity_id: source_entity_id,
                        owner_entity_type,
                        suppresses_impact_damage,
                    },
                    environment,
                    retail_tick,
                )
                .map(|birth| birth.particle_class),
            NativeBallisticProfileId::Type16
            | NativeBallisticProfileId::Type128
            | NativeBallisticProfileId::Type58
            | NativeBallisticProfileId::Type94
            | NativeBallisticProfileId::Type57
            | NativeBallisticProfileId::Type122
            | NativeBallisticProfileId::Type30
            | NativeBallisticProfileId::Type56
            | NativeBallisticProfileId::Type40
            | NativeBallisticProfileId::Type31
            | NativeBallisticProfileId::Type105
            | NativeBallisticProfileId::Type109
            | NativeBallisticProfileId::Type18
            | NativeBallisticProfileId::Type76
            | NativeBallisticProfileId::Type77
            | NativeBallisticProfileId::Type12
            | NativeBallisticProfileId::Type127
            | NativeBallisticProfileId::Type33
            | NativeBallisticProfileId::Type29
            | NativeBallisticProfileId::Type21
            | NativeBallisticProfileId::Type19
            | NativeBallisticProfileId::Type117 => world_fx
                .materialize_descriptor_particle_request(
                    DescriptorParticleRequest {
                        source_class: P::ID.particle_class(),
                        position_raw: solution.position_raw,
                        velocity_raw: solution.velocity_raw,
                        owner: Some(ParticleOwnerAtBirth {
                            entity_id: source_entity_id,
                            entity_type: owner_entity_type,
                        }),
                        suppresses_impact_damage,
                    },
                    environment,
                    retail_tick,
                )
                .map(|_| P::ID.particle_class()),
            NativeBallisticProfileId::Type35 | NativeBallisticProfileId::Type2 => {
                unreachable!("rejected above")
            }
        };
        if let Some(particle_class) = particle_class {
            materialized_particle_classes.push(particle_class);
        }
    }
    Ok(NativeBallisticShotDrainOutcome {
        consumed_requests,
        materialized_particle_classes,
    })
}

/// The FIFO's 11400 solutions, consumed from the source allocation.
pub(crate) struct NativeShotSolutions {
    pub solutions: Vec<crate::ordinary_type47_shot_math::Type47TransientDrainSolution>,
    /// Which solutions are method-15 auxiliary commands.
    pub auxiliary: Vec<bool>,
    pub suppresses_impact_damage: bool,
    pub owner_entity_type: u8,
}

/// Validate and consume every queued command, returning 44E770's inputs.
pub(crate) fn take_native_shot_solutions<P: NativeBallisticProfile>(
    manager: &mut crate::entity::EntityManager,
    source_entity_id: u32,
) -> Result<NativeShotSolutions, NativeBallisticShotDrainError> {
    let (solutions, auxiliary, suppresses_impact_damage, owner_entity_type) = {
        let entity = manager
            .iter_all()
            .find(|entity| entity.id == source_entity_id)
            .ok_or(NativeBallisticShotDrainError::EntityUnavailable)?;
        if !P::allocation_authenticates(entity) || !native_emitter_shape::<P>(entity) {
            return Err(NativeBallisticShotDrainError::RuntimeContractMismatch);
        }
        let runtime = P::queue(entity).ok_or(NativeBallisticShotDrainError::RuntimeUnavailable)?;
        if runtime.profile != P::ID || !P::ID.accepts(runtime.projectile_descriptor) {
            return Err(NativeBallisticShotDrainError::RuntimeContractMismatch);
        }
        if runtime.transient_shots.is_empty() {
            return Ok(NativeShotSolutions {
                solutions: Vec::new(),
                auxiliary: Vec::new(),
                suppresses_impact_damage: false,
                owner_entity_type: entity.entity_type as u8,
            });
        }
        let suppression = match entity
            .collision
            .state_flags_at_0x08
            .masked(IMPACT_SUPPRESSION_STATE_BIT)
        {
            RetailRuntimeValue::Known(value) => value != 0,
            RetailRuntimeValue::Unresolved => {
                return Err(NativeBallisticShotDrainError::ImpactSuppressionStateUnresolved);
            }
        };
        let mut solutions = Vec::with_capacity(runtime.transient_shots.len());
        let mut auxiliary = Vec::with_capacity(runtime.transient_shots.len());
        for (index, request) in runtime.transient_shots.iter().copied().enumerate() {
            if !is_exact_transient_request::<P>(source_entity_id, request) {
                return Err(NativeBallisticShotDrainError::MalformedTransientRequest { index });
            }
            // 11400 launches from the selector's stamp, else the centre.
            let origin = entity.emitter_muzzles[usize::from(request.emitter_selector)]
                .unwrap_or(entity.position_raw());
            if request.auxiliary {
                // Method 15's row {0, 1, 32, 0} adds the source's velocity
                // to a zero direction: its unwritten speed never reaches it.
                auxiliary.push(true);
                solutions.push(
                    crate::ordinary_type47_shot_math::Type47TransientDrainSolution {
                        position_raw: origin,
                        velocity_raw: entity.velocity_raw(),
                    },
                );
                continue;
            }
            auxiliary.push(false);
            solutions.push(
                match P::ID {
                    // Method 10's leading dword is 1: 4E770 applies only
                    // positive closing-speed boost, without adding source velocity.
                    NativeBallisticProfileId::Type10
                    | NativeBallisticProfileId::Type5
                    | NativeBallisticProfileId::Type80
                    | NativeBallisticProfileId::Type126
                    | NativeBallisticProfileId::Type55
                    | NativeBallisticProfileId::Type81
                    | NativeBallisticProfileId::Type11
                    | NativeBallisticProfileId::Type43
                    | NativeBallisticProfileId::Type38
                    | NativeBallisticProfileId::Type129
                    | NativeBallisticProfileId::Type119
                    | NativeBallisticProfileId::Type32 => {
                        drain_type13_transient_request(request, origin, entity.velocity_raw())
                    }
                    NativeBallisticProfileId::Type16
                    | NativeBallisticProfileId::Type128
                    | NativeBallisticProfileId::Type58
                    | NativeBallisticProfileId::Type94
                    | NativeBallisticProfileId::Type57
                    | NativeBallisticProfileId::Type122
                    | NativeBallisticProfileId::Type30
                    | NativeBallisticProfileId::Type56
                    | NativeBallisticProfileId::Type40
                    | NativeBallisticProfileId::Type31
                    | NativeBallisticProfileId::Type105
                    | NativeBallisticProfileId::Type18
                    | NativeBallisticProfileId::Type76
                    | NativeBallisticProfileId::Type77
                    | NativeBallisticProfileId::Type12
                    | NativeBallisticProfileId::Type127
                    | NativeBallisticProfileId::Type33
                    | NativeBallisticProfileId::Type29
                    | NativeBallisticProfileId::Type21
                    | NativeBallisticProfileId::Type19
                    | NativeBallisticProfileId::Type117 => {
                        drain_intro2_flyer_transient_request(request, origin, entity.velocity_raw())
                    }
                    // Method 16's row has a leading 0 too.
                    NativeBallisticProfileId::Type109 => {
                        crate::ordinary_type47_shot_math::drain_transient_with_method_row(
                            request,
                            origin,
                            entity.velocity_raw(),
                            projectile_class_row(16).expect("method 16 is an authored row"),
                        )
                    }
                    // Method 11's leading dword is 0: drain adds source velocity.
                    NativeBallisticProfileId::Type35 => {
                        crate::ordinary_type47_shot_math::drain_transient_with_method_row(
                            request,
                            origin,
                            entity.velocity_raw(),
                            projectile_class_row(11).expect("method 11 is an authored row"),
                        )
                    }
                    // Method 25's leading dword is 0 too, at the table's speed 1.
                    NativeBallisticProfileId::Type2 => {
                        crate::ordinary_type47_shot_math::drain_transient_with_method_row(
                            request,
                            origin,
                            entity.velocity_raw(),
                            projectile_class_row(25).expect("method 25 is an authored row"),
                        )
                    }
                    // Method 18 adds source velocity (leading 0); method 13
                    // boosts by the closing speed (leading 1).
                    NativeBallisticProfileId::Type107 | NativeBallisticProfileId::Type121 => {
                        crate::ordinary_type47_shot_math::drain_transient_with_method_row(
                            request,
                            origin,
                            entity.velocity_raw(),
                            projectile_class_row(P::ID.method()).expect("an authored row"),
                        )
                    }
                }
                .map_err(NativeBallisticShotDrainError::ShotMath)?,
            );
        }
        (solutions, auxiliary, suppression, entity.entity_type as u8)
    };

    let queued = {
        let entity = manager
            .entity_mut(source_entity_id)
            .ok_or(NativeBallisticShotDrainError::EntityUnavailable)?;
        let runtime = P::queue_slot_mut(entity)
            .as_mut()
            .ok_or(NativeBallisticShotDrainError::RuntimeUnavailable)?;
        std::mem::take(&mut runtime.transient_shots)
    };
    debug_assert_eq!(queued.len(), solutions.len());
    Ok(NativeShotSolutions {
        solutions,
        auxiliary,
        suppresses_impact_damage,
        owner_entity_type,
    })
}

fn drive_aim_machine<P: NativeBallisticProfile>(
    machine: &mut AimAndFireEmitterMachine,
    manager: &mut crate::entity::EntityManager,
    world_fx: &mut WorldFx,
    entity_id: u32,
    task_visit: ActorTaskVisit,
    child_transaction_id: GenericEmitterTransactionId,
    source_allocation_identity: u64,
    target_allocation_identity: u64,
) -> Result<crate::aim_and_fire_transaction::AimAndFireEmitterCompletion, NativeBallisticAimError> {
    loop {
        match machine.poll() {
            AimAndFireEmitterPoll::Action(issued) => {
                let action_phase = issued.action.phase();
                let expected_lease = AimAndFireEmitterLease {
                    owner_entity_id: entity_id,
                    task_visit,
                };
                if issued.action.lease() != expected_lease {
                    return Err(NativeBallisticAimError::TaskLeaseMismatch);
                }
                revalidate_active_owner::<P>(manager, entity_id, task_visit)?;
                let response = match issued.action {
                    AimAndFireEmitterAction::GenericEmitter {
                        phase,
                        child_transaction_id: actual_child,
                        action,
                        ..
                    } if actual_child == child_transaction_id
                        && phase == AimAndFireEmitterPhase::GenericEmitter(action.phase()) =>
                    {
                        let response = handle_generic_action::<P>(
                            manager,
                            world_fx,
                            entity_id,
                            task_visit,
                            action,
                            source_allocation_identity,
                            target_allocation_identity,
                        )?;
                        AimAndFireEmitterResume::GenericEmitter {
                            phase,
                            child_transaction_id,
                            response,
                        }
                    }
                    _ => return Err(NativeBallisticAimError::ActionContractMismatch),
                };
                let _ = action_phase;
                machine
                    .resume(issued.receipt, response)
                    .map_err(|failure| NativeBallisticAimError::MachineProtocol(failure.error))?;
            }
            AimAndFireEmitterPoll::Awaiting(_) => {
                return Err(NativeBallisticAimError::ActionContractMismatch);
            }
            AimAndFireEmitterPoll::Blocked(block) => {
                return Err(NativeBallisticAimError::MachineBlocked(block));
            }
            AimAndFireEmitterPoll::Complete(completion) => return Ok(completion),
        }
    }
}

fn handle_generic_action<P: NativeBallisticProfile>(
    manager: &mut crate::entity::EntityManager,
    world_fx: &mut WorldFx,
    entity_id: u32,
    task_visit: ActorTaskVisit,
    action: GenericEmitterAction,
    source_allocation_identity: u64,
    target_allocation_identity: u64,
) -> Result<GenericEmitterResume, NativeBallisticAimError> {
    let phase = action.phase();
    let source = manager
        .iter_all()
        .find(|entity| entity.id == entity_id)
        .ok_or(NativeBallisticAimError::EntityUnavailable)?;
    let descriptor = P::queue(source)
        .ok_or(NativeBallisticAimError::RuntimeUnavailable)?
        .projectile_descriptor;
    let target_entity_id = {
        let entity = manager
            .iter_all()
            .find(|entity| entity.id == entity_id)
            .ok_or(NativeBallisticAimError::EntityUnavailable)?;
        let Some(ActorTaskRuntime::AimAndFire(state)) =
            entity.actor_task_state(ActorTaskSlot::Tertiary)
        else {
            return Err(NativeBallisticAimError::GraphMismatch);
        };
        state.private_state().target_entity_id()
    };
    match action {
        GenericEmitterAction::LookupEntity { handle, .. } => {
            let entity = if handle == entity_id {
                manager
                    .iter_all()
                    .find(|entity| entity.id == handle && entity.active)
                    .map(|entity| entity_snapshot(entity, source_allocation_identity))
            } else if handle == target_entity_id {
                let target = manager
                    .iter_all()
                    .find(|entity| entity.id == handle && entity.active);
                target.map(|entity| entity_snapshot(entity, target_allocation_identity))
            } else {
                return Err(NativeBallisticAimError::ActionContractMismatch);
            };
            Ok(GenericEmitterResume::EntityLookupResolved { phase, entity })
        }
        GenericEmitterAction::CommitInitialCadence { write, .. } => {
            let expected_after = if write.before_raw < 1 {
                0i32.wrapping_sub(write.elapsed_us as i32)
            } else {
                write.before_raw.wrapping_sub(write.elapsed_us as i32)
            };
            let entity = manager
                .entity_mut(entity_id)
                .ok_or(NativeBallisticAimError::EntityUnavailable)?;
            authenticate_aim_owner::<P>(entity, true)?;
            let runtime =
                P::emitter_mut(entity).ok_or(NativeBallisticAimError::RuntimeUnavailable)?;
            if runtime.cadence_raw != write.before_raw || write.after_raw != expected_after {
                return Err(NativeBallisticAimError::RuntimeContractMismatch);
            }
            runtime.cadence_raw = write.after_raw;
            Ok(GenericEmitterResume::Acknowledged { phase })
        }
        GenericEmitterAction::DrawSharedRandom { .. } => Ok(GenericEmitterResume::RandomDrawn {
            phase,
            value: u32::from(world_fx.next_shared_retail_random_u16()),
        }),
        GenericEmitterAction::RefreshCachedSource {
            source_handle,
            allocation_identity,
            point,
            ..
        } => {
            if source_handle != entity_id
                || allocation_identity != source_allocation_identity
                || !matches!(
                    point,
                    GenericEmitterSourceRefreshPoint::TargetAxisGate
                        | GenericEmitterSourceRefreshPoint::TargetShot
                )
            {
                return Err(NativeBallisticAimError::ActionContractMismatch);
            }
            let entity = manager
                .iter_all()
                .find(|entity| entity.id == entity_id && entity.active)
                .ok_or(NativeBallisticAimError::EntityUnavailable)?;
            authenticate_aim_owner::<P>(entity, true)?;
            Ok(GenericEmitterResume::CachedSourceRefreshed {
                phase,
                entity: Some(entity_snapshot(entity, source_allocation_identity)),
            })
        }
        GenericEmitterAction::EvaluateAim {
            source_handle,
            target_position_raw,
            ..
        } => {
            let source = source_for_math::<P>(manager, entity_id, source_handle, task_visit)?;
            let basis = retained_aim_basis(source)?;
            Ok(GenericEmitterResume::AimEvaluated {
                phase,
                error_raw: i32::from(evaluate_type47_aim_error(
                    source.position_raw(),
                    basis.lateral,
                    basis.forward,
                    target_position_raw,
                )),
            })
        }
        GenericEmitterAction::EvaluateForwardHalfSpace {
            source_handle,
            target_position_raw,
            ..
        } => {
            let source = source_for_math::<P>(manager, entity_id, source_handle, task_visit)?;
            let basis = retained_aim_basis(source)?;
            Ok(GenericEmitterResume::ForwardHalfSpaceEvaluated {
                phase,
                in_forward_half_space: evaluate_type47_forward_half_space(
                    source.position_raw(),
                    basis.forward,
                    target_position_raw,
                ),
            })
        }
        GenericEmitterAction::ResolveTargetLaunch { request, .. } => {
            if request.cached_source.handle != entity_id
                || request.cached_source.allocation_identity != source_allocation_identity
                || request.projectile_method != P::ID.method()
                || request.speed_override_raw != P::ID.speed_override()
                || request.current_target.is_some_and(|target| {
                    target.handle != target_entity_id
                        || target.allocation_identity != target_allocation_identity
                })
            {
                return Err(NativeBallisticAimError::ActionContractMismatch);
            }
            let solution = resolve_ballistic_target_launch(request, P::ID.table_speed())
                .map_err(NativeBallisticAimError::ShotMath)?;
            Ok(GenericEmitterResume::TargetLaunchResolved { phase, solution })
        }
        GenericEmitterAction::AppendTransient { request, .. } => {
            if !is_exact_transient_request::<P>(entity_id, request) {
                return Err(NativeBallisticAimError::ActionContractMismatch);
            }
            let entity = manager
                .entity_mut(entity_id)
                .ok_or(NativeBallisticAimError::EntityUnavailable)?;
            authenticate_aim_owner::<P>(entity, true)?;
            P::queue_slot_mut(entity)
                .as_mut()
                .ok_or(NativeBallisticAimError::RuntimeUnavailable)?
                .transient_shots
                .push(request);
            entity.shot_appended_4147a0(world_fx);
            Ok(GenericEmitterResume::AppendReturned {
                phase,
                result_raw: 0,
            })
        }
        GenericEmitterAction::CommitTargetCadence { write, .. } => {
            if write.interval_us != descriptor.random_interval_us
                || write.cadence_after_raw
                    != write
                        .cadence_before_raw
                        .wrapping_add(write.interval_us as i32)
                || write.time_offset_after_raw
                    != write
                        .time_offset_before_raw
                        .wrapping_add(write.interval_us as i32)
            {
                return Err(NativeBallisticAimError::RuntimeContractMismatch);
            }
            let entity = manager
                .entity_mut(entity_id)
                .ok_or(NativeBallisticAimError::EntityUnavailable)?;
            authenticate_aim_owner::<P>(entity, true)?;
            let runtime =
                P::emitter_mut(entity).ok_or(NativeBallisticAimError::RuntimeUnavailable)?;
            if runtime.cadence_raw != write.cadence_before_raw {
                return Err(NativeBallisticAimError::RuntimeContractMismatch);
            }
            runtime.cadence_raw = write.cadence_after_raw;
            Ok(GenericEmitterResume::Acknowledged { phase })
        }
        GenericEmitterAction::PlayPositionalSound {
            sound_id,
            source_position_raw,
            frequency_multiplier_16_16,
            volume_multiplier_16_16,
            ..
        } => {
            let source = manager
                .iter_all()
                .find(|entity| entity.id == entity_id && entity.active)
                .ok_or(NativeBallisticAimError::EntityUnavailable)?;
            authenticate_aim_owner::<P>(source, true)?;
            let expected_position = source.position_raw();
            if sound_id != u32::from(P::ID.sound())
                || source_position_raw != Some(expected_position)
                || frequency_multiplier_16_16 != 0x0001_0000
                || volume_multiplier_16_16 != 0x0001_0000
            {
                return Err(NativeBallisticAimError::ActionContractMismatch);
            }
            world_fx.queue_networked_positional_sound_raw(P::ID.sound(), expected_position);
            Ok(GenericEmitterResume::Acknowledged { phase })
        }
        GenericEmitterAction::EmitMethod31Rejection { .. }
        | GenericEmitterAction::CommitMethod31Suppression { .. }
        | GenericEmitterAction::ReadManualAngleBinding { .. }
        | GenericEmitterAction::ResolveManualBasis { .. }
        | GenericEmitterAction::CommitGunJoint { .. }
        | GenericEmitterAction::ResolveManualLaunch { .. }
        | GenericEmitterAction::CommitAlternateSelector { .. }
        | GenericEmitterAction::CommitManualCounters { .. } => {
            Err(NativeBallisticAimError::ActionContractMismatch)
        }
    }
}

fn authenticate_aim_owner<P: NativeBallisticProfile>(
    entity: &Entity,
    expected_in_callback: bool,
) -> Result<(), NativeBallisticAimError> {
    if !entity.active || !P::allocation_authenticates(entity) || !P::graph_authenticates(entity) {
        return Err(NativeBallisticAimError::GraphMismatch);
    }
    let Some(task_id) = entity.actor_tasks.task_in_slot(ActorTaskSlot::Tertiary) else {
        return Err(NativeBallisticAimError::VisitUnavailable);
    };
    let flags = entity
        .actor_tasks
        .wrapper_flags(task_id)
        .ok_or(NativeBallisticAimError::VisitUnavailable)?;
    if !flags.alive || flags.in_callback != expected_in_callback {
        return Err(NativeBallisticAimError::VisitUnavailable);
    }
    Ok(())
}

fn revalidate_active_owner<P: NativeBallisticProfile>(
    manager: &crate::entity::EntityManager,
    entity_id: u32,
    task_visit: ActorTaskVisit,
) -> Result<(), NativeBallisticAimError> {
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == entity_id)
        .ok_or(NativeBallisticAimError::EntityUnavailable)?;
    if entity.actor_tasks.task_in_slot(task_visit.slot) != Some(task_visit.task_id) {
        return Err(NativeBallisticAimError::TaskLeaseMismatch);
    }
    authenticate_aim_owner::<P>(entity, true)
}

fn aim_target_runtime_state(
    manager: &crate::entity::EntityManager,
    target_entity_id: u32,
) -> Result<AimAndFireTargetRuntimeState, NativeBallisticAimError> {
    let Some(target) = manager
        .iter_all()
        .find(|entity| entity.id == target_entity_id && entity.active)
    else {
        return Ok(AimAndFireTargetRuntimeState::Missing);
    };
    let state = target.collision.state_flags_at_0x08;
    let dying = match state.masked(AIM_AND_FIRE_DYING_STATE_BIT) {
        RetailRuntimeValue::Known(value) => value,
        RetailRuntimeValue::Unresolved => {
            return Err(NativeBallisticAimError::TargetStateUnresolved)
        }
    };
    if dying != 0 {
        return Ok(AimAndFireTargetRuntimeState::Present {
            state_flags: AIM_AND_FIRE_DYING_STATE_BIT,
        });
    }
    let known_value = state.known_value_bits();
    if known_value != 0 || state.known_mask() == u32::MAX {
        return Ok(AimAndFireTargetRuntimeState::Present {
            state_flags: known_value,
        });
    }
    Err(NativeBallisticAimError::TargetStateUnresolved)
}

fn source_for_math<'a, P: NativeBallisticProfile>(
    manager: &'a crate::entity::EntityManager,
    entity_id: u32,
    source_handle: u32,
    _task_visit: ActorTaskVisit,
) -> Result<&'a Entity, NativeBallisticAimError> {
    if source_handle != entity_id {
        return Err(NativeBallisticAimError::ActionContractMismatch);
    }
    let source = manager
        .iter_all()
        .find(|entity| entity.id == source_handle && entity.active)
        .ok_or(NativeBallisticAimError::EntityUnavailable)?;
    authenticate_aim_owner::<P>(source, true)?;
    Ok(source)
}

fn entity_snapshot(entity: &Entity, allocation_identity: u64) -> GenericEmitterEntitySnapshot {
    GenericEmitterEntitySnapshot {
        handle: entity.id,
        allocation_identity,
        state_flags_at_0x08: entity.collision.state_flags_at_0x08.known_value_bits(),
        position_raw: entity.position_raw(),
        velocity_raw: entity.velocity_raw(),
        orientation_raw: entity.rotation_heading_pitch_roll_raw(),
    }
}

fn retained_aim_basis(entity: &Entity) -> Result<Type9BodyBasis, NativeBallisticAimError> {
    // FUN_0041E4D0 reads retained lateral +0x0C..+0x14 and forward
    // +0x24..+0x2C; FUN_0041E930 reads that same forward column. Chase can
    // already have changed the angle words, but DCA0/E870 calls FUN_00413F70
    // only after the whole A800 traversal, including this same-pass Aim.
    match entity.physical_body_basis_q31() {
        RetailRuntimeValue::Known(basis) => Ok(basis),
        RetailRuntimeValue::Unresolved => Err(NativeBallisticAimError::BodyBasisUnresolved),
    }
}

fn native_emitter_shape<P: NativeBallisticProfile>(entity: &Entity) -> bool {
    P::emitter(entity).is_some_and(|emitter| {
        let emitter = *emitter;
        emitter
            == GenericEmitterRuntime {
                joint_bindings: P::ID.joint_bindings(),
                projectile_method: P::ID.method(),
                emitter_selector: 0,
                sound_id: u32::from(P::ID.sound()),
                direct_mode: 0,
                remaining_time_raw: 0,
                manual_step_raw: 0,
                remaining_bursts_raw: 0,
                cadence_raw: emitter.cadence_raw,
                basis_adjustment_identity: None,
            }
            .keeping_direct_fire_of(emitter)
    })
}

/// `FUN_00444FA0`'s writes and `FUN_00424650`'s direct-mode loop on a Sub-E
/// runtime, appending to its family's FIFO. Returns the shots taken.
pub(crate) fn direct_fire(
    emitter: &mut GenericEmitterRuntime,
    id: u32,
    method: u32,
    speed_raw: i16,
    PossessedFire {
        fire_micros,
        elapsed_micros,
        interval_micros,
        budget,
        direction_raw,
    }: PossessedFire,
    mut push: impl FnMut(GenericEmitterAppendRequest),
) -> usize {
    let elapsed = elapsed_micros as i32;
    emitter.direct_mode = 1;
    emitter.remaining_time_raw = if fire_micros == 0 {
        0
    } else {
        emitter
            .remaining_time_raw
            .wrapping_add(fire_micros.min(elapsed_micros) as i32)
    };
    emitter.manual_step_raw = interval_micros as i32;
    emitter.remaining_bursts_raw = budget;
    emitter.cadence_raw = if emitter.cadence_raw > 0 {
        emitter.cadence_raw.wrapping_sub(elapsed)
    } else {
        elapsed.wrapping_neg()
    };
    let mut shots = 0;
    let mut time_offset_raw = 0_i32;
    while emitter.remaining_time_raw > 0 && emitter.remaining_bursts_raw > 0 {
        let request = GenericEmitterAppendRequest {
            source_handle: id,
            owner_handle: id,
            projectile_method: method,
            emitter_selector: 0,
            direction_raw,
            time_offset_raw,
            speed_field: GenericEmitterSpeedField::Explicit(speed_raw),
            auxiliary: false,
        };
        push(request);
        // Direct mode sends rows 10, 22 and 26 twice.
        if matches!(method, 10 | 22 | 26) {
            push(request);
        }
        emitter.remaining_time_raw = emitter
            .remaining_time_raw
            .wrapping_sub(emitter.manual_step_raw);
        emitter.remaining_bursts_raw -= 1;
        time_offset_raw = time_offset_raw.wrapping_add(emitter.manual_step_raw);
        shots += 1;
    }
    shots
}

/// A possessed body's fire: `FUN_00444FA0`'s writes on its Sub-E runtime,
/// then `FUN_00424650` in direct mode into the FIFO `FUN_00411400` drains.
/// Returns the shots taken from the budget and the sound to play for them.
pub(crate) fn fire_possessed<P: NativeBallisticProfile>(
    entity: &mut Entity,
    metadata: Option<&EntityTypeRuntimeMetadata>,
    PossessedFire {
        fire_micros,
        elapsed_micros,
        interval_micros,
        budget,
        direction_raw,
    }: PossessedFire,
) -> Result<(usize, Option<u16>), NativeBallisticAimError> {
    // No possessable type sends the E +17 auxiliary command.
    if P::ID.auxiliary() {
        return Err(NativeBallisticAimError::DescriptorMismatch);
    }
    ensure_native_aim_runtime::<P>(entity, metadata)?;
    let id = entity.id;
    let mut emitter = *P::emitter(entity).ok_or(NativeBallisticAimError::RuntimeUnavailable)?;
    let queue = P::queue_slot_mut(entity)
        .as_mut()
        .ok_or(NativeBallisticAimError::RuntimeUnavailable)?;
    let shots = direct_fire(
        &mut emitter,
        id,
        P::ID.method(),
        P::ID.launch_speed(),
        PossessedFire {
            fire_micros,
            elapsed_micros,
            interval_micros,
            budget,
            direction_raw,
        },
        |request| queue.transient_shots.push(request),
    );
    *P::emitter_mut(entity).ok_or(NativeBallisticAimError::RuntimeUnavailable)? = emitter;
    let sound = P::ID.sound();
    Ok((shots, (shots != 0 && sound != 0).then_some(sound)))
}

fn is_exact_transient_request<P: NativeBallisticProfile>(
    source_entity_id: u32,
    request: GenericEmitterAppendRequest,
) -> bool {
    request.source_handle == source_entity_id
        && request.owner_handle == source_entity_id
        && request.emitter_selector == 0
        && if request.auxiliary {
            P::ID.auxiliary()
                && request.projectile_method
                    == crate::generic_projectile_emitter::GENERIC_PROJECTILE_AUXILIARY_METHOD
                && request.direction_raw == [0; 3]
                && request.time_offset_raw == 0
                && request.speed_field == GenericEmitterSpeedField::IndeterminateAuxiliaryStackWord
        } else {
            request.projectile_method == P::ID.method()
                && request.speed_field == GenericEmitterSpeedField::Explicit(P::ID.launch_speed())
        }
}

fn transaction_scoped_allocation_identity(seed: u64, handle: u32, discriminator: u64) -> u64 {
    let mut identity = seed.rotate_left(17) ^ discriminator;
    if identity == 0 || identity == u64::from(handle) {
        identity = identity.wrapping_add(discriminator | 1);
    }
    if identity == 0 || identity == u64::from(handle) {
        identity = u64::from(handle) ^ u64::MAX;
    }
    identity
}
