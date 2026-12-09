//! Unlisted pairs: the general 11AD0 visit, or a hold that writes nothing.
use super::*;
use crate::{
    gameplay_notifications::GameplayNotifications,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    static_damage::StaticDamageScheduler, world_fx::WorldFx,
};

/// Park every body far away, put the pair together, then nudge the later one
/// until the oriented probe reports a real overlap.
fn overlap(entities: &mut EntityManager, session: &crate::session::GameSession, pair: [u32; 2]) {
    let center = [4096i16, 6000, 4096];
    for id in entities.retail_live_order_ids().collect::<Vec<_>>() {
        let e = entities.entity_mut(id).unwrap();
        e.set_motion_raw(
            if pair.contains(&id) {
                center
            } else {
                [16000, 16000, 16000]
            },
            [0; 3],
        );
    }
    for dy in [-150i16, -75, 0, 75, 150] {
        for dx in [-240i16, -160, -80, 0, 80, 160, 240] {
            for dz in [-240i16, -160, -80, 0, 80, 160, 240] {
                entities.entity_mut(pair[1]).unwrap().set_position_raw([
                    center[0].wrapping_add(dx),
                    center[1].wrapping_add(dy),
                    center[2].wrapping_add(dz),
                ]);
                let subject = actor(entities, pair[0]).unwrap();
                let entry = active_pair_body_from_entity(subject, &session.cache);
                let found = classify_oriented_active_pair_contact(
                    crate::player_active_contact::OrientedActivePairContactRequest {
                        subject,
                        candidate: actor(entities, pair[1]).unwrap(),
                        subject_entry: &entry,
                        retail_tick: 4794,
                    },
                    &session.cache,
                )
                .unwrap();
                if found.is_some_and(|c| c.penetration_raw >= 32) {
                    return;
                }
            }
        }
    }
    panic!("the pair's solids never overlap");
}

/// The earlier of two ids in the live list: 11AD0's subject.
fn in_live_order(entities: &EntityManager, a: u32, b: u32) -> [u32; 2] {
    let order = entities.retail_live_order_ids().collect::<Vec<_>>();
    let at = |id| order.iter().position(|&x| x == id).unwrap();
    if at(a) < at(b) {
        [a, b]
    } else {
        [b, a]
    }
}

fn walk(
    session: &mut crate::session::GameSession,
    entities: &mut EntityManager,
    fx: &mut WorldFx,
    tasks: &mut SpecializedActorTaskScheduler,
    subject: u32,
) -> NativeCaptorPairOutcome {
    let mut static_damage = StaticDamageScheduler::new();
    let mut notifications = GameplayNotifications::new();
    resolve_native_captor_active_contacts(
        &mut Intro2ContactFrame {
            entities,
            resources: &mut session.cache,
            world_fx: fx,
            static_damage: &mut static_damage,
            notifications: &mut notifications,
            retail_tick: 4794,
            actor_tasks: tasks,
        },
        subject,
        CaptureFeedbackPolicy::Gameplay,
    )
}

#[v2k_test_support::retail_test]
fn two_native_type40_take_the_general_visit_and_separate() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(17);
    let mut tasks = SpecializedActorTaskScheduler::new();
    let ids = entities
        .iter_all()
        .filter(|e| e.entity_type == 40)
        .map(|e| e.id)
        .collect::<Vec<_>>();
    assert_eq!(tasks.adopt_type40(&entities), 2);
    let pair = in_live_order(&entities, ids[0], ids[1]);
    overlap(&mut entities, &session, pair);
    let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("general visit resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching Type40 is visited");
    assert_eq!(visit.general_types, Some([40, 40]));
    // Retail order: both D780 behaviours, both A900 chains, then 12760.
    let behaviors = visit
        .stages
        .iter()
        .filter(|stage| matches!(stage, NativeCaptorPairStage::Behavior { .. }))
        .count();
    assert_eq!(behaviors, 2);
    assert!(matches!(
        visit.stages.last(),
        Some(NativeCaptorPairStage::Physical { .. })
    ));
    assert_ne!(
        pair.map(|id| actor(&entities, id).unwrap().position_raw()),
        before,
        "12760 separates the pair"
    );
    assert!(outcome.general_stop_lines().is_empty());
}

#[v2k_test_support::retail_test]
fn a_pair_without_its_completed_owner_is_held_unwritten() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(17);
    // No scheduler adopts the Type40s: neither lends a completed owner.
    let mut tasks = SpecializedActorTaskScheduler::new();
    let ids = entities
        .iter_all()
        .filter(|e| e.entity_type == 40)
        .map(|e| e.id)
        .collect::<Vec<_>>();
    let pair = in_live_order(&entities, ids[0], ids[1]);
    overlap(&mut entities, &session, pair);
    let before = pair.map(|id| {
        let e = actor(&entities, id).unwrap();
        (e.position_raw(), e.velocity_raw(), e.collision.health_raw)
    });
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("a hold never blocks the walk: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .unwrap();
    assert_eq!(
        visit.stages,
        vec![NativeCaptorPairStage::Held(
            ActivePairHoldReason::NoTaskOwner { entity_type: 40 }
        )]
    );
    assert_eq!(
        pair.map(|id| {
            let e = actor(&entities, id).unwrap();
            (e.position_raw(), e.velocity_raw(), e.collision.health_raw)
        }),
        before
    );
    assert_eq!(
        outcome.general_stop_lines(),
        vec![
            "Active pair Type40 x Type40 stopped before its visit: NoTaskOwner { entity_type: 40 }"
                .to_string()
        ]
    );
}

/// A Type63 born at the player into the hold, as operation 0x38 does.
fn birth_ball(
    session: &crate::session::GameSession,
    entities: &mut EntityManager,
    fx: &mut WorldFx,
    tasks: &mut SpecializedActorTaskScheduler,
) -> u32 {
    entities
        .dispatch_controller_operation_0x38(
            crate::main_base_type54_abort::TYPE63_ENTITY_TYPE,
            &mut crate::entity::CampaignCargoRestoreContext {
                level: session.cache.level_desc().unwrap(),
                resources: crate::entity::EntityConstructionResources {
                    terrain: session.cache.terrain(),
                    terrain_objects: session.cache.terrain_objects(),
                    model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
                },
                retail_tick: 4794,
                scheduler: tasks,
                world_fx: fx,
                notifications: &mut GameplayNotifications::new(),
            },
        )
        .unwrap();
    *entities.auxiliary_owned_entity_ids().last().unwrap()
}

/// 40C800: a body touching the Defender Ball takes a checked {1, 40000}
/// attributed to the ball, then the visit goes on; two balls take 4BE320's
/// A300, which cancels the response.
#[v2k_test_support::retail_test]
fn the_defender_ball_hits_a_touching_body_and_meets_another_ball_with_an_a300() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(17);
    let mut tasks = SpecializedActorTaskScheduler::new();
    assert_eq!(tasks.adopt_type40(&entities), 2);
    let ball = birth_ball(&session, &mut entities, &mut fx, &mut tasks);
    let type40 = entities
        .iter_all()
        .find(|e| e.entity_type == 40)
        .unwrap()
        .id;
    let pair = in_live_order(&entities, ball, type40);
    overlap(&mut entities, &session, pair);
    let health = actor(&entities, type40).unwrap().collision.health_raw;
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the ball's visit resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching pair is visited");
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior { owner, result: NativeCaptorPairBehaviorResult::Null, .. }
            if *owner == ball
    )));
    assert_ne!(
        actor(&entities, type40).unwrap().collision.health_raw,
        health
    );
    assert!(outcome.general_stop_lines().is_empty());

    let second = birth_ball(&session, &mut entities, &mut fx, &mut tasks);
    let pair = in_live_order(&entities, ball, second);
    overlap(&mut entities, &session, pair);
    let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("two balls resolve: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .unwrap();
    assert!(visit
        .stages
        .contains(&NativeCaptorPairStage::DispatchDefenderBall));
    assert!(visit.physical_suppressed);
    assert_eq!(
        pair.map(|id| actor(&entities, id).unwrap().position_raw()),
        before
    );
}

