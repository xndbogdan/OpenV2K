use super::*;
use crate::{
    actor_task_owner::ActorTaskSlot,
    entity_collision_state::{RetailRuntimeValue, RetailStateWord},
    intro2_type47_live::world::native_intro2_fixture,
    session::GameSession,
    specialized_actor_task_production::{
        SpecializedActorTaskFamily, SpecializedActorTaskProductionFrame,
    },
};

struct ContactFixture {
    session: GameSession,
    manager: EntityManager,
    scheduler: SpecializedActorTaskScheduler,
    fx: WorldFx,
    damage: StaticDamageScheduler,
    notifications: GameplayNotifications,
    meteor_ids: Vec<u32>,
}

#[v2k_test_support::retail_test]
fn type58_static_block_stops_its_pair_suffix_but_not_the_late_walk() {
    let Some(mut fixture) = ContactFixture::new() else {
        return;
    };
    let id = fixture
        .manager
        .iter_all()
        .find(|entity| entity.entity_type == 58)
        .unwrap()
        .id;
    assert_eq!(fixture.scheduler.adopt_intro2_type58(&fixture.manager), 1);
    fixture.scheduler.park_intro2_type58_external_prefix(id);
    let entity = fixture.manager.entity_mut(id).unwrap();
    // Living39 disables the bare surface lane; the static lane must still
    // reject the pending owner before proceeding to this actor's pair phase.
    entity.collision.state_flags_at_0x08 = RetailStateWord::exact(0x0406_8000);
    let reports = fixture.contacts();
    assert!(
        reports.iter().any(|report| matches!(report,
            Intro2ContactReport::Type58 {
                entity_id,
                result: Intro2Type58ContactOutcome::Blocked { committed_prefix: false, .. },
            } if *entity_id == id
        )),
        "{reports:?}"
    );
    assert!(
        !reports.iter().any(|report| matches!(report,
            Intro2ContactReport::Type17Pair { entity_id, .. } if *entity_id == id
        )),
        "the pair suffix cannot run after this actor's static failure"
    );
    assert!(
        reports.iter().any(|report| matches!(report,
            Intro2ContactReport::Type17Pair { entity_id, .. } if *entity_id > id
        )),
        "later allocations still receive their own contact visit"
    );

    fixture
        .manager
        .entity_mut(id)
        .unwrap()
        .collision
        .state_flags_at_0x08 = RetailStateWord::exact(0);
    let reports = fixture.contacts();
    assert!(reports.iter().any(|report| matches!(report,
        Intro2ContactReport::Type58 {
            entity_id,
            result: Intro2Type58ContactOutcome::Ineligible,
        } if *entity_id == id
    )));
    assert!(
        reports.iter().any(|report| matches!(report,
            Intro2ContactReport::Type17Pair { entity_id, .. } if *entity_id == id
        )),
        "an ineligible static scan still permits the independent pair phase"
    );
}

#[v2k_test_support::retail_test]
fn type58_surface_block_stops_static_and_pair_suffixes() {
    let Some(mut fixture) = ContactFixture::new() else {
        return;
    };
    let id = fixture
        .manager
        .iter_all()
        .find(|entity| entity.entity_type == 58)
        .unwrap()
        .id;
    fixture
        .manager
        .entity_mut(id)
        .unwrap()
        .collision
        .state_flags_at_0x08 = RetailStateWord::unknown();
    let reports = fixture.contacts();
    assert!(reports.iter().any(|report| matches!(report,
        Intro2ContactReport::NativeSurface {
            entity_id,
            entity_type: 58,
            result: crate::native_actor_surface_contact::NativeActorSurfaceContactOutcome::Blocked {
                committed_prefix: false, ..
            },
        } if *entity_id == id
    )), "{reports:?}");
    assert!(
        !reports.iter().any(|report| matches!(report,
            Intro2ContactReport::Type58 { entity_id, .. }
                | Intro2ContactReport::Type17Pair { entity_id, .. } if *entity_id == id
        )),
        "neither later phase may run after a failed surface entry"
    );
}

