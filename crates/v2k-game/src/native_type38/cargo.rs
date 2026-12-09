//! Type107/Type121's cargo-beam relation callbacks. Search's styles hold
//! `FUN_0040CE70` at `+08`: 16700 -> DBF0 -> CE70 -> CD70 switches the turret
//! to class7 variant2 (`4C7AE0`), whose `+0C` is `FUN_0040CE90`: 409030 ->
//! 16750 -> CE90 reselects it. Class29's `+08` is null, and its `+0C` is
//! `FUN_0040D1C0`: 16AC0's terrain basis and 0x28, then the same AC60.

use super::*;
use crate::{
    actor_task_dispatcher::{
        prepare_shared_generic_constructor_suffix, ActorTaskRuntime, SharedGenericConstructorEffect,
    },
    actor_task_owner::{ActorTaskSlot, PreparedActorTask},
    common_mover::type9_attitude::Type9BodyBasis,
    entity_behavior::{
        audited_behavior_style, translate_state_policy, BehaviorChoiceListSource,
        BehaviorDescriptorIdentity,
    },
    entity_collision_state::REMOTE_OWNED_STATE_BIT,
    entity_relation_release::relation_release_state_word_after,
    intro2_gun_turret::host::GunTurretHost,
    native_ground_actor::behavior::{reselect, ReselectionEntry},
    ordinary_type9_cargo::Type9CargoReleasePosition,
    terrain_crater::terrain_aligned_actor_basis,
};
use v2k_formats::terrain::TerrainGrid;

/// Class7 variant2: `+0C` CE90, `+34` 0x80, `+38` 0x2, initializer ADB0.
pub(crate) const CARRYING_STYLE: u32 = 0x004c_7ae0;

fn turret_style(entity: &Entity) -> Option<u32> {
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return None;
    };
    type38_row(entity)
        .is_some_and(Type38Row::turrets)
        .then(|| context.active_style().style_address())
}

/// Whether 16700 runs CE70 for this body: a mobile turret in Search.
pub(crate) fn attach_hook(entity: &Entity) -> bool {
    matches!(turret_style(entity), Some(0x004c_7a50 | 0x004c_7a98))
}

/// Whether 16750 runs CE90 (carrying) or D1C0 (class29) for this body.
pub(crate) fn release_hook(entity: &Entity) -> bool {
    matches!(turret_style(entity), Some(CARRYING_STYLE | 0x004c_8230))
}

fn local(manager: &EntityManager, id: u32) -> bool {
    manager.iter_all().any(|entity| {
        entity.id == id
            && entity.active
            && entity
                .collision
                .state_flags_at_0x08
                .masked(REMOTE_OWNED_STATE_BIT)
                == RetailRuntimeValue::Known(0)
    })
}

fn authenticated_row(manager: &EntityManager, id: u32) -> Result<Type38Row, &'static str> {
    let row = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .filter(|_| manager_allocation_authenticates(manager, id))
        .and_then(type38_row)
        .filter(|row| row.turrets())
        .ok_or("Type38 relation allocation")?;
    authenticate_metadata(
        row,
        manager
            .type_runtime_metadata(row.entity_type())
            .ok_or("Type38 relation metadata")?,
    )
    .map_err(|_| "Type38 relation metadata")?;
    Ok(row)
}

pub(crate) struct Type38AttachPlan {
    pub cargo: u32,
    pub parent: u32,
    context: BehaviorContextRuntime,
    metadata: EntityTypeRuntimeMetadata,
}

