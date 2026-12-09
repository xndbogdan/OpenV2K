use super::*;
use crate::{
    actor_task_dispatcher::ActorTaskRuntime,
    actor_task_owner::ActorTaskSlot,
    damage::DamagePacket,
    entity::{AuthoredPlayerArrival, AuthoredWorldConstruction, EntityConstructionResources},
    entity_collision_state::{
        EntityTypeRuntimeMetadata, RetailRuntimeValue, CHECKED_DAMAGE_ENABLED_STATE_BIT,
        DYING_STATE_BIT,
    },
    session::GameSession,
    specialized_actor_task_production::SpecializedActorTaskFamily,
};

struct Fixture {
    session: GameSession,
    manager: EntityManager,
    scheduler: SpecializedActorTaskScheduler,
    fx: WorldFx,
    notifications: GameplayNotifications,
    hull: PlayerHull,
}

fn fixture() -> Fixture {
    let data = v2k_test_support::retail_dir();
    assert!(data.join("PRELOAD.DAT").is_file(), "retail corpus required");
    let mut session = GameSession::init(&data).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(25, 1).unwrap();
    let metadata: Vec<_> = session
        .cache
        .global_entity_model_table()
        .iter()
        .enumerate()
        .map(|(kind, _)| {
            EntityTypeRuntimeMetadata::from_section12(
                session.cache.global_entity_type(kind).unwrap(),
            )
        })
        .collect();
    let mut fx = WorldFx::new();
    let mut manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            logical_world_index: 13,
            level: session.cache.level_desc().unwrap(),
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: session.cache.terrain(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| {
                    session.cache.global_model(id).map(|model| model.radius)
                }),
            },
            player_arrival: Some(AuthoredPlayerArrival {
                position_raw: [19_712, -500, 14_848],
                heading_raw: 0x4000,
            }),
            retail_tick: 0,
        },
        &mut fx,
    )
    .unwrap();
    assert!(
        manager.player().is_some(),
        "exercise the actual player-manager admission"
    );
    let mut scheduler = SpecializedActorTaskScheduler::new();
    scheduler.adopt_intro2_type8(&mut manager);
    scheduler.adopt_intro2_type66(&manager);
    scheduler.adopt_main_base(&manager);
    fx.process_pending();
    fx.take_positional_sounds();
    Fixture {
        session,
        manager,
        scheduler,
        fx,
        notifications: GameplayNotifications::new(),
        hull: PlayerHull::default(),
    }
}

fn template() -> RadialDamageTemplate {
    RadialDamageTemplate {
        inner_radius_raw: 8,
        outer_radius_raw: 16,
        impulse_raw: 0,
        packet: DamagePacket {
            channels: [2, 3],
            amounts_raw: [500, 6000],
        },
        trailing_raw: [0, 0],
    }
}

fn isolate(f: &mut Fixture, ids: &[u32]) {
    let other_ids: Vec<_> = f
        .manager
        .iter_all()
        .map(|entity| entity.id)
        .filter(|id| !ids.contains(id))
        .collect();
    for id in other_ids {
        f.manager
            .entity_mut(id)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .overwrite(CHECKED_DAMAGE_ENABLED_STATE_BIT, 0);
    }
}

fn deliver(
    f: &mut Fixture,
    origin_raw: [i16; 3],
    template: RadialDamageTemplate,
) -> PlayingRadialOutcome {
    f.scheduler.apply_playing_radial_damage(PlayingRadialFrame {
        resources: &mut f.session.cache,
        static_damage: &mut crate::static_damage::StaticDamageScheduler::new(),
        active_terminal_calls: Vec::new(),
        entities: &mut f.manager,
        player_hull: &mut f.hull,
        extra_lives: crate::entity_collision_state::RetailRuntimeValue::Known(2),
        origin_raw,
        template,
        world_fx: &mut f.fx,
        notifications: &mut f.notifications,
        retail_tick: 17,
    })
}

