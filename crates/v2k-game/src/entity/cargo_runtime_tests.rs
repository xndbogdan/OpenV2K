//! Live cargo callback custody, beyond the individual type-vtable adapters.
use super::*;
use crate::{
    actor_task_dispatcher::ActorTaskRuntime, actor_task_owner::ActorTaskSlot,
    entity_behavior::ActiveBehaviorStyle,
    native_type122::construction_tests::native_fixture_with_player,
};

fn actor(manager: &EntityManager, id: u32) -> &Entity {
    manager.iter_all().find(|entity| entity.id == id).unwrap()
}

fn completed(
    tasks: &mut SpecializedActorTaskScheduler,
    manager: &EntityManager,
    id: u32,
    kind: u32,
) -> bool {
    match kind {
        79 => tasks.begin_intro2_type8_external_mutation(manager, id),
        7 | 86 => tasks.begin_native_type86_external_mutation(manager, id),
        123 => tasks.begin_native_type123_external_mutation(manager, id),
        _ => unreachable!(),
    }
}

#[v2k_test_support::retail_test]
fn missing_native_type123_receipt_never_falls_back_to_unowned_relation_projection() {
    for attached in [false, true] {
        let (session, mut manager, mut fx) = native_fixture_with_player(49);
        manager.cleanup_pending_actor_deferred_destroys();
        let id = manager
            .iter_all()
            .find(|entity| entity.entity_type == 123)
            .unwrap()
            .id;
        let parent = manager
            .iter_all()
            .find(|entity| {
                entity.id != id
                    && entity.active
                    && matches!(&entity.sub_j_attachment_runtime,
                RetailRuntimeValue::Known(Some(rows)) if rows.is_empty() && rows.capacity() > 0)
            })
            .unwrap()
            .id;
        let mut tasks = SpecializedActorTaskScheduler::new();
        tasks.adopt_native_type123(&mut manager);
        let count = tasks.registered_len();
        let mut notifications = GameplayNotifications::new();
        if attached {
            let mut callbacks = LiveCargoCallbacks {
                scheduler: &mut tasks,
                world_fx: &mut fx,
                notifications: &mut notifications,
                retail_tick: 5000,
                terrain: session.cache.terrain(),
                radar: None,
                blocked: Vec::new(),
            };
            let plan = callbacks.prepare_attach(&manager, id, parent).unwrap();
            callbacks.commit_attach(&mut manager, plan, |manager| {
                let RetailRuntimeValue::Known(Some(rows)) =
                    &mut manager.entity_mut(parent).unwrap().sub_j_attachment_runtime
                else {
                    panic!();
                };
                rows.append(id).unwrap();
            });
        }
        manager.entity_mut(id).unwrap().native_type123_runtime = None;
        let entity = actor(&manager, id);
        let before = (
            entity.current_behavior_context,
            entity.actor_animation_runtime,
            entity.collision.state_flags_at_0x08,
            entity.attached_to,
        );
        let pending = fx.pending_event_count();
        let mut oracle = fx.fork_for_main_base_abort_transaction();
        {
            let mut callbacks = LiveCargoCallbacks {
                scheduler: &mut tasks,
                world_fx: &mut fx,
                notifications: &mut notifications,
                retail_tick: 5000,
                terrain: session.cache.terrain(),
                radar: None,
                blocked: Vec::new(),
            };
            if attached {
                assert!(callbacks
                    .prepare_release(&manager, id, parent, Type9CargoReleasePosition::Retained)
                    .is_none());
            } else {
                assert!(callbacks.prepare_attach(&manager, id, parent).is_none());
            }
            assert_eq!(callbacks.blocked.len(), 1);
        }
        let entity = actor(&manager, id);
        assert_eq!(
            (
                entity.current_behavior_context,
                entity.actor_animation_runtime,
                entity.collision.state_flags_at_0x08,
                entity.attached_to
            ),
            before
        );
        assert_eq!(tasks.registered_len(), count);
        assert_eq!(fx.pending_event_count(), pending);
        assert_eq!(
            fx.next_shared_retail_random_u16(),
            oracle.next_shared_retail_random_u16()
        );
        assert!(manager.pending_actor_deferred_destroy_ids().is_empty());
        assert!(matches!(&actor(&manager,parent).sub_j_attachment_runtime,
            RetailRuntimeValue::Known(Some(rows)) if rows.contains(id) == attached));
    }
}

