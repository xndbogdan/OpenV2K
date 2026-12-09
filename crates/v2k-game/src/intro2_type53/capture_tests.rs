//! Type53 capture transport on the shared captor lane (world 15).

use super::*;
use crate::{
    gameplay_notifications::GameplayNotifications,
    intro2_contacts::Intro2ContactFrame,
    native_actor_capture::{
        carry_tasks::carrying_variant,
        pair::{
            resolve_native_captor_active_contacts, CaptureFeedbackPolicy, NativeCaptorPairOutcome,
        },
    },
    native_type28::tests::{activate, adopt_world, class, entity, fixture, tick},
    session::GameSession,
    specialized_actor_task_production::{
        SpecializedActorTaskProductionOutcome, SpecializedActorTaskScheduler,
    },
    static_damage::StaticDamageScheduler,
    world_fx::WorldFx,
};

struct World {
    session: GameSession,
    manager: EntityManager,
    fx: WorldFx,
    tasks: SpecializedActorTaskScheduler,
    static_damage: StaticDamageScheduler,
    notifications: GameplayNotifications,
}

impl World {
    /// One scheduler pass, then 11AD0's walk in live order. Neither may stop
    /// on a Type53 or on a pair naming one.
    fn step(&mut self, t: u32) {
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
            if let SpecializedActorTaskProductionOutcome::Intro2Type53(outcome) = outcome {
                assert!(
                    !matches!(outcome, Intro2Type53Outcome::Blocked { .. }),
                    "tick{t}: {outcome:?}"
                );
            }
        }
        let live: Vec<u32> = self.manager.retail_live_order_ids().collect();
        for id in live {
            if !self.manager.iter_all().any(|e| e.id == id && e.active) {
                continue;
            }
            let pairs = resolve_native_captor_active_contacts(
                &mut Intro2ContactFrame {
                    entities: &mut self.manager,
                    resources: &mut self.session.cache,
                    world_fx: &mut self.fx,
                    static_damage: &mut self.static_damage,
                    notifications: &mut self.notifications,
                    retail_tick: t,
                    actor_tasks: &mut self.tasks,
                },
                id,
                CaptureFeedbackPolicy::Gameplay,
            );
            if let NativeCaptorPairOutcome::Blocked { reason, .. } = &pairs {
                let subject = entity(&self.manager, id).entity_type;
                let text = format!("{reason:?}");
                let named_type53 = self
                    .manager
                    .iter_all()
                    .any(|e| e.entity_type == 53 && text.contains(&format!("entity_id: {}", e.id)));
                assert!(
                    subject != 53 && !named_type53,
                    "tick{t} subject{id}: {pairs:?} {:?}",
                    self.manager
                        .iter_all()
                        .filter(|e| text.contains(&format!("entity_id: {} ", e.id)))
                        .map(|e| (e.id, e.entity_type))
                        .collect::<Vec<_>>()
                );
            }
        }
    }
}

/// Runs the world, people placed beside the captors, until C910 attaches one.
/// (Moving a pursued peasant would part its retained outer tail.)
fn capture_a_person(level: u32) -> (World, u32, u32, u32) {
    let (session, mut manager, fx) = fixture(level);
    let captors: Vec<u32> = manager
        .iter_all()
        .filter(|e| e.entity_type == 53)
        .map(|e| e.id)
        .collect();
    activate(&mut manager, &captors);
    let people: Vec<u32> = manager
        .iter_all()
        .filter(|e| e.active && e.capability_flags & 0x0c00 != 0)
        .map(|e| e.id)
        .collect();
    assert!(!people.is_empty() && !captors.is_empty(), "world{level}");
    // People beside the captors, so People Nearby can weigh Capture9.
    for (index, &person) in people.iter().enumerate() {
        let [x, y, z] = entity(&manager, captors[index % captors.len()]).position_raw();
        manager.entity_mut(person).unwrap().set_position_raw([
            x.wrapping_add(0x180),
            y,
            z.wrapping_add(0x180),
        ]);
    }
    let mut tasks = adopt_world(&mut manager);
    // The peasants' selected owners, as a production load adopts them.
    tasks
        .adopt_fresh_level1_type9_selected(&mut manager)
        .unwrap();
    let mut world = World {
        session,
        manager,
        fx,
        tasks,
        static_damage: StaticDamageScheduler::new(),
        notifications: GameplayNotifications::new(),
    };
    for t in 1..=6000u32 {
        world.step(t);
        for &captor in &captors {
            let relation = world
                .manager
                .iter_all()
                .find(|e| e.id == captor && e.active)
                .and_then(|e| e.native_capture_relation);
            if let Some(relation) = relation {
                let person = relation.child.entity_id;
                assert_eq!(entity(&world.manager, person).attached_to, Some(captor));
                assert!(carrying_variant(entity(&world.manager, captor)).is_some());
                return (world, captor, person, t);
            }
        }
    }
    panic!("world{level}: no Type53 ever attached a person");
}

