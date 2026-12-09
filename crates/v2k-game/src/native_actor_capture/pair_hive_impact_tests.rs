//! The Hive's `4259F0` pair hook: boulders, people and the null callers.

use super::*;
use crate::{
    gameplay_notifications::GameplayNotifications,
    native_type122::construction_tests::native_fixture,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    static_damage::StaticDamageScheduler,
};

/// `41CE10`: a boulder moving fast enough at the Hive's mouth latches the
/// forced death its next walk runs.
#[v2k_test_support::retail_test]
fn a_fast_boulder_latches_the_hives_forced_death() {
    for (world, kind) in [(31, 3), (27, 27)] {
        let (mut session, mut entities, mut fx) = native_fixture(world);
        let hive = entities
            .iter_all()
            .find(|entity| entity.entity_type == 67)
            .unwrap()
            .id;
        let boulder = entities
            .iter_all()
            .find(|entity| entity.entity_type == kind)
            .unwrap()
            .id;
        let attachment = crate::sub_n_runtime::sub_n_descriptor_attachment(
            entities
                .type_runtime_metadata(67)
                .and_then(|metadata| metadata.sub_n_payload)
                .unwrap(),
        );
        let [x, y, z] = actor(&entities, hive).unwrap().position_raw();
        let body = entities.entity_mut(boulder).unwrap();
        body.set_position_raw([
            x.wrapping_add(attachment[0]).wrapping_add(1000),
            y.wrapping_add(attachment[1]),
            z.wrapping_add(attachment[2]),
        ]);
        body.set_velocity_raw([-4000, 0, 0]);
        assert_eq!(entities.hive_walk_death_due(hive), None);
        let mut tasks = SpecializedActorTaskScheduler::new();
        tasks.adopt_rolling_boulders(&entities);
        let mut notifications = GameplayNotifications::new();
        let mut static_damage = StaticDamageScheduler::new();
        let mut committed = false;
        let result = behavior(
            &mut Intro2ContactFrame {
                entities: &mut entities,
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut static_damage,
                notifications: &mut notifications,
                retail_tick: 5000,
                actor_tasks: &mut tasks,
            },
            hive,
            boulder,
            CaptureFeedbackPolicy::Gameplay,
            None,
            &mut committed,
        );
        assert_eq!(result, Ok(NativeCaptorPairBehaviorResult::Null));
        assert!(committed);
        assert!(matches!(
            entities.hive_walk_death_due(hive),
            Some(crate::entity::HiveWalkDeath::Branch { forced: true, .. })
        ));
    }
}

#[v2k_test_support::retail_test]
fn hive_consumption_keeps_its_explicit_owner_boundary() {
    let (mut session, mut entities, mut fx) = native_fixture(13);
    let hive = entities
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    let villager = entities
        .iter_all()
        .find(|entity| entity.entity_type == 9)
        .unwrap()
        .id;
    assert_ne!(
        actor(&entities, villager).unwrap().capability_flags & 0x0c00,
        0
    );
    let before = actor(&entities, hive).unwrap().sub_n_runtime;
    let style = style_address(actor(&entities, hive).unwrap()).unwrap();
    let mut tasks = SpecializedActorTaskScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    let mut committed = false;
    let result = behavior(
        &mut Intro2ContactFrame {
            entities: &mut entities,
            resources: &mut session.cache,
            world_fx: &mut fx,
            static_damage: &mut static_damage,
            notifications: &mut notifications,
            retail_tick: 5000,
            actor_tasks: &mut tasks,
        },
        hive,
        villager,
        CaptureFeedbackPolicy::Gameplay,
        None,
        &mut committed,
    );
    assert_eq!(
        result,
        Err(NativeCaptorPairBlock::UnsupportedBehavior {
            entity_id: hive,
            style
        })
    );
    assert!(!committed);
    assert_eq!(actor(&entities, hive).unwrap().sub_n_runtime, before);
}

#[v2k_test_support::retail_test]
fn existing_native_gunner_hive_callback_stays_null() {
    let (mut session, mut entities, mut fx) = native_fixture(13);
    let hive = entities
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    let gunner = entities
        .iter_all()
        .find(|entity| entity.entity_type == 47)
        .unwrap()
        .id;
    assert_eq!(actor(&entities, gunner).unwrap().capability_flags, 8);
    let before = actor(&entities, hive).unwrap().sub_n_runtime;
    let mut tasks = SpecializedActorTaskScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    let mut committed = false;
    let result = behavior(
        &mut Intro2ContactFrame {
            entities: &mut entities,
            resources: &mut session.cache,
            world_fx: &mut fx,
            static_damage: &mut static_damage,
            notifications: &mut notifications,
            retail_tick: 5000,
            actor_tasks: &mut tasks,
        },
        hive,
        gunner,
        CaptureFeedbackPolicy::Gameplay,
        None,
        &mut committed,
    );
    assert_eq!(result, Ok(NativeCaptorPairBehaviorResult::Null));
    assert!(!committed);
    assert_eq!(actor(&entities, hive).unwrap().sub_n_runtime, before);
}