/// A spider walking into the Defender Ball: the ball's 40C800 hits the
/// spider, the pair's collision damage kills the ball (health 1), and its
/// 10C10 death is class2 (tasks cleared, removal staged), as F9's ball meets
/// Level 1's spiders.
#[v2k_test_support::retail_test]
fn a_spider_bumping_the_defender_ball_kills_it_through_class2() {
    for vz in [-12_000i16, 12_000] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(13);
        let mut tasks = SpecializedActorTaskScheduler::new();
        assert!(tasks.adopt_intro2_type17(&entities) > 0);
        let ball = birth_ball(&session, &mut entities, &mut fx, &mut tasks);
        let spider = entities
            .iter_all()
            .find(|e| e.entity_type == 17)
            .unwrap()
            .id;
        let pair = in_live_order(&entities, ball, spider);
        overlap(&mut entities, &session, pair);
        let at = actor(&entities, spider).unwrap().position_raw();
        entities
            .entity_mut(spider)
            .unwrap()
            .set_motion_raw(at, [0, 0, vz]);
        let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
        assert!(
            matches!(outcome, NativeCaptorPairOutcome::Resolved { .. })
                && outcome.general_stop_lines().is_empty(),
            "{outcome:?}"
        );
        let ball_body = actor(&entities, ball).unwrap();
        if ball_body.collision.health_raw != RetailRuntimeValue::Known(0) {
            continue;
        }
        assert_eq!(
            ball_body
                .collision
                .state_flags_at_0x08
                .masked(DYING_STATE_BIT),
            RetailRuntimeValue::Known(DYING_STATE_BIT)
        );
        assert!(entities
            .pending_actor_deferred_destroy_ids()
            .contains(&ball));
        return;
    }
    panic!("no bump killed the ball");
}

/// 40C800 on a Main Base: its checked {1, 40000} goes through the Main
/// Base's own 15040 entry, and nothing holds the pair.
#[v2k_test_support::retail_test]
fn the_defender_ball_hits_a_touching_main_base() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(13);
    let mut tasks = SpecializedActorTaskScheduler::new();
    let base = entities.iter_all().find(|e| e.entity_type == 6).unwrap().id;
    assert!(crate::main_base_runtime::main_base_manager_allocation_authenticates(&entities, base));
    tasks.adopt_main_base(&entities);
    let ball = birth_ball(&session, &mut entities, &mut fx, &mut tasks);
    let pair = in_live_order(&entities, ball, base);
    overlap(&mut entities, &session, pair);
    let health = actor(&entities, base).unwrap().collision.health_raw;
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    assert!(
        outcome.general_stop_lines().is_empty(),
        "{:?}",
        outcome.general_stop_lines()
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the ball's visit resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching pair is visited");
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior { owner, result: NativeCaptorPairBehaviorResult::Null, .. }
            if *owner == ball
    )));
    assert_ne!(actor(&entities, base).unwrap().collision.health_raw, health);
}

/// 4484A0 inside the craft's collision hit: a live ball in the hold takes the
/// packet and dies; the craft takes none.
#[v2k_test_support::retail_test]
fn a_collision_on_the_craft_hands_its_packet_to_the_held_ball() {
    use crate::player_active_contact::{resolve_player_active_contacts, PlayerActivePairFrame};
    for dz in [-300i16, -250, -200, -150, -100, 100, 150, 200, 250, 300] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(13);
        let mut tasks = SpecializedActorTaskScheduler::new();
        let ball = birth_ball(&session, &mut entities, &mut fx, &mut tasks);
        let player = entities.player().unwrap().id;
        let type40 = entities.iter_all().find(|e| e.entity_type == 9).unwrap().id;
        let at = actor(&entities, player).unwrap().position_raw();
        for id in entities.retail_live_order_ids().collect::<Vec<_>>() {
            if id != player && id != ball {
                entities
                    .entity_mut(id)
                    .unwrap()
                    .set_motion_raw([16000, 16000, 16000], [0; 3]);
            }
        }
        entities
            .entity_mut(ball)
            .unwrap()
            .set_motion_raw(at, [0; 3]);
        entities.entity_mut(type40).unwrap().set_motion_raw(
            [at[0], at[1], at[2].wrapping_add(dz)],
            [0, 0, if dz > 0 { -12_000 } else { 12_000 }],
        );
        // A sturdy body, so the cap is the craft's and the villager lives.
        entities.entity_mut(type40).unwrap().collision.health_raw =
            RetailRuntimeValue::Known(1_000_000);
        let mut hull = crate::player_hull::PlayerHull::default();
        entities.sync_player_hull_collision_state(&hull);
        let health = hull.health_raw;
        let craft = crate::player::PlayerCraft::new();
        let mut notifications = GameplayNotifications::new();
        resolve_player_active_contacts(
            &mut entities,
            PlayerActivePairFrame {
                resources: &mut session.cache,
                static_damage: &mut StaticDamageScheduler::new(),
                retail_tick: 4794,
                player_craft: &craft,
                player_hull: &mut hull,
                scheduler: &mut tasks,
                world_fx: &mut fx,
                notifications: &mut notifications,
                extra_lives: 3,
            },
        )
        .unwrap();
        if actor(&entities, ball).unwrap().collision.health_raw == RetailRuntimeValue::Known(0) {
            assert_eq!(hull.health_raw, health);
            return;
        }
    }
    panic!("no collision reached the craft");
}

/// 4259F0's consuming branch: the live Hive emits operation 0x33 at a
/// touching native worker and stages its 410B70 deferred destroy; the
/// visit goes on to both A900 chains and 12760.
#[v2k_test_support::retail_test]
fn the_hive_consumes_a_touching_native_worker() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(19);
    let mut tasks = SpecializedActorTaskScheduler::new();
    assert!(tasks.adopt_intro2_type8(&mut entities) > 0);
    let hive = entities
        .iter_all()
        .find(|e| e.entity_type == crate::hive_controller::HIVE_ENTITY_TYPE)
        .unwrap()
        .id;
    let worker = entities
        .iter_all()
        .find(|e| e.entity_type == 79)
        .unwrap()
        .id;
    let pair = in_live_order(&entities, hive, worker);
    overlap(&mut entities, &session, pair);
    let before_pending = entities.pending_actor_deferred_destroy_ids().to_vec();
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    assert!(
        outcome.general_stop_lines().is_empty(),
        "{:?}",
        outcome.general_stop_lines()
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the Hive's visit resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching pair is visited");
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior { owner, result: NativeCaptorPairBehaviorResult::Null, .. }
            if *owner == hive
    )));
    assert!(matches!(
        visit.stages.last(),
        Some(NativeCaptorPairStage::Physical { .. })
    ));
    assert_eq!(
        actor(&entities, worker)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(crate::entity_collision_state::DEFERRED_DESTROY_STATE_WRITE_MASK),
        RetailRuntimeValue::Known(
            crate::entity_collision_state::DEFERRED_DESTROY_PENDING_STATE_BIT
        )
    );
    assert!(!before_pending.contains(&worker));
    assert_eq!(
        entities.pending_actor_deferred_destroy_ids(),
        [before_pending, vec![worker]].concat()
    );
    assert!(entities
        .cleanup_pending_actor_deferred_destroys()
        .contains(&worker));
    assert!(actor(&entities, worker).is_err());
}

