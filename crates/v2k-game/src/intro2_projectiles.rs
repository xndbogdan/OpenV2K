//! `FUN_00411400` source-FIFO drain during actor presentation.
//!
//! 4942E0 runs the simulation chain before the drawing chain. In normal
//! Intro2 and Playing, 44FFA0 has already completed physical particles and contacts when
//! 53760 -> 11720 reaches this drain. New shots first move on the next update.
//! The final black card submits Klaus alone and does not visit these sources.
//!
//! Every source retains a FIFO through task replacement. Drain sources in
//! manager order, including newly selected emitter families, so allocation
//! and pool saturation do not depend on which Rust adapter owns the actor.

use crate::entity::EntityManager;
use crate::intro2_flyer_aim::{drain_intro2_flyer_shots, Intro2FlyerShotDrainError};
use crate::intro2_type13_aim::{drain_intro2_type13_shots, Type13ShotDrainError};
use crate::ordinary_type47_live::{
    drain_fresh_level1_ordinary_type47_shots, OrdinaryType47LiveError,
};
use crate::world_fx::{ParticleEnvironment, WorldFx};

#[derive(Debug)]
pub enum Intro2ShotDrainError {
    GunTurret(crate::intro2_gun_turret::aim::Intro2GunTurretShotDrainError),
    Type10(crate::intro2_type10::aim::Intro2Type10ShotDrainError),
    Type57(crate::intro2_type57::aim::Intro2Type57ShotDrainError),
    Ptersect(Type13ShotDrainError),
    Ant(OrdinaryType47LiveError),
    Flyer(Intro2FlyerShotDrainError),
    Type16(crate::intro2_type16::aim::Intro2Type16ShotDrainError),
    Type58(crate::intro2_type58::aim::Intro2Type58ShotDrainError),
    Type122(crate::native_type122::aim::Type122ShotDrainError),
    Type18(crate::native_type18::aim::Type18ShotDrainError),
    Type76Family(crate::native_type76::aim::Type76ShotDrainError),
    Type56(crate::native_type56::aim::Type56ShotDrainError),
    Type30(crate::native_type30::aim::Type30ShotDrainError),
    Type40(crate::native_type40::aim::Type40ShotDrainError),
    Type31(crate::native_type31::aim::Type31ShotDrainError),
    Type43(crate::native_type43::aim::Type43ShotDrainError),
    Type35(crate::native_type43::aim::Type35ShotDrainError),
    Type2(crate::native_type38::aim::Type2ShotDrainError),
    Type38Family(crate::native_type38::aim::Type38ShotDrainError),
    Type12Family(crate::native_type12::aim::Type12ShotDrainError),
    Type94(crate::intro2_type94::aim::Intro2Type94ShotDrainError),
    Fish(crate::shared_fish::aim::FishShotDrainError),
    /// `FUN_00413BE0` could not run for this source.
    TransformPass(MuzzlePassError),
    Autobot(crate::entity::Class0ActorError),
}

/// Why the transform-only pass for queued shots stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuzzlePassError {
    DetailStateUnresolved,
    ModelUnavailable,
    BodyBasisUnresolved,
    SubHRuntimeUnavailable,
    /// The type has Sub-M (type `+104`): its selector runs `FUN_004198E0`,
    /// which moves the factory's product and clears every queued shot's
    /// mark. Sub-M types (6, 66, 82, 125) queue only through
    /// `FUN_00419010` in a network game, which the port does not run.
    SubMSelectorOwner,
    /// The component table's `+3C` record is live: two selectors run
    /// `FUN_00421AE0`, the Queen's gun stamps. Only her `FUN_00421B40`
    /// fills it, and her guns fire without queued shots.
    LiveJointRecord,
    Pass(crate::model_tree::ActorTransformPassBoundary),
}

#[derive(Clone, Copy)]
enum EmitterFamily {
    GunTurret,
    Type10,
    Type57,
    Ptersect,
    Ant,
    Flyer,
    Type16,
    Type58,
    Type122,
    Type18,
    Type76Family,
    Type56,
    Type30,
    Type40,
    Type31,
    Type43,
    Type38Family,
    Type12Family,
    Type94,
    Fish,
}