impl ContactFixture {
    fn new() -> Option<Self> {
        let (session, mut manager, _) = native_intro2_fixture()?;
        let meteor_ids = manager
            .iter_all()
            .filter_map(|entity| Intro2MeteorOwner::adopt_published(entity).ok())
            .map(|owner| owner.entity_id())
            .collect::<Vec<_>>();
        assert_eq!(meteor_ids.len(), 4);
        // Isolate contact custody from unrelated actor hits. Every allocation,
        // task pair, transform and model still comes from the native scene.
        let ids = manager
            .iter_all()
            .map(|entity| entity.id)
            .collect::<Vec<_>>();
        for id in ids {
            let entity = manager.entity_mut(id).unwrap();
            entity.collision.state_flags_at_0x08 = RetailStateWord::exact(0);
            entity.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
        }
        let mut scheduler = SpecializedActorTaskScheduler::default();
        assert_eq!(scheduler.adopt_intro2_meteors(&manager), 4);
        Some(Self {
            session,
            manager,
            scheduler,
            fx: WorldFx::new(),
            damage: StaticDamageScheduler::default(),
            notifications: GameplayNotifications::new(),
            meteor_ids,
        })
    }

    fn contacts(&mut self) -> Vec<Intro2ContactReport> {
        resolve_intro2_contacts(Intro2ContactFrame {
            entities: &mut self.manager,
            resources: &mut self.session.cache,
            world_fx: &mut self.fx,
            static_damage: &mut self.damage,
            notifications: &mut self.notifications,
            retail_tick: 145,
            actor_tasks: &mut self.scheduler,
        })
    }

    fn collide_first_meteor(&mut self) -> u32 {
        let id = self.meteor_ids[0];
        let entity = self.manager.entity_mut(id).unwrap();
        entity.collision.state_flags_at_0x08 = RetailStateWord::exact(0x0747_8825);
        let [x, _, z] = entity.position_raw();
        let terrain_y = self
            .session
            .cache
            .level_terrain()
            .unwrap()
            .bilinear_height_raw(x, z);
        // Actual model560 collision geometry supplies the separating plane.
        entity.set_motion_raw([x, terrain_y.wrapping_sub(300), z], [0, -10000, 0]);
        id
    }
}

#[v2k_test_support::retail_test]
fn late_finalized_meteor_contact_retires_exact_scheduler_owner_before_next_sweep() {
    let Some(mut fixture) = ContactFixture::new() else {
        return;
    };
    let initial = fixture.contacts();
    assert_eq!(fixture.scheduler.registered_len(), 4);
    assert_eq!(
        initial
            .iter()
            .filter(|report| matches!(
                report,
                Intro2ContactReport::Meteor {
                    result: Ok(None),
                    ..
                }
            ))
            .count(),
        4
    );
    let id = fixture.collide_first_meteor();
    let reports = fixture.contacts();
    assert!(
        reports.iter().any(|report| matches!(report,
            Intro2ContactReport::Meteor {
                entity_id,
                result: Ok(Some(Intro2MeteorDeathReport::Applied { finalized: true, .. })),
            } if *entity_id == id
        )),
        "{reports:?}"
    );
    assert_eq!(fixture.scheduler.family_for(id), None);
    assert_eq!(fixture.scheduler.registered_len(), 3);
    for &other in &fixture.meteor_ids[1..] {
        assert_eq!(
            fixture.scheduler.family_for(other),
            Some(SpecializedActorTaskFamily::Intro2Meteor)
        );
    }
    let entity = fixture.manager.entity_mut(id).unwrap();
    assert!(entity.active, "14990 owns the subsequent allocation sweep");
    for slot in [
        ActorTaskSlot::Primary,
        ActorTaskSlot::Secondary,
        ActorTaskSlot::Tertiary,
    ] {
        assert_eq!(entity.actor_tasks.task_in_slot(slot), None);
    }
    assert_eq!(fixture.manager.pending_actor_deferred_destroy_ids(), [id]);

    let mut rng_oracle = fixture.fx.fork_for_main_base_abort_transaction();
    let repeated = fixture.contacts();
    assert!(!repeated.iter().any(|report| matches!(report,
        Intro2ContactReport::Meteor { entity_id, .. } if *entity_id == id
    )));
    assert_eq!(
        fixture.fx.next_shared_retail_random_u16(),
        rng_oracle.next_shared_retail_random_u16()
    );
    let pass = fixture.scheduler.tick(
        &mut fixture.manager,
        SpecializedActorTaskProductionFrame {
            world: crate::specialized_actor_task_production::SpecializedActorTaskWorld::Cinematic,
            hive_components: None,
            notification_phase:
                crate::gameplay_notifications::GameplayNotificationPhase::NonGameplay,
            resources: &mut fixture.session.cache,
            world_fx: &mut fixture.fx,
            static_damage: &mut fixture.damage,
            elapsed_micros: 20_000,
            global_elapsed_micros: 20_000,
            retail_tick: 146,
            main_base_abort_active: false,
        },
        &mut fixture.notifications,
    );
    assert_eq!(pass.block, None);
    assert!(
        pass.outcomes
            .iter()
            .all(|outcome| outcome.entity_id() != id),
        "{pass:?}"
    );
    assert_eq!(
        fixture.manager.cleanup_pending_actor_deferred_destroys(),
        [id]
    );
}

