use super::*;
use crate::native_model_frame::NativeModelFrame;
use crate::{
    actor_task_dispatcher::ActorTaskRuntime,
    actor_task_owner::ActorTaskSlot,
    damage::DamagePacket,
    entity::{AuthoredWorldConstruction, EntityConstructionResources},
    entity_collision_state::{EntityTypeRuntimeMetadata, RetailRuntimeValue},
    hive_birth::HIVE_EJECTION_DELAY_US,
    hive_controller::{objective_hostile_present, HIVE_LOCKED_HEALTH_RAW},
    intro2_contacts::Intro2ContactFrame,
    intro2_flyer_contacts::{resolve_native_flyer_contacts, Intro2FlyerContactOutcome},
    intro2_flyer_impact::{apply_native_flyer_particle_hit, NativeFlyerImpactOutcome},
    intro2_flyers_live::Intro2FlyerSchedulerProductionOutcome,
    main_base_abort_world_effects::{
        snapshot_main_base_abort_terrain_geometry, MainBaseAbortWorldEffects,
    },
    native_actor_surface_contact::{
        resolve_native_actor_surface_contact, NativeActorSurfaceContactOutcome,
    },
    native_ground_actor::contact::NativeGroundContactOutcome,
    player_hull::PlayerHull,
    session::GameSession,
    static_damage::StaticDamageScheduler,
    sub_n_runtime::MAIN_BASE_ABORT_SUB_N_TIMER_US,
    world_fx::{BallisticDamageRequest, ParticleEntityImpact},
};

#[derive(Clone, Copy)]
enum FixturePhase {
    Cinematic,
    Playing,
}

struct Fixture {
    session: GameSession,
    manager: EntityManager,
    fx: WorldFx,
    scheduler: SpecializedActorTaskScheduler,
    notifications: GameplayNotifications,
    tally: WorldCompleteTally,
    static_damage: StaticDamageScheduler,
    player_hull: PlayerHull,
    hive: u32,
    aborted: bool,
    retail_tick: u32,
    /// The camera sits at the Hive, which presentation publishes in full
    /// detail before each walk.
    camera_at_hive: bool,
}

impl Fixture {
    fn new() -> Self {
        let data = v2k_test_support::retail_dir();
        assert!(
            data.join("PRELOAD.DAT").is_file(),
            "normal-tier corpus required"
        );
        let mut session = GameSession::init(&data).unwrap();
        session.load_auxiliary_ovl(3, 1).unwrap();
        session.load_level_by_id(13, 1).unwrap();
        let metadata: Vec<_> = session
            .cache
            .global_entity_model_table()
            .iter()
            .enumerate()
            .map(|(id, _)| {
                EntityTypeRuntimeMetadata::from_section12(
                    session.cache.global_entity_type(id).unwrap(),
                )
            })
            .collect();
        let mut fx = WorldFx::new();
        let mut manager = EntityManager::from_authored_world(
            AuthoredWorldConstruction {
                level: session.cache.level_desc().unwrap(),
                logical_world_index: 1,
                type_metadata: &metadata,
                resources: EntityConstructionResources {
                    terrain: session.cache.terrain(),
                    terrain_objects: session.cache.terrain_objects(),
                    model_extent_raw: Some(&|id| {
                        session.cache.global_model(id).map(|model| model.radius)
                    }),
                },
                player_arrival: None,
                retail_tick: 0,
            },
            &mut fx,
        )
        .unwrap();
        let hive = manager
            .iter_all()
            .find(|entity| entity.entity_type == 67)
            .unwrap()
            .id;
        // Execute the actual 1CF90 alternate-cleanup prefix against the live
        // Section10 allocation. Other actors are then made inactive to isolate
        // the reached component/task lane. This does not claim the full 56960
        // sweep or an RNG receipt from a retail failed-world recording.
        let geometry = snapshot_main_base_abort_terrain_geometry(&session.cache).unwrap();
        let mut static_damage = StaticDamageScheduler::new();
        let mut effects =
            MainBaseAbortWorldEffects::new(&geometry, &mut session.cache, &mut static_damage)
                .unwrap();
        let lease = manager
            .main_base_abort_actor_observation(hive)
            .unwrap()
            .lease;
        manager
            .apply_main_base_abort_alternate_cleanup(lease, &mut effects)
            .unwrap();
        let others: Vec<_> = manager
            .iter_all()
            .filter(|entity| entity.id != hive && entity.entity_type != 46)
            .map(|entity| entity.id)
            .collect();
        for id in others {
            manager.entity_mut(id).unwrap().active = false;
        }
        let RetailRuntimeValue::Known(Some(sub_n)) =
            &manager.entity_mut(hive).unwrap().sub_n_runtime
        else {
            panic!()
        };
        assert_eq!(sub_n.cleanup_timer_us(), MAIN_BASE_ABORT_SUB_N_TIMER_US);
        Self {
            session,
            manager,
            fx,
            scheduler: SpecializedActorTaskScheduler::new(),
            notifications: GameplayNotifications::new(),
            tally: WorldCompleteTally::default(),
            static_damage,
            player_hull: PlayerHull::default(),
            hive,
            aborted: true,
            retail_tick: 0,
            camera_at_hive: true,
        }
    }

    /// Level 1 as it starts.
    fn level1() -> Self {
        let mut f = Self::new();
        let data = v2k_test_support::retail_dir();
        f.session = GameSession::init(&data).unwrap();
        f.session.load_auxiliary_ovl(3, 1).unwrap();
        f.session.load_level_by_id(13, 1).unwrap();
        let metadata: Vec<_> = (0..f.session.cache.global_entity_model_table().len())
            .map(|id| {
                EntityTypeRuntimeMetadata::from_section12(
                    f.session.cache.global_entity_type(id).unwrap(),
                )
            })
            .collect();
        f.manager = EntityManager::from_authored_world(
            AuthoredWorldConstruction {
                level: f.session.cache.level_desc().unwrap(),
                logical_world_index: 1,
                type_metadata: &metadata,
                resources: EntityConstructionResources {
                    terrain: f.session.cache.terrain(),
                    terrain_objects: f.session.cache.terrain_objects(),
                    model_extent_raw: Some(&|id| {
                        f.session.cache.global_model(id).map(|model| model.radius)
                    }),
                },
                player_arrival: None,
                retail_tick: 0,
            },
            &mut f.fx,
        )
        .unwrap();
        f.hive = f
            .manager
            .iter_all()
            .find(|entity| entity.entity_type == 67)
            .unwrap()
            .id;
        f.static_damage = StaticDamageScheduler::new();
        f.aborted = false;
        f.camera_at_hive = false;
        f
    }

    fn children(&self) -> Vec<u32> {
        self.manager
            .iter_all()
            .filter(|entity| entity.entity_type == 15)
            .map(|entity| entity.id)
            .collect()
    }

    fn row(&self) -> &crate::hive_birth::HiveBirthRowRuntime {
        &self
            .manager
            .iter_all()
            .find(|entity| entity.id == self.hive)
            .unwrap()
            .authored_radial_emitter
            .as_ref()
            .unwrap()
            .birth_runtime()
            .unwrap()
            .rows()[0]
    }

    fn ejection_timer_us(&self, id: u32) -> Option<i32> {
        self.manager
            .iter_all()
            .find(|entity| entity.id == self.hive)
            .unwrap()
            .authored_radial_emitter
            .as_ref()
            .unwrap()
            .birth_runtime()
            .unwrap()
            .ejection_slots()
            .iter()
            .find(|slot| slot.child_handle == Some(id))
            .map(|slot| slot.timer_us)
    }

    fn tick(&mut self, elapsed_micros: u32) -> SpecializedActorTaskProductionPass {
        self.tick_in_phase(elapsed_micros, FixturePhase::Cinematic)
    }