/// C910 attaches a pursued person to a Type53's J row; the carrying variants
/// run on Type53's mover, and 18640 keeps the person at the captor.
#[v2k_test_support::retail_test]
fn a_type53_captures_and_carries_its_pursued_person() {
    let (mut world, captor, person, at) = capture_a_person(15);
    let mut variants = std::collections::BTreeSet::new();
    for t in at + 1..=at + 500 {
        world.step(t);
        let held = entity(&world.manager, captor).native_capture_relation;
        if held.is_some_and(|relation| relation.child.entity_id == person) {
            variants.extend(carrying_variant(entity(&world.manager, captor)));
            // 18640 places the person at the slot [0,0,120] turned by the
            // captor's basis, before the captor's own master motion.
            let [a, b] = [captor, person].map(|id| entity(&world.manager, id).position_raw());
            let r2: i32 = (0..3)
                .map(|i| i32::from(a[i].wrapping_sub(b[i])).pow(2))
                .sum();
            assert!((60 * 60..=180 * 180).contains(&r2), "tick{t}: {a:?} {b:?}");
        }
    }
    assert!(!variants.is_empty());
}

/// A Type53 killed while carrying: DB80's D040 pops the person, released
/// alive, then class12 replaces the captor's graph.
#[v2k_test_support::retail_test]
fn a_type53_killed_while_carrying_lets_its_captive_go() {
    use crate::shared_actor_impact::{
        apply_shared_actor_particle_hit, SharedActorImpactFrame, SharedActorImpactOutcome,
    };
    let (mut world, captor, person, at) = capture_a_person(15);
    let outcome = apply_shared_actor_particle_hit(
        SharedActorImpactFrame {
            resources: &world.session.cache,
            entities: &mut world.manager,
            world_fx: &mut world.fx,
            scheduler: &mut world.tasks,
            notifications: &mut world.notifications,
            retail_tick: at + 1,
        },
        crate::native_type28::tests::lethal_hit(captor),
    )
    .unwrap();
    let SharedActorImpactOutcome::Type53(impact::Intro2Type53ImpactOutcome::Applied(applied)) =
        outcome
    else {
        panic!("{outcome:?}")
    };
    assert!(applied.death_publication.is_some());
    let dead = entity(&world.manager, captor);
    assert_eq!(dead.collision.health_raw, RetailRuntimeValue::Known(0));
    assert!(dead.native_capture_relation.is_none());
    assert_eq!(class(&world.manager, captor), 12);
    let released = entity(&world.manager, person);
    assert_eq!(released.attached_to, None);
    assert_ne!(released.collision.health_raw, RetailRuntimeValue::Known(0));
    for t in at + 2..=at + 250 {
        world.step(t);
    }
}

/// G147: a second Type53's C910 reaches a person the first already carries.
/// 16700 sets the attached bit and the parent word; 40DBF0 finds the carrying
/// style's +08 attach hook null, so the person's style, tasks and animation
/// stay, and its carried task now follows the new parent's row.
#[v2k_test_support::retail_test]
fn a_second_type53_regrabs_a_carried_person_with_only_16700s_writes() {
    use crate::{
        actor_task_owner::ActorTaskSlot,
        ordinary_type9_carried_production::Type9CarriedProductionOutcome as Carried,
    };
    let (mut world, captor, person, at) = capture_a_person(15);
    let snapshot = |e: &crate::entity::Entity| {
        (
            e.current_behavior_context,
            e.actor_animation_runtime,
            ActorTaskSlot::IN_RETAIL_TICK_ORDER.map(|slot| e.actor_tasks.task_in_slot(slot)),
        )
    };
    let before = snapshot(entity(&world.manager, person));
    let second = regrab(&mut world, captor, person, at);
    let child = entity(&world.manager, person);
    assert_eq!(child.attached_to, Some(second));
    assert_eq!(
        child.collision.state_flags_at_0x08.masked(0x1000),
        RetailRuntimeValue::Known(0x1000)
    );
    assert_eq!(snapshot(child), before);
    for parent in [captor, second] {
        let RetailRuntimeValue::Known(Some(rows)) =
            &entity(&world.manager, parent).sub_j_attachment_runtime
        else {
            panic!("captor {parent} Sub-J")
        };
        assert_eq!(rows.ordered_entity_ids(), [person], "captor {parent}");
    }
    let mut carried = 0;
    for t in at + 1..=at + 50 {
        let pass = tick(
            &mut world.tasks,
            &mut world.manager,
            &mut world.session,
            &mut world.fx,
            &mut world.static_damage,
            &mut world.notifications,
            t,
        );
        assert!(pass.block.is_none(), "tick{t}: {:?}", pass.block);
        for outcome in &pass.outcomes {
            if let SpecializedActorTaskProductionOutcome::OrdinaryType9Carried(outcome) = outcome {
                if outcome.entity_id() == person {
                    assert!(
                        matches!(
                            outcome,
                            Carried::SchedulerWaiting { .. } | Carried::Continuing { .. }
                        ),
                        "tick{t}: {outcome:?}"
                    );
                    carried += 1;
                }
            }
        }
    }
    assert!(carried > 0);
}