#[v2k_test_support::retail_test]
fn late_meteor_contact_keeps_scheduler_custody_when_radial_suffix_is_blocked() {
    let Some(mut fixture) = ContactFixture::new() else {
        return;
    };
    let id = fixture.collide_first_meteor();
    let [x, _, z] = fixture.manager.entity_mut(id).unwrap().position_raw();
    let y = fixture
        .session
        .cache
        .level_terrain()
        .unwrap()
        .bilinear_height_raw(x, z);
    let target_id = fixture
        .manager
        .iter_all()
        .find(|entity| entity.entity_type == 94)
        .unwrap()
        .id;
    let target = fixture.manager.entity_mut(target_id).unwrap();
    target.set_position_raw([x, y, z]);
    target.collision.state_flags_at_0x08 = RetailStateWord::unknown();
    let reports = fixture.contacts();
    assert!(reports.iter().any(|report| matches!(report,
        Intro2ContactReport::Meteor {
            entity_id,
            result: Ok(Some(Intro2MeteorDeathReport::Applied { finalized: false, dynamic, .. })),
        } if *entity_id == id && dynamic.blocked.as_ref().is_some_and(|block| block.target_id == target_id)
    )), "{reports:?}");
    assert_eq!(fixture.scheduler.registered_len(), 4);
    assert_eq!(
        fixture.scheduler.family_for(id),
        Some(SpecializedActorTaskFamily::Intro2Meteor)
    );
    assert!(fixture
        .manager
        .pending_actor_deferred_destroy_ids()
        .is_empty());
    assert!(fixture
        .manager
        .entity_mut(id)
        .unwrap()
        .actor_tasks
        .task_in_slot(ActorTaskSlot::Primary)
        .is_some());
    let mut rng_oracle = fixture.fx.fork_for_main_base_abort_transaction();
    let _ = fixture.contacts();
    assert_eq!(
        fixture.fx.next_shared_retail_random_u16(),
        rng_oracle.next_shared_retail_random_u16()
    );
    assert_eq!(
        fixture.scheduler.registered_len(),
        4,
        "an unfinished suffix is not a retirement"
    );
}

/// G100: retail's Intro2 lab run (tick 30) wrote meteor spawn 33 onto a
/// peasant. 11AD0's visit of the peasant ran both A900s (null hooks), its
/// bounce and 12760 on these exact bodies, then 14D30's cap 3001: 1001 to
/// each body, lethal to the meteor, whose death ran inside the same hit
/// (sound 62, its radial, then BAC0's deferred destroy).
#[v2k_test_support::retail_test]
fn peasant_meteor_pair_kills_the_meteor_inside_the_hit() {
    let Some(mut fixture) = ContactFixture::new() else {
        return;
    };
    peasant_kills_meteor(&mut fixture);
}