pub fn drain_intro2_projectiles(
    entities: &mut EntityManager,
    world_fx: &mut WorldFx,
    resources: &crate::resource_cache::ResourceCache,
    environment: ParticleEnvironment<'_>,
    retail_tick: u32,
) -> Vec<(u32, Result<usize, Intro2ShotDrainError>)> {
    let sources = entities
        .iter_all()
        .filter_map(|entity| emitter_family(entity).map(|family| (entity.id, family)))
        .collect::<Vec<_>>();
    sources
        .into_iter()
        .map(|(id, family)| {
            (
                id,
                drain_emitter_family(
                    entities,
                    world_fx,
                    resources,
                    environment,
                    retail_tick,
                    id,
                    family,
                ),
            )
        })
        .collect()
}

/// Drain one actor immediately after its model callback visitation (11400).
/// An offscreen source still drains its unstamped FIFO in manager order.
pub fn drain_intro2_projectile_source(
    entities: &mut EntityManager,
    world_fx: &mut WorldFx,
    resources: &crate::resource_cache::ResourceCache,
    environment: ParticleEnvironment<'_>,
    retail_tick: u32,
    id: u32,
) -> Option<Result<usize, Intro2ShotDrainError>> {
    if !entities.autobot_queued_shots(id).is_empty() {
        if let Err(error) = stamp_unstamped_muzzles(entities, world_fx, resources, retail_tick, id)
        {
            return Some(Err(Intro2ShotDrainError::TransformPass(error)));
        }
        return Some(
            entities
                .drain_autobot_shots(id, world_fx, environment, retail_tick)
                .map_err(Intro2ShotDrainError::Autobot),
        );
    }
    let family = entities
        .iter_all()
        .find(|entity| entity.id == id)
        .and_then(emitter_family)?;
    if let Err(error) = stamp_unstamped_muzzles(entities, world_fx, resources, retail_tick, id) {
        return Some(Err(Intro2ShotDrainError::TransformPass(error)));
    }
    Some(drain_emitter_family(
        entities,
        world_fx,
        resources,
        environment,
        retail_tick,
        id,
        family,
    ))
}

impl crate::entity::Entity {
    /// `FUN_004147A0`'s tail after each append: a capability-8 body drawn in
    /// full detail pulses any Sub-G wings (`FUN_0041B9D0`) and asks for
    /// event 9.
    pub(crate) fn shot_appended_4147a0(&mut self, world_fx: &mut WorldFx) {
        use crate::entity_collision_state::RetailRuntimeValue::Known;
        let full_detail = matches!(
            self.collision
                .state_flags_at_0x08
                .masked(crate::entity_view_detail::FULL_DETAIL_STATE_BIT),
            Known(bits) if bits != 0
        );
        if self.capability_flags & 8 == 0 || !full_detail {
            return;
        }
        if let Known(Some(sub_g)) = &mut self.sub_g_06070_runtime {
            sub_g.apply_collision_pulse_1b9d0();
        }
        world_fx.request_firing_hint();
    }
}

/// Every queued shot's append payload, whichever family queued it.
fn queued_requests(
    entity: &crate::entity::Entity,
) -> Vec<crate::generic_projectile_emitter::GenericEmitterAppendRequest> {
    let mut requests = Vec::new();
    if let Some(queue) = &entity.intro2_gun_turret_aim_runtime {
        requests.extend(queue.transient_shots().iter().copied());
    }
    if let Some(queue) = &entity.intro2_type13_aim_runtime {
        requests.extend_from_slice(queue.transient_shots());
    }
    if let Some(queue) = &entity.ordinary_type47_aim_and_fire_runtime {
        requests.extend(queue.queued_requests());
    }
    if let Some(queue) = &entity.intro2_flyer_aim_runtime {
        requests.extend_from_slice(queue.transient_shots());
    }
    for queue in [
        &entity.intro2_type10_aim_runtime,
        &entity.intro2_type57_aim_runtime,
        &entity.intro2_type16_aim_runtime,
        &entity.intro2_type58_aim_runtime,
        &entity.native_type122_aim_runtime,
        &entity.native_type18_aim_runtime,
        &entity.native_type76_aim_runtime,
        &entity.native_type56_aim_runtime,
        &entity.native_type30_aim_runtime,
        &entity.native_type40_aim_runtime,
        &entity.native_type31_aim_runtime,
        &entity.native_type43_aim_runtime,
        &entity.native_type38_aim_runtime,
        &entity.native_type12_aim_runtime,
        &entity.intro2_type94_aim_runtime,
        &entity.shared_fish_aim_runtime,
    ]
    .into_iter()
    .flatten()
    {
        requests.extend_from_slice(queue.transient_shots());
    }
    requests
}