/// A second active Type53's C910 grabs `person`, whom `captor` carries.
fn regrab(world: &mut World, captor: u32, person: u32, at: u32) -> u32 {
    let second = world
        .manager
        .iter_all()
        .find(|e| e.entity_type == 53 && e.active && e.id != captor)
        .expect("world 15 places a second Type53")
        .id;
    with_capture(world, at, |manager, context| {
        crate::native_actor_capture::attach_capture_child(manager, second, person, context)
    })
    .expect("C910 attaches a person whatever its graph");
    second
}

/// G150: the first captor dies holding a person a second captor regrabbed.
/// DB80's D040 pops the first row through 18500 -> CAD0 -> 16750, which has
/// no parent test: the person loses 0x1000 and 0x20000000 and gains 0x800,
/// D3C0's 0x2F policy clears 0x10000, +80 becomes the null handle, and the
/// carrying style's CE90 sets 0x8000 and reselects the root through AC60.
/// The second captor's row still holds the person.
#[v2k_test_support::retail_test]
fn a_regrabbed_person_dropped_by_its_first_captor_is_released_whatever_its_parent() {
    let (mut world, captor, person, at) = capture_a_person(15);
    let second = regrab(&mut world, captor, person, at);
    kill(&mut world, captor, at + 1);
    assert!(rows(&world, captor).is_empty());
    assert_eq!(rows(&world, second), [person]);
    assert_eq!(
        entity(&world.manager, second)
            .native_capture_relation
            .map(|relation| relation.child.entity_id),
        Some(person)
    );
    let released = entity(&world.manager, person);
    assert_eq!(released.attached_to, None);
    assert_eq!(
        released.collision.state_flags_at_0x08.masked(0x2001_9800),
        RetailRuntimeValue::Known(0x8800)
    );
    assert_ne!(released.collision.health_raw, RetailRuntimeValue::Known(0));
    assert!(!matches!(
        world.tasks.family_for(person),
        Some(crate::specialized_actor_task_production::SpecializedActorTaskFamily::OrdinaryType9Carried)
    ));
    // The second captor flies on with the person still in its row.
    for t in at + 2..=at + 250 {
        world.step(t);
    }
}

/// A lethal hit on a Type53: its death runs DB80's D040 on its row.
fn kill(world: &mut World, id: u32, t: u32) {
    use crate::shared_actor_impact::{
        apply_shared_actor_particle_hit, SharedActorImpactFrame, SharedActorImpactOutcome,
    };
    let outcome = apply_shared_actor_particle_hit(
        SharedActorImpactFrame {
            resources: &world.session.cache,
            entities: &mut world.manager,
            world_fx: &mut world.fx,
            scheduler: &mut world.tasks,
            notifications: &mut world.notifications,
            retail_tick: t,
        },
        crate::native_type28::tests::lethal_hit(id),
    )
    .unwrap();
    let SharedActorImpactOutcome::Type53(impact::Intro2Type53ImpactOutcome::Applied(applied)) =
        outcome
    else {
        panic!("{outcome:?}")
    };
    assert!(applied.death_publication.is_some());
    assert!(entity(&world.manager, id).native_capture_relation.is_none());
}

fn rows(world: &World, id: u32) -> Vec<u32> {
    let RetailRuntimeValue::Known(Some(rows)) =
        &entity(&world.manager, id).sub_j_attachment_runtime
    else {
        panic!("captor {id} Sub-J")
    };
    rows.ordered_entity_ids().to_vec()
}

