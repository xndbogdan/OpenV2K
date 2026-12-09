//! Ordinary Type28 rows on the shared ground host.

use super::*;
use crate::{
    gameplay_notifications::{GameplayNotificationPhase, GameplayNotifications},
    intro2_contacts::Intro2ContactFrame,
    session::GameSession,
    specialized_actor_task_production::{
        SpecializedActorTaskProductionFrame, SpecializedActorTaskProductionOutcome,
        SpecializedActorTaskScheduler, SpecializedActorTaskWorld,
    },
    static_damage::StaticDamageScheduler,
    world_fx::WorldFx,
};

/// Every authored world and its Type28 count (11 rows).
const WORLDS: [(u32, usize); 5] = [(21, 1), (22, 1), (23, 2), (30, 5), (36, 2)];

pub(crate) fn fixture(level: u32) -> (GameSession, EntityManager, WorldFx) {
    crate::native_type122::construction_tests::native_fixture_with_player(level)
}

pub(crate) fn ids(manager: &EntityManager) -> Vec<u32> {
    manager
        .iter_all()
        .filter(|entity| entity.entity_type == ENTITY_TYPE)
        .map(|entity| entity.id)
        .collect()
}

pub(crate) fn entity(manager: &EntityManager, id: u32) -> &Entity {
    manager.iter_all().find(|entity| entity.id == id).unwrap()
}

pub(crate) fn class(manager: &EntityManager, id: u32) -> u8 {
    let RetailRuntimeValue::Known(Some(context)) = entity(manager, id).current_behavior_context
    else {
        panic!("context");
    };
    context
        .active_style()
        .audited()
        .map_or(0, |style| style.class_id)
}

pub(crate) fn style(manager: &EntityManager, id: u32) -> u32 {
    let RetailRuntimeValue::Known(Some(context)) = entity(manager, id).current_behavior_context
    else {
        panic!("context");
    };
    context.active_style().style_address()
}

pub(crate) fn context_target(manager: &EntityManager, id: u32) -> Option<u32> {
    let RetailRuntimeValue::Known(Some(context)) = entity(manager, id).current_behavior_context
    else {
        return None;
    };
    match context.target_handle_at_0x08() {
        RetailRuntimeValue::Known(target) => target,
        RetailRuntimeValue::Unresolved => None,
    }
}

pub(crate) fn activate(manager: &mut EntityManager, ids: &[u32]) {
    for &id in ids {
        let entity = manager.entity_mut(id).unwrap();
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(0x0202_8000, 0x0202_8000);
        entity.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
    }
}

/// Production's ordinary adoption set: every native owner `main` adopts.
pub(crate) fn adopt_world(manager: &mut EntityManager) -> SpecializedActorTaskScheduler {
    let mut tasks = SpecializedActorTaskScheduler::new();
    adopt_world_into(&mut tasks, manager);
    tasks
}

/// [`adopt_world`] after owners adopted earlier (Level 1's, in `main`).
pub(crate) fn adopt_world_into(
    tasks: &mut SpecializedActorTaskScheduler,
    manager: &mut EntityManager,
) {
    tasks.adopt_intro2_type13_search_attack(manager);
    tasks.adopt_intro2_type26(manager);
    tasks.adopt_intro2_type47_guards(manager);
    tasks.adopt_intro2_flyers(manager);
    tasks.adopt_intro2_type53(manager);
    tasks.adopt_type122(manager);
    tasks.adopt_type18(manager);
    tasks.adopt_type28(manager);
    tasks.adopt_type76_family(manager);
    tasks.adopt_type30(manager);
    tasks.adopt_rolling_boulders(manager);
    tasks.adopt_type40(manager);
    tasks.adopt_type56(manager);
    tasks.adopt_type43(manager);
    tasks.adopt_type38_family(manager);
    tasks.adopt_type12_family(manager);
    tasks.adopt_type31_family(manager);
    tasks.adopt_shared_fish(manager);
    tasks.adopt_cleansing_vehicle(manager);
    tasks.adopt_intro2_type16(manager);
    tasks.adopt_intro2_type58(manager);
    tasks.adopt_intro2_type94(manager);
    tasks.adopt_intro2_type66(manager);
    tasks.adopt_class0_actors(manager);
    tasks.adopt_portable_radars(manager);
    tasks.adopt_main_base(manager);
    tasks.adopt_intro2_type10(manager);
    tasks.adopt_intro2_type57(manager);
    tasks.adopt_intro2_gun_turret(manager);
    tasks.adopt_intro2_type17(manager);
    tasks.adopt_intro2_type8(manager);
    tasks.adopt_intro2_type9(manager);
    tasks.adopt_native_type123(manager);
    tasks.adopt_native_type86(manager);
    tasks.adopt_intro2_meteors(manager);
}