/// G114: the meteor killed above still has its own walk later in the frame.
/// Its death leaves 11AD0's eligibility bits alone, so the walk visits the
/// Factory it touches, and 12760 pushes the ownerless corpse.
#[v2k_test_support::retail_test]
fn a_meteor_killed_earlier_in_the_frame_still_meets_a_factory() {
    use crate::intro2_type17::pair::{Type17PairOutcome, Type17PairStage};
    let Some(mut fixture) = ContactFixture::new() else {
        return;
    };
    let meteor = peasant_kills_meteor(&mut fixture);
    assert_eq!(fixture.scheduler.adopt_intro2_type66(&fixture.manager), 2);
    let factory = fixture
        .manager
        .iter_all()
        .find(|entity| entity.authored_spawn_index == Some(36))
        .unwrap()
        .id;
    let order = fixture.manager.retail_live_order_ids().collect::<Vec<_>>();
    let at = |id| order.iter().position(|&x| x == id).unwrap();
    assert!(at(meteor) < at(factory), "the corpse is the subject");
    let corpse = fixture.manager.entity_mut(meteor).unwrap();
    corpse.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
    let center = corpse.position_raw();
    let entity = fixture.manager.entity_mut(factory).unwrap();
    // The constructed Factory's word: pair-eligible.
    entity.collision.state_flags_at_0x08 = RetailStateWord::exact(0x0f02_8805);
    let touching = (0..4000i16).step_by(50).any(|dx| {
        fixture
            .manager
            .entity_mut(factory)
            .unwrap()
            .set_position_raw([center[0].wrapping_add(dx), center[1], center[2]]);
        let find = |id| fixture.manager.iter_all().find(|e| e.id == id).unwrap();
        let (subject, candidate) = (find(meteor), find(factory));
        let entry = crate::player_active_contact::active_pair_body_from_entity(
            subject,
            &fixture.session.cache,
        );
        crate::player_active_contact::classify_oriented_active_pair_contact(
            crate::player_active_contact::OrientedActivePairContactRequest {
                subject,
                candidate,
                subject_entry: &entry,
                retail_tick: 145,
            },
            &fixture.session.cache,
        )
        .is_ok_and(|contact| contact.is_some_and(|c| c.penetration_raw >= 16))
    });
    assert!(touching, "the Factory never touches the corpse");
    let result = crate::intro2_type17::pair::resolve_type17_active_contacts(
        &mut Intro2ContactFrame {
            entities: &mut fixture.manager,
            resources: &mut fixture.session.cache,
            world_fx: &mut fixture.fx,
            static_damage: &mut fixture.damage,
            notifications: &mut fixture.notifications,
            retail_tick: 146,
            actor_tasks: &mut fixture.scheduler,
        },
        meteor,
        crate::intro2_type17::pair::CaptureFeedbackPolicy::Cinematic,
    );
    assert!(result.general_stop_lines().is_empty(), "{result:?}");
    let Type17PairOutcome::Resolved { visits } = &result else {
        panic!("{result:?}")
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == factory)
        .unwrap_or_else(|| panic!("{result:?}"));
    assert!(
        matches!(visit.stages.last(), Some(Type17PairStage::Physical { .. })),
        "{result:?}"
    );
    // The corpse's 15040 finds it already dying: no second death.
    assert_eq!(
        fixture.manager.pending_actor_deferred_destroy_ids(),
        [meteor]
    );
}

