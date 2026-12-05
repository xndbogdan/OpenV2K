//! A walk stopped at a body for the frame's own visit, then resumed, visits
//! every owner once in live order, as one uninterrupted `FUN_00413500` does;
//! a body without an owner still gets its `FUN_00412DA0` visit's tail.

use super::*;
use crate::{
    gameplay_notifications::GameplayNotificationPhase, static_damage::StaticDamageScheduler,
};

fn frame<'a>(
    resources: &'a mut ResourceCache,
    fx: &'a mut WorldFx,
    static_damage: &'a mut StaticDamageScheduler,
    t: u32,
) -> SpecializedActorTaskProductionFrame<'a> {
    SpecializedActorTaskProductionFrame {
        world: SpecializedActorTaskWorld::Cinematic,
        hive_components: None,
        notification_phase: GameplayNotificationPhase::Playing,
        resources,
        world_fx: fx,
        static_damage,
        elapsed_micros: 20_000,
        global_elapsed_micros: t * 20_000,
        retail_tick: t,
        main_base_abort_active: false,
    }
}

#[v2k_test_support::retail_test]
fn a_walk_stopped_mid_list_and_resumed_matches_one_pass() {
    let world = || {
        let (session, mut manager, fx) = crate::native_type28::tests::fixture(30);
        let tasks = crate::native_type28::tests::adopt_world(&mut manager);
        (session, manager, fx, tasks)
    };
    let (mut whole_session, mut whole, mut whole_fx, mut whole_tasks) = world();
    let (mut split_session, mut split, mut split_fx, mut split_tasks) = world();
    // As the craft, the stopped body has no owner: its visit is the frame's.
    let live: Vec<u32> = split
        .retail_live_order_ids()
        .filter(|&id| {
            !split_tasks
                .owners
                .iter()
                .any(|owner| owner.entity_id() == id)
        })
        .collect();
    let stop_at = live[live.len() / 2];
    let owned_before = split
        .retail_live_order_ids()
        .take_while(|&id| id != stop_at)
        .filter(|&id| {
            split_tasks
                .owners
                .iter()
                .any(|owner| owner.entity_id() == id)
        })
        .count();
    assert!(owned_before > 3, "owners run on both sides of the stop");
    let mut whole_damage = StaticDamageScheduler::new();
    let mut split_damage = StaticDamageScheduler::new();
    let mut visited = 0;
    for t in 1..=60 {
        let one = whole_tasks.tick(
            &mut whole,
            frame(
                &mut whole_session.cache,
                &mut whole_fx,
                &mut whole_damage,
                t,
            ),
            &mut GameplayNotifications::new(),
        );
        let (mut first, stop) = split_tasks.tick_span(
            &mut split,
            frame(
                &mut split_session.cache,
                &mut split_fx,
                &mut split_damage,
                t,
            ),
            &mut GameplayNotifications::new(),
            None,
            &[stop_at],
        );
        let stop = stop.expect("the walk reaches the middle body");
        assert_eq!(stop.entity_id, stop_at);
        let (rest, none) = split_tasks.tick_span(
            &mut split,
            frame(
                &mut split_session.cache,
                &mut split_fx,
                &mut split_damage,
                t,
            ),
            &mut GameplayNotifications::new(),
            Some(stop),
            &[stop_at],
        );
        assert_eq!(none, None, "a resumed walk does not stop at its own body");
        first.absorb(rest);
        let order = |pass: &SpecializedActorTaskProductionPass| {
            pass.outcomes
                .iter()
                .map(SpecializedActorTaskProductionOutcome::entity_id)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&first), order(&one), "tick {t}");
        visited += one.outcomes.len();
        assert_eq!(
            split_fx.next_shared_retail_random_u16(),
            whole_fx.next_shared_retail_random_u16(),
            "tick {t}: the shared stream"
        );
        let poses = |manager: &EntityManager| {
            manager
                .iter_all()
                .map(|entity| (entity.id, entity.position_raw()))
                .collect::<Vec<_>>()
        };
        assert_eq!(poses(&split), poses(&whole), "tick {t}");
    }
    assert!(visited > 60, "the world's owners ran");
}