/// Every authored owner a campaign world adopts at arrival.
fn adopt_authored(entities: &mut EntityManager) -> SpecializedActorTaskScheduler {
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.adopt_fresh_level1_type9_selected(entities).unwrap();
    tasks.adopt_fresh_level1_type17_follow_beacons(entities);
    tasks.adopt_fresh_level1_type47_scheduler(entities).unwrap();
    tasks.adopt_intro2_type13_search_attack(entities);
    tasks.adopt_intro2_type26(entities);
    tasks.adopt_intro2_type47_guards(entities);
    tasks.adopt_intro2_flyers(entities);
    tasks.adopt_intro2_type53(entities);
    tasks.adopt_type122(entities);
    tasks.adopt_type18(entities);
    tasks.adopt_type28(entities);
    tasks.adopt_type76_family(entities);
    tasks.adopt_type30(entities);
    tasks.adopt_rolling_boulders(entities);
    tasks.adopt_type40(entities);
    tasks.adopt_type56(entities);
    tasks.adopt_type43(entities);
    tasks.adopt_type38_family(entities);
    tasks.adopt_type12_family(entities);
    tasks.adopt_type31_family(entities);
    tasks.adopt_shared_fish(entities);
    tasks.adopt_cleansing_vehicle(entities);
    tasks.adopt_intro2_type16(entities);
    tasks.adopt_intro2_type58(entities);
    tasks.adopt_intro2_type94(entities);
    tasks.adopt_intro2_type66(entities);
    tasks.adopt_class0_actors(entities);
    tasks.adopt_portable_radars(entities);
    tasks.adopt_main_base(entities);
    tasks.adopt_intro2_type10(entities);
    tasks.adopt_intro2_type57(entities);
    tasks.adopt_intro2_gun_turret(entities);
    tasks.adopt_intro2_type17(entities);
    tasks.adopt_intro2_type8(entities);
    tasks.adopt_intro2_type9(entities);
    tasks.adopt_native_type123(entities);
    tasks.adopt_native_type86(entities);
    tasks
}

/// Overlap the first authored bodies of two types in `level`, send the second
/// type's at the first's at `speed`, and walk from the earlier: the visit must
/// take the general path without a stop.
fn general_pair(
    level: u32,
    types: [u32; 2],
    speed: i32,
) -> (EntityManager, [u32; 2], NativeCaptorPairVisit) {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(level);
    let mut tasks = adopt_authored(&mut entities);
    let ids = types.map(|kind| {
        entities
            .iter_all()
            .find(|e| e.entity_type == kind)
            .unwrap_or_else(|| panic!("world {level} authors a Type{kind}"))
            .id
    });
    let pair = in_live_order(&entities, ids[0], ids[1]);
    overlap(&mut entities, &session, pair);
    let from = actor(&entities, ids[0]).unwrap().position_raw();
    let at = actor(&entities, ids[1]).unwrap().position_raw();
    let toward =
        std::array::from_fn::<i32, 3, _>(|axis| i32::from(from[axis]) - i32::from(at[axis]));
    let length = toward.iter().map(|v| v * v).sum::<i32>().max(1).isqrt();
    let velocity = toward.map(|v| (v * speed / length) as i16);
    entities
        .entity_mut(ids[1])
        .unwrap()
        .set_motion_raw(at, velocity);
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    assert!(
        outcome.general_stop_lines().is_empty(),
        "{:?}",
        outcome.general_stop_lines()
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the pair resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching pair is visited")
        .clone();
    assert!(visit.general_types.is_some());
    assert!(matches!(
        visit.stages.last(),
        Some(NativeCaptorPairStage::Physical { .. })
    ));
    (entities, ids, visit)
}

/// A dead Type118 holds `407BC0`'s Geyser, whose `+18` contact hook is null:
/// retail's World 40 pair with a Type94 runs 11AD0 whole. Both bodies take the
/// collision damage and the fixed geyser stays put.
#[v2k_test_support::retail_test]
fn a_geysers_pair_runs_without_a_contact_hook() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(40);
    let mut tasks = adopt_authored(&mut entities);
    let [flyer, geyser] = [94, 118].map(|kind| {
        entities
            .iter_all()
            .find(|e| e.entity_type == kind)
            .unwrap()
            .id
    });
    assert!(tasks.take_class0_actor_external_mutation(&entities, geyser));
    let terrain = session.cache.terrain().unwrap().clone();
    entities
        .apply_class0_geyser_death(geyser, &terrain)
        .unwrap();
    tasks.register_class0_actor(crate::entity::Class0ActorOwner::adopt(&entities, geyser).unwrap());
    let pair = in_live_order(&entities, flyer, geyser);
    overlap(&mut entities, &session, pair);
    let at = actor(&entities, geyser).unwrap().position_raw();
    let from = actor(&entities, flyer).unwrap().position_raw();
    let toward =
        std::array::from_fn::<i32, 3, _>(|axis| i32::from(at[axis]) - i32::from(from[axis]));
    let length = toward.iter().map(|v| v * v).sum::<i32>().max(1).isqrt();
    entities
        .entity_mut(flyer)
        .unwrap()
        .set_motion_raw(from, toward.map(|v| (v * 2_000 / length) as i16));
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    assert!(
        outcome.general_stop_lines().is_empty(),
        "{:?}",
        outcome.general_stop_lines()
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the pair resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching pair is visited");
    assert!(
        matches!(
            visit.stages.last(),
            Some(NativeCaptorPairStage::Physical { .. })
        ),
        "{visit:?}"
    );
    let body = actor(&entities, geyser).unwrap();
    assert_eq!(body.position_raw(), at);
    assert_eq!(body.collision.health_raw, RetailRuntimeValue::Known(0));
    assert_ne!(actor(&entities, flyer).unwrap().position_raw(), from);
}

/// World 40's lab: a Type94 placed on the Die When Moved plug at 2000 along X.
/// Both take 3001 of collision damage, which kills the plug into class38, and
/// 12760 leaves them 460 apart on X, the plug at 1000.
#[v2k_test_support::retail_test]
fn a_rammed_plug_moves_and_dies_into_class38() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(40);
    let mut tasks = adopt_authored(&mut entities);
    let [flyer, plug] = [94, 50].map(|kind| {
        entities
            .iter_all()
            .find(|e| e.entity_type == kind)
            .unwrap()
            .id
    });
    let at = actor(&entities, plug).unwrap().position_raw();
    entities
        .entity_mut(flyer)
        .unwrap()
        .set_motion_raw(at, [2_000, 0, 0]);
    let mut hull = player_hull(&session, &entities);
    let pair = in_live_order(&entities, flyer, plug);
    let outcome = walk_playing(
        &mut session,
        &mut entities,
        &mut fx,
        &mut tasks,
        &mut hull,
        pair[0],
    );
    visit_of(&outcome, pair);
    let body = actor(&entities, plug).unwrap();
    assert_eq!(body.collision.health_raw, RetailRuntimeValue::Known(0));
    assert!(tasks.holds_main_base_type54_sea_level(&entities, plug));
    assert_eq!(
        (body.position_raw(), body.velocity_raw()),
        ([at[0] + 230, at[1], at[2]], [1_000, 0, 0])
    );
    let other = actor(&entities, flyer).unwrap();
    assert_eq!(
        (other.position_raw(), other.velocity_raw()),
        ([at[0] - 230, at[1], at[2]], [0; 3])
    );
}

