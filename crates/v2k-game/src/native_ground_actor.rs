//! Common 12DA0 task execution for separately authenticated ground actors.
//!
//! Type53 and Type122 share Follow/Search/Capture callback structure, not
//! construction identity. Profiles retain their actual component receipts,
//! default policy, selectors, emitter and capture-relation ownership.

pub(crate) mod behavior;
pub mod contact;
pub(crate) mod defecate;
pub(crate) mod guard;
pub mod impact;
pub(crate) mod live;
pub(crate) mod mover;
pub(crate) mod publication;
pub(crate) mod run_away;
pub(crate) mod search;
mod world;

pub use live::{
    tick_native_ground_actor, NativeGroundActorBlock, NativeGroundActorFrame,
    NativeGroundActorOutcome, NativeGroundActorOwner, NativeGroundActorTick,
};

use crate::{
    actor_task_dispatcher::SharedGenericConstructorEffect,
    actor_task_owner::ActorTaskSlot,
    common_mover::{
        component_dispatch::CommonMoverDispatchMode,
        sub_d::{Type9SubDFrameOwner, Type9SubDRuntime},
    },
    entity::{Entity, EntityManager},
    entity_behavior::{
        select_initial_behavior, BehaviorContextRuntime, BehaviorSelection, BehaviorWeightRule,
    },
    entity_collision_state::{
        CommonMoverComponentTopology, EntityTypeRuntimeMetadata, RetailRuntimeValue,
    },
    gameplay_notifications::GameplayNotifications,
    guard_location_owner::acquisition::{
        select_guard_location_candidate, GuardLocationCandidateFilter,
        GuardLocationCandidateRequest, GuardLocationCandidateSelection, GuardLocationEntityRef,
        GuardLocationSearchContext,
    },
    intro2_common_dying::Intro2CommonDyingOwner,
    world_fx::WorldFx,
    wrapped_axis_range::WrappedAxisRange,
};
use std::num::NonZeroU32;
use v2k_formats::{
    collision::{BehaviorChoice, CommonAxisDescriptor},
    terrain::TerrainGrid,
};

/// Capture support is an explicit actor admission, independent of task shape.
pub enum NativeCaptureDispatch<'a> {
    NoCapture,
    AbsentJ {
        tasks: &'a mut dyn NativeGroundTaskCustody,
        notifications: &'a mut GameplayNotifications,
    },
    Transport {
        tasks: &'a mut dyn crate::intro2_type17::capture::CaptureTaskCustody,
        notifications: &'a mut GameplayNotifications,
    },
    /// No capture; class29's turret task lends `425160` the frame's
    /// notification sink for `4147A0`'s infected firing hint.
    Turret {
        notification_phase: crate::gameplay_notifications::GameplayNotificationPhase,
    },
}

/// What a visit borrows when E370's `162B0` may run a class1/49/63 terminal
/// inside the tick: every owner of the pass, the static queue, the
/// notifications and the scene's player, as the weapon pass lends them.
pub struct NativeGroundTerminalWorld<'a> {
    pub scheduler: &'a mut crate::specialized_actor_task_production::SpecializedActorTaskScheduler,
    pub static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
    pub notifications: &'a mut GameplayNotifications,
    pub world: crate::specialized_actor_task_production::SpecializedActorTaskWorld<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCapturePolicy {
    NoCapture,
    AbsentJ,
    Transport,
    Turret,
}

/// Ground-family task ownership, including source-inline class18 children.
/// The sealed Type56 owner comes only from its real dynamic constructor.
pub trait NativeGroundTaskCustody: crate::intro2_type17::capture::CaptureTaskCustody {
    fn register_split_type56_child(
        &mut self,
        owner: crate::native_type56::Type56Owner,
    ) -> Result<(), &'static str>;
    /// Type31's class18 Type105 or a lethal 416820 split's newborn.
    fn register_split_type31_family_child(
        &mut self,
        owner: crate::native_type31::Type31FamilyOwner,
    ) -> Result<(), &'static str>;
    /// Type27's class18 Type3 child, published before the next launch draw.
    fn register_split_rolling_boulder_child(
        &mut self,
        owner: crate::rolling_boulder::RollingBoulderOwner,
    ) -> Result<(), &'static str>;
}