#[v2k_test_support::retail_test]
fn live_cargo_attach_transfers_living_graphs_and_retires_terminal_people_and_workers() {
    for (level, kind) in [(19, 79), (24, 86), (34, 7), (49, 123)] {
        for dying in [false, true] {
            let (session, mut manager, mut fx) = native_fixture_with_player(level);
            manager.cleanup_pending_actor_deferred_destroys();
            let id = manager
                .iter_all()
                .find(|entity| entity.entity_type == kind)
                .unwrap()
                .id;
            let parent = manager
                .iter_all()
                .find(|entity| {
                    entity.id != id
                        && entity.active
                        && matches!(&entity.sub_j_attachment_runtime,
                    RetailRuntimeValue::Known(Some(rows)) if rows.is_empty() && rows.capacity() > 0)
                })
                .unwrap()
                .id;
            let mut tasks = SpecializedActorTaskScheduler::new();
            match kind {
                79 => {
                    tasks.adopt_intro2_type8(&mut manager);
                }
                7 | 86 => {
                    tasks.adopt_native_type86(&mut manager);
                }
                123 => {
                    tasks.adopt_native_type123(&mut manager);
                }
                _ => unreachable!(),
            }
            if dying {
                match kind {
                    79 => {
                        let owner = crate::intro2_type8::impact::run_intro2_type8_standard_death(
                            &mut manager,
                            id,
                            &mut fx,
                        )
                        .unwrap()
                        .publication
                        .unwrap();
                        tasks.register_intro2_type8(owner);
                    }
                    7 | 86 => {
                        let owner = crate::native_type86::impact::run_native_type86_standard_death(
                            &mut manager,
                            id,
                            &mut fx,
                        )
                        .unwrap()
                        .publication
                        .unwrap();
                        tasks.register_native_type86(owner);
                    }
                    123 => {
                        let owner =
                            crate::native_type123::impact::run_native_type123_standard_death(
                                &mut manager,
                                id,
                                &mut fx,
                            )
                            .unwrap()
                            .publication
                            .unwrap();
                        tasks.register_native_type123(owner);
                    }
                    _ => unreachable!(),
                }
            }
            assert!(completed(&mut tasks, &manager, id, kind));
            let family = tasks.family_for(id).unwrap();
            let count = tasks.registered_len();
            let old_task = actor(&manager, id)
                .actor_tasks
                .task_in_slot(ActorTaskSlot::Primary)
                .unwrap();
            fx.process_pending();
            fx.take_positional_sounds();
            let mut oracle = fx.fork_for_main_base_abort_transaction();
            let mut notifications = GameplayNotifications::new();
            {
                let mut callbacks = LiveCargoCallbacks {
                    scheduler: &mut tasks,
                    world_fx: &mut fx,
                    notifications: &mut notifications,
                    retail_tick: 5000,
                    terrain: session.cache.terrain(),
                    radar: None,
                    blocked: Vec::new(),
                };
                let plan = callbacks
                    .prepare_attach(&manager, id, parent)
                    .unwrap_or_else(|| panic!("type{kind} dying={dying}: {:?}", callbacks.blocked));
                let mut prefix_calls = 0;
                callbacks.commit_attach(&mut manager, plan, |manager| {
                    prefix_calls += 1;
                    // The production caller must publish Sub-J before 16700.
                    assert_eq!(actor(manager, id).attached_to, None);
                    let RetailRuntimeValue::Known(Some(rows)) =
                        &mut manager.entity_mut(parent).unwrap().sub_j_attachment_runtime
                    else {
                        panic!();
                    };
                    rows.append(id).unwrap();
                });
                assert_eq!(prefix_calls, 1);
                assert!(callbacks.blocked.is_empty());
            }
            assert_eq!(actor(&manager, id).attached_to, Some(parent));
            assert!(matches!(&actor(&manager,parent).sub_j_attachment_runtime,
                RetailRuntimeValue::Known(Some(rows)) if rows.contains(id)));
            assert_eq!(
                fx.next_shared_retail_random_u16(),
                oracle.next_shared_retail_random_u16()
            );
            if dying {
                assert_eq!(tasks.family_for(id), None);
                assert_eq!(tasks.registered_len(), count - 1);
                assert!(!completed(&mut tasks, &manager, id, kind));
                assert_eq!(
                    actor(&manager, id).actor_tasks.wrapper_flags(old_task),
                    None
                );
                for slot in ActorTaskSlot::IN_RETAIL_TICK_ORDER {
                    assert_eq!(actor(&manager, id).actor_tasks.task_in_slot(slot), None);
                }
                let RetailRuntimeValue::Known(Some(context)) =
                    actor(&manager, id).current_behavior_context
                else {
                    panic!();
                };
                let ActiveBehaviorStyle::Audited(style) = context.active_style() else {
                    panic!();
                };
                assert_eq!(style.frame_address, 0x004c7108);
                assert_eq!(manager.pending_actor_deferred_destroy_ids(), [id]);
                assert!(actor(&manager, id).active);
                assert_eq!(manager.cleanup_pending_actor_deferred_destroys(), [id]);
                assert!(!manager.iter_all().any(|entity| entity.id == id));
            } else {
                assert_eq!(tasks.family_for(id), Some(family));
                assert_eq!(tasks.registered_len(), count);
                // The retained owner authenticates the new relation publication,
                // not merely the old family tag or the pre-attach task ID.
                assert!(completed(&mut tasks, &manager, id, kind));
                assert_ne!(
                    actor(&manager, id)
                        .actor_tasks
                        .task_in_slot(ActorTaskSlot::Primary),
                    Some(old_task)
                );
                assert!(matches!(
                    actor(&manager, id)
                        .actor_tasks
                        .state_in_slot(ActorTaskSlot::Primary),
                    Some(ActorTaskRuntime::None)
                ));
                assert!(manager.pending_actor_deferred_destroy_ids().is_empty());
                assert!(manager.cleanup_pending_actor_deferred_destroys().is_empty());
                assert!(actor(&manager, id).active);
            }
        }
    }
}