/// The craft flown into a class0 body at 2000. Retail's lab (World 14's
/// weight, World 21's beamer): 447D70 returns null, both take collision
/// damage, the fixed body stays and the craft bounces.
#[v2k_test_support::retail_test]
fn the_craft_bounces_off_fixed_class0_bodies() {
    for (level, kind) in [(14, 68), (21, 74)] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(level);
        let mut tasks = adopt_authored(&mut entities);
        let craft = entities.player().unwrap().id;
        let body = entities.iter_all().find(|e| e.entity_type == kind).unwrap();
        let (body, at) = (body.id, body.position_raw());
        entities.entity_mut(craft).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
            crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
        );
        entities
            .entity_mut(craft)
            .unwrap()
            .set_motion_raw([at[0], at[1].wrapping_sub(40), at[2]], [0, 2_000, 0]);
        let mut hull = player_hull(&session, &entities);
        let pair = in_live_order(&entities, craft, body);
        let outcome = walk_playing(
            &mut session,
            &mut entities,
            &mut fx,
            &mut tasks,
            &mut hull,
            pair[0],
        );
        let visit = visit_of(&outcome, pair);
        assert!(
            matches!(
                visit.stages.last(),
                Some(NativeCaptorPairStage::Physical { capped_damage_raw }) if *capped_damage_raw != 0
            ),
            "{visit:?}"
        );
        let other = actor(&entities, body).unwrap();
        assert_eq!((other.position_raw(), other.velocity_raw()), (at, [0; 3]));
        assert!(actor(&entities, craft).unwrap().velocity_raw()[1] < 2_000);
    }
}

/// A craft's ram kills World 40's plug into class38 and its geyser trigger
/// into class65, through the same 10C10 alternates a shot takes.
/// The craft driven into `target` (the first body of `kind` without an id), the
/// craft lent to the walk as play lends it, so the pairs the player adapter
/// resolves run too.
fn craft_ram(
    level: u32,
    kind: u32,
    id: Option<u32>,
    health: Option<i32>,
) -> (
    EntityManager,
    SpecializedActorTaskScheduler,
    u32,
    crate::entity_collision_state::RetailStateWord,
) {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(level);
    let mut tasks = adopt_authored(&mut entities);
    let craft = entities.player().unwrap().id;
    let body = entities
        .iter_all()
        .find(|e| e.entity_type == kind && id.is_none_or(|id| e.id == id))
        .unwrap();
    let (body, before) = (body.id, body.collision.state_flags_at_0x08);
    for id in [craft, body] {
        let e = entities.entity_mut(id).unwrap();
        if matches!(e.physical_body_basis_q31(), RetailRuntimeValue::Unresolved) {
            e.physical_body_basis_q31 = RetailRuntimeValue::Known(
                crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
            );
        }
    }
    if let Some(health) = health {
        entities.entity_mut(body).unwrap().collision.health_raw = RetailRuntimeValue::Known(health);
    }
    let mut hull = player_hull(&session, &entities);
    let pair = in_live_order(&entities, craft, body);
    overlap(&mut entities, &session, pair);
    let from = actor(&entities, craft).unwrap().position_raw();
    let at = actor(&entities, body).unwrap().position_raw();
    let toward = std::array::from_fn::<i32, 3, _>(|a| i32::from(at[a]) - i32::from(from[a]));
    let length = toward.iter().map(|v| v * v).sum::<i32>().max(1).isqrt();
    entities
        .entity_mut(craft)
        .unwrap()
        .set_motion_raw(from, toward.map(|v| (v * 8_000 / length) as i16));
    let outcome = resolve_native_captor_active_contacts_with_playing(
        &mut Intro2ContactFrame {
            entities: &mut entities,
            resources: &mut session.cache,
            world_fx: &mut fx,
            static_damage: &mut StaticDamageScheduler::new(),
            notifications: &mut GameplayNotifications::new(),
            retail_tick: 4794,
            actor_tasks: &mut tasks,
        },
        pair[0],
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: Some(&crate::player::PlayerCraft::new()),
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    assert!(
        matches!(outcome, NativeCaptorPairOutcome::Resolved { .. })
            && outcome.general_stop_lines().is_empty(),
        "level {level} type {kind}: {outcome:?}"
    );
    (entities, tasks, body, before)
}

#[v2k_test_support::retail_test]
fn a_crafts_ram_takes_a_class0_bodys_own_death() {
    for (level, kind) in [(40, 50), (40, 118), (13, 54), (17, 72)] {
        let (entities, tasks, body, _) = craft_ram(level, kind, None, Some(1));
        let dead = actor(&entities, body).unwrap();
        assert_eq!(
            dead.collision.health_raw,
            RetailRuntimeValue::Known(0),
            "type {kind}"
        );
        match kind {
            50 => assert!(tasks.holds_main_base_type54_sea_level(&entities, body)),
            118 => assert!(matches!(
                dead.actor_task_state(ActorTaskSlot::Primary),
                Some(ActorTaskRuntime::Geyser(_))
            )),
            _ => assert_eq!(
                dead.collision.state_flags_at_0x08.masked(DYING_STATE_BIT),
                RetailRuntimeValue::Known(DYING_STATE_BIT),
                "type {kind}"
            ),
        }
    }
    // Type85's collision multiplier is 0: no ram hurts it.
    let (entities, _, body, _) = craft_ram(43, 85, None, Some(1));
    assert_eq!(
        actor(&entities, body).unwrap().collision.health_raw,
        RetailRuntimeValue::Known(1)
    );
}

/// A hurt open Hive dies to the craft's ram; 425F60 takes the dying model
/// within state bit 0x2000, so World 25's second Hive, on slot 0, dies too.
#[v2k_test_support::retail_test]
fn a_crafts_ram_kills_an_open_hive_of_either_model_slot() {
    for (level, id, doors) in [(13, None, 0x2000), (25, Some(88), 0)] {
        let (entities, _, hive, before) = craft_ram(level, 67, id, Some(1000));
        assert_eq!(
            before.masked(0x6000),
            RetailRuntimeValue::Known(doors),
            "level {level}"
        );
        let dead = actor(&entities, hive).unwrap();
        assert!(matches!(dead.collision.health_raw, RetailRuntimeValue::Known(h) if h <= 0));
        assert_eq!(
            dead.collision.state_flags_at_0x08.masked(0x6000),
            RetailRuntimeValue::Known(doors | DYING_STATE_BIT)
        );
    }
}

/// A radial that kills a Type26 or a class0-allocated 50, 54, 72 or 118 runs
/// its death.
#[v2k_test_support::retail_test]
fn a_lethal_radial_runs_the_class0_and_type26_deaths() {
    for (level, kind) in [(15, 26), (40, 50), (13, 54), (17, 72), (40, 118)] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(level);
        let mut tasks = adopt_authored(&mut entities);
        let body = entities.iter_all().find(|e| e.entity_type == kind).unwrap();
        let (body, at) = (body.id, body.position_raw());
        entities.entity_mut(body).unwrap().collision.health_raw = RetailRuntimeValue::Known(1);
        let mut hull = player_hull(&session, &entities);
        let report = crate::hive_death::apply_hive_death_burst_and_radial(
            crate::hive_death::HiveDeathBlastFrame {
                entities: &mut entities,
                cache: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut StaticDamageScheduler::new(),
                player_hull: &mut hull,
                extra_lives: RetailRuntimeValue::Known(3),
                actor_tasks: &mut tasks,
                notifications: &mut GameplayNotifications::new(),
                retail_tick: 4794,
                active_terminal_calls: Vec::new(),
            },
            crate::hive_death::HiveDeathBlast {
                target_id: u32::MAX,
                position_raw: at,
                model_after: 343,
            },
        );
        assert!(
            report.dynamic.blocked.is_none(),
            "type {kind}: {:?}",
            report.dynamic.blocked
        );
        assert_eq!(
            actor(&entities, body).unwrap().collision.health_raw,
            RetailRuntimeValue::Known(0),
            "type {kind}"
        );
    }
}