/// 12DA0's tail runs master motion only on the callback's zero result. With
/// no port callback, only a disabled one (bit 0x20000 clear) gives it.
#[v2k_test_support::retail_test]
fn an_ownerless_visit_moves_its_body_only_when_the_callback_is_disabled() {
    use crate::entity_collision_state::RetailStateWord;
    let (mut session, mut manager, mut fx) = crate::native_type28::tests::fixture(30);
    let ids: Vec<u32> = manager.retail_live_order_ids().collect();
    for &id in &ids {
        manager
            .entity_mut(id)
            .unwrap()
            .collision
            .zero_scheduler_words_in_view();
    }
    let (disabled, enabled) = (ids[ids.len() - 2], ids[ids.len() - 1]);
    let mut before = Vec::new();
    for (id, state) in [(disabled, 0x0204_0000), (enabled, 0x0206_0000)] {
        let entity = manager.entity_mut(id).unwrap();
        entity.collision.state_flags_at_0x08 = RetailStateWord::exact(state);
        entity.set_velocity_raw([256, 0, -512]);
        before.push(entity.position_raw());
    }
    let mut damage = StaticDamageScheduler::new();
    let mut tally = crate::world_complete_results::WorldCompleteTally::default();
    // Production frames always bring the Hive context, so the walk runs.
    let mut walk = frame(&mut session.cache, &mut fx, &mut damage, 1);
    walk.hive_components = Some(hive::HiveComponentProductionContext {
        world_complete_tally: &mut tally,
    });
    SpecializedActorTaskScheduler::new().tick(
        &mut manager,
        walk,
        &mut GameplayNotifications::new(),
    );
    let moved = manager.entity_mut(disabled).unwrap();
    // 20,000 >> 5 = 625 per velocity unit, >> 15.
    let [x, y, z] = before[0];
    assert_eq!(moved.position_raw(), [x + 4, y, z - 10]);
    assert_eq!(
        moved.collision.state_flags_at_0x08.masked(0x20),
        RetailRuntimeValue::Known(0x20)
    );
    let held = manager.entity_mut(enabled).unwrap();
    assert_eq!(held.position_raw(), before[1]);
}

/// The run's first frame sheds (mask 1, team 1): in a world that holds the
/// table, each body out of view at an odd entry ends its visit with `+0x70`
/// at 1; the even ones run their prefix.
#[v2k_test_support::retail_test]
fn the_first_frame_sheds_odd_entries_out_of_view() {
    let (mut session, mut manager, mut fx) = crate::native_type28::tests::fixture(30);
    manager.adopt_body_slots(crate::body_slots::BodySlots::start());
    let ids: Vec<u32> = manager.retail_live_order_ids().collect();
    for &id in &ids {
        let collision = &mut manager.entity_mut(id).unwrap().collision;
        collision.zero_scheduler_words_in_view();
        collision.state_flags_at_0x08.overwrite(0x0200_0000, 0);
    }
    fx.advance_frame_pacing(20_000);
    let mut damage = StaticDamageScheduler::new();
    let mut tally = crate::world_complete_results::WorldCompleteTally::default();
    let mut walk = frame(&mut session.cache, &mut fx, &mut damage, 1);
    walk.hive_components = Some(hive::HiveComponentProductionContext {
        world_complete_tally: &mut tally,
    });
    SpecializedActorTaskScheduler::new().tick(
        &mut manager,
        walk,
        &mut GameplayNotifications::new(),
    );
    let entries: Vec<u32> = ids
        .iter()
        .map(|&id| crate::body_slots::handle_entry(manager.body_handle(id).unwrap()))
        .collect();
    assert_eq!(
        entries[0], 253,
        "the world's first body follows the menu pair"
    );
    assert!(entries.windows(2).all(|pair| pair[1] == pair[0] - 1));
    let shed: Vec<u32> = ids
        .iter()
        .zip(&entries)
        .filter(|(&id, _)| {
            manager
                .entity_mut(id)
                .unwrap()
                .collision
                .subject_scan_gate_at_0x70
                == RetailRuntimeValue::Known(1)
        })
        .map(|(_, &entry)| entry)
        .collect();
    let odd: Vec<u32> = entries
        .iter()
        .copied()
        .filter(|entry| entry & 1 == 1)
        .collect();
    assert_eq!(shed, odd);
}