#[v2k_test_support::retail_test]
fn real_player_manager_radial_publishes_native_death_tasks_and_updates_player_hull() {
    for kind in [6, 8, 66] {
        let mut f = fixture();
        let target = f
            .manager
            .iter_all()
            .find(|entity| entity.entity_type == kind)
            .unwrap()
            .id;
        let player_id = f.manager.player().unwrap().id;
        isolate(&mut f, &[target, player_id]);
        let entity = f.manager.entity_mut(target).unwrap();
        let origin = entity.position_raw();
        // Prior damage is a live health value; birth/graph/basis/config receipts
        // remain untouched. This small real packet crosses the death boundary.
        entity.collision.health_raw = RetailRuntimeValue::Known(1);
        let primary = entity
            .actor_tasks
            .task_in_slot(ActorTaskSlot::Primary)
            .unwrap();
        let before_body = (
            entity.position_raw(),
            entity.physical_body_basis_q31,
            entity.model_slots,
        );
        let player = f.manager.player_mut().unwrap();
        player.set_motion_raw(origin, [0; 3]);
        player.collision.health_raw = RetailRuntimeValue::Known(f.hull.health_raw);
        player.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
        let RetailRuntimeValue::Known(profile) = player.collision.damage_profile else {
            panic!()
        };
        let expected_player_health = f.hull.health_raw - profile.filter(template().packet);
        assert!(expected_player_health > 0 && expected_player_health < f.hull.health_raw);
        let expected_order: Vec<_> = f
            .manager
            .retail_live_order_ids()
            .filter(|id| *id == target || *id == player_id)
            .collect();
        let mut expected_fx = f.fx.fork_for_main_base_abort_transaction();
        expected_fx.next_shared_retail_random_u16(); // 25730/257C0 selector or C3A0 Sub-A constructor.
        let outcome = deliver(&mut f, origin, template());
        assert!(outcome.blocked.is_none(), "type{kind}: {outcome:?}");
        assert_eq!(outcome.completed_target_ids, expected_order);
        assert_eq!(outcome.accepted_targets, 2);
        assert_eq!(f.hull.health_raw, expected_player_health);
        assert_eq!(
            f.manager.player().unwrap().collision.health_raw,
            RetailRuntimeValue::Known(expected_player_health)
        );
        assert_eq!(
            f.fx.next_shared_retail_random_u16(),
            expected_fx.next_shared_retail_random_u16()
        );
        let entity = f.manager.entity_mut(target).unwrap();
        assert_eq!(
            (
                entity.position_raw(),
                entity.physical_body_basis_q31,
                entity.model_slots
            ),
            before_body
        );
        assert_ne!(
            entity.actor_tasks.task_in_slot(ActorTaskSlot::Primary),
            Some(primary)
        );
        assert_eq!(entity.actor_tasks.wrapper_flags(primary), None);
        if kind == 8 {
            assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
            assert_eq!(
                entity.collision.state_flags_at_0x08.masked(DYING_STATE_BIT),
                RetailRuntimeValue::Known(DYING_STATE_BIT)
            );
            assert!(matches!(
                entity.actor_task_state(ActorTaskSlot::Primary),
                Some(ActorTaskRuntime::SharedRetarget(_))
            ));
            assert_eq!(
                f.scheduler.family_for(target),
                Some(SpecializedActorTaskFamily::Intro2Type8)
            );
        } else {
            assert_eq!(
                entity.collision.health_raw,
                RetailRuntimeValue::Known(10_000_000)
            );
            let RetailRuntimeValue::Known(Some(base)) = entity.base_factory_runtime else {
                panic!()
            };
            assert_eq!(base.progressive_death.elapsed_micros_raw, 1);
            assert_eq!(
                f.scheduler.family_for(target),
                Some(if kind == 6 {
                    SpecializedActorTaskFamily::MainBase
                } else {
                    SpecializedActorTaskFamily::Intro2Type66
                })
            );
        }
    }
}