/// 40C800 against a Hive, the turrets, a Power-Up and both boulders, each
/// driven into the ball: the ball dies to the collision (health 1), a turret
/// the hit killed takes the same visit's damage, and nothing stops.
#[v2k_test_support::retail_test]
fn the_defender_ball_meets_hives_turrets_power_ups_and_boulders() {
    for (level, kind) in [
        (13, 67),
        (14, 104),
        (15, 115),
        (18, 113),
        (13, 61),
        (27, 27),
        (31, 3),
    ] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(level);
        let mut tasks = adopt_authored(&mut entities);
        let ball = birth_ball(&session, &mut entities, &mut fx, &mut tasks);
        let other = entities
            .iter_all()
            .find(|e| e.entity_type == kind)
            .unwrap()
            .id;
        let mut hull = player_hull(&session, &entities);
        let pair = in_live_order(&entities, ball, other);
        overlap(&mut entities, &session, pair);
        let from = actor(&entities, other).unwrap().position_raw();
        let at = actor(&entities, ball).unwrap().position_raw();
        let toward = std::array::from_fn::<i32, 3, _>(|a| i32::from(at[a]) - i32::from(from[a]));
        let length = toward.iter().map(|v| v * v).sum::<i32>().max(1).isqrt();
        entities
            .entity_mut(other)
            .unwrap()
            .set_motion_raw(from, toward.map(|v| (v * 8_000 / length) as i16));
        let outcome = walk_playing(
            &mut session,
            &mut entities,
            &mut fx,
            &mut tasks,
            &mut hull,
            pair[0],
        );
        assert!(
            matches!(outcome, NativeCaptorPairOutcome::Resolved { .. })
                && outcome.general_stop_lines().is_empty(),
            "type {kind}: {outcome:?}"
        );
    }
}

/// 259F0 reads a capability-0x2000 body's words only, so a Rolling Boulder
/// takes the Hive's impact (1CE10) like any other body.
#[v2k_test_support::retail_test]
fn the_hive_takes_a_rolling_boulders_impact() {
    for level in [27, 31] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(level);
        let mut tasks = adopt_authored(&mut entities);
        let [hive, boulder] = [67, 27].map(|kind| {
            entities
                .iter_all()
                .find(|e| e.entity_type == kind)
                .unwrap()
                .id
        });
        let mut hull = player_hull(&session, &entities);
        let pair = in_live_order(&entities, hive, boulder);
        overlap(&mut entities, &session, pair);
        let outcome = walk_playing(
            &mut session,
            &mut entities,
            &mut fx,
            &mut tasks,
            &mut hull,
            pair[0],
        );
        assert!(visit_of(&outcome, pair).stages.iter().any(|stage| matches!(
            stage,
            NativeCaptorPairStage::Behavior { owner, result: NativeCaptorPairBehaviorResult::Null, .. }
                if *owner == hive
        )));
    }
}

/// 40CF00, both Mobbing styles' +18, hits only a capability-bit0 body: a
/// Type29 against any other body takes the general visit.
#[v2k_test_support::retail_test]
fn mobbing_type29_meets_a_non_player_with_a_null_callback() {
    let (_, ids, visit) = general_pair(24, [29, 86], 0);
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior { owner, result: NativeCaptorPairBehaviorResult::Null, .. }
            if *owner == ids[0]
    )));
}

/// 40D210's class67 Primary keeps 01020's null +18; the Queen lends her
/// class0 host owner to the visit.
#[v2k_test_support::retail_test]
fn the_queen_takes_the_general_visit() {
    general_pair(47, [110, 33], 0);
}

/// A flower turret waiting in class0 (4C7468, null pair slot) takes 14D30's
/// collision damage like a living class29 one.
#[v2k_test_support::retail_test]
fn a_waiting_flower_turret_takes_pair_collision_damage() {
    let (entities, ids, visit) = general_pair(39, [115, 80], 6000);
    assert_eq!(
        crate::native_actor_capture::pair::style_address(actor(&entities, ids[0]).unwrap()),
        Ok(0x004c_7468)
    );
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Physical { capped_damage_raw } if *capped_damage_raw != 0
    )));
}

/// Type71 shares the Type47 owner: after a contact hook writes a Type71's
/// task state, its owner takes the new graph and lends it to the next pair.
#[v2k_test_support::retail_test]
fn a_type71_lends_its_owner_again_after_a_contact_write() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(28);
    let mut tasks = adopt_authored(&mut entities);
    let ids = entities
        .iter_all()
        .filter(|e| e.entity_type == 71)
        .map(|e| e.id)
        .collect::<Vec<_>>();
    let mut applied = false;
    // Each pair repeats a Type71 the previous visit's 02DA0 may have written.
    for [a, b] in [[0, 1], [1, 2], [2, 0]] {
        let pair = in_live_order(&entities, ids[a], ids[b]);
        overlap(&mut entities, &session, pair);
        let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
        let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
            panic!("{outcome:?}");
        };
        let visit = visits
            .iter()
            .find(|visit| visit.candidate_id == pair[1])
            .expect("the touching Type71 is visited");
        assert_eq!(visit.general_types, Some([71, 71]), "{visit:?}");
        assert!(
            matches!(
                visit.stages.last(),
                Some(NativeCaptorPairStage::Physical { .. })
            ),
            "{visit:?}"
        );
        applied |= visit.stages.iter().any(|stage| {
            matches!(
                stage,
                NativeCaptorPairStage::Component {
                    result: NativeCaptorPairComponentResult::Applied { .. },
                    ..
                }
            )
        });
    }
    assert!(applied, "a contact hook wrote a Type71's task state");
}

/// A native body's player pair, which the player adapter does not visit (its
/// pair identity is not closed: a world 22 fish), takes this walk in live
/// order: 447D70's feedback, the body's behaviour and A900, then 12760 and
/// the damage with the player's hull.
#[v2k_test_support::retail_test]
fn a_native_fish_touching_the_player_takes_the_walk() {
    use crate::player_hull::{HullDamageProfile, PlayerHull};
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(22);
    let mut tasks = adopt_authored(&mut entities);
    let fish = entities
        .iter_all()
        .find(|e| e.entity_type == 25 && e.shared_fish_runtime.is_some())
        .expect("world 22 authors a native Type25")
        .id;
    let player = entities.player().unwrap().id;
    assert!(crate::player_active_contact::player_pair_left_to_walk(
        &entities,
        actor(&entities, fish).unwrap()
    ));
    let pair = in_live_order(&entities, player, fish);
    entities.entity_mut(player).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
        crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
    );
    overlap(&mut entities, &session, pair);
    let mut hull = PlayerHull::new(HullDamageProfile::from_type_record(
        session.cache.global_entity_type(46).unwrap(),
    ));
    hull.readback_entity_damage_state(&entities.player().unwrap().collision);
    let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
    let outcome = resolve_native_captor_active_contacts_with_playing(
        &mut Intro2ContactFrame {
            entities: &mut entities,
            resources: &mut session.cache,
            world_fx: &mut fx,
            static_damage: &mut StaticDamageScheduler::new(),
            notifications: &mut GameplayNotifications::new(),
            retail_tick: 4794,
            actor_tasks: &mut tasks,
        },
        pair[0],
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: None,
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("{outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the player pair is visited");
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior { owner, result: NativeCaptorPairBehaviorResult::Null, .. }
            if *owner == player
    )));
    assert!(
        matches!(
            visit.stages.last(),
            Some(NativeCaptorPairStage::Physical { .. })
        ),
        "{visit:?}"
    );
    assert_ne!(
        pair.map(|id| actor(&entities, id).unwrap().position_raw()),
        before,
        "12760 separates the pair"
    );
}