    fn tick_playing(&mut self, elapsed_micros: u32) -> SpecializedActorTaskProductionPass {
        self.tick_in_phase(elapsed_micros, FixturePhase::Playing)
    }

    fn tick_in_phase(
        &mut self,
        elapsed_micros: u32,
        phase: FixturePhase,
    ) -> SpecializedActorTaskProductionPass {
        self.retail_tick = self.retail_tick.wrapping_add(elapsed_micros / 1_000);
        // The camera at the Hive: presentation publishes it in full detail.
        let position = self
            .manager
            .iter_all()
            .find(|entity| entity.id == self.hive)
            .unwrap()
            .position_raw();
        if self.camera_at_hive {
            let hive = self.manager.entity_mut(self.hive).unwrap();
            RetailViewDetailContext::from_raw(position.map(i32::from), 0, (52, 30))
                .publish(position, &mut hive.collision.state_flags_at_0x08);
        }
        self.scheduler.tick(
            &mut self.manager,
            SpecializedActorTaskProductionFrame {
                world: match phase {
                    FixturePhase::Cinematic => SpecializedActorTaskWorld::Cinematic,
                    FixturePhase::Playing => SpecializedActorTaskWorld::Playing {
                        player_hull: &mut self.player_hull,
                        extra_lives: RetailRuntimeValue::Known(0),
                    },
                },
                hive_components: Some(HiveComponentProductionContext {
                    world_complete_tally: &mut self.tally,
                }),
                resources: &mut self.session.cache,
                world_fx: &mut self.fx,
                static_damage: &mut self.static_damage,
                elapsed_micros,
                global_elapsed_micros: elapsed_micros,
                retail_tick: self.retail_tick,
                notification_phase: GameplayNotificationPhase::Playing,
                main_base_abort_active: self.aborted,
            },
            &mut self.notifications,
        )
    }

    fn contact_frame(&mut self) -> Intro2ContactFrame<'_> {
        Intro2ContactFrame {
            entities: &mut self.manager,
            resources: &mut self.session.cache,
            actor_tasks: &mut self.scheduler,
            world_fx: &mut self.fx,
            static_damage: &mut self.static_damage,
            notifications: &mut self.notifications,
            retail_tick: self.retail_tick,
        }
    }

    fn terrain_penetration(&self, id: u32) -> Option<f64> {
        let entity = self
            .manager
            .iter_all()
            .find(|entity| entity.id == id)
            .unwrap();
        let RetailRuntimeValue::Known(basis) = entity.physical_body_basis_q31() else {
            panic!("real native task must retain its physical basis")
        };
        self.session
            .cache
            .global_model(276)
            .unwrap()
            .collide_terrain_raw_oriented(
                self.session.cache.level_terrain().unwrap(),
                entity.position_raw(),
                &NativeModelFrame::contact(basis),
                &entity.presentation_anim_vars(self.retail_tick),
            )
            .unwrap()
            .map(|hit| hit.penetration_raw)
    }

    fn dry_flat_level1_ground(&self) -> [i16; 3] {
        let terrain = self.session.cache.level_terrain().unwrap();
        for x in 2..254 {
            for z in 2..254 {
                let height = terrain.cell(x, z).unwrap().height;
                let floor_raw = i16::from(height as i8) * 32;
                // 129B0 excludes water when the signed cell floor is at or
                // above sea level; it does not require an extra512raw margin.
                if floor_raw < terrain.sea_level_raw() {
                    continue;
                }
                if (x - 1..=x + 1).all(|nx| {
                    (z - 1..=z + 1).all(|nz| terrain.cell(nx, nz).unwrap().height == height)
                }) {
                    return [
                        ((x * 256) + 128) as i16,
                        floor_raw,
                        ((z * 256) + 128) as i16,
                    ];
                }
            }
        }
        panic!("normal-tier Level1 needs an unmodified dry flat ground patch")
    }
}

#[v2k_test_support::retail_test]
fn failed_level1_row_births_an_objective_wasp_and_ticks_its_new_tail_same_pass() {
    let mut f = Fixture::new();
    f.aborted = false;
    let seed = f.fx.next_sub_d_allocation_seed();
    let ordinal = f.manager.next_common_body_ordinal();
    let normal = f.tick(20_000);
    assert!(normal.block.is_none());
    assert!(f.children().is_empty());
    assert_eq!(f.row().timer_us(), 0, "inactive failed-only row freezes");
    assert_eq!(f.fx.next_sub_d_allocation_seed(), seed);
    assert_eq!(f.manager.next_common_body_ordinal(), ordinal);
    f.aborted = true;
    let pass = f.tick(20_000);
    assert!(pass.block.is_none());
    assert!(
        f.scheduler.hive_diagnostics.is_empty(),
        "{:?}",
        f.scheduler.hive_diagnostics
    );
    let children = f.children();
    assert_eq!(children.len(), 1);
    let child = f.manager.entity_mut(children[0]).unwrap();
    assert_eq!(child.authored_spawn_index, None);
    assert_eq!(child.attached_to, None);
    assert_eq!(
        child.collision.recent_relation_id_at_0x60,
        RetailRuntimeValue::Known(Some(f.hive))
    );
    assert_eq!(
        child.collision.state_flags_at_0x08.masked(0x0100_8000),
        RetailRuntimeValue::Known(0x0100_0000),
        "ejection clears only pair admission"
    );
    let Some(ActorTaskRuntime::SharedRetarget(task)) =
        child.actor_task_state(ActorTaskSlot::Primary)
    else {
        panic!()
    };
    assert_eq!(
        task.elapsed_ms(),
        20,
        "new tail is eligible during the birth pass"
    );
    assert!(pass.outcomes.iter().any(|outcome| matches!(outcome,
        SpecializedActorTaskProductionOutcome::Intro2FlyerScheduler(Intro2FlyerSchedulerProductionOutcome::B6c0Visit {entity_id,..}) if *entity_id == children[0])));
    assert_eq!(f.row().produced_count(), 1);
    assert_eq!(
        f.row().children().iter().copied().collect::<Vec<_>>(),
        children
    );
    assert_eq!(
        f.manager.entity_mut(f.hive).unwrap().collision.health_raw,
        RetailRuntimeValue::Known(HIVE_LOCKED_HEALTH_RAW)
    );
    assert_eq!(
        objective_hostile_present(f.manager.iter_all()),
        Ok(true),
        "8000 is not15120's hostile gate"
    );
}

#[v2k_test_support::retail_test]
fn failed_level1_finite_three_births_survive_varied_rng_and_callback_durations() {
    // 12DA0 hands a callback at most 125,000 us a visit, carrying the rest.
    for (prior_draws, delta, visits) in [(0, 20_000, 360), (19, 125_000, 60)] {
        let mut f = Fixture::new();
        for _ in 0..prior_draws {
            f.fx.next_shared_retail_random_u16();
        }
        let before_seed = f.fx.next_sub_d_allocation_seed();
        let RetailRuntimeValue::Known(before_ordinal) = f.manager.next_common_body_ordinal() else {
            panic!()
        };
        for _ in 0..visits {
            let pass = f.tick(delta);
            assert!(pass.block.is_none());
            assert!(
                f.scheduler.hive_diagnostics.is_empty(),
                "{:?}",
                f.scheduler.hive_diagnostics
            );
        }
        assert_eq!(
            f.children().len(),
            3,
            "delta{delta}, RNG prefix{prior_draws}"
        );
        assert_eq!(f.row().produced_count(), 3);
        assert_eq!(f.row().children().len(), 3);
        assert_eq!(
            f.fx.next_sub_d_allocation_seed(),
            before_seed.wrapping_add(3)
        );
        assert_eq!(
            f.manager.next_common_body_ordinal(),
            RetailRuntimeValue::Known(before_ordinal.wrapping_add(3))
        );
        assert_eq!(
            f.manager
                .entity_mut(f.hive)
                .unwrap()
                .authored_radial_emitter
                .as_ref()
                .unwrap()
                .controller_state(),
            1
        );
        let frozen_timer = f.row().timer_us();
        for _ in 0..3 {
            f.tick(delta);
        }
        assert_eq!(
            f.row().timer_us(),
            frozen_timer,
            "expired total-cap timer remains unchanged"
        );
        assert_eq!(f.row().produced_count(), 3);
    }
}

