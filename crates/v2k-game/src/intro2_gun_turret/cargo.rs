//! The cargo beam's drop of an Intro2 gun turret. Class29's style `4C8230`
//! holds a null `+08` (the pickup runs no hook) and `FUN_0040D1C0` at `+0C`:
//! 409030 -> 16750 -> D1C0 aligns the body to the terrain under it (16AC0),
//! sets 0x28 and reselects through AC60.

use super::{
    intro2_gun_turret_allocation_authenticates, native::authenticate_metadata,
    profile::profile_for_entity, Intro2GunTurretOwner,
};
use crate::{
    common_mover::type9_attitude::Type9BodyBasis,
    entity::{Entity, EntityManager},
    entity_behavior::BehaviorChoiceListSource,
    entity_collision_state::{
        EntityTypeRuntimeMetadata, RetailRuntimeValue, REMOTE_OWNED_STATE_BIT,
    },
    entity_relation_release::relation_release_state_word_after,
    ordinary_type9_cargo::Type9CargoReleasePosition,
    terrain_crater::terrain_aligned_actor_basis,
};
use v2k_formats::terrain::TerrainGrid;

const TURRET_STYLE: u32 = 0x004c_8230;

pub(crate) struct GunTurretReleasePlan {
    cargo: u32,
    position: Type9CargoReleasePosition,
    default_flags: u32,
    basis: Type9BodyBasis,
    metadata: EntityTypeRuntimeMetadata,
}

/// Whether 16750's hook for this body is the turret's D1C0.
pub(crate) fn release_hook(entity: &Entity) -> bool {
    intro2_gun_turret_allocation_authenticates(entity)
        && matches!(entity.current_behavior_context, RetailRuntimeValue::Known(Some(context))
            if context.active_style().style_address() == TURRET_STYLE)
}

fn local(entity: &Entity) -> bool {
    entity
        .collision
        .state_flags_at_0x08
        .masked(REMOTE_OWNED_STATE_BIT)
        == RetailRuntimeValue::Known(0)
}

/// Every read the drop's AC60 can fail on, before 18500 removes the Sub-J
/// row or the proxy takes its selector word. Draws stay at commit.
pub(crate) fn prepare_release(
    manager: &EntityManager,
    id: u32,
    parent: u32,
    position: Type9CargoReleasePosition,
    terrain: Option<&TerrainGrid>,
) -> Result<GunTurretReleasePlan, &'static str> {
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .ok_or("turret release allocation")?;
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err("turret release context");
    };
    let state = entity.collision.state_flags_at_0x08;
    if !release_hook(entity)
        || entity.attached_to != Some(parent)
        || state.masked(0x1000 | 0x4000) != RetailRuntimeValue::Known(0x1000)
        || state.masked(0x2000) == RetailRuntimeValue::Unresolved
        || context.choice_list_source()
            != RetailRuntimeValue::Known(BehaviorChoiceListSource::TypeDefault)
    {
        return Err("turret release graph");
    }
    let parent_entity = manager.iter_all().find(|entity| entity.id == parent);
    if !local(entity) || !parent_entity.is_some_and(local) {
        return Err("turret local relation");
    }
    let metadata = manager
        .type_runtime_metadata(entity.entity_type)
        .cloned()
        .ok_or("turret release metadata")?;
    authenticate_metadata(
        profile_for_entity(entity).ok_or("turret release profile")?,
        &metadata,
    )
    .map_err(|_| "turret release metadata")?;
    let default_flags = metadata
        .initializer
        .as_ref()
        .map(|initializer| initializer.initializer_state_flags_raw)
        .ok_or("turret default flags")?;
    let position_raw = match position {
        Type9CargoReleasePosition::Materialiser(raw) => raw,
        _ => entity.position_raw(),
    };
    let basis = terrain_aligned_actor_basis(terrain.ok_or("turret release terrain")?, position_raw);
    Ok(GunTurretReleasePlan {
        cargo: id,
        position,
        default_flags,
        basis,
        metadata,
    })
}

/// 409030's position and 0x40000, 16750's state and C8, then D1C0: the
/// terrain basis and 0x28 (never position or Euler) and AC60's reselect.
pub(crate) fn commit_release(
    manager: &mut EntityManager,
    plan: GunTurretReleasePlan,
    next_random: &mut impl FnMut() -> u32,
) -> Intro2GunTurretOwner {
    let id = plan.cargo;
    let entity = manager.entity_mut(id).expect("prepared turret cargo");
    if let Type9CargoReleasePosition::Materialiser(raw) = plan.position {
        entity.set_position_raw(raw);
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(0x40000, 0x40000);
    }
    entity.collision.state_flags_at_0x08 =
        relation_release_state_word_after(entity.collision.state_flags_at_0x08, plan.default_flags);
    entity.collision.default_state_flags_at_0xc8 = RetailRuntimeValue::Known(plan.default_flags);
    entity.attached_to = None;
    entity.physical_body_basis_q31 = RetailRuntimeValue::Known(plan.basis);
    entity.collision.state_flags_at_0x08.overwrite(0x28, 0x28);
    super::native::reselect_intro2_gun_turret(entity, &plan.metadata, next_random)
        .expect("release preflighted AC60's reads");
    Intro2GunTurretOwner::adopt(manager, id).expect("released turret graph")
}