/// The walk in Playing, the craft's hull lent as production lends it.
fn walk_playing(
    session: &mut crate::session::GameSession,
    entities: &mut EntityManager,
    fx: &mut WorldFx,
    tasks: &mut SpecializedActorTaskScheduler,
    hull: &mut crate::player_hull::PlayerHull,
    subject: u32,
) -> NativeCaptorPairOutcome {
    resolve_native_captor_active_contacts_with_playing(
        &mut Intro2ContactFrame {
            entities,
            resources: &mut session.cache,
            world_fx: fx,
            static_damage: &mut StaticDamageScheduler::new(),
            notifications: &mut GameplayNotifications::new(),
            retail_tick: 4794,
            actor_tasks: tasks,
        },
        subject,
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: None,
            hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    )
}

fn player_hull(
    session: &crate::session::GameSession,
    entities: &EntityManager,
) -> crate::player_hull::PlayerHull {
    let mut hull = crate::player_hull::PlayerHull::new(
        crate::player_hull::HullDamageProfile::from_type_record(
            session.cache.global_entity_type(46).unwrap(),
        ),
    );
    hull.readback_entity_damage_state(&entities.player().unwrap().collision);
    hull
}

/// The visit of `pair` (in live order) in a resolved walk, with no stop.
fn visit_of(outcome: &NativeCaptorPairOutcome, pair: [u32; 2]) -> NativeCaptorPairVisit {
    assert!(
        outcome.general_stop_lines().is_empty(),
        "{:?}",
        outcome.general_stop_lines()
    );
    let NativeCaptorPairOutcome::Resolved { visits } = outcome else {
        panic!("{outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching pair is visited")
        .clone();
    assert!(
        matches!(
            visit.stages.last(),
            Some(NativeCaptorPairStage::Physical { .. })
        ),
        "{visit:?}"
    );
    visit
}

/// World 27's first Type27 against its first Type127, the Type127 driven
/// into the boulder: the walk's visit from the earlier body.
fn boulder_pair(
    style: crate::rolling_boulder::RollingBoulderStyle,
) -> (
    EntityManager,
    SpecializedActorTaskScheduler,
    u32,
    NativeCaptorPairVisit,
) {
    use crate::rolling_boulder::{switch_style, RollingBoulderOwner};
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(27);
    let mut tasks = adopt_authored(&mut entities);
    let first = |kind| {
        entities
            .iter_all()
            .find(|e| e.entity_type == kind)
            .unwrap()
            .id
    };
    let (boulder, ant) = (first(27), first(127));
    let body = entities.entity_mut(boulder).unwrap();
    body.collision
        .state_flags_at_0x08
        .overwrite(0x0202_8000, 0x0202_8000);
    body.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
    switch_style(body, style).unwrap();
    tasks.register_rolling_boulder(RollingBoulderOwner::adopt(&entities, boulder).unwrap());
    let pair = in_live_order(&entities, boulder, ant);
    overlap(&mut entities, &session, pair);
    let from = actor(&entities, boulder).unwrap().position_raw();
    let at = actor(&entities, ant).unwrap().position_raw();
    let toward =
        std::array::from_fn::<i32, 3, _>(|axis| i32::from(from[axis]) - i32::from(at[axis]));
    let length = toward.iter().map(|v| v * v).sum::<i32>().max(1).isqrt();
    entities
        .entity_mut(ant)
        .unwrap()
        .set_motion_raw(at, toward.map(|v| (v * 2000 / length) as i16));
    let mut hull = player_hull(&session, &entities);
    let outcome = walk_playing(
        &mut session,
        &mut entities,
        &mut fx,
        &mut tasks,
        &mut hull,
        pair[0],
    );
    let visit = visit_of(&outcome, pair);
    assert!(visit
        .general_types
        .is_some_and(|types| types.contains(&27) && types.contains(&127)));
    (entities, tasks, boulder, visit)
}

/// A rolling boulder's style keeps a null `+18`; its owner takes 12760's
/// push and the collision damage, as in the player's pair.
#[v2k_test_support::retail_test]
fn a_type127_pushes_a_rolling_boulder() {
    use crate::rolling_boulder::{current_style, RollingBoulderOwner, RollingBoulderStyle};
    let (entities, _, boulder, visit) = boulder_pair(RollingBoulderStyle::Rolling);
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Physical { capped_damage_raw } if *capped_damage_raw != 0
    )));
    assert_ne!(actor(&entities, boulder).unwrap().velocity_raw(), [0; 3]);
    assert_eq!(
        current_style(actor(&entities, boulder).unwrap()),
        Ok(RollingBoulderStyle::Rolling)
    );
    assert!(RollingBoulderOwner::adopt(&entities, boulder).is_ok());
}

/// A resting boulder's `+18`, 40C730, reinstalls rolling style0 through
/// C6B0 before the A900 chains and the response, and returns null; the
/// boulder's owner is the rolling one afterwards.
#[v2k_test_support::retail_test]
fn a_type127_wakes_a_resting_boulder() {
    use crate::rolling_boulder::{current_style, RollingBoulderOwner, RollingBoulderStyle};
    let (entities, mut tasks, boulder, visit) = boulder_pair(RollingBoulderStyle::Resting);
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior {
            owner,
            style: 0x004c_78e8,
            result: NativeCaptorPairBehaviorResult::Null,
        } if *owner == boulder
    )));
    assert_eq!(
        current_style(actor(&entities, boulder).unwrap()),
        Ok(RollingBoulderStyle::Rolling)
    );
    let owner = RollingBoulderOwner::adopt(&entities, boulder).unwrap();
    assert_eq!(owner.style(), RollingBoulderStyle::Rolling);
    assert!(tasks.prepare_native_actor_mutation(&entities, boulder));
}

/// 11AD0 has no dying test: the craft's wreck (Dying bounce, whose `+18` is
/// 447D70 too) pairs with a native Type7, which the adapter visits for the
/// living craft. 447D70 returns null for a 0xC00 body, the wreck's BB8 task
/// has a null hook, and the response and damage run with the dying hull.
#[v2k_test_support::retail_test]
fn the_crafts_wreck_pairs_with_a_type7() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(22);
    let mut tasks = adopt_authored(&mut entities);
    let player = entities.player().unwrap().id;
    let worker = entities
        .iter_all()
        .find(|e| e.entity_type == 7 && requires_body_custody(e))
        .expect("world 22 authors a native Type7")
        .id;
    assert!(crate::player_active_contact::player_adapter_visits(
        &entities,
        actor(&entities, worker).unwrap()
    ));
    entities.entity_mut(player).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
        crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
    );
    let mut hull = player_hull(&session, &entities);
    hull.health_raw = 0;
    hull.dying = true;
    entities.sync_player_hull_collision_state(&hull);
    entities
        .begin_player_dying(crate::entity::PlayerCheckedDamageFrame {
            tasks: &mut Default::default(),
            hull: &mut hull,
            resources: &session.cache,
            world_fx: &mut fx,
            retail_tick: 4794,
            notifications: &mut GameplayNotifications::new(),
            extra_lives: 3,
        })
        .unwrap();
    let pair = in_live_order(&entities, player, worker);
    overlap(&mut entities, &session, pair);
    let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
    let outcome = walk_playing(
        &mut session,
        &mut entities,
        &mut fx,
        &mut tasks,
        &mut hull,
        pair[0],
    );
    let visit = visit_of(&outcome, pair);
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior {
            owner,
            style: 0x004c_daa8,
            result: NativeCaptorPairBehaviorResult::Null,
        } if *owner == player
    )));
    assert_ne!(
        pair.map(|id| actor(&entities, id).unwrap().position_raw()),
        before,
        "12760 separates the pair"
    );
    assert!(hull.dying);
}

