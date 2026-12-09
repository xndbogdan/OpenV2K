//! One complete retained Hive visit at its `13500` live-list position.

use super::*;
use crate::{
    entity::{
        EntityConstructionResources, HiveBirthManagerContext, HiveBirthManagerHost, HiveWalkDeath,
    },
    entity_emitters::{AuthoredHiveComponentEffects, AuthoredRadialEmission, ComponentUpdateMode},
    hive_birth::HiveBirthVisit,
    hive_controller::AuthoredHiveComponentFrame,
    infection_evolution::{
        InfectionCellWrite, InfectionEvolutionEffects, InfectionTailSound, InfectionTerrainSnapshot,
    },
    world_complete_results::WorldCompleteTally,
};

#[cfg(test)]
mod fallback_tests;
#[cfg(test)]
mod tests;

pub struct HiveComponentProductionContext<'a> {
    pub world_complete_tally: &'a mut WorldCompleteTally,
}

pub(super) struct HiveComponentProductionPass {
    pub newborn_owners: Vec<crate::entity::NativeHiveNewborn>,
    pub terrain_changed: bool,
    pub diagnostics: Vec<String>,
}

/// The production Hive's effects: `FUN_00436960` and `FUN_00436750` write
/// the terrain through `FUN_00433720` and its listeners between their draws.
struct LiveHiveEffects<'a> {
    resources: &'a mut ResourceCache,
    world_fx: &'a mut WorldFx,
    retail_tick: u32,
    blocked: Option<&'static str>,
}

impl InfectionEvolutionEffects for LiveHiveEffects<'_> {
    fn next_shared_random_u16(&mut self) -> u16 {
        self.world_fx.next_shared_retail_random_u16()
    }

    fn queue_infection_tail_sound(&mut self, sound: InfectionTailSound) {
        self.world_fx.queue_infection_tail_sound(sound);
    }

    fn write_infection(&mut self, write: InfectionCellWrite) {
        if let Err(listener) = crate::infection_listeners::write_infection(
            self.resources,
            self.world_fx,
            write,
            self.retail_tick,
        ) {
            self.blocked.get_or_insert(listener);
        }
    }
}

impl AuthoredHiveComponentEffects for LiveHiveEffects<'_> {
    fn emit_authored_radial(&mut self, emission: AuthoredRadialEmission) {
        debug_assert_eq!(
            emission.particle_class,
            crate::world_fx::ALIEN_HIVE_PARTICLE_CLASS
        );
        self.world_fx.emit_alien_hive_particle_raw(
            emission.position_raw,
            emission.source_id,
            crate::world_fx::ParticleBirthContext::current_level(self.resources, self.retail_tick),
        );
    }

    fn queue_hive_detailed_sound(&mut self, sound_id: u16, position_raw: [i16; 3]) {
        self.world_fx
            .queue_networked_positional_sound_raw(sound_id, position_raw);
    }
}

/// A step of `FUN_0041BEB0` that reaches the whole world.
pub(super) enum HiveVisitStep {
    /// A death branch, between the walk's health logic and its creature rows.
    Death(HiveWalkDeath),
    /// The mouth walk (`41C54C`), after the creature rows and before the
    /// final `1CA90`; the rows' newborns join the scheduler's custody first.
    Mouth(Vec<crate::entity::NativeHiveNewborn>),
}

/// The scheduler's world for the steps of a Hive's visit that reach it.
pub(super) type HiveVisitHost<'a> = dyn FnMut(
        HiveVisitStep,
        &mut EntityManager,
        &mut ResourceCache,
        &mut WorldFx,
        &mut GameplayNotifications,
    ) + 'a;

/// What a death branch reached.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct HiveWalkDeathOutcome {
    pub terrain_changed: bool,
    /// `4567B0`: `FUN_0041D050` left no Hive locked, so the world is complete.
    pub completion: bool,
}