/// `FUN_00416700` on a peer's body runs its style `+08`. A type born with
/// null-callback classes is attached through that route. A carried Type-9
/// person (classes 10, 6) is attached too: the peer copy keeps the CD70
/// style `+08`, so the projection is the relation row alone and the
/// effective attach state lands on the owner when its kind 13 record arrives.
#[test]
fn a_peer_body_is_carried_when_its_callback_is_null_or_it_is_a_person() {
    use v2k_formats::collision::BehaviorChoice;
    let choices = |classes: &[u32]| crate::entity_collision_state::EntityInitializerSpec {
        initializer_state_flags_raw: 0,
        common_axis_descriptor: Default::default(),
        behavior_rule_ref: 0,
        alternate_behavior_class_ref: 0,
        behavior_choices: classes
            .iter()
            .map(|&behavior_class_id| BehaviorChoice {
                weight_rule_id: 1,
                weight_multiplier: 1,
                behavior_class_id,
            })
            .collect(),
    };
    let mut metadata = vec![EntityTypeRuntimeMetadata::default(); 70];
    metadata[68].initializer = Some(choices(&[0]));
    metadata[9].initializer = Some(choices(&[10, 6]));
    let mut manager =
        EntityManager::from_entities_with_type_metadata_for_test(Vec::new(), metadata, false);
    let crate_id = manager.append_network_body(68, None, None).unwrap().id();
    let person = manager.append_network_body(9, None, None).unwrap().id();
    let mut tasks = SpecializedActorTaskScheduler::new();
    let mut fx = WorldFx::new();
    let mut notifications = GameplayNotifications::new();
    let mut callbacks = LiveCargoCallbacks {
        scheduler: &mut tasks,
        world_fx: &mut fx,
        notifications: &mut notifications,
        retail_tick: 0,
        terrain: None,
        radar: None,
        blocked: Vec::new(),
    };
    assert!(matches!(
        callbacks.prepare_attach(&manager, crate_id, 1),
        Some(CargoAttachPlan::Other(id, 1)) if id == crate_id
    ));
    // The person is carried too, through the CD70 peer-copy route: the same
    // `Other` projection, and no blocked row.
    assert!(matches!(
        callbacks.prepare_attach(&manager, person, 1),
        Some(CargoAttachPlan::Other(id, 1)) if id == person
    ));
    assert!(callbacks.blocked.is_empty());
}

/// `FUN_00447280` -> `FUN_00447590`: the dying craft's hold drops row by row,
/// each into its own Type93, before the wreck.
#[v2k_test_support::retail_test]
fn a_dying_craft_drops_everyone_aboard() {
    let (session, mut manager, mut fx) = native_fixture_with_player(19);
    manager.cleanup_pending_actor_deferred_destroys();
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.adopt_intro2_type8(&mut manager);
    let mut notifications = GameplayNotifications::new();
    let aboard: Vec<u32> = manager
        .iter_all()
        .filter(|entity| entity.entity_type == 79)
        .map(|entity| entity.id)
        .take(2)
        .collect();
    assert!(!aboard.is_empty());
    manager
        .player_sub_j_runtime_mut()
        .unwrap()
        .set_capacity_clamped(5);
    let mut callbacks = LiveCargoCallbacks {
        scheduler: &mut tasks,
        world_fx: &mut fx,
        notifications: &mut notifications,
        retail_tick: 5000,
        terrain: session.cache.terrain(),
        radar: None,
        blocked: Vec::new(),
    };
    for &id in &aboard {
        callbacks.attach_to_player(&mut manager, id).unwrap();
    }
    let mut hull = crate::player_hull::PlayerHull::default();
    hull.health_raw = 0;
    hull.dying = true;
    manager.sync_player_hull_collision_state(&hull);
    assert!(manager
        .begin_player_dying(PlayerCheckedDamageFrame {
            tasks: &mut tasks,
            hull: &mut hull,
            resources: &session.cache,
            world_fx: &mut fx,
            retail_tick: 5001,
            notifications: &mut notifications,
            extra_lives: 1,
        })
        .unwrap());
    assert!(manager.player_sub_j_runtime().unwrap().is_empty());
    for &id in &aboard {
        let proxy = actor(&manager, id).attached_to.expect("in a Type93");
        assert_eq!(
            actor(&manager, proxy).entity_type,
            CARGO_DROP_PROXY_ENTITY_TYPE
        );
    }
    let spawned = manager
        .take_cargo_proxy_events()
        .into_iter()
        .filter(|event| matches!(event, CargoProxyEvent::Spawned { .. }))
        .count();
    assert_eq!(spawned, aboard.len());
}