pub(crate) fn prepare_attach(
    manager: &EntityManager,
    id: u32,
    parent: u32,
) -> Result<Type38AttachPlan, &'static str> {
    let row = authenticated_row(manager, id)?;
    let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
    if !attach_hook(entity) || entity.attached_to.is_some() {
        return Err("Type38 attach style");
    }
    if !local(manager, id) || !local(manager, parent) {
        return Err("Type38 local relation");
    }
    // CD70's no-cue arm: capability 0x1000 set and 0xC00 clear.
    if entity.capability_flags & 0x1c00 != 0x1000 {
        return Err("Type38 attach capability");
    }
    if !matches!(
        entity.sub_a_propulsion_runtime,
        RetailRuntimeValue::Known(Some(_))
    ) {
        return Err("Type38 attach Sub-A");
    }
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        unreachable!("attach_hook read the context");
    };
    let BehaviorDescriptorIdentity::Named(program) = context.descriptor() else {
        return Err("Type38 attach context");
    };
    // C6B0 keeps the target handle and choice-list source.
    let carrying = BehaviorContextRuntime::named_audited(
        program,
        2,
        context.choice_list_source(),
        context.target_handle_at_0x08(),
        context.auxiliary_word_at_0x0c(),
        *audited_behavior_style(7, 2).ok_or("Type38 carrying style")?,
    )
    .ok_or("Type38 carrying context")?;
    Ok(Type38AttachPlan {
        cargo: id,
        parent,
        context: carrying,
        metadata: manager
            .type_runtime_metadata(row.entity_type())
            .unwrap()
            .clone(),
    })
}

/// CD70 -> C6B0 -> ADB0, after 16700's relation writes.
pub(crate) fn commit_attach(manager: &mut EntityManager, plan: Type38AttachPlan, fx: &mut WorldFx) {
    let entity = manager
        .entity_mut(plan.cargo)
        .expect("prepared Type38 cargo");
    assert_eq!(entity.attached_to, Some(plan.parent));
    entity.collision.state_flags_at_0x08.overwrite(0x8000, 0);
    entity.current_behavior_context = RetailRuntimeValue::Known(Some(plan.context));
    // `+34` 0x80 applies as written; `+38` 0x2 is applied reversed.
    let enabled = translate_state_policy(0x80);
    let disabled = translate_state_policy(2);
    let set = enabled.set_bits | disabled.clear_bits;
    let clear = enabled.clear_bits | disabled.set_bits;
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(set | clear, set);
    // ADB0: clear Tertiary then Secondary, then 403230's None through 06070.
    entity.actor_tasks.clear_slot(ActorTaskSlot::Tertiary);
    entity.actor_tasks.clear_slot(ActorTaskSlot::Secondary);
    let prepared = prepare_shared_generic_constructor_suffix(
        PreparedActorTask::new(ActorTaskRuntime::None),
        &plan.metadata,
    )
    .expect("authenticated Type38 topology");
    let RetailRuntimeValue::Known(Some(a)) = &mut entity.sub_a_propulsion_runtime else {
        unreachable!("prepared Sub-A");
    };
    let prepared = prepared.apply_suffix(
        || u32::from(fx.next_shared_retail_random_u16()),
        |effect| match effect {
            SharedGenericConstructorEffect::WriteSubADirection {
                direction_multiplier,
            } => a.set_direction_multiplier(direction_multiplier),
            SharedGenericConstructorEffect::WriteSubATargetSpeed {
                target_speed_raw, ..
            } => a.apply_shared_initializer_target_speed_write(target_speed_raw),
            SharedGenericConstructorEffect::WriteSubHState08 { .. } => {
                unreachable!("the turrets own no Sub-H")
            }
        },
    );
    entity
        .actor_tasks
        .replace_prepared(ActorTaskSlot::Primary, prepared);
}

pub(crate) struct Type38ReleasePlan {
    pub cargo: u32,
    row: Type38Row,
    position: Type9CargoReleasePosition,
    /// D1C0's 16AC0 basis; CE90 sets 0x8000 instead.
    aligned_basis: Option<Type9BodyBasis>,
}