/// `FUN_0041BEB0`'s death branch on one Hive; the frame's scheduler holds
/// every actor's owner.
pub(super) fn run_hive_walk_death(
    due: HiveWalkDeath,
    hive_id: u32,
    frame: crate::main_base_abort_production::GenericDeathFrame<'_>,
) -> Result<HiveWalkDeathOutcome, String> {
    let mut outcome = HiveWalkDeathOutcome::default();
    let HiveWalkDeath::Branch { forced, locked } = due else {
        outcome.terrain_changed =
            crate::main_base_abort_production::run_generic_death(hive_id, frame)
                .map_err(|block| format!("{block:?}"))?;
        return Ok(outcome);
    };
    let crate::main_base_abort_production::GenericDeathFrame {
        entities,
        resources,
        static_damage,
        player_hull,
        world_fx,
        scheduler,
        notifications,
        retail_tick,
        extra_lives,
    } = frame;
    let hostile = crate::hive_controller::objective_hostile_present(entities.iter_all())
        .map_err(|block| format!("{block:?}"))?;
    if !forced || !hostile {
        notifications.queue_hive_destroyed_hint(retail_tick as i32);
        // FUN_0041D050 runs before the branch clears this Hive's word, so a
        // Hive still locked (a completed world's, killed at load) counts.
        outcome.completion = !(hostile && locked) && !entities.release_locked_hives(hostile);
    }
    let hive = entities
        .iter_all()
        .find(|entity| entity.id == hive_id)
        .ok_or("Hive missing")?;
    let sound = entities
        .type_runtime_metadata(hive.entity_type)
        .and_then(|metadata| metadata.sub_n_payload)
        .map(|payload| u16::from_le_bytes([payload[0], payload[1]]))
        .ok_or("Sub-N descriptor")?;
    let RetailRuntimeValue::Known(Some(sub_n)) = hive.sub_n_runtime else {
        return Err("Sub-N runtime".into());
    };
    let RetailRuntimeValue::Known(anchor_raw) = sub_n.anchor_raw() else {
        return Err("Sub-N anchor".into());
    };
    let RetailRuntimeValue::Known(slot_bits) = hive.collision.state_flags_at_0x08.masked(0x6000)
    else {
        return Err("model slot".into());
    };
    let model = hive
        .model_in_slot(crate::entity_collision_state::active_model_slot_from_state_flags(slot_bits))
        .ok_or("active model")?;
    world_fx.queue_networked_positional_sound_raw(sound.into(), hive.position_raw());
    let radial = crate::hive_death::apply_hive_walk_death_burst_and_radial(
        crate::hive_death::HiveDeathBlastFrame {
            entities: &mut *entities,
            cache: resources,
            world_fx,
            static_damage,
            player_hull,
            extra_lives,
            actor_tasks: scheduler,
            notifications,
            retail_tick,
            active_terminal_calls: Vec::new(),
        },
        crate::hive_death::HiveDeathBlast {
            target_id: hive_id,
            position_raw: anchor_raw,
            model_after: model,
        },
    );
    if entities.hive_has_mouth(hive_id) {
        if let Some(emitter) = entities
            .entity_mut(hive_id)
            .and_then(|hive| hive.authored_radial_emitter.as_mut())
        {
            emitter.arm_wreck_suction();
        }
    }
    radial
        .static_outcomes
        .map_err(|block| format!("{block:?}"))?;
    if let Some(block) = radial.dynamic.blocked {
        return Err(format!("{block:?}"));
    }
    outcome.terrain_changed = radial.terrain_changed;
    Ok(outcome)
}