/// The host's own meteor against the guest's craft: the copy's collision damage
/// goes to its owner, so a guest takes meteor damage.
#[v2k_test_support::retail_test]
fn a_local_meteor_hurts_a_peers_craft_through_its_owner() {
    use crate::native_entity_weapons::{EntityWeaponConstructionRequest, EntityWeaponKind};
    let mut fx = WorldFx::new();
    let (mut session, mut entities) = crate::entity::network_body::tests::client_arena(29, &mut fx);
    let mut tasks = SpecializedActorTaskScheduler::default();
    let owner = entities
        .construct_entity_weapon(
            EntityWeaponConstructionRequest {
                kind: EntityWeaponKind::Meteor,
                source_actor_id: 0,
                position_raw: [0x5000, 0x600, 0x5000],
                velocity_raw: [0; 3],
                rotation_raw: [0; 3],
            },
            &session.cache,
            &mut fx,
            4794,
        )
        .unwrap();
    let meteor = owner.actor.entity_id;
    tasks.register_native_weapon(&entities, owner).unwrap();
    let copy = peer_body(&session, &mut entities, &mut fx, 51);
    let pair = in_live_order(&entities, meteor, copy);
    overlap(&mut entities, &session, pair);
    // A falling meteor: 14D30's damage comes from the closing speed alone.
    let at = actor(&entities, meteor).unwrap().position_raw();
    entities
        .entity_mut(meteor)
        .unwrap()
        .set_motion_raw(at, [3000, -3000, 3000]);
    let mut hull = player_hull(&session, &entities);
    fx.set_network_sends(true);
    let outcome = walk_playing(
        &mut session,
        &mut entities,
        &mut fx,
        &mut tasks,
        &mut hull,
        pair[0],
    );
    visit_of(&outcome, pair);
    let sends = fx.take_network_sends();
    assert!(
        sends.iter().any(|send| matches!(
            send,
            crate::world_fx::NetworkSend::Damage { entity_id, attacker_type: 34, .. }
                if *entity_id == copy
        )),
        "{outcome:?} {sends:?}"
    );
}

/// `425AF0` against a peer's craft: the pickup fails `443AF0` there, so the
/// host's power-up stays, nothing is sent and neither body moves; a peer's
/// meteor is no player and gets the same.
#[v2k_test_support::retail_test]
fn a_peers_body_cannot_take_this_machines_power_up() {
    for kind in [51, 34] {
        let mut fx = WorldFx::new();
        let (mut session, mut entities) =
            crate::entity::network_body::tests::client_arena(29, &mut fx);
        let mut tasks = SpecializedActorTaskScheduler::default();
        let copy = peer_body(&session, &mut entities, &mut fx, kind);
        let power_up = entities
            .append_network_power_up(
                [0x5000, 0x600, 0x5000],
                0x0C + 100 * 0x100,
                session.cache.terrain().unwrap(),
                4794,
                &mut fx,
            )
            .unwrap();
        let mut hull = player_hull(&session, &entities);
        let pair = in_live_order(&entities, power_up, copy);
        overlap(&mut entities, &session, pair);
        let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
        fx.set_network_sends(true);
        let outcome = walk_playing(
            &mut session,
            &mut entities,
            &mut fx,
            &mut tasks,
            &mut hull,
            pair[0],
        );
        assert!(
            outcome.general_stop_lines().is_empty(),
            "{kind}: {outcome:?}"
        );
        let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
            panic!("{kind}: {outcome:?}");
        };
        assert!(
            visits
                .iter()
                .any(|visit| visit.candidate_id == pair[1] && visit.physical_suppressed),
            "{kind}: {outcome:?}"
        );
        assert_eq!(
            pair.map(|id| actor(&entities, id).unwrap().position_raw()),
            before,
            "{kind}"
        );
        assert!(fx.take_network_sends().is_empty(), "{kind}");
    }
}

/// N43: this machine's craft against a peer's Power-Up copy. 11AD0 visits the
/// pair as a local one (425AF0 has no remote test): the walk pauses for the
/// pickup, and the resumed pair runs the pickup's A300 (no response) and both
/// A900s.
#[v2k_test_support::retail_test]
fn a_peers_power_up_pair_runs_its_chain_after_the_pickup() {
    let mut fx = WorldFx::new();
    let (mut session, mut entities) = crate::entity::network_body::tests::client_arena(29, &mut fx);
    let mut tasks = SpecializedActorTaskScheduler::default();
    let player = entities.player().unwrap().id;
    let copy = peer_body(&session, &mut entities, &mut fx, 61);
    assert!(actor(&entities, copy).unwrap().is_network_remote());
    entities.entity_mut(player).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
        crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
    );
    let mut hull = player_hull(&session, &entities);
    let pair = in_live_order(&entities, player, copy);
    overlap(&mut entities, &session, pair);
    let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
    let player_craft = crate::player::PlayerCraft::new();
    let mut static_damage = StaticDamageScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut frame = Intro2ContactFrame {
        entities: &mut entities,
        resources: &mut session.cache,
        world_fx: &mut fx,
        static_damage: &mut static_damage,
        notifications: &mut notifications,
        retail_tick: 4794,
        actor_tasks: &mut tasks,
    };
    let outcome = resolve_native_captor_active_contacts_with_playing(
        &mut frame,
        pair[0],
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: Some(&player_craft),
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    assert!(
        matches!(outcome, NativeCaptorPairOutcome::Resolved { .. }),
        "{outcome:?}"
    );
    let pending = frame
        .actor_tasks
        .pending_power_up_pickup
        .take()
        .expect("the walk stops at the pickup");
    assert_eq!(pending.power_up, copy);
    let outcome = resume_after_power_up_pickup(
        &mut frame,
        pending,
        true,
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: Some(&player_craft),
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("{outcome:?}")
    };
    let visit = visits.iter().find(|v| v.candidate_id == pair[1]).unwrap();
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior {
            owner,
            result: NativeCaptorPairBehaviorResult::PowerUpPickupA300,
            ..
        } if *owner == copy
    )));
    assert!(visit
        .stages
        .contains(&NativeCaptorPairStage::DispatchPowerUpPickup));
    for owner in pair {
        for slot in ActorTaskSlot::IN_RETAIL_TICK_ORDER {
            assert!(
                visit.stages.iter().any(|stage| matches!(
                    stage,
                    NativeCaptorPairStage::Component { owner: o, slot: s, .. } if *o == owner && *s == slot
                )),
                "{visit:?}"
            );
        }
    }
    assert!(
        visit.physical_suppressed
            && !visit
                .stages
                .iter()
                .any(|stage| matches!(stage, NativeCaptorPairStage::Physical { .. })),
        "{visit:?}"
    );
    assert_eq!(
        pair.map(|id| actor(frame.entities, id).unwrap().position_raw()),
        before
    );
}