/// `FUN_00411400`'s tail before its launches. `FUN_004147A0` marks each
/// queued shot 1, or in a network game 2 when its method word is zero or the
/// actor held the broader-detail bit as it queued; a muzzle stamp clears the
/// mark. When a mark reaches 2, or 1 with the bit now set (the actor is in
/// the broader or the full-detail window), `FUN_00413BE0` runs the actor's
/// model through the transform-only pass, stamping every shot whose selector
/// it reaches. A shot still marked leaves from the actor's centre.
pub fn stamp_unstamped_muzzles(
    entities: &mut EntityManager,
    world_fx: &mut WorldFx,
    resources: &crate::resource_cache::ResourceCache,
    retail_tick: u32,
    id: u32,
) -> Result<(), MuzzlePassError> {
    use crate::entity_collision_state::RetailRuntimeValue;
    use crate::entity_view_detail::BROADER_DETAIL_STATE_BIT;
    let Some(entity) = entities.iter_all().find(|entity| entity.id == id) else {
        return Ok(());
    };
    let network = world_fx.is_network_game();
    let threshold = match entity
        .collision
        .state_flags_at_0x08
        .masked(BROADER_DETAIL_STATE_BIT)
    {
        RetailRuntimeValue::Known(0) => 2,
        RetailRuntimeValue::Known(_) => 1,
        RetailRuntimeValue::Unresolved => return Err(MuzzlePassError::DetailStateUnresolved),
    };
    let mut requests = queued_requests(entity);
    requests.extend_from_slice(entities.autobot_queued_shots(id));
    let runs = requests.iter().any(|request| {
        let marker =
            if network && (entity.broader_detail_when_queued || request.projectile_method == 0) {
                2
            } else {
                1
            };
        let unstamped = entity
            .emitter_muzzles
            .get(usize::from(request.emitter_selector))
            .is_none_or(|stamp| stamp.is_none());
        unstamped && marker >= threshold
    });
    if !runs {
        return Ok(());
    }
    // FUN_00413BE0 does nothing for a zero model word.
    let Some(model_id) = entity.model_index else {
        return Ok(());
    };
    let RetailRuntimeValue::Known(basis) = entity.physical_body_basis_q31() else {
        return Err(MuzzlePassError::BodyBasisUnresolved);
    };
    let record = resources
        .global_entity_type(entity.entity_type as usize)
        .ok_or(MuzzlePassError::ModelUnavailable)?;
    // FUN_0040A9F0: Sub-H, Sub-E, then +104 (Sub-M) and the component
    // table's +3C record before the terminal suffix. It never reads the
    // authored Sub-G at +E8; FUN_00409A80 zeroes +3C for every actor.
    if record.subsection("M").is_some() {
        return Err(MuzzlePassError::SubMSelectorOwner);
    }
    if entity.queen.record.is_some() {
        return Err(MuzzlePassError::LiveJointRecord);
    }
    let emitter = record.projectile_emitter_descriptor();
    let sub_h_descriptor = record.sub_h_external_frame_descriptor();
    let relation_origin_raw = match entity.collision.recent_relation_id_at_0x60 {
        RetailRuntimeValue::Known(relation) => {
            RetailRuntimeValue::Known(relation.and_then(|other| {
                entities
                    .iter_all()
                    .find(|entity| entity.id == other)
                    .map(|entity| entity.position_raw())
            }))
        }
        RetailRuntimeValue::Unresolved => RetailRuntimeValue::Unresolved,
    };
    let vars = entity.presentation_anim_vars(retail_tick);
    let origin_raw = entity.position_raw();
    let entity = entities
        .entity_mut(id)
        .ok_or(MuzzlePassError::ModelUnavailable)?;
    let sub_h = match (
        sub_h_descriptor.as_ref(),
        &mut entity.sub_h_external_frame_runtime,
    ) {
        (None, _) => None,
        (Some(descriptor), RetailRuntimeValue::Known(Some(runtime))) => Some((runtime, descriptor)),
        (Some(_), _) => return Err(MuzzlePassError::SubHRuntimeUnavailable),
    };
    let mut random_u16 = || world_fx.next_shared_retail_random_u16();
    let reservations = crate::actor_external_frame_fallback::ActorExternalFrameReservations {
        sub_h_records: sub_h_descriptor
            .as_ref()
            .map_or(0, |descriptor| descriptor.records.len() as u16),
        sub_e_joint_slots: emitter.map_or(
            0,
            crate::actor_emitter_external_frame::emitter_external_selector_count,
        ),
        sub_m_present: false,
        live_sub_g_present: false,
    };
    let stamps = crate::model_tree::ActorTransformPass {
        cache: resources,
        model_id,
        vars: &vars,
        origin_raw,
        body_axes_q31: [basis.lateral, basis.up, basis.forward],
        surface: resources
            .terrain()
            .map(|terrain| v2k_render::WorldSurfaceProjection::new(terrain, retail_tick as i32)),
        retail_tick,
        sub_h,
        emitter,
        fallback: Some(
            crate::actor_external_frame_fallback::ActorExternalFrameFallback {
                reservations,
                own_origin_raw: origin_raw,
                relation_origin_raw,
                random_u16: &mut random_u16,
                last_boundary: None,
            },
        ),
    }
    .run()
    .map_err(MuzzlePassError::Pass)?;
    for (slot, stamp) in entity.emitter_muzzles.iter_mut().zip(stamps) {
        if stamp.is_some() {
            *slot = stamp;
        }
    }
    Ok(())
}