#[v2k_test_support::retail_test]
fn failed_level1_large_health_unlock_and_already_unlocked_hive_produce_no_children() {
    for previously_unlocked in [false, true] {
        let mut f = Fixture::new();
        if previously_unlocked {
            f.manager
                .entity_mut(f.hive)
                .unwrap()
                .authored_radial_emitter
                .as_mut()
                .unwrap()
                .enter_vulnerable();
        }
        let seed = f.fx.next_sub_d_allocation_seed();
        let ordinal = f.manager.next_common_body_ordinal();
        if previously_unlocked {
            assert!(f.tick(20_000).block.is_none());
        } else {
            // 12DA0 never hands a callback more than 125,000 us a visit, so a
            // 5 s one reaches the component only directly.
            let pass = tick_hive_component(
                &mut f.manager,
                f.hive,
                &mut f.session.cache,
                &mut f.fx,
                &mut HiveComponentProductionContext {
                    world_complete_tally: &mut f.tally,
                },
                &mut f.notifications,
                5_000_000,
                f.retail_tick,
                GameplayNotificationPhase::Playing,
                f.aborted,
                &mut |_, _, _, _, _| {},
            );
            assert!(pass.newborn_owners.is_empty());
            assert!(pass.diagnostics.is_empty(), "{:?}", pass.diagnostics);
        }
        assert!(f.children().is_empty());
        assert_eq!(f.row().produced_count(), 0);
        assert_eq!(f.row().timer_us(), 0);
        assert_eq!(f.fx.next_sub_d_allocation_seed(), seed);
        assert_eq!(f.manager.next_common_body_ordinal(), ordinal);
        assert_eq!(
            f.manager
                .entity_mut(f.hive)
                .unwrap()
                .authored_radial_emitter
                .as_ref()
                .unwrap()
                .controller_state(),
            2
        );
    }
}

#[v2k_test_support::retail_test]
fn failed_level1_native_wasp_restores_pairs_then_uses_full_hit_and_quiet_death_owner() {
    let mut f = Fixture::new();
    for _ in 0..25 {
        f.tick(20_000);
    }
    let id = f.children()[0];
    assert_eq!(
        f.manager
            .entity_mut(id)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(0x8000),
        RetailRuntimeValue::Known(0x8000)
    );
    assert!(f.scheduler.intro2_flyer_completed_owner(&f.manager, id));
    let source_owner_id = f.manager.player().map(|entity| entity.id);
    let impact = |amount| ParticleEntityImpact {
        no_packet: false,
        source_particle_class: 16,
        impact_position_argument_va: 0,
        target_entity_id: id,
        position_world: [0.; 3],
        velocity_raw: [0, 0, 8192],
        damage: Some(BallisticDamageRequest {
            packet: DamagePacket {
                channels: [3, 0],
                amounts_raw: [amount, 0],
            },
            source_entity_type_at_birth: Some(46),
            source_owner_id,
        }),
    };
    let hit = impact(100);
    let lethal = impact(100_000);
    let result = apply_native_flyer_particle_hit(
        crate::shared_actor_impact::SharedActorImpactFrame {
            entities: &mut f.manager,
            resources: &f.session.cache,
            world_fx: &mut f.fx,
            scheduler: &mut f.scheduler,
            notifications: &mut f.notifications,
            retail_tick: f.retail_tick,
        },
        hit,
    );
    assert!(
        matches!(result, NativeFlyerImpactOutcome::Applied(ref result) if result.filtered_damage_raw > 0 && result.death_publication.is_none()),
        "{result:?}"
    );
    assert!(f.scheduler.intro2_flyer_completed_owner(&f.manager, id));
    let result = apply_native_flyer_particle_hit(
        crate::shared_actor_impact::SharedActorImpactFrame {
            entities: &mut f.manager,
            resources: &f.session.cache,
            world_fx: &mut f.fx,
            scheduler: &mut f.scheduler,
            notifications: &mut f.notifications,
            retail_tick: f.retail_tick + 1,
        },
        lethal,
    );
    assert!(
        matches!(result, NativeFlyerImpactOutcome::Applied(ref result) if result.death_publication.is_some()),
        "{result:?}"
    );
    assert!(f.manager.pending_actor_deferred_destroy_ids().contains(&id));
    assert_ne!(
        f.notifications.save_tail_seen_mask()
            & (1 << crate::gameplay_notifications::PLAYER_KILL_HINT_EVENT_ID),
        0
    );
    assert!(!f.scheduler.intro2_flyer_completed_owner(&f.manager, id));
    assert!(ActorTaskSlot::IN_RETAIL_TICK_ORDER.into_iter().all(|slot| f
        .manager
        .entity_mut(id)
        .unwrap()
        .actor_task_state(slot)
        .is_none()));
    assert_eq!(
        f.row().produced_count(),
        1,
        "death does not refund the total cap"
    );
}