/// Concrete death dependencies for genuine native policies. Basic quiet/common
/// death reads resources and FX; Capture retains its existing relation owner;
/// Split owns synchronous child construction/publication at the current tick.
pub enum NativeGroundDeathContext<'a> {
    Basic {
        resources: &'a crate::resource_cache::ResourceCache,
        fx: &'a mut WorldFx,
    },
    Capture {
        resources: &'a crate::resource_cache::ResourceCache,
        context: crate::intro2_type17::capture::CaptureContext<'a>,
    },
    Split {
        resources: &'a crate::resource_cache::ResourceCache,
        fx: &'a mut WorldFx,
        tick: u32,
        tasks: &'a mut dyn NativeGroundTaskCustody,
    },
    /// The shared class1/49/63 terminal: BAF0's radial needs the mutable
    /// static world, the scheduler's target custody and, in Playing, the
    /// player. Only an entry that owns all of them can lend this context.
    Terminal {
        resources: &'a mut crate::resource_cache::ResourceCache,
        fx: &'a mut WorldFx,
        static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
        notifications: &'a mut GameplayNotifications,
        retail_tick: u32,
        tasks: &'a mut crate::specialized_actor_task_production::SpecializedActorTaskScheduler,
        player: Option<crate::native_actor_capture::pair::PlayingPlayerContact<'a>>,
    },
}
impl NativeGroundDeathContext<'_> {
    pub fn resources(&self) -> &crate::resource_cache::ResourceCache {
        match self {
            Self::Basic { resources, .. }
            | Self::Capture { resources, .. }
            | Self::Split { resources, .. } => resources,
            Self::Terminal { resources, .. } => resources,
        }
    }
    pub fn world_fx(&mut self) -> &mut WorldFx {
        match self {
            Self::Basic { fx, .. } | Self::Split { fx, .. } | Self::Terminal { fx, .. } => fx,
            Self::Capture { context, .. } => context.world_fx,
        }
    }

    /// Run the shared terminal through a lent Terminal context.
    pub(crate) fn run_class49_terminal(
        &mut self,
        manager: &mut EntityManager,
        id: u32,
    ) -> Result<
        crate::live_actor_checked_damage::LiveActorDeathResult<NativeGroundTerminalPublication>,
        crate::intro2_common_dying::Intro2CommonDyingBlock,
    > {
        let Self::Terminal {
            resources,
            fx,
            static_damage,
            notifications,
            retail_tick,
            tasks,
            player,
        } = self
        else {
            return Err(crate::intro2_common_dying::Intro2CommonDyingBlock::Runtime(
                "class1/49/63 terminal without its static world",
            ));
        };
        crate::class49_terminal::run_class49_standard_death(
            crate::class49_terminal::Class49TerminalFrame {
                entities: manager,
                resources,
                world_fx: fx,
                static_damage,
                notifications,
                retail_tick: *retail_tick,
                world: crate::class49_terminal::Class49WorldContext::for_contact(
                    tasks,
                    player
                        .as_mut()
                        .map(crate::native_actor_capture::pair::PlayingPlayerContact::reborrow),
                ),
            },
            id,
        )
        .map(
            |result| crate::live_actor_checked_damage::LiveActorDeathResult {
                returned_nonzero: result.returned_nonzero,
                publication: None,
            },
        )
        .map_err(|error| {
            crate::intro2_common_dying::Intro2CommonDyingBlock::Terminal(Box::new(error))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeGroundSubDState {
    pub origin: NativeGroundAllocationOrigin,
    pub runtime: Type9SubDRuntime,
    pub owner: Type9SubDFrameOwner,
}

/// Constructor provenance, authenticated against the current manager before
/// motion. An enum tag never grants dynamic allocation custody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeGroundAllocationOrigin {
    Authored {
        spawn_index: usize,
    },
    Dynamic {
        allocation: crate::main_base_abort::MainBaseAbortActorLease,
    },
}
impl NativeGroundAllocationOrigin {
    pub(crate) fn authenticates(self, manager: &EntityManager, entity: &Entity) -> bool {
        match self {
            Self::Authored { spawn_index } => entity.authored_spawn_index == Some(spawn_index),
            Self::Dynamic { allocation } => {
                entity.authored_spawn_index.is_none()
                    && allocation.entity_id == entity.id
                    && manager
                        .main_base_abort_actor_observation(entity.id)
                        .is_some_and(|observation| observation.lease == allocation)
            }
        }
    }
    pub(crate) fn authenticates_entity(self, entity: &Entity) -> bool {
        match self {
            Self::Authored { spawn_index } => entity.authored_spawn_index == Some(spawn_index),
            Self::Dynamic { allocation } => {
                entity.authored_spawn_index.is_none() && allocation.entity_id == entity.id
            }
        }
    }
}

/// Completed synchronous terminal publication. Quiet death has no timed task;
/// its issuing allocation/context remain damage-addressable until 14990.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeGroundDeferredDeathReceipt {
    allocation: crate::main_base_abort::MainBaseAbortActorLease,
    context: BehaviorContextRuntime,
}
impl NativeGroundDeferredDeathReceipt {
    pub(crate) const fn new(
        allocation: crate::main_base_abort::MainBaseAbortActorLease,
        context: BehaviorContextRuntime,
    ) -> Self {
        Self {
            allocation,
            context,
        }
    }
    pub const fn allocation(self) -> crate::main_base_abort::MainBaseAbortActorLease {
        self.allocation
    }
    pub const fn context(self) -> BehaviorContextRuntime {
        self.context
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeGroundTerminalPublication {
    CommonDying(Intro2CommonDyingOwner),
    Deferred(NativeGroundDeferredDeathReceipt),
}

/// Existing53/122 callbacks only read resources. Class4's coarse 02850 writes
/// the terrain immediately before the remaining actor phases read it.
pub enum NativeGroundResources<'a> {
    ReadOnly(&'a crate::resource_cache::ResourceCache),
    Mutable(&'a mut crate::resource_cache::ResourceCache),
}
impl std::ops::Deref for NativeGroundResources<'_> {
    type Target = crate::resource_cache::ResourceCache;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::ReadOnly(resources) => resources,
            Self::Mutable(resources) => resources,
        }
    }
}
impl NativeGroundResources<'_> {
    pub(crate) fn apply_infection_write(
        &mut self,
        write: crate::infection_evolution::InfectionCellWrite,
        world_fx: &mut crate::world_fx::WorldFx,
        retail_tick: u32,
    ) -> Result<(), NativeGroundActorBlock> {
        let Self::Mutable(resources) = self else {
            return Err(NativeGroundActorBlock::Runtime(
                "live class4 terrain writer",
            ));
        };
        crate::infection_listeners::write_infection(resources, world_fx, write, retail_tick)
            .map_err(NativeGroundActorBlock::Runtime)?;
        Ok(())
    }
}