/// 11AD0's pair walk over every subject in live order, as Playing runs it:
/// a pair is visited from whichever body comes first.
#[allow(clippy::too_many_arguments)]
fn walk_pairs(
    manager: &mut EntityManager,
    session: &mut GameSession,
    fx: &mut WorldFx,
    static_damage: &mut StaticDamageScheduler,
    notifications: &mut GameplayNotifications,
    tasks: &mut SpecializedActorTaskScheduler,
    t: u32,
) {
    let live: Vec<u32> = manager.retail_live_order_ids().collect();
    for id in live {
        if !manager
            .iter_all()
            .any(|entity| entity.id == id && entity.active)
        {
            continue;
        }
        let pairs = crate::native_actor_capture::pair::resolve_native_captor_active_contacts(
            &mut Intro2ContactFrame {
                entities: manager,
                resources: &mut session.cache,
                world_fx: fx,
                static_damage,
                notifications,
                retail_tick: t,
                actor_tasks: tasks,
            },
            id,
            crate::native_actor_capture::pair::CaptureFeedbackPolicy::Gameplay,
        );
        if let crate::native_actor_capture::pair::NativeCaptorPairOutcome::Blocked {
            reason, ..
        } = &pairs
        {
            let blocked_on_type28 = match reason {
                crate::native_actor_capture::pair::NativeCaptorPairBlock::UnresolvedBehavior {
                    entity_type,
                    ..
                } => *entity_type == ENTITY_TYPE,
                _ => true,
            };
            let subject = manager.iter_all().find(|entity| entity.id == id).unwrap();
            assert!(
                !blocked_on_type28,
                "tick{t} subject{id} type{} attached {:?} relation {:?}: {pairs:?}",
                subject.entity_type,
                subject.attached_to,
                subject.native_capture_relation.is_some()
            );
        }
    }
}