fn with_capture<R>(
    world: &mut World,
    t: u32,
    run: impl FnOnce(&mut EntityManager, &mut crate::native_actor_capture::CaptureContext<'_>) -> R,
) -> R {
    let World {
        session,
        manager,
        fx,
        tasks,
        notifications,
        ..
    } = world;
    run(
        manager,
        &mut crate::native_actor_capture::CaptureContext {
            resources: Some(&session.cache),
            tasks,
            world_fx: fx,
            notifications,
            retail_tick: t,
            result_screen: crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
            hive_dying: Default::default(),
        },
    )
}

/// G154: after the first captor's drop freed a regrabbed person, the second
/// captor's D040 drops it too: 18500 -> CAD0 -> 16750 runs on a free person
/// whose root style's +0C is null (every Type9 style but the carrying ones),
/// so only 16750's writes land; the person keeps its graph and lives.
#[v2k_test_support::retail_test]
fn a_freed_person_left_in_a_second_captors_row_is_released_again_when_it_drops() {
    let (mut world, captor, person, at) = capture_a_person(15);
    let second = regrab(&mut world, captor, person, at);
    kill(&mut world, captor, at + 1);
    let graph = |e: &crate::entity::Entity| {
        (
            e.current_behavior_context,
            crate::actor_task_owner::ActorTaskSlot::IN_RETAIL_TICK_ORDER
                .map(|slot| e.actor_tasks.task_in_slot(slot)),
        )
    };
    let before = graph(entity(&world.manager, person));
    let family = world.tasks.family_for(person);
    with_capture(&mut world, at + 2, |manager, context| {
        crate::native_actor_capture::execute_capture_root(
            manager,
            second,
            crate::native_actor_capture::CaptureRootCallback::Cleanup,
            context,
        )
    })
    .unwrap();
    assert!(rows(&world, second).is_empty());
    let released = entity(&world.manager, person);
    assert_eq!(released.attached_to, None);
    assert_eq!(
        released.collision.state_flags_at_0x08.masked(0x2011_9800),
        RetailRuntimeValue::Known(0x8800)
    );
    assert_ne!(released.collision.health_raw, RetailRuntimeValue::Known(0));
    assert_eq!(graph(released), before);
    assert_eq!(world.tasks.family_for(person), family);
    for t in at + 3..=at + 250 {
        world.step(t);
    }
}

/// G154: the second captor delivers the freed person. D0B0's 18590 ->
/// 443D10 runs 16750 (null +0C, so it returns 0) and then 10B70 queues the
/// person's destroy wherever it walks.
#[v2k_test_support::retail_test]
fn a_freed_person_left_in_a_second_captors_row_is_destroyed_on_delivery() {
    let (mut world, captor, person, at) = capture_a_person(15);
    let second = regrab(&mut world, captor, person, at);
    kill(&mut world, captor, at + 1);
    let destination = world
        .manager
        .iter_all()
        .find(|e| e.capability_flags & 0x10 != 0)
        .expect("world 15 authors a delivery destination")
        .id;
    let health = entity(&world.manager, person).collision.health_raw;
    with_capture(&mut world, at + 2, |manager, context| {
        crate::native_actor_capture::execute_capture_delivery(manager, second, destination, context)
    })
    .unwrap();
    assert!(rows(&world, second).is_empty());
    assert!(entity(&world.manager, second)
        .native_capture_relation
        .is_none());
    let delivered = entity(&world.manager, person);
    assert_eq!(delivered.attached_to, None);
    assert_eq!(delivered.collision.health_raw, health);
    assert_eq!(
        delivered.collision.state_flags_at_0x08.masked(0x2011_1800),
        RetailRuntimeValue::Known(0x10_0800)
    );
    assert_eq!(
        world
            .manager
            .pending_actor_deferred_destroy_ids()
            .iter()
            .filter(|&&id| id == person)
            .count(),
        1
    );
}

/// G154: the first captor is swept while its row still holds a person the
/// second captor regrabbed. 0A620's 183D0 gives every row left 18590's
/// 443D10: 16750 releases the person from the second captor's carry (CE90
/// reselects it) and 10B70 queues its destroy. The second captor's row keeps
/// the handle until its 18640 finds the person gone.
#[v2k_test_support::retail_test]
fn a_swept_first_captor_destroys_the_person_a_second_captor_regrabbed() {
    let (mut world, captor, person, at) = capture_a_person(15);
    let second = regrab(&mut world, captor, person, at);
    let swept = world.manager.entity_mut(captor).unwrap();
    swept.mark_actor_deferred_destroy_pending();
    world.manager.queue_actor_deferred_destroy(captor);
    with_capture(&mut world, at + 1, |manager, context| {
        crate::native_actor_capture::release_swept_captor_rows(manager, context)
    })
    .unwrap();
    assert!(rows(&world, captor).is_empty());
    assert_eq!(rows(&world, second), [person]);
    let released = entity(&world.manager, person);
    assert_eq!(released.attached_to, None);
    assert_eq!(
        released.collision.state_flags_at_0x08.masked(0x2011_1800),
        RetailRuntimeValue::Known(0x10_0800)
    );
    assert!(!matches!(
        world.tasks.family_for(person),
        Some(crate::specialized_actor_task_production::SpecializedActorTaskFamily::OrdinaryType9Carried)
    ));
    assert!(world
        .manager
        .pending_actor_deferred_destroy_ids()
        .contains(&person));
    world.manager.cleanup_pending_actor_deferred_destroys();
    assert!(!world
        .manager
        .iter_all()
        .any(|e| e.id == person || e.id == captor));
    for t in at + 2..=at + 250 {
        world.step(t);
    }
}