#[v2k_test_support::retail_test]
fn later_native_custody_block_preserves_prior_factory_death_and_rng_once() {
    let mut f = fixture();
    let ids: Vec<_> = f
        .manager
        .iter_all()
        .filter(|entity| entity.entity_type == 66)
        .take(2)
        .map(|entity| entity.id)
        .collect();
    assert_eq!(ids.len(), 2);
    isolate(&mut f, &ids);
    let positions: Vec<_> = ids
        .iter()
        .map(|id| {
            let entity = f.manager.entity_mut(*id).unwrap();
            entity.collision.health_raw = RetailRuntimeValue::Known(1);
            entity.position_raw()
        })
        .collect();
    let before_primary = f
        .manager
        .entity_mut(ids[0])
        .unwrap()
        .actor_tasks
        .task_in_slot(ActorTaskSlot::Primary);
    f.scheduler
        .owners
        .retain(|owner| owner.entity_id() != ids[1]);
    let origin = std::array::from_fn(|axis| {
        positions[0][axis].wrapping_add(positions[1][axis].wrapping_sub(positions[0][axis]) / 2)
    });
    let mut expected_fx = f.fx.fork_for_main_base_abort_transaction();
    expected_fx.next_shared_retail_random_u16();
    let outcome = deliver(
        &mut f,
        origin,
        RadialDamageTemplate {
            inner_radius_raw: 30_000,
            outer_radius_raw: 32_767,
            ..template()
        },
    );
    assert!(
        matches!(outcome.blocked, Some(PlayingRadialBlock::Native(DynamicRadialLiveBlock {
        target_id, target_prefix_committed: false,
        reason: crate::entity::DynamicRadialLiveBlockReason::NativeActorMutationCustody, ..
    })) if target_id == ids[1]),
        "{outcome:?}"
    );
    assert_eq!(outcome.completed_target_ids, vec![ids[0]]);
    assert_eq!(
        f.manager.entity_mut(ids[0]).unwrap().collision.health_raw,
        RetailRuntimeValue::Known(10_000_000)
    );
    assert_ne!(
        f.manager
            .entity_mut(ids[0])
            .unwrap()
            .actor_tasks
            .task_in_slot(ActorTaskSlot::Primary),
        before_primary
    );
    assert_eq!(
        f.manager.entity_mut(ids[1]).unwrap().collision.health_raw,
        RetailRuntimeValue::Known(1)
    );
    assert_eq!(
        f.fx.next_shared_retail_random_u16(),
        expected_fx.next_shared_retail_random_u16()
    );
}

