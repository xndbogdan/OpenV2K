//! Native fish 12DA0 -> DCA0/E870 ownership and exact three-slot task order.

#[path = "environment.rs"]
mod environment;

use std::{convert::Infallible, num::NonZeroU16};

use crate::{
    actor_task_dispatcher::ActorTaskRuntime,
    actor_task_owner::{ActorTaskId, ActorTaskSlot, ActorTaskWrapperFlags},
    common_mover::{
        component_dispatch::CommonMoverDispatchMode,
        frame_machine::{
            CommonMoverFrameAction, CommonMoverFrameAdvanceError, CommonMoverFrameBlock,
        },
        sub_d::Type9SubDStep,
        sub_f::SubFSwimmingError,
        type9_attitude::Type9BodyBasis,
        type9_tail::{
            plan_common_master_motion, Type9ModeZeroDrag, COMMON_MASTER_MOTION_REQUIRED_STATE_MASK,
        },
    },
    entity::{commit_common_master_motion, Entity, EntityManager},
    entity_behavior::{BehaviorContextRuntime, BehaviorDescriptorIdentity},
    entity_collision_state::{
        EntityTypeRuntimeMetadata, RetailRuntimeValue, BODY_BASIS_REBUILT_STATE_BIT,
        DYING_STATE_BIT, REMOTE_OWNED_STATE_BIT,
    },
    entity_scheduler::*,
    guard_location_owner::acquisition::GuardLocationCandidateSelectionError,
    main_base_abort::MainBaseAbortActorLease,
    shared_fish_tasks::{self as tasks, FishTaskError, FishTaskFrame},
    world_fx::WorldFx,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharedFishBlock {
    Allocation,
    Graph,
    Metadata,
    Runtime(&'static str),
    SubD(Type9SubDStep),
    SubF(SubFSwimmingError),
    Mover(CommonMoverFrameBlock),
    MoverAction(CommonMoverFrameAction),
    MoverAdvance(CommonMoverFrameAdvanceError),
    Acquisition(GuardLocationCandidateSelectionError),
    Aim(super::aim::FishAimError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedFishOwner {
    allocation: MainBaseAbortActorLease,
    context: BehaviorContextRuntime,
    slots: [Option<ActorTaskId>; 3],
    pending: bool,
}

impl SharedFishOwner {
    pub fn adopt(manager: &EntityManager, entity_id: u32) -> Result<Self, SharedFishBlock> {
        if !super::allocation_authenticates(manager, entity_id) {
            return Err(SharedFishBlock::Allocation);
        }
        let entity = manager
            .iter_all()
            .find(|entity| entity.id == entity_id)
            .ok_or(SharedFishBlock::Allocation)?;
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(SharedFishBlock::Graph);
        };
        let BehaviorDescriptorIdentity::Named(program) = context.descriptor() else {
            return Err(SharedFishBlock::Graph);
        };
        if !matches!(
            (program.class_id, context.style_table_index_raw_at_0x10()),
            (4 | 5 | 6 | 69, 0) | (7 | 10 | 13, 0 | 1)
        ) && !super::dying::dying_graph(entity)
        {
            return Err(SharedFishBlock::Graph);
        }
        let allocation = manager
            .main_base_abort_actor_observation(entity_id)
            .ok_or(SharedFishBlock::Allocation)?
            .lease;
        Ok(Self {
            allocation,
            context,
            slots: slots(entity),
            pending: false,
        })
    }

    pub const fn entity_id(self) -> u32 {
        self.allocation.entity_id
    }
    pub(crate) const fn actor_lease(self) -> MainBaseAbortActorLease {
        self.allocation
    }
    pub(crate) const fn has_pending_prefix(&self) -> bool {
        self.pending
    }
    pub(crate) const fn fork_for_main_base_abort_transaction(self) -> Self {
        self
    }
    pub(crate) fn completed_mutation_boundary(self, manager: &EntityManager) -> bool {
        !self.pending
            && Self::adopt(manager, self.entity_id()) == Ok(self)
            && manager
                .iter_all()
                .find(|entity| entity.id == self.entity_id())
                .is_some_and(|entity| {
                    !entity
                        .shared_fish_runtime
                        .as_ref()
                        .unwrap()
                        .impact_prefix_pending
                        && self.slots.into_iter().flatten().all(|id| {
                            entity.actor_tasks.wrapper_flags(id)
                                == Some(ActorTaskWrapperFlags {
                                    alive: true,
                                    in_callback: false,
                                })
                        })
                })
    }
}

fn slots(entity: &Entity) -> [Option<ActorTaskId>; 3] {
    ActorTaskSlot::IN_RETAIL_TICK_ORDER.map(|slot| entity.actor_tasks.task_in_slot(slot))
}

pub struct SharedFishFrame<'a> {
    /// Mutable when the scheduler can lend it: class4's coarse visit writes
    /// the infected cell under Type37.
    pub resources: crate::native_ground_actor::NativeGroundResources<'a>,
    pub world_fx: &'a mut WorldFx,
    pub elapsed_micros: u32,
    /// Engine DAT_004D04E4; Sub-D integrates yaw independently of owner carry.
    pub global_elapsed_micros: u32,
    pub retail_tick: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharedFishOutcome {
    Waiting {
        entity_id: u32,
    },
    Advanced {
        entity_id: u32,
        callback_enabled: bool,
        callback_elapsed_micros: u32,
    },
    Blocked {
        entity_id: u32,
        reason: SharedFishBlock,
        prefix_committed: bool,
    },
    Pending {
        entity_id: u32,
    },
    Dropped {
        entity_id: u32,
    },
}

impl SharedFishOutcome {
    pub const fn entity_id(&self) -> u32 {
        match self {
            Self::Waiting { entity_id }
            | Self::Advanced { entity_id, .. }
            | Self::Blocked { entity_id, .. }
            | Self::Pending { entity_id }
            | Self::Dropped { entity_id } => *entity_id,
        }
    }
}

pub struct SharedFishTick {
    pub outcome: SharedFishOutcome,
    pub retained_owner: Option<SharedFishOwner>,
}

pub fn tick_shared_fish(
    manager: &mut EntityManager,
    mut owner: SharedFishOwner,
    frame: SharedFishFrame<'_>,
) -> SharedFishTick {
    let id = owner.entity_id();
    let current = SharedFishOwner::adopt(manager, id);
    if !current.is_ok_and(|current| {
        current.allocation == owner.allocation
            && current.context == owner.context
            && current.slots == owner.slots
    }) {
        return SharedFishTick {
            outcome: SharedFishOutcome::Dropped { entity_id: id },
            retained_owner: None,
        };
    }
    if owner.pending {
        return SharedFishTick {
            outcome: SharedFishOutcome::Pending { entity_id: id },
            retained_owner: Some(owner),
        };
    }
    let mut prefix_committed = false;
    match run_frame(manager, owner, frame, &mut prefix_committed) {
        Ok(outcome) => SharedFishTick {
            outcome,
            retained_owner: SharedFishOwner::adopt(manager, id).ok(),
        },
        Err(reason) => {
            if prefix_committed {
                owner = SharedFishOwner::adopt(manager, id).unwrap_or(owner);
            }
            owner.pending = prefix_committed;
            SharedFishTick {
                outcome: SharedFishOutcome::Blocked {
                    entity_id: id,
                    reason,
                    prefix_committed,
                },
                retained_owner: Some(owner),
            }
        }
    }
}

fn run_frame(
    manager: &mut EntityManager,
    owner: SharedFishOwner,
    mut frame: SharedFishFrame<'_>,
    prefix_committed: &mut bool,
) -> Result<SharedFishOutcome, SharedFishBlock> {
    use SharedFishBlock as Block;
    let id = owner.entity_id();
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .ok_or(Block::Allocation)?;
    if super::dying::dying_graph(entity) {
        return super::dying::run_frame(manager, id, frame, prefix_committed);
    }
    let state = bits(
        entity,
        REMOTE_OWNED_STATE_BIT
            | DYING_STATE_BIT
            | COMMON_SCHEDULER_CALLBACK_ENABLED_STATE_BIT
            | SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT
            | COMMON_MASTER_MOTION_REQUIRED_STATE_MASK,
    )?;
    if state & (REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT) != 0 || entity.attached_to.is_some() {
        return Err(Block::Runtime("local living unattached fish"));
    }
    let metadata = manager
        .type_runtime_metadata(entity.entity_type)
        .cloned()
        .ok_or(Block::Metadata)?;
    super::authenticate_metadata(&metadata).map_err(|_| Block::Metadata)?;
    let callback_enabled = state & COMMON_SCHEDULER_CALLBACK_ENABLED_STATE_BIT != 0;
    let detailed = state & SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT != 0;
    let RetailRuntimeValue::Known(prefix) =
        plan_common_scheduler_prefix(&entity.collision, frame.elapsed_micros, &mut || {
            u32::from(frame.world_fx.next_shared_retail_random_u16())
        })
    else {
        return Err(Block::Runtime("fish scheduler state"));
    };
    let entity = manager.entity_mut(id).unwrap();
    commit_common_scheduler_prefix(&mut entity.collision, prefix);
    *prefix_committed = true;
    let CommonSchedulerPrefixFlow::Continue {
        callback_elapsed_us: dt,
    } = prefix.flow
    else {
        return Ok(SharedFishOutcome::Waiting { entity_id: id });
    };
    let advanced = SharedFishOutcome::Advanced {
        entity_id: id,
        callback_enabled,
        callback_elapsed_micros: dt,
    };
    if !callback_enabled {
        commit_motion(entity, dt)?;
        return Ok(advanced);
    }
    let RetailRuntimeValue::Known(mass) = common_scheduler_callback_mass(
        metadata.mass_raw,
        entity.collision.animation_offset_at_0xb2,
    ) else {
        return Err(Block::Runtime("fish callback mass"));
    };
    entity.mass_raw = mass;
    // PE DCA0/E870 latch entry effective flags before tasks. Every admitted
    // fish style preserves 2004/200C; Wander's21000 clear mask clears neither.
    let environment = effective_flags(entity)? & 0x2000 != 0;
    if !detailed && environment {
        // 40E8AF -> 40E9C0: environment 2000 skips A800 AND the complete outer
        // tail. Stored velocity, task clocks, F state and basis remain parked.
        entity.collision.state_flags_at_0x08.overwrite(0x40000, 0);
        commit_motion(entity, dt)?;
        return Ok(advanced);
    }
    if environment {
        // 40DCFC..40DD06: detailed 2000&&!1000 enables master motion before A800.
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(0x40000, 0x40000);
    }
    // The shark's C (no 2000) runs A800 on coarse visits too, in mode1 (F only).
    let mode = if detailed {
        CommonMoverDispatchMode::Normal
    } else {
        CommonMoverDispatchMode::Restricted
    };
    let terrain = frame
        .resources
        .level_terrain()
        .ok_or(Block::Runtime("fish terrain"))?;
    let active_model_extent_raw = entity
        .model_index
        .and_then(|model| frame.resources.global_model(model))
        .ok_or(Block::Runtime("fish model"))?
        .radius;
    let immutable_anchor_raw = entity
        .shared_fish_runtime
        .as_ref()
        .ok_or(Block::Allocation)?
        .immutable_anchor_raw;
    let [x, _, z] = entity.position_raw();
    let cell_height_raw = terrain
        .cell(usize::from(x as u16 >> 8), usize::from(z as u16 >> 8))
        .ok_or(Block::Runtime("fish cell"))?
        .height as i8;
    {
        let primary = manager
            .iter_all()
            .find(|entity| entity.id == id)
            .ok_or(Block::Allocation)?
            .actor_task_state(ActorTaskSlot::Primary);
        let fleeing = matches!(primary, Some(ActorTaskRuntime::RunAway(_)));
        let chasing = matches!(primary, Some(ActorTaskRuntime::ChaseTarget(_)));
        let fish_frame = super::mover::FishMoverFrame {
            metadata: &metadata,
            terrain,
            dispatch_mode: mode,
            elapsed_micros: dt,
            global_elapsed_micros: frame.global_elapsed_micros,
            active_model_extent_raw,
        };
        // Run Away's 403F40 draws its own words around the mover.
        let fled = if fleeing {
            Some(
                crate::native_ground_actor::run_away::tick_primary(
                    manager,
                    id,
                    crate::native_ground_actor::run_away::NativeRunAwayFrame {
                        elapsed_micros: dt,
                        dispatch_mode: mode,
                    },
                    frame.world_fx,
                    |request| {
                        super::mover::run(
                            request.entity,
                            fish_frame,
                            Some(request.target),
                            request.tracked_target,
                            &mut || u32::from(request.world_fx.next_shared_retail_random_u16()),
                        )
                    },
                )
                .map_err(map_run_away)?,
            )
        } else if chasing {
            // Class7's 03490 around the fish mover; its tag reaches 4C7A98's
            // +00/+04 C690.
            if !manager
                .iter_all()
                .find(|entity| entity.id == id)
                .is_some_and(super::aim::pursuing_graph_authenticates)
            {
                return Err(Block::Graph);
            }
            let world_fx = &mut *frame.world_fx;
            Some(
                crate::chase_target::live_primary::tick_chase_target_live_primary(
                    manager,
                    crate::chase_target::live_primary::ChaseTargetLivePrimaryFrame {
                        entity_id: id,
                        elapsed_micros: dt,
                        dispatch_mode: mode,
                    },
                    |request| {
                        super::mover::run(
                            request.entity,
                            fish_frame,
                            Some(request.target),
                            request.tracked_target,
                            &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                        )
                    },
                )
                .map(|transition| transition.is_some())
                .map_err(map_chase)?,
            )
        } else {
            None
        };
        let mut next_random = || u32::from(frame.world_fx.next_shared_retail_random_u16());
        let changed = if let Some(changed) = fled {
            changed
        } else {
            tasks::tick_primary(
                manager,
                FishTaskFrame {
                    entity_id: id,
                    elapsed_micros: dt,
                    dispatch_mode: mode,
                    immutable_anchor_raw,
                    sea_level_raw: terrain.sea_level_raw(),
                    cell_height_raw,
                },
                &mut next_random,
                |entity, target, tracked_target, random| {
                    super::mover::run(
                        entity,
                        super::mover::FishMoverFrame {
                            metadata: &metadata,
                            terrain,
                            dispatch_mode: mode,
                            elapsed_micros: dt,
                            global_elapsed_micros: frame.global_elapsed_micros,
                            active_model_extent_raw,
                        },
                        Some(target),
                        tracked_target,
                        random,
                    )
                },
            )
            .map_err(map_task)?
        };
        if changed {
            tasks::reselect_after_task_result(
                manager,
                id,
                &metadata,
                frame.retail_tick,
                &mut next_random,
            )
            .map_err(map_plain_task)?;
        }
        // Read Secondary after Primary and C690. C7D0 may install a new
        // Primary; that new task waits for the next actor visit.
        let entity = manager
            .iter_all()
            .find(|entity| entity.id == id)
            .ok_or(Block::Allocation)?;
        match entity.actor_task_state(ActorTaskSlot::Secondary) {
            None => {}
            Some(ActorTaskRuntime::GuardLocationAcquisition(_)) => {
                tasks::acquire(manager, id, &mut next_random).map_err(map_plain_task)?
            }
            Some(ActorTaskRuntime::TargetAcquisition(_)) => {
                tasks::acquire_target(manager, id, &metadata, frame.world_fx)
                    .map_err(map_plain_task)?
            }
            Some(_) => return Err(Block::Graph),
        }
    }
    // Slot2 is read after the Secondary; class4's terrain task can write the
    // coarse cell before the tail reads it.
    let (terrain_task, aiming) = match manager
        .iter_all()
        .find(|entity| entity.id == id)
        .ok_or(Block::Allocation)?
        .actor_task_state(ActorTaskSlot::Tertiary)
    {
        None => (false, false),
        Some(ActorTaskRuntime::DefecateVirusTerrain(_)) => (true, false),
        Some(ActorTaskRuntime::AimAndFire(_)) => (false, true),
        Some(_) => return Err(Block::Graph),
    };
    // A newborn Aim runs once on the pass that acquired its target. D7A0
    // (style +04) and D760 (+00) both select C690 for 4C7A98.
    if aiming
        && matches!(
            super::aim::tick_fish_aim(mode, manager, frame.world_fx, id, dt, &metadata)
                .map_err(Block::Aim)?
                .resolution
                .outcome,
            crate::aim_and_fire::AimAndFireFrameOutcome::RequestOwnerTransition { .. }
        )
    {
        let tick = frame.retail_tick;
        tasks::reselect_after_task_result(manager, id, &metadata, tick, &mut || {
            u32::from(frame.world_fx.next_shared_retail_random_u16())
        })
        .map_err(map_plain_task)?;
    }
    if terrain_task && defecate_terrain(manager, id, &mut frame, mode, dt)? {
        let tick = frame.retail_tick;
        tasks::reselect_after_task_result(manager, id, &metadata, tick, &mut || {
            u32::from(frame.world_fx.next_shared_retail_random_u16())
        })
        .map_err(map_plain_task)?;
    }
    finish(manager, id, &metadata, &mut frame, dt, detailed)?;
    Ok(advanced)
}

fn effective_flags(entity: &Entity) -> Result<u32, SharedFishBlock> {
    let RetailRuntimeValue::Known(flags @ (0x2004 | 0x200c | 0xc | 0x4)) =
        entity.collision.default_state_flags_at_0xc8
    else {
        return Err(SharedFishBlock::Runtime("fish default environment"));
    };
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(SharedFishBlock::Graph);
    };
    // PE styles5/6/13: +34=0; +38=0 except Wander21000. Neither policy
    // changes these defaults. Zebra fish omit E100's independent drag bit8.
    // The C swimmers keep 4 and 8: Shark Attack's 4C7D20, Defecate Virus's
    // 4C7E88 and Run Away's 4C7618/4C7660 have zero masks. Type19/117's 4
    // has no drag bit8. Search & Attack's 4C7A50/4C7A98 clear 21080 and 80,
    // neither of which is 4 or 8.
    let style = context.active_style().style_address();
    if !matches!(style, 0x4c7930 | 0x4c79c0 | 0x4c7df8 | 0x4c7e40)
        && !(flags == 0xc
            && matches!(
                style,
                0x4c7d20 | 0x4c7e88 | 0x4c7618 | 0x4c7660 | 0x4c7a50 | 0x4c7a98
            ))
        && !(flags == 0x4 && matches!(style, 0x4c7618 | 0x4c7660))
    {
        return Err(SharedFishBlock::Graph);
    }
    Ok(flags)
}

/// DCA0's (detailed) or E870's (coarse) tail; only DCA0 has the sound.
fn finish(
    manager: &mut EntityManager,
    id: u32,
    metadata: &EntityTypeRuntimeMetadata,
    frame: &mut SharedFishFrame<'_>,
    dt: u32,
    detailed: bool,
) -> Result<(), SharedFishBlock> {
    use SharedFishBlock as Block;
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    let record = frame
        .resources
        .global_entity_type(entity.entity_type as usize)
        .ok_or(Block::Metadata)?;
    let RetailRuntimeValue::Known(health_raw) = entity.collision.health_raw else {
        return Err(Block::Runtime("fish detailed health"));
    };
    let visible = bits(entity, 0x800)? != 0;
    if let Some(sound) = detailed
        .then(|| {
            crate::actor_detailed_sound::plan_actor_detailed_sound(
                crate::actor_detailed_sound::ActorDetailedSoundFrame {
                    type_record: record,
                    health_raw,
                    visible,
                    callback_elapsed_micros: dt,
                },
                &mut || u32::from(frame.world_fx.next_shared_retail_random_u16()),
            )
        })
        .flatten()
    {
        frame
            .world_fx
            .queue_networked_positional_sound_raw(sound, entity.position_raw());
    }
    // Entry2004/200C skips E640(10), DF70(2), and hot-terrain damage(800).
    // DCA0 still publishes 13F70; E100 rereads the current style. Bit4 skips
    // gravity/buoyancy; bit8 alone admits the independent wind/drag callback.
    let [heading, pitch, roll] = entity.rotation_heading_pitch_roll_raw();
    entity.physical_body_basis_q31 =
        RetailRuntimeValue::Known(Type9BodyBasis::from_angle_words(heading, pitch, roll));
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(BODY_BASIS_REBUILT_STATE_BIT, BODY_BASIS_REBUILT_STATE_BIT);
    if effective_flags(entity)? & 8 != 0 {
        apply_environment(manager, id, frame, dt)?;
    }
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    super::surface::run(
        entity,
        metadata.common_world_effects,
        frame
            .resources
            .level_terrain()
            .ok_or(Block::Runtime("fish surface terrain"))?
            .sea_level_raw(),
        dt,
    )?;
    commit_motion(entity, dt)
}

/// E100's bit8-gated 44EC60 call. Types23/62 never enter this callback;
/// Sub-F's own velocity damping remains in the preceding component update.
pub(super) fn apply_environment(
    manager: &mut EntityManager,
    id: u32,
    frame: &SharedFishFrame<'_>,
    dt: u32,
) -> Result<(), SharedFishBlock> {
    use SharedFishBlock as Block;
    let environment = manager.intro2_type13_environment();
    let physics = manager.common_environment_physics();
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    let [heading, pitch, roll] = entity.rotation_heading_pitch_roll_raw();
    let wind = match environment.0 {
        0 => None,
        1 => {
            let level = frame
                .resources
                .level_desc()
                .ok_or(Block::Runtime("fish environment level"))?;
            let field = |offset| {
                level
                    .raw_u32(offset)
                    .ok_or(Block::Runtime("fish environment field"))
            };
            Some(environment::SteadyWind {
                vector_raw: [
                    field(0x9c)? as i16,
                    field(0xa0)? as i16,
                    field(0xa4)? as i16,
                ],
                height_limit_raw: field(0x98)? as i32,
                above_sea: field(0x80)? != 0,
            })
        }
        // 44EBD0's gust, advanced once a world frame before the actors.
        2 => Some(environment::SteadyWind {
            vector_raw: physics.current_wind_raw,
            height_limit_raw: physics.maximum_wind_height_raw,
            above_sea: physics.wind_above_sea,
        }),
        _ => return Err(Block::Runtime("fish unknown wind mode")),
    };
    let mass = NonZeroU16::new(entity.mass_raw).ok_or(Block::Runtime("fish nonzero drag mass"))?;
    let RetailRuntimeValue::Known(basis) = entity.physical_body_basis_q31() else {
        return Err(Block::Runtime("fish environment basis"));
    };
    let mut body = environment::EnvironmentBody {
        position_raw: entity.position_raw(),
        velocity_raw: entity.velocity_raw(),
        pitch_raw: pitch,
        roll_raw: roll,
        lateral_q31: basis.lateral,
        forward_q31: basis.forward,
    };
    environment::apply(
        &mut body,
        environment::EnvironmentFrame {
            terrain: frame
                .resources
                .level_terrain()
                .ok_or(Block::Runtime("fish environment terrain"))?,
            elapsed_micros: dt,
            drag: Type9ModeZeroDrag {
                callback_mass_raw: mass,
                strength: environment.1,
            },
            wind,
        },
    );
    entity.set_velocity_raw(body.velocity_raw);
    entity.set_rotation_heading_pitch_roll_raw([heading, body.pitch_raw, body.roll_raw]);
    Ok(())
}

pub(super) fn bits(entity: &Entity, mask: u32) -> Result<u32, SharedFishBlock> {
    match entity.collision.state_flags_at_0x08.masked(mask) {
        RetailRuntimeValue::Known(value) => Ok(value),
        RetailRuntimeValue::Unresolved => Err(SharedFishBlock::Runtime("fish state bits")),
    }
}

pub(super) fn commit_motion(entity: &mut Entity, dt: u32) -> Result<(), SharedFishBlock> {
    let state = bits(entity, COMMON_MASTER_MOTION_REQUIRED_STATE_MASK)?;
    let motion = plan_common_master_motion(entity.position_raw(), entity.velocity_raw(), state, dt);
    commit_common_scheduler_post_callback(&mut entity.collision);
    commit_common_master_motion(entity, motion);
    Ok(())
}

fn map_task(error: FishTaskError<SharedFishBlock>) -> SharedFishBlock {
    match error {
        FishTaskError::Allocation => SharedFishBlock::Allocation,
        FishTaskError::Metadata => SharedFishBlock::Metadata,
        FishTaskError::Graph => SharedFishBlock::Graph,
        FishTaskError::Runtime(reason) => SharedFishBlock::Runtime(reason),
        FishTaskError::Acquisition(reason) => SharedFishBlock::Acquisition(reason),
        FishTaskError::Mover(reason) => reason,
    }
}

fn map_plain_task(error: FishTaskError<Infallible>) -> SharedFishBlock {
    map_task(error.map_mover(|never| match never {}))
}

fn map_chase(
    error: crate::chase_target::live_primary::ChaseTargetLivePrimaryError<SharedFishBlock>,
) -> SharedFishBlock {
    use crate::chase_target::live_primary::ChaseTargetLivePrimaryError as Chase;
    match error {
        Chase::Allocation => SharedFishBlock::Allocation,
        Chase::Graph => SharedFishBlock::Graph,
        Chase::Runtime(reason) => SharedFishBlock::Runtime(reason),
        Chase::Mover(reason) => reason,
    }
}

fn map_run_away(
    error: crate::native_ground_actor::run_away::NativeRunAwayBlock<SharedFishBlock>,
) -> SharedFishBlock {
    use crate::native_ground_actor::run_away::NativeRunAwayBlock as RunAway;
    match error {
        RunAway::Allocation => SharedFishBlock::Allocation,
        RunAway::Graph => SharedFishBlock::Graph,
        RunAway::Runtime(reason) => SharedFishBlock::Runtime(reason),
        RunAway::Acquisition(_) => SharedFishBlock::Runtime("Run Away acquisition"),
        RunAway::Mover(reason) => reason,
    }
}

/// Class4's 02850 in slot2: a detailed visit drops a particle by chance; a
/// coarse one writes the cell under the body.
fn defecate_terrain(
    manager: &mut EntityManager,
    id: u32,
    frame: &mut SharedFishFrame<'_>,
    mode: CommonMoverDispatchMode,
    dt: u32,
) -> Result<bool, SharedFishBlock> {
    use crate::defecate_virus::*;
    use SharedFishBlock as Block;
    let entity = manager.entity_mut(id).ok_or(Block::Allocation)?;
    if !matches!(entity.current_behavior_context,
        RetailRuntimeValue::Known(Some(context)) if context.active_style().style_address() == 0x004c_7e88)
    {
        return Err(Block::Graph);
    }
    let visit = crate::actor_task_owner::ActorTaskVisit {
        slot: ActorTaskSlot::Tertiary,
        task_id: entity
            .actor_tasks
            .task_in_slot(ActorTaskSlot::Tertiary)
            .ok_or(Block::Graph)?,
    };
    let prefix = entity
        .actor_tasks
        .begin_exact_visit_with(visit, |runtime| {
            let ActorTaskRuntime::DefecateVirusTerrain(task) = runtime else {
                unreachable!()
            };
            task.before_callback(dt)
        })
        .ok_or(Block::Graph)?;
    let applied = crate::native_ground_actor::defecate::plan_callback(
        entity,
        &frame.resources,
        frame.world_fx,
        mode,
        dt,
    )
    .map_err(|_| Block::Runtime("class4 plan"))
    .and_then(|plan| match plan {
        DefecateVirusCallbackPlan::SuppressedByEntityState
        | DefecateVirusCallbackPlan::DetailedChanceRejected => Ok(()),
        DefecateVirusCallbackPlan::DetailedModelExtentUnavailable { .. } => {
            Err(Block::Runtime("class4 model extent"))
        }
        DefecateVirusCallbackPlan::DetailedParticle(emission) => {
            frame.world_fx.emit_defecate_virus_particle_raw(
                emission,
                crate::world_fx::ParticleBirthContext::current_level(
                    &*frame.resources,
                    frame.retail_tick,
                ),
            );
            Ok(())
        }
        DefecateVirusCallbackPlan::CoarseTerrainMutation(write) => frame
            .resources
            .apply_infection_write(write, frame.world_fx, frame.retail_tick)
            .map_err(|_| Block::Runtime("class4 infection terrain")),
    });
    let survived = entity.actor_tasks.finish_exact_visit(visit);
    applied?;
    if !survived {
        return Err(Block::Graph);
    }
    Ok(defecate_virus_terrain_after_unwind(visit, prefix).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common_mover::type9_surface::ACTOR_SURFACE_OWNER_DISABLED_STATE_BIT;

    #[v2k_test_support::retail_test]
    fn zebra_environment_omits_the_drag_callback_and_its_mass_read() {
        for (world, kind, has_drag) in [(13, 62, false), (30, 23, false), (30, 22, true)] {
            let (session, mut manager, mut fx) = super::super::tests::fixture(world);
            let id = manager
                .iter_all()
                .find(|e| e.entity_type == kind)
                .unwrap()
                .id;
            let metadata = manager.type_runtime_metadata(kind).unwrap().clone();
            let entity = manager.entity_mut(id).unwrap();
            // Isolate E100: the separate surface owner is disabled, and mass
            // is deliberately invalid only for the bit8-gated drag callback.
            entity.collision.state_flags_at_0x08.overwrite(
                ACTOR_SURFACE_OWNER_DISABLED_STATE_BIT,
                ACTOR_SURFACE_OWNER_DISABLED_STATE_BIT,
            );
            entity.mass_raw = 0;
            entity.set_velocity_raw([101, -29, 73]);
            let result = finish(
                &mut manager,
                id,
                &metadata,
                &mut SharedFishFrame {
                    resources: crate::native_ground_actor::NativeGroundResources::ReadOnly(
                        &session.cache,
                    ),
                    world_fx: &mut fx,
                    elapsed_micros: 20_000,
                    global_elapsed_micros: 20_000,
                    retail_tick: 1001,
                },
                20_000,
                true,
            );
            if has_drag {
                assert_eq!(
                    result,
                    Err(SharedFishBlock::Runtime("fish nonzero drag mass"))
                );
            } else {
                assert_eq!(result, Ok(()));
                assert_eq!(
                    manager.entity_mut(id).unwrap().velocity_raw(),
                    [101, -29, 73]
                );
            }
        }
    }

    #[v2k_test_support::retail_test]
    fn detailed_coarse_detailed_callbacks_clear_and_restore_master_motion() {
        let (session, mut manager, mut fx) = super::super::tests::fixture(30);
        let id = manager.iter_all().find(|e| e.entity_type == 22).unwrap().id;
        manager
            .entity_mut(id)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .overwrite(0x40000, 0);
        let mut owner = SharedFishOwner::adopt(&manager, id).unwrap();
        let tick = tick_shared_fish(
            &mut manager,
            owner,
            SharedFishFrame {
                resources: crate::native_ground_actor::NativeGroundResources::ReadOnly(
                    &session.cache,
                ),
                world_fx: &mut fx,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: 1001,
            },
        );
        assert!(
            matches!(tick.outcome, SharedFishOutcome::Advanced { .. }),
            "{:?}",
            tick.outcome
        );
        owner = tick.retained_owner.unwrap();
        let entity = manager.entity_mut(id).unwrap();
        assert_eq!(bits(entity, 0x40000), Ok(0x40000));
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT, 0);
        let parked_motion = (
            entity.position_raw(),
            entity.velocity_raw(),
            entity.rotation_heading_pitch_roll_raw(),
        );
        let parked_runtime = entity.shared_fish_runtime.clone();
        let parked_tasks =
            ActorTaskSlot::IN_RETAIL_TICK_ORDER.map(|slot| entity.actor_task_state(slot).copied());
        let mut reached_coarse_callback = false;
        for retail_tick in 1002..1022 {
            let tick = tick_shared_fish(
                &mut manager,
                owner,
                SharedFishFrame {
                    resources: crate::native_ground_actor::NativeGroundResources::ReadOnly(
                        &session.cache,
                    ),
                    world_fx: &mut fx,
                    elapsed_micros: 20_000,
                    global_elapsed_micros: 20_000,
                    retail_tick,
                },
            );
            assert!(
                matches!(
                    tick.outcome,
                    SharedFishOutcome::Waiting { .. } | SharedFishOutcome::Advanced { .. }
                ),
                "{:?}",
                tick.outcome
            );
            owner = tick.retained_owner.unwrap();
            if matches!(tick.outcome, SharedFishOutcome::Advanced { .. }) {
                reached_coarse_callback = true;
                break;
            }
        }
        assert!(reached_coarse_callback);
        let entity = manager.entity_mut(id).unwrap();
        assert_eq!(bits(entity, 0x40000), Ok(0));
        assert_eq!(
            (
                entity.position_raw(),
                entity.velocity_raw(),
                entity.rotation_heading_pitch_roll_raw()
            ),
            parked_motion
        );
        assert_eq!(entity.shared_fish_runtime, parked_runtime);
        assert_eq!(
            ActorTaskSlot::IN_RETAIL_TICK_ORDER.map(|slot| entity.actor_task_state(slot).copied()),
            parked_tasks
        );
        entity.collision.state_flags_at_0x08.overwrite(
            SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT,
            SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT,
        );
        let tick = tick_shared_fish(
            &mut manager,
            owner,
            SharedFishFrame {
                resources: crate::native_ground_actor::NativeGroundResources::ReadOnly(
                    &session.cache,
                ),
                world_fx: &mut fx,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: 1022,
            },
        );
        assert!(
            matches!(tick.outcome, SharedFishOutcome::Advanced { .. }),
            "{:?}",
            tick.outcome
        );
        let entity = manager.entity_mut(id).unwrap();
        assert_eq!(bits(entity, 0x40000), Ok(0x40000));
        assert_ne!(
            entity.shared_fish_runtime.as_ref().unwrap().sub_f.phase_raw,
            parked_runtime.as_ref().unwrap().sub_f.phase_raw
        );
    }
}