// Profile operations are private to the actor adapters. The public marker is
// sealed only so existing public owner facades can preserve their concrete type.
pub(crate) mod sealed {
    use super::*;
    pub trait Sealed: Copy + std::fmt::Debug + Eq {
        const ENTITY_TYPE: u32;
        const CAPTURE_POLICY: NativeCapturePolicy;
        const DEFAULT_FLAGS: u32;
        const TOPOLOGY: CommonMoverComponentTopology;
        const AXIS: CommonAxisDescriptor;
        const CHOICES: &'static [BehaviorChoice];
        const LIVING_CLASSES: &'static [u8];
        /// The alternate is a shared class1/49/63 terminal, not class12/18.
        /// Its deaths need a Terminal context; E370 lends none in the tick.
        const TERMINAL_DEATH: bool = false;
        fn graph_authenticates(_: &Entity) -> bool {
            true
        }
        fn completed_terminal_authenticates(_: &EntityManager, _: u32) -> bool {
            false
        }
        /// Entity `+0x90`, read by class6/32's `02EB0` wander.
        fn wander_anchor(_: &Entity) -> Option<[i16; 3]> {
            None
        }
        // Sealed crate-local component custody is intentionally not public API.
        fn kl_components(_: &Entity) -> Option<crate::intro2_common_mover::Intro2KlComponents> {
            None
        }
        fn store_kl_components(_: &mut Entity, _: crate::intro2_common_mover::Intro2KlComponents) {
            unreachable!("profile has no Sub-K/L allocation")
        }
        /// `104B0` installed `FUN_00416820` at `+44` (Type73/109).
        const LETHAL_SPLIT: bool = false;
        /// `416820`'s lethal branch: births, particle, zeroed health, 10C10.
        fn publish_lethal_split(
            _: &mut EntityManager,
            _: u32,
            _: &mut NativeGroundDeathContext<'_>,
            _: crate::live_actor_checked_damage::LethalSplitRequest,
            _: Option<&mut GameplayNotifications>,
        ) -> Result<
            crate::live_actor_checked_damage::LiveActorDeathResult<NativeGroundTerminalPublication>,
            crate::intro2_common_dying::Intro2CommonDyingBlock,
        > {
            Err(crate::intro2_common_dying::Intro2CommonDyingBlock::Runtime(
                "profile has no 416820 modifier",
            ))
        }
        fn allocation_authenticates(entity: &Entity) -> bool;
        fn register_owner(
            scheduler: &mut crate::specialized_actor_task_production::SpecializedActorTaskScheduler,
            owner: NativeGroundActorOwner<Self>,
        );
        fn publish_standard_death(
            manager: &mut EntityManager,
            id: u32,
            context: &mut NativeGroundDeathContext<'_>,
        ) -> Result<
            crate::live_actor_checked_damage::LiveActorDeathResult<NativeGroundTerminalPublication>,
            crate::intro2_common_dying::Intro2CommonDyingBlock,
        >;
        fn publish_direct_surface_death(
            _: &mut EntityManager,
            _: u32,
            _: &mut NativeGroundDeathContext<'_>,
        ) -> Result<
            crate::live_actor_checked_damage::LiveActorDeathResult<NativeGroundTerminalPublication>,
            crate::intro2_common_dying::Intro2CommonDyingBlock,
        > {
            Err(crate::intro2_common_dying::Intro2CommonDyingBlock::Runtime(
                "direct surface terminal custody",
            ))
        }
        fn manager_authenticates(manager: &EntityManager, id: u32) -> bool;
        fn metadata_authenticates(metadata: &EntityTypeRuntimeMetadata) -> bool;
        fn sub_d_state(entity: &Entity) -> Option<NativeGroundSubDState>;
        fn store_sub_d_state(entity: &mut Entity, state: NativeGroundSubDState);
        fn publish_acquiring(
            entity: &mut Entity,
            metadata: &EntityTypeRuntimeMetadata,
            selection: BehaviorSelection,
            context: BehaviorContextRuntime,
            next_random: &mut impl FnMut() -> u32,
        ) -> bool;
        fn acquire_capture(
            manager: &mut EntityManager,
            id: u32,
            tick: u32,
            fx: &mut WorldFx,
        ) -> Result<(), NativeGroundActorBlock>;
        fn tick_capture_primary(
            manager: &mut EntityManager,
            id: u32,
            frame: mover::MoverFrame<'_>,
            fx: &mut WorldFx,
        ) -> Result<bool, NativeGroundActorBlock>;
        fn tick_aim(
            manager: &mut EntityManager,
            id: u32,
            dt: u32,
            mode: CommonMoverDispatchMode,
            fx: &mut WorldFx,
        ) -> Result<bool, NativeGroundActorBlock>;
        fn update_attachment(
            manager: &mut EntityManager,
            id: u32,
        ) -> Result<(), NativeGroundActorBlock>;
        /// One visit of class29's `408BD0` turret task in Tertiary. Returns
        /// whether it asks for `C690`.
        fn tick_turret(
            _: &mut EntityManager,
            _: u32,
            _: crate::intro2_gun_turret::task::TurretTaskFrame<'_>,
            _: &mut WorldFx,
        ) -> Result<bool, NativeGroundActorBlock> {
            Err(NativeGroundActorBlock::Graph)
        }
    }
}
#[doc(hidden)]
pub trait NativeGroundActorProfile: sealed::Sealed {}