/// Every read the release's AC60 can fail on, against the state and position
/// it leaves, before 18500 removes the Sub-J row. Draws stay at commit.
pub(crate) fn prepare_release(
    manager: &EntityManager,
    id: u32,
    parent: u32,
    position: Type9CargoReleasePosition,
    terrain: Option<&TerrainGrid>,
) -> Result<Type38ReleasePlan, &'static str> {
    let row = authenticated_row(manager, id)?;
    let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err("Type38 release context");
    };
    if !release_hook(entity)
        || Type38FamilyOwner::adopt(manager, id).is_err()
        || entity.attached_to != Some(parent)
        || entity.collision.state_flags_at_0x08.masked(0x1000 | 0x4000)
            != RetailRuntimeValue::Known(0x1000)
        || context.choice_list_source()
            != RetailRuntimeValue::Known(BehaviorChoiceListSource::TypeDefault)
    {
        return Err("Type38 release graph");
    }
    if !local(manager, id) || !local(manager, parent) {
        return Err("Type38 local relation");
    }
    let mut state = entity.collision.state_flags_at_0x08;
    let mut owner = shared::candidate(entity);
    if let Type9CargoReleasePosition::Materialiser(raw) = position {
        owner.position_raw = raw;
        state.overwrite(0x40000, 0x40000);
    }
    state = relation_release_state_word_after(state, row.default_flags());
    let aligned_basis = if context.active_style().style_address() == CARRYING_STYLE {
        state.overwrite(0x8000, 0x8000);
        None
    } else {
        state.overwrite(0x28, 0x28);
        Some(terrain_aligned_actor_basis(
            terrain.ok_or("Type38 release terrain")?,
            owner.position_raw,
        ))
    };
    owner.state_flags_raw = state;
    owner.attached_entity_handle = entity.collision.recent_relation_id_at_0x60;
    let RetailRuntimeValue::Known(axis) = entity.actor_common_axis_descriptor else {
        return Err("Type38 release axis");
    };
    let candidates: Vec<_> = manager
        .iter_all()
        .filter(|entity| entity.active)
        .map(shared::candidate)
        .collect();
    // The rows' rules: Always, BaddieNearby (mask 8) and BaseNearby (0x20).
    for mask in [8, 0x20] {
        shared::nearby_within(owner, &candidates, mask, axis.strict_axis_limit_raw)
            .map_err(|_| "Type38 release selector")?;
    }
    // Search's B6C0 reads this storage; class29's D190 reads L's outputs.
    if !super::tasks::initializer_storage_authenticates(entity)
        || super::turret::Type107Turret::l_outputs(entity).is_none()
    {
        return Err("Type38 release storage");
    }
    Ok(Type38ReleasePlan {
        cargo: id,
        row,
        position,
        aligned_basis,
    })
}

/// 409030's position and anchor, 16750, then CE90 (0x8000, no Sub-I) or
/// D1C0 (16AC0's basis and 0x28, never position or Euler), then AC60.
pub(crate) fn commit_release(
    manager: &mut EntityManager,
    plan: Type38ReleasePlan,
    fx: &mut WorldFx,
    retail_tick: u32,
) -> Type38FamilyOwner {
    let id = plan.cargo;
    let entity = manager.entity_mut(id).expect("prepared Type38 cargo");
    if let Type9CargoReleasePosition::Materialiser(raw) = plan.position {
        entity.set_position_raw(raw);
        entity.native_type38_runtime.as_mut().unwrap().anchor_raw = raw;
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(0x40000, 0x40000);
    }
    let flags = plan.row.default_flags();
    entity.collision.state_flags_at_0x08 =
        relation_release_state_word_after(entity.collision.state_flags_at_0x08, flags);
    entity.collision.default_state_flags_at_0xc8 = RetailRuntimeValue::Known(flags);
    entity.attached_to = None;
    if let Some(basis) = plan.aligned_basis {
        entity.physical_body_basis_q31 = RetailRuntimeValue::Known(basis);
        entity.collision.state_flags_at_0x08.overwrite(0x28, 0x28);
    } else {
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(0x8000, 0x8000);
    }
    match plan.row {
        Type38Row::Type107 => reselect::<profile::Type107Profile>(
            manager,
            id,
            retail_tick,
            fx,
            None,
            ReselectionEntry::TaskResult,
        ),
        Type38Row::Type121 => reselect::<profile::Type121Profile>(
            manager,
            id,
            retail_tick,
            fx,
            None,
            ReselectionEntry::TaskResult,
        ),
        _ => unreachable!("only the turrets carry"),
    }
    .expect("release preflighted AC60's selectors and storage");
    Type38FamilyOwner::adopt(manager, id).expect("released Type38 graph")
}