fn emitter_family(entity: &crate::entity::Entity) -> Option<EmitterFamily> {
    let family = if entity
        .intro2_gun_turret_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::GunTurret
    } else if entity
        .intro2_type13_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Ptersect
    } else if entity
        .ordinary_type47_aim_and_fire_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Ant
    } else if entity
        .intro2_flyer_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Flyer
    } else if entity
        .intro2_type10_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type10
    } else if entity
        .intro2_type57_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type57
    } else if entity
        .intro2_type16_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type16
    } else if entity
        .intro2_type58_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type58
    } else if entity
        .native_type122_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type122
    } else if entity
        .native_type18_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type18
    } else if entity
        .native_type76_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type76Family
    } else if entity
        .native_type56_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type56
    } else if entity
        .native_type30_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type30
    } else if entity
        .native_type40_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type40
    } else if entity
        .native_type31_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type31
    } else if entity
        .native_type43_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type43
    } else if entity
        .native_type38_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type38Family
    } else if entity
        .native_type12_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type12Family
    } else if entity
        .intro2_type94_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Type94
    } else if entity
        .shared_fish_aim_runtime
        .as_ref()
        .is_some_and(|runtime| runtime.queued_shot_count() > 0)
    {
        EmitterFamily::Fish
    } else {
        return None;
    };
    Some(family)
}