/// FUN_00419010 -> FUN_00419B50 runs from the factory's own 412DA0 visit
/// (lab: Intro2 tick 303, every draw inside body 04D80001's visit). Three
/// factories in a row in the live list are dying; two copies of one world
/// differ only in the middle one's clock, which crosses stage 31 this frame
/// in one copy and nothing in the other. Each explosion bundle queues a
/// sound whose rate is a fresh shared random number, so the bundles name
/// the stream's position at each visit: the first factory's are the same in
/// both copies, the last one's are shifted by the middle one's draws.
#[v2k_test_support::retail_test]
fn factory_progressive_death_draws_inside_its_own_walk_visit() {
    use crate::entity_scheduler::{
        COMMON_SCHEDULER_CALLBACK_ENABLED_STATE_BIT, SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT,
    };
    use crate::specialized_actor_task_production::{
        SpecializedActorTaskProductionFrame, SpecializedActorTaskWorld,
    };
    use crate::world_fx::COMMON_EXPLOSION_SOUND_ID;
    let run = |middle_clock_raw: i32| {
        let mut f = fixture();
        let factories: Vec<_> = f
            .manager
            .retail_live_order_ids()
            .filter(|id| {
                f.manager
                    .iter_all()
                    .any(|entity| entity.id == *id && entity.entity_type == 66)
            })
            .take(3)
            .collect();
        assert_eq!(factories.len(), 3);
        isolate(&mut f, &factories);
        for (index, &id) in factories.iter().enumerate() {
            let entity = f.manager.entity_mut(id).unwrap();
            entity.collision.health_raw = RetailRuntimeValue::Known(1);
            let origin = entity.position_raw();
            let outcome = deliver(&mut f, origin, template());
            assert_eq!(outcome.completed_target_ids, [id], "{outcome:?}");
            let entity = f.manager.entity_mut(id).unwrap();
            // Detailed and due now: no scheduler-prefix draws of its own.
            let bits = COMMON_SCHEDULER_CALLBACK_ENABLED_STATE_BIT
                | SCHEDULER_RANDOM_WAIT_DISABLED_STATE_BIT;
            entity.collision.state_flags_at_0x08.overwrite(bits, bits);
            entity.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
            entity.collision.callback_scheduler_accumulator_us_at_0x6c =
                RetailRuntimeValue::Known(0);
            let RetailRuntimeValue::Known(Some(base)) = &mut entity.base_factory_runtime else {
                panic!("native Sub-M")
            };
            assert_eq!(base.progressive_death.elapsed_micros_raw, 1);
            base.progressive_death.elapsed_micros_raw = if index == 1 {
                middle_clock_raw
            } else {
                3_090_001
            };
        }
        f.fx.process_pending();
        f.fx.take_positional_sounds();
        let pass = f.scheduler.tick(
            &mut f.manager,
            SpecializedActorTaskProductionFrame {
                world: SpecializedActorTaskWorld::Playing {
                    player_hull: &mut f.hull,
                    extra_lives: RetailRuntimeValue::Known(2),
                },
                hive_components: None,
                resources: &mut f.session.cache,
                world_fx: &mut f.fx,
                static_damage: &mut crate::static_damage::StaticDamageScheduler::new(),
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: 18,
                notification_phase:
                    crate::gameplay_notifications::GameplayNotificationPhase::Playing,
                main_base_abort_active: false,
            },
            &mut f.notifications,
        );
        assert!(pass.block.is_none());
        for (index, &id) in factories.iter().enumerate() {
            let RetailRuntimeValue::Known(Some(base)) =
                f.manager.entity_mut(id).unwrap().base_factory_runtime
            else {
                panic!("native Sub-M")
            };
            let clock_raw = if index == 1 {
                middle_clock_raw
            } else {
                3_090_001
            };
            assert_eq!(
                base.progressive_death.elapsed_micros_raw,
                clock_raw + 20_000,
                "the walk advanced factory {id}'s clock"
            );
        }
        f.fx.process_pending();
        let rates: Vec<_> =
            f.fx.take_positional_sounds()
                .into_iter()
                .filter(|sound| sound.sound_id == COMMON_EXPLOSION_SOUND_ID)
                .map(|sound| sound.frequency_q16)
                .collect();
        // One light and one sound per bundle, in order: the light names the
        // factory whose sphere it came from.
        assert_eq!(rates.len(), pass.explosion_lights.len());
        let centres: Vec<_> = factories
            .iter()
            .map(|id| f.manager.entity_mut(*id).unwrap().position_raw())
            .collect();
        let mut per_factory = [Vec::new(), Vec::new(), Vec::new()];
        for (light, rate) in pass.explosion_lights.iter().zip(rates) {
            let nearest = (0..3)
                .min_by_key(|&index| {
                    let dx = i64::from(light.x_raw) - i64::from(centres[index][0]);
                    let dz = i64::from(light.z_raw) - i64::from(centres[index][2]);
                    dx * dx + dz * dz
                })
                .unwrap();
            per_factory[nearest].push(rate);
        }
        per_factory
    };
    let [first, middle, last] = run(3_090_001);
    let [quiet_first, quiet_middle, quiet_last] = run(3_050_001);
    assert!(!middle.is_empty() && quiet_middle.is_empty());
    assert!(!first.is_empty() && !last.is_empty());
    assert_eq!(
        first, quiet_first,
        "the middle factory draws after the first one's visit"
    );
    assert_ne!(last, quiet_last, "and before the last one's");
}
