//! Late `11AD0 -> 12CF0` static contact for native workers (Intro2's Type8
//! and the level workers 79/90/91/116) and, through
//! [`StaticContactFamily`], the Type7/78/86/95 people.
//!
//! `12CF0` plays type `+8A`, runs `27E20` (a no-op without capability bit 1;
//! workers carry `0x1404`, people `0x1804`), then `A8B0`'s current task `+20`
//! hooks, then the common vtable's `D920`. Every style either family holds
//! has a null `+1C` and masks that never set `0x400` over their `C8 = 0x2F`,
//! so `D920` goes straight to `11760`: separation, then static-before-actor
//! damage on a nonzero impact.
//!
//! `02CA0` is installed only by `02B10`, `02E20`, `02FB0`, `032A0`, `03360`,
//! `03650`, `03900`, `03B70` and `03E20`. Here that is Wander (`02E20`, hook at
//! `402E7B`), Go To Job and the attention route (`03650`, `4036B3`), the
//! Exploding person and the attention wander (`032A0`, `4032FB`), the
//! run-away wander (`02B10`) and Run Away (`03E20`). The carried None
//! (`03230 -> 05F80`), the acquisitions (`01F80`, `02050`, `02100`) and the
//! attention cue (`02A10`) keep `05FF0`'s null hook. Both families have
//! Sub-I, so `02CA0` turns heading `+0x2000` and retargets X/Z with two
//! shared words.