#[v2k_test_support::retail_test]
fn type28_births_publish_every_authored_row() {
    let mut total = 0;
    for (level, count) in WORLDS {
        let (session, manager, _) = fixture(level);
        let ids = ids(&manager);
        assert_eq!(ids.len(), count, "world{level}");
        for &id in &ids {
            assert!(
                manager_allocation_authenticates(&manager, id),
                "world{level}"
            );
            assert!(
                matches!(class(&manager, id), 9 | 10 | 26 | 33),
                "world{level}: class{}",
                class(&manager, id)
            );
            assert!(Type28Owner::adopt(&manager, id).is_ok(), "world{level}");
            assert!(entity(&manager, id).native_type28_runtime.is_some());
        }
        let mut tasks = SpecializedActorTaskScheduler::new();
        assert_eq!(tasks.adopt_type28(&manager), count, "world{level}");
        assert!(session.cache.level_desc().is_some());
        total += count;
    }
    assert_eq!(total, 11);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn tick(
    tasks: &mut SpecializedActorTaskScheduler,
    manager: &mut EntityManager,
    session: &mut GameSession,
    fx: &mut WorldFx,
    static_damage: &mut StaticDamageScheduler,
    notifications: &mut GameplayNotifications,
    t: u32,
) -> crate::specialized_actor_task_production::SpecializedActorTaskProductionPass {
    tasks.tick(
        manager,
        SpecializedActorTaskProductionFrame {
            world: SpecializedActorTaskWorld::Cinematic,
            hive_components: None,
            notification_phase: GameplayNotificationPhase::Playing,
            resources: &mut session.cache,
            world_fx: fx,
            static_damage,
            elapsed_micros: 20_000,
            global_elapsed_micros: t * 20_000,
            retail_tick: t,
            main_base_abort_active: false,
        },
        notifications,
    )
}

/// Ten seconds of every cohort under the real scheduler and the late static
/// walk: no owner blocks and every survivor keeps a living graph.
#[v2k_test_support::retail_test]
fn type28_cohorts_run_ten_seconds_with_late_static_contact() {
    for (level, _) in WORLDS {
        let (mut session, mut manager, mut fx) = fixture(level);
        let ids = ids(&manager);
        activate(&mut manager, &ids);
        let mut tasks = SpecializedActorTaskScheduler::new();
        assert_eq!(tasks.adopt_type28(&manager), ids.len());
        let mut static_damage = StaticDamageScheduler::new();
        let mut notifications = GameplayNotifications::new();
        let mut classes = std::collections::BTreeSet::new();
        for t in 1..=500u32 {
            let pass = tick(
                &mut tasks,
                &mut manager,
                &mut session,
                &mut fx,
                &mut static_damage,
                &mut notifications,
                t,
            );
            assert!(
                pass.block.is_none(),
                "world{level} tick{t}: {:?}",
                pass.block
            );
            for outcome in &pass.outcomes {
                if let SpecializedActorTaskProductionOutcome::NativeType28(outcome) = outcome {
                    assert!(
                        !matches!(outcome, Type28Outcome::Blocked { .. }),
                        "world{level} tick{t}: {outcome:?}"
                    );
                }
            }
            for &id in &ids {
                let outcome = contact::resolve_type28_static_contact(
                    &mut Intro2ContactFrame {
                        entities: &mut manager,
                        resources: &mut session.cache,
                        world_fx: &mut fx,
                        static_damage: &mut static_damage,
                        notifications: &mut notifications,
                        retail_tick: t,
                        actor_tasks: &mut tasks,
                    },
                    id,
                );
                assert!(
                    !matches!(outcome, contact::Type28ContactOutcome::Blocked { .. }),
                    "world{level} tick{t} id{id}: {outcome:?}"
                );
                classes.insert(class(&manager, id));
            }
        }
        assert!(classes
            .iter()
            .all(|class| matches!(class, 4 | 7 | 9 | 26 | 33)));
    }
}

pub(crate) fn lethal_hit(id: u32) -> crate::world_fx::ParticleEntityImpact {
    crate::world_fx::ParticleEntityImpact {
        no_packet: false,
        source_particle_class: 16,
        impact_position_argument_va: 0,
        target_entity_id: id,
        position_world: [0.0; 3],
        velocity_raw: [0, 0, 8192],
        damage: Some(crate::world_fx::BallisticDamageRequest {
            packet: crate::damage::DamagePacket {
                channels: [1, 0],
                amounts_raw: [1_000_000, 0],
            },
            source_entity_type_at_birth: Some(34),
            source_owner_id: Some(35),
        }),
    }
}

/// A lethal primary hit takes alternate class12 through Type122's captor
/// death: the Class12 owner replaces the living one.
#[v2k_test_support::retail_test]
fn a_lethal_hit_runs_class12() {
    use crate::shared_actor_impact::{
        apply_shared_actor_particle_hit, SharedActorImpactFrame, SharedActorImpactOutcome,
    };
    for (level, _) in WORLDS {
        let (mut session, mut manager, mut fx) = fixture(level);
        let id = ids(&manager)[0];
        let mut tasks = SpecializedActorTaskScheduler::new();
        assert!(tasks.adopt_type28(&manager) > 0);
        let mut notifications = GameplayNotifications::new();
        let outcome = apply_shared_actor_particle_hit(
            SharedActorImpactFrame {
                resources: &session.cache,
                entities: &mut manager,
                world_fx: &mut fx,
                scheduler: &mut tasks,
                notifications: &mut notifications,
                retail_tick: 5000,
            },
            lethal_hit(id),
        )
        .unwrap();
        let SharedActorImpactOutcome::Type28(impact::Type28ImpactOutcome::Applied(applied)) =
            outcome
        else {
            panic!("world{level}: {outcome:?}")
        };
        assert!(applied.death_publication.is_some(), "world{level}");
        assert_eq!(
            entity(&manager, id).collision.health_raw,
            RetailRuntimeValue::Known(0)
        );
        assert!(
            crate::intro2_common_dying::Intro2CommonDyingOwner::adopt(&manager, id).is_ok(),
            "world{level}"
        );
        assert_eq!(
            tasks.family_for(id),
            Some(crate::specialized_actor_task_production::SpecializedActorTaskFamily::Intro2CommonDying)
        );
        // The corpse falls under the class12 world (effective 428).
        let mut static_damage = StaticDamageScheduler::new();
        for t in 5001..=5250 {
            let pass = tick(
                &mut tasks,
                &mut manager,
                &mut session,
                &mut fx,
                &mut static_damage,
                &mut notifications,
                t,
            );
            assert!(
                pass.block.is_none(),
                "world{level} tick{t}: {:?}",
                pass.block
            );
        }
    }
}

/// Carried four-choice people that release themselves into death while their
/// captor's receipt still names them: E370 drowning, never a captor's pop.
fn drowned_in_custody(manager: &EntityManager, carried: &[(u32, u32)]) -> Vec<(u32, u32)> {
    carried
        .iter()
        .copied()
        .filter(|&(person, captor)| {
            manager.iter_all().any(|entity| {
                entity.id == person && crate::native_actor_capture::self_released_corpse(entity)
            }) && entity(manager, captor)
                .native_capture_relation
                .is_some_and(|relation| relation.child.entity_id == person)
        })
        .collect()
}

/// Living four-choice people and the captors carrying them.
fn carried_people(manager: &EntityManager) -> Vec<(u32, u32)> {
    manager
        .iter_all()
        .filter(|entity| {
            entity.active
                && crate::native_type86::NativeFourChoiceProfile::from_entity_type(
                    entity.entity_type,
                )
                .is_some()
                && entity
                    .collision
                    .state_flags_at_0x08
                    .masked(crate::entity_collision_state::DYING_STATE_BIT)
                    == RetailRuntimeValue::Known(0)
        })
        .filter_map(|entity| entity.attached_to.map(|captor| (entity.id, captor)))
        .collect()
}

/// A minute of every Type28 world with its pair walks: no owner or pair
/// blocks, and the classes and captures each actor reaches.
#[v2k_test_support::retail_test]
fn type28_worlds_run_a_minute_with_pairs() {
    for (level, _) in WORLDS {
        let (mut session, mut manager, mut fx) = fixture(level);
        let ids = ids(&manager);
        activate(&mut manager, &ids);
        let mut tasks = adopt_world(&mut manager);
        let mut static_damage = StaticDamageScheduler::new();
        let mut notifications = GameplayNotifications::new();
        let mut classes = std::collections::BTreeSet::new();
        let mut captures = 0;
        let mut drowned = std::collections::BTreeSet::new();
        for t in 1..=3000u32 {
            let carried = carried_people(&manager);
            let pass = tick(
                &mut tasks,
                &mut manager,
                &mut session,
                &mut fx,
                &mut static_damage,
                &mut notifications,
                t,
            );
            assert!(
                pass.block.is_none(),
                "world{level} tick{t}: {:?}",
                pass.block
            );
            for outcome in &pass.outcomes {
                if matches!(
                    outcome,
                    SpecializedActorTaskProductionOutcome::NativeType86(
                        crate::native_type86::Type86Outcome::Blocked { .. }
                    ) | SpecializedActorTaskProductionOutcome::NativeType28(
                        Type28Outcome::Blocked { .. }
                    ) | SpecializedActorTaskProductionOutcome::NativeType18(
                        crate::native_type18::Type18Outcome::Blocked { .. }
                    )
                ) {
                    panic!("world{level} tick{t}: {outcome:?}");
                }
            }
            drowned.extend(drowned_in_custody(&manager, &carried));
            walk_pairs(
                &mut manager,
                &mut session,
                &mut fx,
                &mut static_damage,
                &mut notifications,
                &mut tasks,
                t,
            );
            for &id in &ids {
                if !manager
                    .iter_all()
                    .any(|entity| entity.id == id && entity.active)
                {
                    continue;
                }
                if entity(&manager, id).native_capture_relation.is_some() {
                    captures += 1;
                }
                classes.insert(class(&manager, id));
            }
        }
        println!("world{level} classes {classes:?} captured-ticks {captures} drowned {drowned:?}");
        if level == 36 {
            // This setup's own outcome, not a retail capture: it moves
            // whenever the world's random stream does.
            assert!(drowned.contains(&(20, 50)), "world36 drowned {drowned:?}");
        }
    }
}

/// One Type28-family world under the real scheduler: no Type86 or Type18
/// owner blocks.
struct Run {
    session: GameSession,
    manager: EntityManager,
    fx: WorldFx,
    tasks: SpecializedActorTaskScheduler,
    static_damage: StaticDamageScheduler,
    notifications: GameplayNotifications,
}

impl Run {
    fn new(level: u32) -> Self {
        let (session, mut manager, fx) = fixture(level);
        let ids = ids(&manager);
        activate(&mut manager, &ids);
        let tasks = adopt_world(&mut manager);
        Self {
            session,
            manager,
            fx,
            tasks,
            static_damage: StaticDamageScheduler::new(),
            notifications: GameplayNotifications::new(),
        }
    }

    fn tick(&mut self, t: u32) {
        let pass = tick(
            &mut self.tasks,
            &mut self.manager,
            &mut self.session,
            &mut self.fx,
            &mut self.static_damage,
            &mut self.notifications,
            t,
        );
        assert!(pass.block.is_none(), "tick{t}: {:?}", pass.block);
        for outcome in &pass.outcomes {
            if matches!(
                outcome,
                SpecializedActorTaskProductionOutcome::NativeType86(
                    crate::native_type86::Type86Outcome::Blocked { .. }
                ) | SpecializedActorTaskProductionOutcome::NativeType18(
                    crate::native_type18::Type18Outcome::Blocked { .. }
                )
            ) {
                panic!("tick{t}: {outcome:?}");
            }
        }
    }

    fn pairs(&mut self, t: u32) {
        walk_pairs(
            &mut self.manager,
            &mut self.session,
            &mut self.fx,
            &mut self.static_damage,
            &mut self.notifications,
            &mut self.tasks,
            t,
        );
    }

    fn row_holds(&self, captor: u32, person: u32) -> bool {
        let RetailRuntimeValue::Known(Some(rows)) =
            &entity(&self.manager, captor).sub_j_attachment_runtime
        else {
            panic!("captor Sub-J");
        };
        rows.contains(person)
    }
}

/// Run until `person`'s own E370 (162B0) releases it into death in
/// `captor`'s grip (this setup's own outcome, not a retail capture). Returns
/// the world after that tick's production, before its pair walk.
fn die_in_custody(level: u32, person: u32, captor: u32) -> (Run, u32) {
    let mut run = Run::new(level);
    for t in 1..=3000u32 {
        let carried = carried_people(&run.manager);
        run.tick(t);
        if drowned_in_custody(&run.manager, &carried).contains(&(person, captor)) {
            assert_eq!(
                class(&run.manager, person),
                14,
                "class14 replaced CE90's graph"
            );
            assert_eq!(
                entity(&run.manager, person).collision.health_raw,
                RetailRuntimeValue::Known(0)
            );
            return (run, t);
        }
        run.pairs(t);
    }
    panic!("person {person} never died in captor {captor}'s custody");
}

/// World 36's person 20 drowns in Type18 captor 50's grip. Its own E370 runs
/// 16750 and CE90, then 10C10: the corpse lets go of the captor, whose row
/// keeps it until 18640 compacts it. Neither owner parks afterwards.
#[v2k_test_support::retail_test]
fn a_carried_person_drowns_and_its_captor_drops_the_corpse() {
    let (mut run, drowned) = die_in_custody(36, 20, 50);
    let sea = run.session.cache.level_terrain().unwrap().sea_level_raw();
    assert!(
        entity(&run.manager, 20).position_raw()[1] < sea,
        "under the sea"
    );
    run.pairs(drowned);
    for t in drowned + 1..=drowned + 250 {
        run.tick(t);
        run.pairs(t);
        // 18640 ran on the captor's tick after the drowning.
        assert!(!run.row_holds(50, 20), "tick{t}: the corpse left the row");
    }
}

/// World 21's captor 6 updates before person 14, whose own E370 (162B0)
/// releases it into death in its grip: the row keeps the corpse past that
/// tick's 18640. Swept then, the captor's 414990 -> 183D0 gives that row
/// 443D10 too, so 16750 writes the corpse again under class14's null hook and
/// 10B70 queues it with the captor.
#[v2k_test_support::retail_test]
fn a_swept_captor_releases_and_destroys_its_self_released_corpse() {
    use crate::actor_task_owner::ActorTaskSlot;
    let (mut run, t) = die_in_custody(21, 14, 6);
    assert!(run.row_holds(6, 14), "18640 ran before the death");
    let task = entity(&run.manager, 14)
        .actor_tasks
        .task_in_slot(ActorTaskSlot::Primary);
    let manager = &mut run.manager;
    manager
        .entity_mut(6)
        .unwrap()
        .mark_actor_deferred_destroy_pending();
    manager.queue_actor_deferred_destroy(6);
    crate::native_actor_capture::release_swept_captor_rows(
        manager,
        &mut crate::native_actor_capture::CaptureContext {
            resources: Some(&run.session.cache),
            tasks: &mut run.tasks,
            world_fx: &mut run.fx,
            notifications: &mut run.notifications,
            retail_tick: t,
            result_screen: crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
            hive_dying: Default::default(),
        },
    )
    .unwrap();
    assert!(!run.row_holds(6, 14), "183D0 freed the row");
    let person = entity(&run.manager, 14);
    assert_eq!(person.attached_to, None);
    assert_eq!(
        person.collision.state_flags_at_0x08.masked(0x2000_1800),
        RetailRuntimeValue::Known(0x800)
    );
    assert_eq!(
        person.collision.default_state_flags_at_0xc8,
        RetailRuntimeValue::Known(0x2f)
    );
    assert_eq!(
        person.actor_tasks.task_in_slot(ActorTaskSlot::Primary),
        task,
        "class14 keeps its task"
    );
    assert!(run
        .manager
        .pending_actor_deferred_destroy_ids()
        .contains(&14));
    run.manager.cleanup_pending_actor_deferred_destroys();
    assert!(!run
        .manager
        .iter_all()
        .any(|entity| entity.id == 14 || entity.id == 6));
}

/// With a person beside it, PeopleNearby weighs Capture9 against Follow3.
/// Once Type28 pursues that person, a body contact runs C910: the person
/// attaches to Type28's J row and is carried without a block.
#[v2k_test_support::retail_test]
fn a_type28_captures_its_pursued_person() {
    let (mut session, mut manager, mut fx) = fixture(21);
    let ids = ids(&manager);
    activate(&mut manager, &ids);
    let person = manager
        .iter_all()
        .find(|entity| {
            entity.capability_flags & 0x0c00 != 0 && entity.native_type86_runtime.is_some()
        })
        .map(|entity| entity.id)
        .expect("world 21 authors native Type86 people");
    let [x, y, z] = entity(&manager, ids[0]).position_raw();
    manager.entity_mut(person).unwrap().set_position_raw([
        x.wrapping_add(0x180),
        y,
        z.wrapping_add(0x180),
    ]);
    let mut tasks = adopt_world(&mut manager);
    let mut static_damage = StaticDamageScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut captured_at = None;
    for t in 1..=3000u32 {
        let pass = tick(
            &mut tasks,
            &mut manager,
            &mut session,
            &mut fx,
            &mut static_damage,
            &mut notifications,
            t,
        );
        assert!(pass.block.is_none(), "tick{t}: {:?}", pass.block);
        for outcome in &pass.outcomes {
            if let SpecializedActorTaskProductionOutcome::NativeType28(outcome) = outcome {
                assert!(
                    !matches!(outcome, Type28Outcome::Blocked { .. }),
                    "tick{t}: {outcome:?}"
                );
            }
        }
        // Pursuit 4C8038 of this person: bring the bodies into contact.
        if captured_at.is_none()
            && style(&manager, ids[0]) == 0x004c_8038
            && context_target(&manager, ids[0]) == Some(person)
        {
            let [x, y, z] = entity(&manager, ids[0]).position_raw();
            manager
                .entity_mut(person)
                .unwrap()
                .set_position_raw([x.wrapping_add(0x20), y, z]);
        }
        walk_pairs(
            &mut manager,
            &mut session,
            &mut fx,
            &mut static_damage,
            &mut notifications,
            &mut tasks,
            t,
        );
        if captured_at.is_none() && entity(&manager, ids[0]).native_capture_relation.is_some() {
            captured_at = Some(t);
            assert_eq!(entity(&manager, person).attached_to, Some(ids[0]));
        }
    }
    assert!(
        captured_at.is_some(),
        "the pursued person was never attached"
    );
}