/// A peer's body of `kind`, built as a client builds it.
fn peer_body(
    session: &crate::session::GameSession,
    entities: &mut EntityManager,
    fx: &mut WorldFx,
    kind: u32,
) -> u32 {
    use crate::entity::network_body::{PeerBirth, PeerBirthWorld};
    let birth = entities
        .append_network_body(
            kind,
            Some([0x5000, 0x600, 0x5000]),
            Some(PeerBirthWorld {
                terrain: session.cache.terrain().unwrap(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
                resources: &session.cache,
                world_fx: fx,
                retail_tick: 4794,
            }),
        )
        .unwrap();
    let PeerBirth::Native(id) = birth else {
        panic!("{birth:?}");
    };
    // A live record names the owner's models, not the copy's type's.
    let body = entities.entity_mut(id).unwrap();
    if kind == 51 {
        body.model_slots = [body.model_slots[0], None, None, None];
    }
    id
}

/// Network play: 11AD0 visits this machine's craft against a peer's body
/// (a peer's craft, type 51, and a copied meteor, type 34): both move, the
/// craft takes no damage here and the copy's goes to its owner (kind 9).
#[v2k_test_support::retail_test]
fn the_craft_pairs_with_a_peers_body() {
    for kind in [51, 34] {
        // Arena 5 loads both types, as a client builds it.
        let mut fx = WorldFx::new();
        let (mut session, mut entities) =
            crate::entity::network_body::tests::client_arena(29, &mut fx);
        let mut tasks = SpecializedActorTaskScheduler::default();
        let player = entities.player().unwrap().id;
        let copy = peer_body(&session, &mut entities, &mut fx, kind);
        entities.entity_mut(player).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
            crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
        );
        let mut hull = player_hull(&session, &entities);
        entities.sync_player_hull_collision_state(&hull);
        let health = hull.health_raw;
        let pair = in_live_order(&entities, player, copy);
        overlap(&mut entities, &session, pair);
        // A closing speed, so 14D30 has collision damage to hand out.
        let at = actor(&entities, player).unwrap().position_raw();
        entities
            .entity_mut(player)
            .unwrap()
            .set_motion_raw(at, [3000, 0, 3000]);
        let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
        fx.set_network_sends(true);
        let outcome = walk_playing(
            &mut session,
            &mut entities,
            &mut fx,
            &mut tasks,
            &mut hull,
            pair[0],
        );
        let visit = visit_of(&outcome, pair);
        assert!(
            visit
                .stages
                .iter()
                .any(|stage| matches!(stage, NativeCaptorPairStage::Physical { .. })),
            "{kind}: {visit:?}"
        );
        assert_ne!(
            pair.map(|id| actor(&entities, id).unwrap().position_raw()),
            before,
            "{kind}"
        );
        let body = actor(&entities, copy).unwrap();
        assert_eq!(
            body.network_body().unwrap().position_raw,
            body.position_raw(),
            "{kind}: the push reaches the integrated words"
        );
        assert_eq!(hull.health_raw, health, "{kind}");
        let sends = fx.take_network_sends();
        assert!(
            sends.iter().any(|send| matches!(
                send,
                crate::world_fx::NetworkSend::Damage { entity_id, attacker_type: 46, .. }
                    if *entity_id == copy
            )),
            "{kind}: {sends:?}"
        );
    }
}

/// The Portable Radar's owner takes its pairs: a person's (world 42) and
/// the craft's (world 39).
#[v2k_test_support::retail_test]
fn the_portable_radar_takes_its_pairs() {
    let (entities, [radar, _], _) = general_pair(42, [83, 116], 2000);
    assert!(crate::portable_radar::allocation_authenticates(
        actor(&entities, radar).unwrap()
    ));

    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(39);
    let mut tasks = adopt_authored(&mut entities);
    let player = entities.player().unwrap().id;
    let radar = entities
        .iter_all()
        .find(|e| e.entity_type == 83)
        .unwrap()
        .id;
    entities.entity_mut(player).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
        crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
    );
    let mut hull = player_hull(&session, &entities);
    entities.sync_player_hull_collision_state(&hull);
    let pair = in_live_order(&entities, player, radar);
    overlap(&mut entities, &session, pair);
    let before = pair.map(|id| actor(&entities, id).unwrap().position_raw());
    let outcome = walk_playing(
        &mut session,
        &mut entities,
        &mut fx,
        &mut tasks,
        &mut hull,
        pair[0],
    );
    visit_of(&outcome, pair);
    // The radar is collision-fixed: 12760 pushes the craft alone.
    for (id, from) in pair.into_iter().zip(before) {
        assert_eq!(
            actor(&entities, id).unwrap().position_raw() != from,
            id == player
        );
    }
}

/// A Type73 that died quietly keeps its place with no task until 14990.
#[v2k_test_support::retail_test]
fn a_quiet_corpse_takes_the_general_visit() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(18);
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.adopt_type31_family(&entities);
    let ids = entities
        .iter_all()
        .filter(|e| e.entity_type == 73)
        .map(|e| e.id)
        .collect::<Vec<_>>();
    let pair = in_live_order(&entities, ids[0], ids[1]);
    overlap(&mut entities, &session, pair);
    crate::native_type31::death::begin_quiet_standard_death(
        &mut entities,
        pair[1],
        crate::native_type31::Type31Row::from_entity_type(73).unwrap(),
    )
    .unwrap();
    let outcome = walk(&mut session, &mut entities, &mut fx, &mut tasks, pair[0]);
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("general visit resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == pair[1])
        .expect("the touching corpse is visited");
    assert!(
        matches!(
            visit.stages.last(),
            Some(NativeCaptorPairStage::Physical { .. })
        ),
        "{visit:?}"
    );
    assert!(outcome.general_stop_lines().is_empty());
}

/// D21: the walk stops at the craft's pair with a Power-Up, at the pair's
/// place, and hands the pickup to the player's code; the resumed pair runs
/// the pickup's A300 (no response), then the A900s, before the subject's
/// later pairs, the order of the retail lab's world 19 run.
#[v2k_test_support::retail_test]
fn the_walk_pauses_at_a_power_up_pair_for_its_pickup() {
    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(19);
    let mut tasks = adopt_authored(&mut entities);
    let craft = entities.player().unwrap().id;
    let power_up = entities
        .iter_all()
        .find(|e| e.entity_type == 61)
        .unwrap()
        .id;
    for id in [craft, power_up] {
        let e = entities.entity_mut(id).unwrap();
        if matches!(e.physical_body_basis_q31(), RetailRuntimeValue::Unresolved) {
            e.physical_body_basis_q31 = RetailRuntimeValue::Known(
                crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
            );
        }
    }
    let mut hull = player_hull(&session, &entities);
    let pair = in_live_order(&entities, craft, power_up);
    overlap(&mut entities, &session, pair);
    let player_craft = crate::player::PlayerCraft::new();
    let mut static_damage = StaticDamageScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut frame = Intro2ContactFrame {
        entities: &mut entities,
        resources: &mut session.cache,
        world_fx: &mut fx,
        static_damage: &mut static_damage,
        notifications: &mut notifications,
        retail_tick: 4794,
        actor_tasks: &mut tasks,
    };
    let outcome = resolve_native_captor_active_contacts_with_playing(
        &mut frame,
        pair[0],
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: Some(&player_craft),
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("{outcome:?}")
    };
    let pending = frame
        .actor_tasks
        .pending_power_up_pickup
        .take()
        .expect("the walk stops at the pickup");
    assert_eq!((pending.subject, pending.power_up), (pair[0], power_up));
    let paused = visits.last().unwrap();
    assert_eq!(paused.candidate_id, pair[1]);
    assert!(
        !paused.stages.iter().any(|stage| matches!(
            stage,
            NativeCaptorPairStage::Component { .. } | NativeCaptorPairStage::DispatchPowerUpPickup
        )),
        "{paused:?}"
    );
    let outcome = resume_after_power_up_pickup(
        &mut frame,
        pending,
        true,
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: Some(&player_craft),
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("{outcome:?}")
    };
    let visit = visits.iter().find(|v| v.candidate_id == pair[1]).unwrap();
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior {
            owner,
            result: NativeCaptorPairBehaviorResult::PowerUpPickupA300,
            ..
        } if *owner == power_up
    )));
    assert!(visit
        .stages
        .contains(&NativeCaptorPairStage::DispatchPowerUpPickup));
    assert!(
        visit.physical_suppressed
            && !visit
                .stages
                .iter()
                .any(|stage| matches!(stage, NativeCaptorPairStage::Physical { .. })),
        "{visit:?}"
    );
    assert!(frame.actor_tasks.pending_power_up_pickup.is_none());
}