use super::{
    impact::run_intro2_type8_standard_death, intro2_type8_manager_allocation_authenticates,
    validate_worker_metadata, Intro2Type8Block, Intro2Type8Owner, NativeWorkerProfile,
};
use crate::{
    actor_task_dispatcher::{ActorTaskRuntime, ActorTaskRuntimeFamily},
    actor_task_owner::ActorTaskSlot,
    damage::{velocity_delta_impact_raw, DamageDeliveryRecord, DamagePacket},
    entity::{Entity, EntityManager},
    entity_collision_state::{
        active_model_slot_from_state_flags, EntityTypeRuntimeMetadata, RetailRuntimeValue,
        ACTIVE_MODEL_SLOT_HIGH_STATE_BIT, ACTIVE_MODEL_SLOT_LOW_STATE_BIT, REMOTE_OWNED_STATE_BIT,
    },
    follow_beacons::static_contact::{
        plan_wander_private_static_contact, FollowBeaconsStaticContactTopology,
        WanderPrivateStaticContactRequest,
    },
    intro2_contacts::Intro2ContactFrame,
    live_actor_checked_damage::{
        apply_live_actor_checked_damage, LiveActorDamageEntry, LiveActorDamageError,
        LiveActorDamageOutcome, LiveActorDamageRequest, LiveActorDeathResult,
    },
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    static_contact::{
        apply_contact_response_raw, scan_deepest_static_contact, static_contact_subject_eligible,
        StaticContactError, StaticContactQuery, StaticModelContact,
    },
    static_damage::StaticDamageOutcome,
    static_damage_live::{resolve_current_static_damage_target, CurrentStaticDamageLookupError},
    world_fx::WorldFx,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticContactBlock<B, O> {
    Runtime(&'static str),
    Metadata(B),
    UnsupportedStyle(u32),
    UnsupportedTask {
        slot: ActorTaskSlot,
        family: ActorTaskRuntimeFamily,
    },
    Scan(StaticContactError),
    StaticLookup(CurrentStaticDamageLookupError),
    UnsupportedStaticKind(u32),
    UnsupportedStaticSound(u16),
    Damage(LiveActorDamageError<B, O>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticContactApplied<O> {
    pub contact: StaticModelContact,
    pub position_before_raw: [i16; 3],
    pub position_after_raw: [i16; 3],
    pub velocity_before_raw: [i16; 3],
    pub velocity_after_raw: [i16; 3],
    pub impact_raw: i32,
    pub static_damage: Option<StaticDamageOutcome>,
    pub actor_damage: Option<LiveActorDamageOutcome<O>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticContactOutcome<B, O> {
    Ineligible,
    Miss,
    Applied(StaticContactApplied<O>),
    Blocked {
        reason: StaticContactBlock<B, O>,
        committed_prefix: bool,
    },
}

pub type WorkerStaticContactBlock = StaticContactBlock<Intro2Type8Block, Intro2Type8Owner>;
pub type WorkerStaticContactApplied = StaticContactApplied<Intro2Type8Owner>;
pub type WorkerStaticContactOutcome = StaticContactOutcome<Intro2Type8Block, Intro2Type8Owner>;

/// A live family this late static contact serves: its allocation receipt,
/// metadata, task custody and standard death. Everything else is shared.
pub(crate) trait StaticContactFamily {
    type Block;
    type Owner: Copy;
    /// The block when the allocation receipt fails.
    const ALLOCATION: &'static str;
    /// The constructor identity and live runtime; anything else is not ours.
    fn admits(entity: &Entity) -> bool;
    fn allocation_authenticates(manager: &EntityManager, id: u32) -> bool;
    fn validate_metadata(
        entity_type: u32,
        metadata: &EntityTypeRuntimeMetadata,
    ) -> Result<(), Self::Block>;
    fn begin_custody(
        tasks: &mut SpecializedActorTaskScheduler,
        manager: &EntityManager,
        id: u32,
    ) -> bool;
    fn park(tasks: &mut SpecializedActorTaskScheduler, id: u32);
    fn register(tasks: &mut SpecializedActorTaskScheduler, owner: Self::Owner);
    fn standard_death(
        manager: &mut EntityManager,
        id: u32,
        fx: &mut WorldFx,
    ) -> Result<LiveActorDeathResult<Self::Owner>, Self::Block>;
}

pub(crate) struct NativeWorkers;

impl StaticContactFamily for NativeWorkers {
    type Block = Intro2Type8Block;
    type Owner = Intro2Type8Owner;
    const ALLOCATION: &'static str = "native worker allocation";
    fn admits(entity: &Entity) -> bool {
        NativeWorkerProfile::from_entity_type(entity.entity_type).is_some()
            && entity.intro2_type8_runtime.is_some()
    }
    fn allocation_authenticates(manager: &EntityManager, id: u32) -> bool {
        intro2_type8_manager_allocation_authenticates(manager, id)
    }
    fn validate_metadata(
        entity_type: u32,
        metadata: &EntityTypeRuntimeMetadata,
    ) -> Result<(), Self::Block> {
        validate_worker_metadata(entity_type, metadata)
    }
    fn begin_custody(
        tasks: &mut SpecializedActorTaskScheduler,
        manager: &EntityManager,
        id: u32,
    ) -> bool {
        tasks.begin_intro2_type8_external_mutation(manager, id)
    }
    fn park(tasks: &mut SpecializedActorTaskScheduler, id: u32) {
        tasks.park_intro2_type8_external_prefix(id)
    }
    fn register(tasks: &mut SpecializedActorTaskScheduler, owner: Self::Owner) {
        tasks.register_intro2_type8(owner)
    }
    fn standard_death(
        manager: &mut EntityManager,
        id: u32,
        fx: &mut WorldFx,
    ) -> Result<LiveActorDeathResult<Self::Owner>, Self::Block> {
        run_intro2_type8_standard_death(manager, id, fx)
    }
}

/// One worker's static prefix. A block stops this subject's pair walk; a
/// failure after a committed write parks the worker's owner.
pub fn resolve_worker_static_contact(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
) -> WorkerStaticContactOutcome {
    resolve_family_static_contact::<NativeWorkers>(frame, id)
}

pub(crate) fn resolve_family_static_contact<F: StaticContactFamily>(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
) -> StaticContactOutcome<F::Block, F::Owner> {
    let mut committed = false;
    match resolve::<F>(frame, id, &mut committed) {
        Ok(outcome) => outcome,
        Err(reason) => {
            if committed {
                F::park(frame.actor_tasks, id);
            }
            StaticContactOutcome::Blocked {
                reason,
                committed_prefix: committed,
            }
        }
    }
}

/// The styles both families hold: each `+1C` is null and `+34` sets at most
/// `0x80`, so `D920` never crushes (`0x400`) and goes straight to `11760`.
const STATIC_STYLES: [u32; 11] = [
    0x004c_79c0, // Wander
    0x004c_8788, // Go To Job
    0x004c_70c0, // Exploding
    0x004c_7a08, // carried
    0x004c_87d0, // carried
    0x004c_76a8, // carried
    0x004c_8740, // carried
    crate::attract_attention::ATTRACT_ATTENTION_INITIAL_STYLE_ADDRESS,
    crate::attract_attention::ATTRACT_ATTENTION_TARGET_STYLE_ADDRESS,
    crate::run_away::RUN_AWAY_ACQUIRING_STYLE_ADDRESS,
    crate::run_away::RUN_AWAY_FLEEING_STYLE_ADDRESS,
];

fn resolve<F: StaticContactFamily>(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    committed: &mut bool,
) -> Result<StaticContactOutcome<F::Block, F::Owner>, StaticContactBlock<F::Block, F::Owner>> {
    use StaticContactBlock as Block;
    let Some(entity) = frame
        .entities
        .iter_all()
        .find(|entity| entity.id == id && entity.active)
    else {
        return Ok(StaticContactOutcome::Ineligible);
    };
    if !F::admits(entity) {
        return Ok(StaticContactOutcome::Ineligible);
    }
    let entity_type = entity.entity_type;
    if !F::allocation_authenticates(frame.entities, id) {
        return Err(Block::Runtime(F::ALLOCATION));
    }
    let selector = match entity
        .collision
        .state_flags_at_0x08
        .masked(ACTIVE_MODEL_SLOT_LOW_STATE_BIT | ACTIVE_MODEL_SLOT_HIGH_STATE_BIT)
    {
        RetailRuntimeValue::Known(selector) => selector,
        _ => return Err(Block::Runtime("active model selector")),
    };
    let model_id = entity
        .model_in_slot(active_model_slot_from_state_flags(selector))
        .ok_or(Block::Runtime("active model"))?;
    let model = frame
        .resources
        .global_model(model_id)
        .ok_or(Block::Runtime("active model resource"))?;
    match static_contact_subject_eligible(&entity.collision, model.collision_radius_raw) {
        RetailRuntimeValue::Known(false) => return Ok(StaticContactOutcome::Ineligible),
        RetailRuntimeValue::Unresolved => return Err(Block::Runtime("static scan eligibility")),
        RetailRuntimeValue::Known(true) => {}
    }
    let RetailRuntimeValue::Known(basis) = entity.physical_body_basis_q31() else {
        return Err(Block::Runtime("physical body basis"));
    };
    let contact = scan_deepest_static_contact(StaticContactQuery {
        terrain: frame
            .resources
            .level_terrain()
            .ok_or(Block::Runtime("terrain"))?,
        terrain_objects: frame
            .resources
            .terrain_objects()
            .ok_or(Block::Runtime("terrain objects"))?,
        model_pool: &*frame.resources,
        tick: frame.retail_tick,
        active_model: model,
        active_model_basis: basis,
        active_anim_vars: &entity.presentation_anim_vars(frame.retail_tick),
        position_raw: entity.position_raw(),
    })
    .map_err(Block::Scan)?;
    let Some(contact) = contact else {
        return Ok(StaticContactOutcome::Miss);
    };
    let metadata = frame
        .entities
        .type_runtime_metadata(entity_type)
        .ok_or(Block::Runtime("family metadata"))?;
    F::validate_metadata(entity_type, metadata).map_err(Block::Metadata)?;
    // 27E20's kind actions need capability bit 1; 0x1404 and 0x1804 leave them out.
    if entity.capability_flags & 1 != 0 {
        return Err(Block::Runtime("static capability"));
    }
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Block::Runtime("current static style"));
    };
    let style = context.active_style().style_address();
    if !STATIC_STYLES.contains(&style) {
        return Err(Block::UnsupportedStyle(style));
    }
    // 12CF0 plays type +8A, and 11760 again scaled by a nonzero impact. Every
    // worker and person row has it zero; any other value fails closed before a write.
    let cue = frame
        .resources
        .global_entity_type(entity_type as usize)
        .map(|record| u16::from_le_bytes([record.raw_header[0x8a], record.raw_header[0x8b]]))
        .ok_or(Block::Runtime("type record"))?;
    if cue != 0 {
        return Err(Block::UnsupportedStaticSound(cue));
    }
    if !F::begin_custody(frame.actor_tasks, frame.entities, id) {
        return Err(Block::Runtime("completed static custody"));
    }
    apply_task_static_hooks::<F>(frame, id, committed)?;
    apply_contact::<F>(frame, id, contact, committed).map(StaticContactOutcome::Applied)
}

/// `A8B0` visits the freshly read slots in Primary/Secondary/Tertiary order.
fn task_has_static_retarget(task: &ActorTaskRuntime) -> Option<bool> {
    match task {
        ActorTaskRuntime::OrdinaryType9Wander(_)
        | ActorTaskRuntime::GoToJob(_)
        | ActorTaskRuntime::SharedRetarget(_)
        | ActorTaskRuntime::RunAway(_)
        | ActorTaskRuntime::AttractAttentionTargetRoute(_) => Some(true),
        ActorTaskRuntime::None
        | ActorTaskRuntime::TargetAcquisition(_)
        | ActorTaskRuntime::AttractAttentionCandidate(_)
        | ActorTaskRuntime::AttractAttentionCue(_) => Some(false),
        _ => None,
    }
}

fn apply_task_static_hooks<F: StaticContactFamily>(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    committed: &mut bool,
) -> Result<(), StaticContactBlock<F::Block, F::Owner>> {
    use StaticContactBlock as Block;
    for slot in ActorTaskSlot::IN_RETAIL_TICK_ORDER {
        let entity = frame
            .entities
            .entity_mut(id)
            .ok_or(Block::Runtime("allocation"))?;
        let Some(task_id) = entity.actor_tasks.task_in_slot(slot) else {
            continue;
        };
        let task = entity
            .actor_tasks
            .task_state(task_id)
            .ok_or(Block::Runtime("static task"))?;
        match task_has_static_retarget(task) {
            Some(false) => continue,
            None => {
                return Err(Block::UnsupportedTask {
                    slot,
                    family: task.family(),
                })
            }
            Some(true) => {}
        }
        let private_state = crate::native_actor_descriptor_contact::private_state(task)
            .expect("audited static task private layout");
        let plan = plan_wander_private_static_contact(
            WanderPrivateStaticContactRequest {
                private_state,
                controlled_position_raw: entity.position_raw(),
                heading_raw: entity.heading_raw(),
                topology: RetailRuntimeValue::Known(FollowBeaconsStaticContactTopology {
                    sub_i: true,
                    sub_a: None,
                    sub_f: false,
                    sub_g: false,
                }),
            },
            || u32::from(frame.world_fx.next_shared_retail_random_u16()),
        )
        .expect("authenticated Sub-I topology");
        *committed = true;
        crate::native_actor_descriptor_contact::commit_private(
            entity.actor_tasks.task_state_mut(task_id).unwrap(),
            plan.private_state_after,
        );
        entity.set_heading_raw(plan.heading_raw);
    }
    Ok(())
}

fn apply_contact<F: StaticContactFamily>(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    contact: StaticModelContact,
    committed: &mut bool,
) -> Result<StaticContactApplied<F::Owner>, StaticContactBlock<F::Block, F::Owner>> {
    use StaticContactBlock as Block;
    let entity = frame
        .entities
        .entity_mut(id)
        .ok_or(Block::Runtime("allocation"))?;
    let position_before_raw = entity.position_raw();
    let velocity_before_raw = entity.velocity_raw();
    let mut position_after_raw = position_before_raw;
    let mut velocity_after_raw = velocity_before_raw;
    apply_contact_response_raw(&mut position_after_raw, &mut velocity_after_raw, contact);
    *committed = true;
    entity.set_motion_raw(position_after_raw, velocity_after_raw);
    // 11760 rereads remote ownership after the response, before delivery.
    let impact_raw = match entity
        .collision
        .state_flags_at_0x08
        .masked(REMOTE_OWNED_STATE_BIT)
    {
        RetailRuntimeValue::Known(0) => {
            velocity_delta_impact_raw(velocity_before_raw, velocity_after_raw, entity.mass_raw)
        }
        RetailRuntimeValue::Known(_) => 0,
        RetailRuntimeValue::Unresolved => return Err(Block::Runtime("post-response remote state")),
    };
    let delivery = DamageDeliveryRecord {
        packet: DamagePacket::collision(impact_raw),
        source_entity_type_raw: entity.entity_type,
        owner_handle: entity.id,
    };
    let mut applied = StaticContactApplied {
        contact,
        position_before_raw,
        position_after_raw,
        velocity_before_raw,
        velocity_after_raw,
        impact_raw,
        static_damage: None,
        actor_damage: None,
    };
    if impact_raw == 0 {
        return Ok(applied);
    }
    if let Some(target) = resolve_current_static_damage_target(frame.resources, contact.cell)
        .map_err(Block::StaticLookup)?
    {
        let world_fx = &mut *frame.world_fx;
        let outcome = frame
            .static_damage
            .submit_hit(target, delivery.packet, &mut || {
                world_fx.next_shared_retail_random_u16()
            });
        match outcome {
            StaticDamageOutcome::UnsupportedKind { kind_index } => {
                return Err(Block::UnsupportedStaticKind(kind_index));
            }
            StaticDamageOutcome::BurnedKind10Transition { cell, .. } => {
                frame.resources.apply_burned_kind_10_transition(cell);
            }
            StaticDamageOutcome::ImmediateBurn { cell, .. } => {
                crate::static_terrain_burn::apply_immediate_static_burn(
                    cell,
                    frame.resources,
                    frame.world_fx,
                    frame.retail_tick,
                )
                .map_err(|error| {
                    Block::StaticLookup(CurrentStaticDamageLookupError::BurnCallback(error))
                })?;
            }
            _ => {}
        }
        applied.static_damage = Some(outcome);
    }
    let damage = apply_live_actor_checked_damage(
        frame.entities,
        frame.world_fx,
        LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            feedback: None,
            entity_id: id,
            delivery,
            entry: LiveActorDamageEntry::Checked,
        },
        |manager, fx, _feedback| F::standard_death(manager, id, fx),
    );
    let damage = match damage {
        Ok(damage) => damage,
        Err(error) => {
            *committed |= error.committed_prefix;
            if let Some(owner) = error.death_publication {
                F::register(frame.actor_tasks, owner);
            }
            return Err(Block::Damage(error));
        }
    };
    if let Some(owner) = damage.death_publication {
        F::register(frame.actor_tasks, owner);
    }
    applied.actor_damage = Some(damage);
    Ok(applied)
}