#[v2k_test_support::retail_test]
fn failed_level1_hive_wasp_playing_contact_restores_gate_and_corrects_solid_burial() {
    // The real OVL13 constructor, 1CF90 cleanup and Hive birth/ejection/task
    // lane supply custody. Only the contact stress pose is controlled; this
    // isolated lane is not a full 56960 sweep or a retail trajectory oracle.
    for prior_draws in [0, 19] {
        for delta in [16_667, 40_000, 125_000] {
            let mut f = Fixture::new();
            for _ in 0..prior_draws {
                f.fx.next_shared_retail_random_u16();
            }
            let birth = f.tick_playing(delta);
            assert!(birth.block.is_none(), "{:?}", birth.block);
            assert!(f.scheduler.hive_diagnostics.is_empty());
            let id = f.children()[0];
            let child = f.manager.entity_mut(id).unwrap();
            assert_eq!(child.entity_type, 15);
            assert_eq!(child.model_index, Some(276));
            assert_eq!(child.authored_spawn_index, None);
            assert!(matches!(
                child.intro2_flyer_frame_owner.unwrap().birth_provenance,
                crate::intro2_flyers_live::FlyerBirthProvenance::NativeFlyer(_)
            ));
            assert_eq!(
                child.collision.state_flags_at_0x08.masked(0x8000),
                RetailRuntimeValue::Known(0),
                "the actual Hive ejection suppresses admission"
            );
            let initial_primary = child
                .actor_tasks
                .task_in_slot(ActorTaskSlot::Primary)
                .unwrap();
            let Some(ActorTaskRuntime::SharedRetarget(task)) =
                child.actor_task_state(ActorTaskSlot::Primary)
            else {
                panic!("the native child must publish its real acquiring task")
            };
            assert_eq!(task.elapsed_ms(), delta / 1_000);
            assert_eq!(task.lifetime_ms(), 500);
            let initial_pose = (child.position_raw(), child.velocity_raw());
            let suppressed = resolve_native_flyer_contacts(&mut f.contact_frame(), id);
            assert_eq!(suppressed.surface, Intro2FlyerContactOutcome::Ineligible);
            assert_eq!(
                suppressed.static_contact,
                Some(NativeGroundContactOutcome::Ineligible)
            );
            assert!(!suppressed.blocks_later_contacts());
            let child = f.manager.entity_mut(id).unwrap();
            assert_eq!((child.position_raw(), child.velocity_raw()), initial_pose);

            // 1CA90 ages its ejection slot in microseconds. The task's generic
            // wrapper independently truncates each callback delta to ms.
            let mut ejection_elapsed_us = delta;
            let mut wander_elapsed_ms = delta / 1_000;
            while f
                .manager
                .entity_mut(id)
                .unwrap()
                .collision
                .state_flags_at_0x08
                .masked(0x8000)
                == RetailRuntimeValue::Known(0)
            {
                assert!(ejection_elapsed_us < HIVE_EJECTION_DELAY_US as u32);
                assert_eq!(
                    f.ejection_timer_us(id),
                    Some(HIVE_EJECTION_DELAY_US - ejection_elapsed_us as i32),
                    "the actual1CA90 slot retains the remaining suppression duration"
                );
                let child = f.manager.entity_mut(id).unwrap();
                if child.actor_tasks.task_in_slot(ActorTaskSlot::Primary) == Some(initial_primary) {
                    let Some(ActorTaskRuntime::SharedRetarget(task)) =
                        child.actor_task_state(ActorTaskSlot::Primary)
                    else {
                        panic!("unchanged acquiring wrapper must retain its native task")
                    };
                    assert_eq!(task.elapsed_ms(), wander_elapsed_ms);
                }
                let pass = f.tick_playing(delta);
                assert!(pass.block.is_none(), "{:?}", pass.block);
                assert!(f.scheduler.hive_diagnostics.is_empty());
                ejection_elapsed_us += delta;
                wander_elapsed_ms += delta / 1_000;
            }
            assert!(ejection_elapsed_us >= HIVE_EJECTION_DELAY_US as u32);
            assert!(ejection_elapsed_us - delta < HIVE_EJECTION_DELAY_US as u32);
            assert_eq!(
                f.ejection_timer_us(id),
                None,
                "expired1CA90 clears its slot"
            );
            assert_eq!(
                f.manager
                    .entity_mut(id)
                    .unwrap()
                    .collision
                    .state_flags_at_0x08
                    .masked(0x8000),
                RetailRuntimeValue::Known(0x8000)
            );
            assert!(f.scheduler.intro2_flyer_completed_owner(&f.manager, id));

            let [x, floor, z] = f.dry_flat_level1_ground();
            let descent_raw = (1000_i64 * i64::from(delta) / 1_000_000) as i16;
            let buried_pose = [x, floor - 32 - descent_raw, z];
            let child = f.manager.entity_mut(id).unwrap();
            child.set_position_raw(buried_pose);
            child.set_velocity_raw([0, -1000, 0]);
            let before_penetration = f.terrain_penetration(id).unwrap();
            assert!(before_penetration > 3.0);
            let old = resolve_native_actor_surface_contact(&mut f.contact_frame(), id);
            assert_eq!(old, NativeActorSurfaceContactOutcome::Ineligible);
            assert_eq!(
                f.manager.entity_mut(id).unwrap().position_raw(),
                buried_pose
            );
            assert_eq!(f.terrain_penetration(id), Some(before_penetration));

            let outcome = resolve_native_flyer_contacts(&mut f.contact_frame(), id);
            assert!(
                matches!(
                    outcome.surface,
                    Intro2FlyerContactOutcome::Applied {
                        solid_contact: true,
                        water_entry: false,
                        ..
                    }
                ),
                "RNG prefix{prior_draws}, dt{delta}: {outcome:?}"
            );
            assert!(
                matches!(
                    outcome.static_contact,
                    Some(NativeGroundContactOutcome::Miss | NativeGroundContactOutcome::Applied(_))
                ),
                "the complete source visit must reach its static suffix: {outcome:?}"
            );
            assert!(!outcome.blocks_later_contacts(), "{outcome:?}");
            assert!(f.manager.entity_mut(id).unwrap().position_raw()[1] > buried_pose[1]);
            let after = f.terrain_penetration(id);
            assert!(
                after.is_none_or(|penetration| penetration <= 3.0),
                "RNG prefix{prior_draws}, dt{delta}: residual{after:?}, {outcome:?}"
            );

            if prior_draws == 19 && delta == 125_000 {
                let child = f.manager.entity_mut(id).unwrap();
                child.set_position_raw([x, floor - 32, z]);
                child.set_velocity_raw([0, -12000, 0]);
                child.collision.health_raw = RetailRuntimeValue::Known(1);
                let entry_slot = child.collision.active_model_slot();
                let RetailRuntimeValue::Known(entry_slot) = entry_slot else {
                    panic!("native live model selector")
                };
                assert_eq!(child.model_in_slot(entry_slot), Some(276));
                let lethal = resolve_native_flyer_contacts(&mut f.contact_frame(), id);
                assert!(
                    matches!(lethal.surface, Intro2FlyerContactOutcome::Applied {
                    solid_contact: true, water_entry: false, collision_damage_raw, ..
                } if collision_damage_raw > 0),
                    "{lethal:?}"
                );
                assert!(matches!(lethal.static_contact,
                    Some(NativeGroundContactOutcome::Miss | NativeGroundContactOutcome::Applied(_))),
                    "quiet death must retain entry model276 for this admitted static suffix: {lethal:?}");
                assert!(!lethal.blocks_later_contacts(), "{lethal:?}");
                assert!(
                    crate::native_flying_surface_contact::native_flyer_quiet_death_authenticates(
                        &f.manager, id
                    )
                );
                assert!(f.manager.pending_actor_deferred_destroy_ids().contains(&id));
                assert!(!f.scheduler.intro2_flyer_completed_owner(&f.manager, id));
                let child = f.manager.entity_mut(id).unwrap();
                assert_eq!(child.collision.health_raw, RetailRuntimeValue::Known(0));
                assert_eq!(
                    child
                        .collision
                        .state_flags_at_0x08
                        .masked(crate::entity_collision_state::DYING_STATE_BIT,),
                    RetailRuntimeValue::Known(crate::entity_collision_state::DYING_STATE_BIT),
                );
                let RetailRuntimeValue::Known(terminal_slot) = child.collision.active_model_slot()
                else {
                    panic!("native quiet terminal model selector")
                };
                assert_ne!(terminal_slot, entry_slot);
                assert_eq!(
                    child.model_in_slot(terminal_slot),
                    Some(276),
                    "retail Type15 aliases model276 across its changed terminal selector"
                );
                assert_eq!(
                    child.collision.constructor_sound_attachment_id_at_0x8c,
                    RetailRuntimeValue::Known(None)
                );
                assert!(ActorTaskSlot::IN_RETAIL_TICK_ORDER
                    .into_iter()
                    .all(|slot| child.actor_task_state(slot).is_none()));
                assert!(f
                    .terrain_penetration(id)
                    .is_none_or(|penetration| penetration <= 3.0));
            }
        }
    }
}