pub(crate) fn candidate(entity: &Entity) -> GuardLocationEntityRef {
    GuardLocationEntityRef {
        id: entity.id,
        entity_type: entity.entity_type,
        position_raw: entity.position_raw(),
        state_flags_raw: entity.collision.state_flags_at_0x08,
        capability_flags: RetailRuntimeValue::Known(entity.capability_flags),
        attached_entity_handle: RetailRuntimeValue::Known(None),
    }
}

/// A birth's rule: its live axis is still the authored one.
pub(crate) fn nearby<P: NativeGroundActorProfile>(
    owner: GuardLocationEntityRef,
    prefix: &[GuardLocationEntityRef],
    mask: u32,
) -> Result<bool, NativeGroundActorBlock> {
    nearby_within(owner, prefix, mask, P::AXIS.strict_axis_limit_raw)
}

/// `FUN_004164D0`: `22C10` within the strict limit of the actor's live axis
/// component (`+28`'s first word), which Follow Beacons' acquisition and
/// the carrying tasks rewrite.
pub(crate) fn nearby_within(
    owner: GuardLocationEntityRef,
    prefix: &[GuardLocationEntityRef],
    mask: u32,
    strict_axis_limit_raw: i32,
) -> Result<bool, NativeGroundActorBlock> {
    select_guard_location_candidate(GuardLocationCandidateRequest {
        owner,
        candidates_in_intrusive_order: prefix,
        search_context: GuardLocationSearchContext::new(
            WrappedAxisRange::from_raw(strict_axis_limit_raw),
            GuardLocationCandidateFilter::CapabilityMask(NonZeroU32::new(mask).unwrap()),
        ),
    })
    .map(|selection| matches!(selection, GuardLocationCandidateSelection::Selected(_)))
    .map_err(|_| NativeGroundActorBlock::Runtime("nearby selector"))
}