fn drain_emitter_family(
    entities: &mut EntityManager,
    world_fx: &mut WorldFx,
    resources: &crate::resource_cache::ResourceCache,
    environment: ParticleEnvironment<'_>,
    retail_tick: u32,
    id: u32,
    family: EmitterFamily,
) -> Result<usize, Intro2ShotDrainError> {
    match family {
        EmitterFamily::GunTurret => crate::intro2_gun_turret::aim::drain_intro2_gun_turret_shots(
            entities,
            world_fx,
            id,
            resources,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::GunTurret),
        EmitterFamily::Type10 => crate::intro2_type10::aim::drain_intro2_type10_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type10),
        EmitterFamily::Type57 => crate::intro2_type57::aim::drain_intro2_type57_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type57),
        EmitterFamily::Ptersect => {
            drain_intro2_type13_shots(entities, world_fx, id, environment, retail_tick)
                .map(|outcome| outcome.consumed_requests)
                .map_err(Intro2ShotDrainError::Ptersect)
        }
        EmitterFamily::Ant => drain_fresh_level1_ordinary_type47_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Ant),
        EmitterFamily::Type16 => crate::intro2_type16::aim::drain_intro2_type16_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type16),
        EmitterFamily::Type58 => crate::intro2_type58::aim::drain_intro2_type58_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type58),
        EmitterFamily::Type122 => crate::native_type122::aim::drain_type122_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type122),
        EmitterFamily::Type18 => crate::native_type18::aim::drain_type18_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type18),
        EmitterFamily::Type76Family => crate::native_type76::aim::drain_type76_family_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type76Family),
        EmitterFamily::Type56 => crate::native_type56::aim::drain_type56_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type56),
        EmitterFamily::Type30 => crate::native_type30::aim::drain_type30_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type30),
        EmitterFamily::Type40 => crate::native_type40::aim::drain_type40_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type40),
        EmitterFamily::Type31 => crate::native_type31::aim::drain_type31_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type31),
        EmitterFamily::Type43
            if entities
                .iter_all()
                .find(|entity| entity.id == id)
                .and_then(crate::native_type43::type43_row)
                == Some(crate::native_type43::Type43Row::Type35) =>
        {
            crate::native_type43::aim::drain_type35_shots(
                entities,
                world_fx,
                resources,
                id,
                retail_tick,
            )
            .map_err(Intro2ShotDrainError::Type35)
        }
        EmitterFamily::Type43 => crate::native_type43::aim::drain_type43_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type43),
        EmitterFamily::Type38Family
            if entities
                .iter_all()
                .find(|entity| entity.id == id)
                .and_then(crate::native_type38::type38_row)
                == Some(crate::native_type38::Type38Row::Type2) =>
        {
            crate::native_type38::aim::drain_type2_shots(
                entities,
                world_fx,
                resources,
                id,
                retail_tick,
            )
            .map_err(Intro2ShotDrainError::Type2)
        }
        EmitterFamily::Type38Family => crate::native_type38::aim::drain_type38_family_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type38Family),
        EmitterFamily::Type12Family => crate::native_type12::aim::drain_type12_family_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type12Family),
        EmitterFamily::Fish => crate::shared_fish::aim::drain_fish_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Fish),
        EmitterFamily::Type94 => crate::intro2_type94::aim::drain_intro2_type94_shots(
            entities,
            world_fx,
            id,
            environment,
            retail_tick,
        )
        .map(|outcome| outcome.consumed_requests)
        .map_err(Intro2ShotDrainError::Type94),
        EmitterFamily::Flyer => {
            drain_intro2_flyer_shots(entities, world_fx, id, environment, retail_tick)
                .map(|outcome| outcome.consumed_requests)
                .map_err(Intro2ShotDrainError::Flyer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        common_mover::{
            component_dispatch::CommonMoverDispatchMode, type9_attitude::Type9BodyBasis,
        },
        entity_collision_state::RetailRuntimeValue,
        native_ground_actor, native_type56,
        split_and_explode::SplitChildRequest,
    };

    fn queue_native_type56_shots(
        entities: &mut EntityManager,
        resources: &crate::resource_cache::ResourceCache,
        fx: &mut WorldFx,
    ) -> (u32, usize) {
        let mut selected = None;
        for _ in 0..128 {
            let birth = SplitChildRequest {
                requested_entity_handle_raw: 0,
                entity_type: 56,
                position_raw: entities.player().unwrap().position_raw(),
                objective: true,
                velocity_raw: [-2000, -3000, 2000],
                rotation_heading_pitch_roll_raw: [0x9234, 0x8123, 0x7654],
            };
            let publication = entities
                .construct_native_type56(birth, resources, fx, 4793)
                .unwrap();
            if publication.publication.selection.program.class_id == 7 {
                selected = Some(publication.owner.entity_id());
                break;
            }
        }
        let id = selected.expect("genuine selector reaches class7");
        let target = entities.player().unwrap().id;
        let player = entities.entity_mut(target).unwrap();
        player.set_position_raw([0, 1000, 1000]);
        player.set_velocity_raw([0; 3]);
        player.collision.state_flags_at_0x08.overwrite(u32::MAX, 4);
        let entity = entities.entity_mut(id).unwrap();
        entity.set_position_raw([0, 1000, 0]);
        entity.set_velocity_raw([100, 0, -200]);
        entity.set_rotation_heading_pitch_roll_raw([0x4000, 0, 0]);
        entity.physical_body_basis_q31 =
            RetailRuntimeValue::Known(Type9BodyBasis::from_angle_words(0x4000, 0, 0));
        entity.collision.state_flags_at_0x08.overwrite(u32::MAX, 4);
        native_ground_actor::behavior::secondary::<native_type56::profile::Type56Profile>(
            entities, id, 20_000, 4794, fx,
        )
        .unwrap();
        let metadata = entities.type_runtime_metadata(56).unwrap().clone();
        // Exercise real cadence using the process RNG. No captured word or
        // fabricated queue is installed to force a shot.
        for _ in 0..32 {
            let outcome = native_type56::aim::tick_type56_aim(
                CommonMoverDispatchMode::Normal,
                entities,
                fx,
                id,
                125_000,
                Some(&metadata),
            )
            .unwrap();
            if outcome.queued_shots_added > 0 {
                let count = entities
                    .entity_mut(id)
                    .unwrap()
                    .native_type56_aim_runtime
                    .as_ref()
                    .unwrap()
                    .queued_shot_count();
                return (id, count);
            }
        }
        panic!("native cadence did not append a transient");
    }

    /// World 19's Type55 guard: authored Sub-G (+E8) but no Sub-H or Sub-M.
    /// 40A9F0 sends selector 0 of model 1028's root to Sub-E slot 46
    /// `(0, 15, 125)`; the component table's +3C stays null, so its other
    /// selectors reach the terminal suffix.
    #[v2k_test_support::retail_test]
    fn undrawn_sub_g_guard_stamps_its_sub_e_muzzle() {
        use crate::entity_view_detail::BROADER_DETAIL_STATE_BIT;
        use crate::generic_projectile_emitter::{
            GenericEmitterAppendRequest, GenericEmitterSpeedField,
        };
        let (session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(19);
        let id = entities
            .iter_all()
            .find(|entity| entity.entity_type == 55)
            .unwrap()
            .id;
        let record = session.cache.global_entity_type(55).unwrap();
        assert!(record.subsection("G").is_some());
        assert!(record.subsection("M").is_none());
        let metadata = entities.type_runtime_metadata(55).cloned();
        let entity = entities.entity_mut(id).unwrap();
        crate::intro2_type10::aim::ensure_intro2_type10_aim_runtime(entity, metadata.as_ref())
            .unwrap();
        entity
            .intro2_type10_aim_runtime
            .as_mut()
            .unwrap()
            .transient_shots_mut()
            .push(GenericEmitterAppendRequest {
                source_handle: id,
                owner_handle: id,
                projectile_method: 10,
                emitter_selector: 0,
                direction_raw: [0, 0, i32::MAX],
                time_offset_raw: 0,
                speed_field: GenericEmitterSpeedField::Explicit(0),
                auxiliary: false,
            });
        entity.set_position_raw([1000, 2000, 3000]);
        entity.physical_body_basis_q31 = RetailRuntimeValue::Known(Type9BodyBasis {
            lateral: [i32::MAX, 0, 0],
            up: [0, i32::MAX, 0],
            forward: [0, 0, i32::MAX],
        });
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(BROADER_DETAIL_STATE_BIT, BROADER_DETAIL_STATE_BIT);
        entity.emitter_muzzles = [None; 2];
        stamp_unstamped_muzzles(&mut entities, &mut fx, &session.cache, 4794, id).unwrap();
        // Each Q31 identity product loses one unit: 15 -> 14, 125 -> 124.
        assert_eq!(
            entities.entity_mut(id).unwrap().emitter_muzzles,
            [Some([1000, 2014, 3124]), None]
        );

        // The Queen's record is the only live +3C owner; with it the pass holds.
        let entity = entities.entity_mut(id).unwrap();
        entity.emitter_muzzles = [None; 2];
        entity.queen.record = Some(Box::new(crate::queen::QueenRecord::new()));
        assert_eq!(
            stamp_unstamped_muzzles(&mut entities, &mut fx, &session.cache, 4794, id),
            Err(MuzzlePassError::LiveJointRecord)
        );
    }

    #[v2k_test_support::retail_test]
    fn production_source_and_bulk_drains_consume_native_type56_fifo_after_quiet_death() {
        let (session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(19);
        let (id, expected) = queue_native_type56_shots(&mut entities, &session.cache, &mut fx);
        native_type56::death::begin_type56_standard_death(&mut entities, id, &mut fx).unwrap();
        let before = fx.particle_count();
        let result = drain_intro2_projectile_source(
            &mut entities,
            &mut fx,
            &session.cache,
            ParticleEnvironment::Dry,
            4794,
            id,
        )
        .expect("retained Type56 FIFO is a production source")
        .unwrap();
        assert_eq!(result, expected);
        let particles = fx.test_particles_in_virgin_birth_order();
        assert_eq!(particles.len() - before, expected);
        assert!(particles[before..].iter().all(|particle| {
            particle.source_class == 87
                && particle.owner_id == Some(id)
                && particle.source_entity_type_at_birth == Some(56)
                && particle.age_ticks == 0.0
        }));
        assert!(drain_intro2_projectile_source(
            &mut entities,
            &mut fx,
            &session.cache,
            ParticleEnvironment::Dry,
            4794,
            id,
        )
        .is_none());

        let (next, queued) = queue_native_type56_shots(&mut entities, &session.cache, &mut fx);
        let results = drain_intro2_projectiles(
            &mut entities,
            &mut fx,
            &session.cache,
            ParticleEnvironment::Dry,
            4794,
        );
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, next);
        assert_eq!(*results[0].1.as_ref().unwrap(), queued);
        assert!(drain_intro2_projectiles(
            &mut entities,
            &mut fx,
            &session.cache,
            ParticleEnvironment::Dry,
            4794,
        )
        .is_empty());
    }
}