/// Every Hive of a native world through the production scheduler, viewed from
/// the arriving player: each new allocation's (tick, type, id), and each
/// Hive's visits that 12DA0's prefix let through (its `+68` moved). No other
/// owner is adopted, so only Hive births appear. Ground newborns never block.
fn hive_world_births(
    level: u32,
    ticks: u32,
) -> (
    EntityManager,
    SpecializedActorTaskScheduler,
    Vec<(u32, u32, u32)>,
    std::collections::BTreeMap<u32, Vec<u32>>,
) {
    let (mut session, mut manager, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(level);
    let view = manager.player().unwrap().position_raw();
    let mut known: std::collections::BTreeSet<u32> =
        manager.iter_all().map(|entity| entity.id).collect();
    let mut scheduler = SpecializedActorTaskScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut tally = WorldCompleteTally::default();
    let mut static_damage = StaticDamageScheduler::new();
    let mut births = Vec::new();
    let mut passes = std::collections::BTreeMap::<u32, Vec<u32>>::new();
    // A playing world, so a Hive's mouth walk runs as in the game.
    let mut hull = PlayerHull::default();
    let hive_words = |manager: &EntityManager| -> Vec<_> {
        manager
            .iter_all()
            .filter(|entity| entity.entity_type == 67)
            .map(|entity| {
                (
                    entity.id,
                    entity.collision.recent_relation_elapsed_us_at_0x68,
                )
            })
            .collect()
    };
    for t in 1..=ticks {
        let before = hive_words(&manager);
        scheduler.publish_presented_view_detail(
            &mut manager,
            RetailViewDetailContext::from_raw(view.map(i32::from), 0, (52, 30)),
        );
        let pass = scheduler.tick(
            &mut manager,
            SpecializedActorTaskProductionFrame {
                world: SpecializedActorTaskWorld::Playing {
                    player_hull: &mut hull,
                    extra_lives: RetailRuntimeValue::Known(3),
                },
                hive_components: Some(HiveComponentProductionContext {
                    world_complete_tally: &mut tally,
                }),
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut static_damage,
                elapsed_micros: 20_000,
                global_elapsed_micros: t * 20_000,
                retail_tick: 4793 + t,
                notification_phase: GameplayNotificationPhase::Playing,
                main_base_abort_active: false,
            },
            &mut notifications,
        );
        assert!(
            pass.block.is_none(),
            "world{level} tick{t}: {:?}",
            pass.block
        );
        for outcome in &pass.outcomes {
            if let SpecializedActorTaskProductionOutcome::NativeType18(outcome)
            | SpecializedActorTaskProductionOutcome::NativeType38Family(outcome)
            | SpecializedActorTaskProductionOutcome::NativeType76Family(outcome) = outcome
            {
                assert!(
                    !matches!(
                        outcome,
                        crate::native_ground_actor::NativeGroundActorOutcome::Blocked { .. }
                    ),
                    "world{level} tick{t}: {outcome:?}"
                );
            }
            if let SpecializedActorTaskProductionOutcome::Intro2Type13SearchAttack(outcome) =
                outcome
            {
                assert!(
                    !matches!(
                        outcome,
                        crate::intro2_type13_live::Intro2Type13WorldOutcome::Blocked { .. }
                            | crate::intro2_type13_live::Intro2Type13WorldOutcome::Dropped { .. }
                    ),
                    "world{level} tick{t}: {outcome:?}"
                );
            }
            if let SpecializedActorTaskProductionOutcome::Intro2FlyerScheduler(outcome) = outcome {
                assert!(
                    !matches!(
                        outcome,
                        Intro2FlyerSchedulerProductionOutcome::Blocked { .. }
                            | Intro2FlyerSchedulerProductionOutcome::Dropped { .. }
                    ),
                    "world{level} tick{t}: {outcome:?}"
                );
            }
        }
        for entity in manager.iter_all() {
            if known.insert(entity.id) {
                births.push((t, entity.entity_type, entity.id));
            }
        }
        for (id, words) in before {
            if hive_words(&manager).contains(&(id, words)) {
                continue;
            }
            passes.entry(id).or_default().push(t);
        }
    }
    (manager, scheduler, births, passes)
}

/// A birth due at `due` (retail's tick when every visit runs) lands on its
/// Hive's first visit from `due` on that 12DA0's prefix lets through. The lab's
/// out-of-view Hives wait at random too, so their exact ticks follow retail's
/// stream, which a single-world test does not reproduce.
fn first_pass_from(
    passes: &std::collections::BTreeMap<u32, Vec<u32>>,
    manager: &EntityManager,
    child: u32,
    due: u32,
) -> u32 {
    let RetailRuntimeValue::Known(Some(hive)) = manager
        .iter_all()
        .find(|entity| entity.id == child)
        .unwrap()
        .collision
        .recent_relation_id_at_0x60
    else {
        panic!("child{child} has no source");
    };
    *passes[&hive]
        .iter()
        .find(|&&tick| tick >= due)
        .expect("the Hive's prefix lets a visit through")
}

/// A dynamic ground newborn: no authored index, the Hive at +60, the row's
/// objective bit, a scheduler owner from its birth pass.
fn assert_hive_child(
    manager: &EntityManager,
    scheduler: &SpecializedActorTaskScheduler,
    id: u32,
    authenticates: fn(&EntityManager, u32) -> bool,
) {
    assert!(scheduler.owners.iter().any(|owner| owner.entity_id() == id));
    assert!(authenticates(manager, id), "child{id}");
    let child = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert_eq!(child.authored_spawn_index, None);
    let RetailRuntimeValue::Known(Some(hive)) = child.collision.recent_relation_id_at_0x60 else {
        panic!("child{id} has no source");
    };
    assert_eq!(
        manager
            .iter_all()
            .find(|entity| entity.id == hive)
            .map(|entity| entity.entity_type),
        Some(67)
    );
    assert_eq!(
        child.collision.state_flags_at_0x08.masked(0x0100_0000),
        RetailRuntimeValue::Known(0x0100_0000),
        "the row's flag bit 0 is the objective constructor flag"
    );
}

/// Retail (lab, idle player from the default arrival): world18's Hive gives
/// birth to a Type77 at ticks 503 and 1006 and a Type14 at 1001.
#[v2k_test_support::retail_test]
fn world18_hive_births_type77_and_type14_through_their_constructors() {
    let (manager, scheduler, births, ..) = hive_world_births(18, 1100);
    let type77: Vec<_> = births.iter().filter(|birth| birth.1 == 77).collect();
    assert_eq!(type77.len(), 2, "{births:?}");
    assert_eq!(type77[0].0, 503, "{births:?}");
    assert!((990..=1010).contains(&type77[1].0), "{births:?}");
    for birth in &type77 {
        assert_eq!(
            manager
                .iter_all()
                .find(|e| e.id == birth.2)
                .unwrap()
                .native_type76_runtime
                .unwrap()
                .spawn_index,
            None
        );
        assert_hive_child(
            &manager,
            &scheduler,
            birth.2,
            crate::native_type76::manager_allocation_authenticates,
        );
    }
    // The Type14 row runs the B/D/G flyer constructor (no emitter).
    let type14: Vec<_> = births.iter().filter(|birth| birth.1 == 14).collect();
    assert_eq!(type14.len(), 1, "{births:?}");
    assert!((990..=1010).contains(&type14[0].0), "{births:?}");
    let id = type14[0].2;
    assert!(scheduler.owners.iter().any(|owner| owner.entity_id() == id));
    let child = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert!(crate::intro2_flyers_live::flyer_identity_authenticates(
        child
    ));
    assert_eq!(child.authored_spawn_index, None);
    assert!(
        births.iter().all(|birth| matches!(birth.1, 77 | 14)),
        "{births:?}"
    );
    assert!(
        scheduler.hive_diagnostics.is_empty(),
        "{:?}",
        scheduler.hive_diagnostics
    );
}

/// Retail (lab, idle player from the default arrival): world19's Hive gives
/// birth to a Type39 at tick 1502 and world38's at 1002, each through the
/// B/D/E/G/K flyer constructor. The port's land on 1501 and 1001; with the
/// world start's three words world19's Hive also walks its mouth inside the
/// run, which needs the playing world.
#[v2k_test_support::retail_test]
fn world19_and_world38_hives_birth_type39_through_the_flyer_constructor() {
    for (level, ticks, retail) in [(19, 1600, 1502), (38, 1100, 1002)] {
        let (manager, scheduler, births, ..) = hive_world_births(level, ticks);
        let [birth] = births.as_slice() else {
            panic!("world{level}: {births:?}");
        };
        assert_eq!(birth.1, 39, "world{level}: {births:?}");
        assert!(birth.0.abs_diff(retail) <= 10, "world{level}: {births:?}");
        assert!(scheduler
            .owners
            .iter()
            .any(|owner| owner.entity_id() == birth.2));
        let child = manager
            .iter_all()
            .find(|entity| entity.id == birth.2)
            .unwrap();
        assert!(crate::intro2_flyers_live::flyer_identity_authenticates(
            child
        ));
        assert!(child.intro2_flyer_aim_runtime.is_some(), "Type39 shoots");
        assert_eq!(child.authored_spawn_index, None);
        assert!(
            scheduler.hive_diagnostics.is_empty(),
            "world{level}: {:?}",
            scheduler.hive_diagnostics
        );
    }
}

/// Retail: world36's Hive gives birth to a Type18 one tick after the arrival
/// (its first visit, which retail's stream let through) and again at tick
/// 1000.
#[v2k_test_support::retail_test]
fn world36_hive_births_type18_through_the_shared_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(36, 60);
    let type18: Vec<_> = births.iter().filter(|birth| birth.1 == 18).collect();
    assert_eq!(type18.len(), 1, "{births:?}");
    assert_eq!(
        type18[0].0,
        first_pass_from(&passes, &manager, type18[0].2, 1),
        "{births:?}"
    );
    assert_hive_child(
        &manager,
        &scheduler,
        type18[0].2,
        crate::native_type18::manager_allocation_authenticates,
    );
}