pub(super) fn tick_hive_component(
    manager: &mut EntityManager,
    entity_id: u32,
    resources: &mut ResourceCache,
    world_fx: &mut WorldFx,
    context: &mut HiveComponentProductionContext<'_>,
    notifications: &mut GameplayNotifications,
    elapsed_us: u32,
    retail_tick: u32,
    notification_phase: GameplayNotificationPhase,
    session_aborted: bool,
    host: &mut HiveVisitHost<'_>,
) -> HiveComponentProductionPass {
    let mut pass = HiveComponentProductionPass {
        newborn_owners: Vec::new(),
        terrain_changed: false,
        diagnostics: Vec::new(),
    };
    let Some(entity) = manager.iter_all().find(|entity| {
        entity.id == entity_id && entity.active && entity.authored_radial_emitter.is_some()
    }) else {
        return pass;
    };
    let source_position_raw = entity.position_raw();
    // 12DA0 takes the detailed callback on the published bit 0x02000000.
    let mode = match entity
        .collision
        .state_flags_at_0x08
        .masked(crate::entity_view_detail::BROADER_DETAIL_STATE_BIT)
    {
        RetailRuntimeValue::Known(0) => ComponentUpdateMode::Coarse,
        RetailRuntimeValue::Known(_) => ComponentUpdateMode::Detailed,
        RetailRuntimeValue::Unresolved => {
            pass.diagnostics.push(format!(
                "Hive{entity_id}: visit held: detail bit unresolved"
            ));
            return pass;
        }
    };
    let terrain = resources
        .level_terrain()
        .map(InfectionTerrainSnapshot::from_terrain);
    let death = manager.hive_walk_death_due(entity_id);
    let mut effects = LiveHiveEffects {
        resources: &mut *resources,
        world_fx: &mut *world_fx,
        retail_tick,
        blocked: None,
    };
    let writes = manager.advance_authored_hive_component_prefix(
        entity_id,
        AuthoredHiveComponentFrame {
            elapsed_us,
            terrain: None,
            retail_tick: retail_tick as i32,
            notification_phase,
            notifications,
            world_complete_tally: context.world_complete_tally,
        },
        terrain,
        mode,
        &mut effects,
    );
    if let Some(listener) = effects.blocked {
        pass.diagnostics.push(format!(
            "Hive{entity_id}: infection write blocked: {listener}"
        ));
    }
    let birth_prefix_admitted = match writes {
        Ok(writes) => {
            // Each write reached the terrain, with its listeners, as it ran.
            pass.terrain_changed = !writes.is_empty();
            true
        }
        Err(block) => {
            pass.diagnostics.push(format!(
                "Hive{entity_id}: component prefix blocked: {block:?}"
            ));
            false
        }
    };
    if let (Some(death), true) = (death, birth_prefix_admitted) {
        host(
            HiveVisitStep::Death(death),
            manager,
            resources,
            world_fx,
            notifications,
        );
    }
    let emitter = manager
        .entity_mut(entity_id)
        .unwrap()
        .authored_radial_emitter
        .as_mut()
        .unwrap();
    if !emitter.behavior_enabled() {
        manager.finish_authored_hive_component(
            entity_id,
            elapsed_us,
            mode,
            &mut LiveHiveEffects {
                resources: &mut *resources,
                world_fx: &mut *world_fx,
                retail_tick,
                blocked: None,
            },
        );
        return pass;
    }
    let state = emitter.controller_state();
    if let Some(block) = emitter.birth_decode_error() {
        pass.diagnostics.push(format!(
            "Hive{entity_id}: authored creature rows blocked: {block:?}"
        ));
    }
    if let Some(mut birth_runtime) = emitter.take_birth_runtime() {
        {
            let waves_enabled = resources
                .level_desc()
                .and_then(|level| level.raw_u32(0x84))
                .map(|word| RetailRuntimeValue::Known(word != 0))
                .unwrap_or(RetailRuntimeValue::Unresolved);
            let model_extent = |id| resources.global_model(id).map(|model| model.radius);
            let resources = EntityConstructionResources {
                terrain: resources.level_terrain(),
                terrain_objects: resources.terrain_objects(),
                model_extent_raw: Some(&model_extent),
            };
            let mut host = HiveBirthManagerHost::new(
                manager,
                HiveBirthManagerContext {
                    resources,
                    retail_tick,
                    waves_enabled,
                },
                world_fx,
            );
            let blocks = if birth_prefix_admitted {
                birth_runtime.advance_rows(
                    HiveBirthVisit {
                        controller_state: state,
                        session_aborted,
                        elapsed_us,
                        source_id: entity_id,
                        source_position_raw,
                    },
                    &mut host,
                )
            } else {
                Vec::new()
            };
            pass.newborn_owners = host.take_newborn_owners();
            pass.diagnostics.extend(
                blocks
                    .into_iter()
                    .map(|block| format!("Hive{entity_id}: creature feature blocked: {block:?}")),
            );
        }
        restore_birth_runtime(manager, entity_id, birth_runtime);
    }
    // 41C54C: the mouth walk, on a Hive whose Sub-N +4C is set.
    if manager.hive_has_mouth(entity_id) {
        host(
            HiveVisitStep::Mouth(std::mem::take(&mut pass.newborn_owners)),
            manager,
            resources,
            world_fx,
            notifications,
        );
    }
    // The final 1CA90 ages the slots, a launch from the walk among them.
    let birth_runtime = manager
        .entity_mut(entity_id)
        .and_then(|entity| entity.authored_radial_emitter.as_mut())
        .and_then(|emitter| emitter.take_birth_runtime());
    if let Some(mut birth_runtime) = birth_runtime {
        let model_extent = |id| resources.global_model(id).map(|model| model.radius);
        let mut host = HiveBirthManagerHost::new(
            manager,
            HiveBirthManagerContext {
                resources: EntityConstructionResources {
                    terrain: resources.level_terrain(),
                    terrain_objects: resources.terrain_objects(),
                    model_extent_raw: Some(&model_extent),
                },
                retail_tick,
                // Only a birth reads the wave policy.
                waves_enabled: RetailRuntimeValue::Unresolved,
            },
            world_fx,
        );
        let blocks = birth_runtime.advance_ejections(elapsed_us, &mut host);
        pass.diagnostics.extend(
            blocks
                .into_iter()
                .map(|block| format!("Hive{entity_id}: creature feature blocked: {block:?}")),
        );
        restore_birth_runtime(manager, entity_id, birth_runtime);
    }
    manager.finish_authored_hive_component(
        entity_id,
        elapsed_us,
        mode,
        &mut LiveHiveEffects {
            resources: &mut *resources,
            world_fx: &mut *world_fx,
            retail_tick,
            blocked: None,
        },
    );
    pass
}

fn restore_birth_runtime(
    manager: &mut EntityManager,
    entity_id: u32,
    runtime: crate::hive_birth::HiveBirthRuntime,
) {
    manager
        .entity_mut(entity_id)
        .unwrap()
        .authored_radial_emitter
        .as_mut()
        .unwrap()
        .restore_birth_runtime(runtime);
}