/// The peasant's hit above; returns the dead meteor's id.
fn peasant_kills_meteor(fixture: &mut ContactFixture) -> u32 {
    use crate::common_mover::type9_attitude::Type9BodyBasis;
    use crate::intro2_type17::pair::{Type17PairOutcome, Type17PairStage};
    assert!(fixture.scheduler.adopt_intro2_type9(&mut fixture.manager) > 0);
    let owners = fixture.scheduler.registered_len();
    let meteor = fixture
        .manager
        .iter_all()
        .find(|entity| {
            fixture.meteor_ids.contains(&entity.id) && entity.authored_spawn_index == Some(33)
        })
        .unwrap()
        .id;
    let peasant = fixture
        .manager
        .iter_all()
        .filter(|entity| entity.entity_type == 9)
        .min_by_key(|entity| {
            let [x, _, z] = entity.position_raw().map(i64::from);
            (x + 29411).pow(2) + (z - 31781).pow(2)
        })
        .unwrap()
        .id;
    let bodies = [
        (
            peasant,
            0x07c6_8825,
            0,
            [-29411, -325, 31781],
            [-168, 0, 11],
            [31708, 0, 0],
            Type9BodyBasis {
                lateral: [216_924_160, 0, 2_136_342_528],
                up: [0, 2_147_352_576, 0],
                forward: [-2_136_342_528, 0, 216_924_160],
            },
        ),
        (
            meteor,
            0x0147_8825,
            20000,
            [-29407, -325, 31781],
            [1480, -510, -2964],
            [0, 0, 0],
            Type9BodyBasis {
                lateral: [0, 0, -2_147_352_576],
                up: [0, 2_147_352_576, 0],
                forward: [2_147_352_576, 0, 0],
            },
        ),
    ];
    for (id, state, gate, position, velocity, rotation, basis) in bodies {
        let entity = fixture.manager.entity_mut(id).unwrap();
        entity.collision.state_flags_at_0x08 = RetailStateWord::exact(state);
        entity.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(gate);
        entity.set_motion_raw(position, velocity);
        entity.set_rotation_heading_pitch_roll_raw(rotation);
        entity.physical_body_basis_q31 = RetailRuntimeValue::Known(basis);
    }
    let health_before = fixture
        .manager
        .entity_mut(peasant)
        .unwrap()
        .collision
        .health_raw;
    // 11AD0 bounces both bodies before 12760: its own hook (41203F) saw the
    // speeds above, 12760's (412782) the bounced ones, and 14D30 got 3785.
    let plan = crate::active_pair::plan_active_pair_response_and_damage_cap(
        crate::player_active_contact::active_pair_body_from_entity(
            fixture.manager.entity_mut(peasant).unwrap(),
            &fixture.session.cache,
        ),
        crate::player_active_contact::active_pair_body_from_entity(
            fixture.manager.entity_mut(meteor).unwrap(),
            &fixture.session.cache,
        ),
        crate::active_pair_arithmetic::ActivePairContact {
            normal_q12: [-202, 4096, 0],
            penetration_raw: 285,
        },
    )
    .unwrap();
    assert_eq!(plan.subject.velocity_raw, [1414, -463, -2698]);
    assert_eq!(plan.candidate.velocity_raw, [590, -208, -1211]);
    assert_eq!(plan.combined_impact_raw, 3785);
    let result = crate::intro2_type17::pair::resolve_type17_active_contacts(
        &mut Intro2ContactFrame {
            entities: &mut fixture.manager,
            resources: &mut fixture.session.cache,
            world_fx: &mut fixture.fx,
            static_damage: &mut fixture.damage,
            notifications: &mut fixture.notifications,
            retail_tick: 145,
            actor_tasks: &mut fixture.scheduler,
        },
        peasant,
        crate::intro2_type17::pair::CaptureFeedbackPolicy::Cinematic,
    );
    let Type17PairOutcome::Resolved { visits } = &result else {
        panic!("{result:?}")
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == meteor)
        .unwrap_or_else(|| panic!("{result:?}"));
    assert_eq!(visit.contact.normal_q12, [-202, 4096, 0]);
    assert_eq!(visit.contact.penetration_raw, 285);
    assert_eq!(
        visit.stages.last(),
        Some(&Type17PairStage::Physical {
            capped_damage_raw: 3001
        }),
        "{result:?}"
    );
    // Retail's damage calls: 1001 from the hit, then the radial's 10000.
    assert_eq!(health_before, RetailRuntimeValue::Known(1500));
    assert_eq!(
        fixture
            .manager
            .entity_mut(peasant)
            .unwrap()
            .collision
            .health_raw,
        RetailRuntimeValue::Known(0)
    );
    assert_eq!(fixture.scheduler.family_for(meteor), None);
    assert_eq!(fixture.scheduler.registered_len(), owners - 1);
    assert_eq!(
        fixture.manager.pending_actor_deferred_destroy_ids(),
        [meteor]
    );
    meteor
}