/// Retail: world42's Hive gives birth to a Type38 two ticks after the arrival
/// and again at 504.
#[v2k_test_support::retail_test]
fn world42_hive_births_type38_through_the_shared_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(42, 60);
    let type38: Vec<_> = births.iter().filter(|birth| birth.1 == 38).collect();
    assert_eq!(type38.len(), 1, "{births:?}");
    assert_eq!(
        type38[0].0,
        first_pass_from(&passes, &manager, type38[0].2, 1),
        "{births:?}"
    );
    assert_hive_child(
        &manager,
        &scheduler,
        type38[0].2,
        crate::native_type38::manager_allocation_authenticates,
    );
}

/// Retail: world20's Hive gives birth to a Type57 (bat) at tick 51 and then
/// every 10 s, through Type57's own constructor.
#[v2k_test_support::retail_test]
fn world20_hive_births_type57_through_its_own_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(20, 80);
    let type57: Vec<_> = births.iter().filter(|birth| birth.1 == 57).collect();
    assert_eq!(type57.len(), 1, "{births:?}");
    assert_eq!(
        type57[0].0,
        first_pass_from(&passes, &manager, type57[0].2, 51),
        "due on retail's tick"
    );
    assert_hive_child(&manager, &scheduler, type57[0].2, |manager, id| {
        manager
            .iter_all()
            .find(|entity| entity.id == id)
            .is_some_and(crate::intro2_type57::intro2_type57_allocation_authenticates)
    });
    // Its first callback reads +B2 as mass (zero under zeroed allocations),
    // and a radial reaches it through 4C8A30's null +30 type-hit hook.
    let child = manager
        .iter_all()
        .find(|entity| entity.id == type57[0].2)
        .unwrap();
    assert_eq!(
        child.collision.animation_offset_at_0xb2,
        RetailRuntimeValue::Known(0)
    );
    assert_eq!(
        child.collision.pair_callbacks.type_hit_callback_address,
        RetailRuntimeValue::Known(None)
    );
}

/// Retail (lab): world26's Hive gives birth to a Type26 (stag beetle) at tick
/// 2, through the shared ground constructor from the zeroed record.
#[v2k_test_support::retail_test]
fn world26_hive_births_type26_through_its_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(26, 20);
    let type26: Vec<_> = births.iter().filter(|birth| birth.1 == 26).collect();
    assert_eq!(type26.len(), 1, "{births:?}");
    assert_eq!(
        type26[0].0,
        first_pass_from(&passes, &manager, type26[0].2, 1),
        "{births:?}"
    );
    assert_hive_child(
        &manager,
        &scheduler,
        type26[0].2,
        crate::intro2_type26_defecate_virus::type26_manager_allocation_authenticates,
    );
}

/// Retail (lab): world42's Hive gives birth to a Type13 at tick 153, through
/// Type13's 09A80. Its visits then run with the Hive at +60 (G47).
#[v2k_test_support::retail_test]
fn world42_hive_births_type13_through_its_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(42, 400);
    let type13: Vec<_> = births.iter().filter(|birth| birth.1 == 13).collect();
    assert_eq!(type13.len(), 1, "{births:?}");
    assert_eq!(
        type13[0].0,
        first_pass_from(&passes, &manager, type13[0].2, 151),
        "retail's coarse-gated visit lands on 153"
    );
    assert_hive_child(
        &manager,
        &scheduler,
        type13[0].2,
        crate::intro2_type13_live::type13_manager_allocation_authenticates,
    );
}

/// Retail (lab, from the state Skip to World carries over): world46's Hive
/// gives birth to a Type5 at tick 251 and world48's to a Type10 at 252 (251
/// here, as world47's Type108), both through the Type10 family's shared 09A80.
#[v2k_test_support::retail_test]
fn hive_births_type5_and_type10_through_the_type10_family_constructor() {
    for (level, entity_type, tick) in [(46, 5, 251), (48, 10, 251)] {
        let (manager, scheduler, births, passes) = hive_world_births(level, 280);
        let born: Vec<_> = births
            .iter()
            .filter(|birth| birth.1 == entity_type)
            .collect();
        assert_eq!(born.len(), 1, "world{level}: {births:?}");
        assert_eq!(
            born[0].0,
            first_pass_from(&passes, &manager, born[0].2, tick),
            "world{level}"
        );
        assert_hive_child(
            &manager,
            &scheduler,
            born[0].2,
            crate::intro2_type10::type10_manager_allocation_authenticates,
        );
    }
}

/// World48's Hive authors a Type29 row (20 s, then 60 s, cap 20, flags 1)
/// beside its Type10 row. The child takes the Type10 family's 09A80 from the
/// zeroed record and AC60's Mobbing or Search like an authored Type29.
#[v2k_test_support::retail_test]
fn world48_hive_births_type29_through_the_type10_family_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(48, 1030);
    let born: Vec<_> = births.iter().filter(|birth| birth.1 == 29).collect();
    assert_eq!(born.len(), 1, "{births:?}");
    assert_eq!(
        born[0].0,
        first_pass_from(&passes, &manager, born[0].2, 1001)
    );
    let id = born[0].2;
    assert_hive_child(
        &manager,
        &scheduler,
        id,
        crate::intro2_type10::type10_manager_allocation_authenticates,
    );
    let child = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert!(matches!(
        child.current_behavior_context,
        RetailRuntimeValue::Known(Some(context))
            if matches!(context.active_style().style_address(), 0x004c_7c48 | 0x004c_7a50)
    ));
}

/// Retail: world21's Hive gives birth to a Type87 (deathwas) at ticks 151, 401
/// and 653, through the same class7 flyer constructor as the Type15 Wasp.
#[v2k_test_support::retail_test]
fn world21_hive_births_type87_through_the_flyer_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(21, 200);
    let type87: Vec<_> = births.iter().filter(|birth| birth.1 == 87).collect();
    assert_eq!(type87.len(), 1, "{births:?}");
    assert_eq!(
        type87[0].0,
        first_pass_from(&passes, &manager, type87[0].2, 151),
        "due on retail's tick"
    );
    let id = type87[0].2;
    assert!(scheduler.owners.iter().any(|owner| owner.entity_id() == id));
    let child = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert_eq!(child.authored_spawn_index, None);
    assert_eq!(
        child.model_index,
        Some(usize::from(
            crate::intro2_flyers_live::INTRO2_TYPE87_MODEL_ID
        ))
    );
    assert!(matches!(
        child
            .intro2_flyer_frame_owner
            .map(|owner| owner.birth_provenance),
        Some(crate::intro2_flyers_live::FlyerBirthProvenance::NativeFlyer(_))
    ));
    assert_eq!(
        child.collision.state_flags_at_0x08.masked(0x0100_0000),
        RetailRuntimeValue::Known(0x0100_0000)
    );
}

/// World32's Hive authors a normal-session Type81 row (30 s, then 20 s with
/// 10 s jitter) beside a failed-world Type39 row. The child takes the Type10
/// family's 09A80 from the zeroed record: Guard Location around its birth
/// point, and the record's zero `+20` as its class63 payload.
#[v2k_test_support::retail_test]
fn world32_hive_births_type81_through_the_type10_family_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(32, 1530);
    let born: Vec<_> = births.iter().filter(|birth| birth.1 == 81).collect();
    assert_eq!(born.len(), 1, "{births:?}");
    assert_eq!(
        born[0].0,
        first_pass_from(&passes, &manager, born[0].2, 1501)
    );
    let id = born[0].2;
    assert_hive_child(
        &manager,
        &scheduler,
        id,
        crate::intro2_type10::type10_manager_allocation_authenticates,
    );
    let child = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert_eq!(child.auto_pilot_payload_packed, Some(0));
    assert!(matches!(
        child.current_behavior_context,
        RetailRuntimeValue::Known(Some(context))
            if context.active_style().style_address() == 0x004c_7bb8
    ));
}

/// World17's Alpine Hive (spawn 18) authors a normal-session Type11 row
/// (120 s, cap 1, flags 1). The child takes the Type10 family's 09A80 from the zeroed record
/// and AC60 weighs Always, UnderAttack and PeopleNearby, each Search.
#[v2k_test_support::retail_test]
fn world17_hive_births_type11_through_the_type10_family_constructor() {
    let (manager, scheduler, births, passes) = hive_world_births(17, 6040);
    let born: Vec<_> = births.iter().filter(|birth| birth.1 == 11).collect();
    assert_eq!(born.len(), 1, "{births:?}");
    assert_eq!(
        born[0].0,
        first_pass_from(&passes, &manager, born[0].2, 6001)
    );
    let id = born[0].2;
    assert_hive_child(
        &manager,
        &scheduler,
        id,
        crate::intro2_type10::type10_manager_allocation_authenticates,
    );
    let child = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert_eq!(
        crate::intro2_type10::type10_profile(child),
        Some(crate::intro2_type10::Type10Profile::Type11)
    );
    assert_eq!(child.model_index, Some(crate::intro2_type10::TYPE55_MODEL));
    assert!(matches!(
        child.current_behavior_context,
        RetailRuntimeValue::Known(Some(context))
            if matches!(context.active_style().style_address(), 0x004c_7a50 | 0x004c_7a98)
    ));
}

/// A latched Sub-N `+44`: the walk's own blast (which reaches the Hive too,
/// killing it there with its own burst and blast), and the Hive dying by the
/// next walk.
#[v2k_test_support::retail_test]
fn a_forced_hive_death_blasts_then_dies_on_the_next_walk() {
    let mut f = Fixture::new();
    f.aborted = false;
    // The blast kills the Hive, whose own 425F60 blast from its centre would
    // reach this fixture's inactive, ownerless Type47: keep the lane isolated.
    let at = f.manager.entity_mut(f.hive).unwrap().position_raw();
    let far = [at[0].wrapping_add(0x4000), at[1], at[2]];
    let type47s: Vec<u32> = f
        .manager
        .iter_all()
        .filter(|entity| entity.entity_type == 47)
        .map(|entity| entity.id)
        .collect();
    for id in type47s {
        f.manager
            .entity_mut(id)
            .unwrap()
            .set_motion_raw(far, [0; 3]);
    }
    f.tick_playing(20_000);
    let hive = f.manager.entity_mut(f.hive).unwrap();
    let RetailRuntimeValue::Known(Some(sub_n)) = &mut hive.sub_n_runtime else {
        panic!()
    };
    sub_n.request_forced_death();
    let objective = objective_hostile_present(f.manager.iter_all()).unwrap();
    f.fx.take_positional_sounds();
    let pass = f.tick_playing(20_000);
    assert_eq!(pass.hive_completion, !objective);
    assert!(!f.fx.take_positional_sounds().is_empty());
    let state = |f: &mut Fixture| {
        let hive = f.manager.entity_mut(f.hive).unwrap();
        let emitter = hive.authored_radial_emitter.as_ref().unwrap();
        (hive.collision.health_raw, emitter.controller_state())
    };
    assert_eq!(state(&mut f), (RetailRuntimeValue::Known(0), 0));
    let pass = f.tick_playing(20_000);
    assert!(!pass.hive_completion);
    let hive = f.manager.entity_mut(f.hive).unwrap();
    assert!(hive.authored_radial_emitter.as_ref().unwrap().dying_slot0());
    assert!(
        f.scheduler.hive_diagnostics.is_empty(),
        "{:?}",
        f.scheduler.hive_diagnostics
    );
}

/// Keep the fixture's inactive, ownerless Type47s out of the Hive's blasts.
fn isolate_type47s(f: &mut Fixture) {
    let at = f.manager.entity_mut(f.hive).unwrap().position_raw();
    let far = [at[0].wrapping_add(0x4000), at[1], at[2]];
    let type47s: Vec<u32> = f
        .manager
        .iter_all()
        .filter(|entity| entity.entity_type == 47)
        .map(|entity| entity.id)
        .collect();
    for id in type47s {
        f.manager
            .entity_mut(id)
            .unwrap()
            .set_motion_raw(far, [0; 3]);
    }
}

fn hive_controller(f: &mut Fixture) -> (u32, bool, i32) {
    let emitter = f
        .manager
        .entity_mut(f.hive)
        .unwrap()
        .authored_radial_emitter
        .as_ref()
        .unwrap();
    (
        emitter.controller_state(),
        emitter.wreck_contact_enabled(),
        emitter.suction_timer_us(),
    )
}

/// Lab (World 14, 2026-12-05): a kill runs 425F60's burst and radial only;
/// the Hive's next 1BEB0 sees health 0 under a nonzero word and runs its death
/// branch: hint 3, 41D050, completion, a burst and radial from the mouth and
/// the suction delay.
#[v2k_test_support::retail_test]
fn a_hit_killed_hive_runs_its_death_branch_on_its_next_walk() {
    let mut f = Fixture::new();
    f.aborted = false;
    isolate_type47s(&mut f);
    assert_eq!(
        f.manager
            .iter_all()
            .filter(|entity| entity.capability_flags & 0x10 != 0)
            .count(),
        1,
        "World 13 has one Hive"
    );
    f.tick_playing(20_000);
    let emitter = f
        .manager
        .entity_mut(f.hive)
        .unwrap()
        .authored_radial_emitter
        .as_mut()
        .unwrap();
    emitter.release_lock();
    f.manager
        .apply_hive_generic_death(f.hive, &mut f.fx)
        .unwrap()
        .expect("a live Hive dies");
    assert_eq!(hive_controller(&mut f), (2, false, 0));
    assert_eq!(f.notifications.save_tail_seen_mask() & (1 << 3), 0);

    f.fx.take_positional_sounds();
    let pass = f.tick_playing(20_000);
    assert!(pass.hive_completion, "41D050 finds no Hive locked");
    assert_ne!(f.notifications.save_tail_seen_mask() & (1 << 3), 0);
    assert!(!f.fx.take_positional_sounds().is_empty());
    let mouth = f.manager.hive_has_mouth(f.hive);
    assert_eq!(
        hive_controller(&mut f),
        (
            0,
            mouth,
            if mouth {
                crate::entity_emitters::HIVE_DEATH_SUCTION_DELAY_US
            } else {
                0
            }
        )
    );

    let pass = f.tick_playing(20_000);
    assert!(!pass.hive_completion, "the branch runs once");
    if mouth {
        assert_eq!(
            hive_controller(&mut f).2,
            crate::entity_emitters::HIVE_DEATH_SUCTION_DELAY_US + 20_000
        );
    }
    assert!(
        f.scheduler.hive_diagnostics.is_empty(),
        "{:?}",
        f.scheduler.hive_diagnostics
    );
}

/// Lab (World 18 revisited, 2026-12-05): a completed world's Hive dies at
/// load still locked; its first walk queues hint 3, but with a hostile left
/// 41D050 counts the Hive itself as locked and the world stays open.
#[v2k_test_support::retail_test]
fn a_hive_killed_while_locked_leaves_the_world_open_while_a_hostile_lives() {
    let mut f = Fixture::new();
    f.aborted = false;
    isolate_type47s(&mut f);
    // An objective enemy, by a state edit as in the World 14 lab run (World
    // 13 has none).
    let enemy = f
        .manager
        .iter_all()
        .find(|entity| {
            entity.active
                && entity.capability_flags & 0x10 == 0
                && entity
                    .collision
                    .state_flags_at_0x08
                    .masked(crate::entity_collision_state::ACTIVE_MODEL_SLOT_LOW_STATE_BIT)
                    == RetailRuntimeValue::Known(0)
        })
        .expect("a live body")
        .id;
    let objective = crate::hive_controller::OBJECTIVE_STATE_BIT;
    let enemy = f.manager.entity_mut(enemy).unwrap();
    enemy.capability_flags |= crate::hive_controller::OBJECTIVE_CAPABILITY_BIT;
    enemy
        .collision
        .state_flags_at_0x08
        .overwrite(objective, objective);
    f.tick_playing(20_000);
    assert!(objective_hostile_present(f.manager.iter_all()).unwrap());
    assert_eq!(hive_controller(&mut f).0, 1);
    f.manager
        .apply_hive_generic_death(f.hive, &mut f.fx)
        .unwrap()
        .expect("a live Hive dies");
    let pass = f.tick_playing(20_000);
    assert!(!pass.hive_completion);
    assert_ne!(f.notifications.save_tail_seen_mask() & (1 << 3), 0);
    assert_eq!(hive_controller(&mut f).0, 0);
}

/// 41D050: with no hostile every locked Hive unlocks; with one, it reports a
/// locked Hive and changes nothing.
#[v2k_test_support::retail_test]
fn the_completion_check_unlocks_locked_hives_only_with_no_hostile() {
    let mut f = Fixture::new();
    assert_eq!(hive_controller(&mut f).0, 1);
    assert!(f.manager.release_locked_hives(true));
    assert_eq!(hive_controller(&mut f).0, 1);
    assert!(!f.manager.release_locked_hives(false));
    assert_eq!(hive_controller(&mut f).0, 2);
    assert!(!f.manager.release_locked_hives(true));
}

/// Retail Level 1 (lab, New Game, ticks 369-392): the Hive is out of view, so
/// each visit takes 12DA0's two prefix draws and waits at random; a visit
/// that passes runs the component with the time carried since the last.
/// Fed retail's word at the Hive's entry, the port leaves retail's word at
/// the next body's entry (a Type 62), visit for visit.
#[v2k_test_support::retail_test]
fn a_coarse_hives_visits_leave_retails_stream_visit_for_visit() {
    // (word at entry, +68, +6C, +70, word after the visit)
    const VISITS: [(u32, u32, u32, u32, u32); 24] = [
        (0x744baf73, 0, 0, 0, 0x944b7185),
        (0x57cb619a, 0, 20000, 20000, 0x918c8ce4),
        (0x9c75914d, 0, 40000, 0, 0x20296ea7),
        (0xaa25e322, 60000, 0, 20000, 0x853a5aac),
        (0xe5bd28a1, 60000, 20000, 40000, 0x3342d473),
        (0xa278cb20, 100000, 0, 0, 0xfa6bb29a),
        (0x3230a365, 100000, 20000, 20000, 0x7b2a7a57),
        (0xb4ba73ee, 140000, 0, 40000, 0x741651d8),
        (0xa5ff8669, 140000, 20000, 60000, 0x6319f02b),
        (0x5e681a6d, 140000, 40000, 80000, 0xb2d8c44f),
        (0x3198c0dd, 140000, 60000, 100000, 0xa96c1e3f),
        (0xd58ef660, 140000, 80000, 0, 0x0c9caf02),
        (0x7b731983, 240000, 0, 20000, 0xcf84ac15),
        (0x2f81ca72, 240000, 20000, 40000, 0xdfa5820c),
        (0x1e7e5b04, 280000, 0, 60000, 0xc182619e),
        (0x59e83af7, 280000, 20000, 0, 0xb969f929),
        (0x36800ac0, 280000, 40000, 20000, 0x01905d52),
        (0x97ce3725, 340000, 0, 40000, 0xf03a86c7),
        (0x55f442df, 340000, 20000, 60000, 0x696c8051),
        (0x2010a266, 340000, 40000, 80000, 0x7c786d68),
        (0xbfb10ce0, 400000, 0, 100000, 0x551c025a),
        (0x7732170d, 400000, 20000, 120000, 0xee13a5ef),
        (0x74d09b2f, 400000, 40000, 0, 0xc1cc1b21),
        (0xea8feef9, 400000, 60000, 20000, 0x47a69ddb),
    ];
    let mut f = Fixture::level1();
    // The lab's player waits at Level 1's arrival; the camera views from there.
    let arrival = crate::campaign_transition::CampaignArrivalCatalog::load(&f.session, 1)
        .unwrap()
        .direct_world_entry(13)
        .unwrap()
        .arrival()
        .position_raw;
    for (tick, &(entry, m68, m6c, m70, after)) in (369..).zip(&VISITS) {
        f.scheduler.publish_presented_view_detail(
            &mut f.manager,
            RetailViewDetailContext::from_raw(arrival.map(i32::from), 0, (52, 30)),
        );
        // The other bodies stay (the Hive's infection needs a hostile) but in
        // full view, so the Hive's visit alone draws from the entry word.
        let others: Vec<_> = f
            .manager
            .retail_live_order_ids()
            .filter(|&id| id != f.hive)
            .collect();
        for id in others {
            f.manager
                .entity_mut(id)
                .unwrap()
                .collision
                .state_flags_at_0x08
                .overwrite(0x0200_0000, 0x0200_0000);
        }
        let hive = &f.manager.entity_mut(f.hive).unwrap().collision;
        assert_eq!(
            hive.state_flags_at_0x08.masked(0x0200_0000),
            RetailRuntimeValue::Known(0)
        );
        assert_eq!(
            (
                hive.recent_relation_elapsed_us_at_0x68,
                hive.callback_scheduler_accumulator_us_at_0x6c,
                hive.subject_scan_gate_at_0x70,
            ),
            (
                RetailRuntimeValue::Known(m68),
                RetailRuntimeValue::Known(m6c),
                RetailRuntimeValue::Known(m70),
            ),
            "tick {tick}"
        );
        f.fx.set_shared_retail_random_state(entry);
        let pass = f.tick_playing(20_000);
        assert!(pass.block.is_none());
        assert_eq!(f.fx.shared_retail_random_state(), after, "tick {tick}");
    }
    assert!(
        f.scheduler.hive_diagnostics.is_empty(),
        "{:?}",
        f.scheduler.hive_diagnostics
    );
}
