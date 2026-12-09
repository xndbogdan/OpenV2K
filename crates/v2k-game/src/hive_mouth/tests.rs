use super::*;
use crate::entity_collision_state::EntityTypeRuntimeMetadata;
use crate::hive_birth::{HiveEjectionSlot, HIVE_EJECTION_DELAY_US};
use crate::session::GameSession;

/// The lab's world 13 Hive (`0x04A30001`): Sub-N `+4C` set, its mouth at
/// `(BB80, FF00, 8180)` and its model's extent `0x180`.
const MOUTH: [i16; 3] = [-17536, -256, -32384];

fn world13() -> (GameSession, EntityManager, WorldFx) {
    let mut session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail PRELOAD");
    session.load_auxiliary_ovl(3, 1).expect("system overlay");
    let type_metadata = session
        .cache
        .global_entity_model_table()
        .iter()
        .copied()
        .enumerate()
        .map(|(entity_type, model_slots)| {
            session
                .cache
                .global_entity_type(entity_type)
                .map(EntityTypeRuntimeMetadata::from_section12)
                .unwrap_or(EntityTypeRuntimeMetadata {
                    model_slots,
                    ..EntityTypeRuntimeMetadata::default()
                })
        })
        .collect::<Vec<_>>();
    session.load_level_by_id(13, 1).expect("world 13");
    let mut world_fx = WorldFx::new();
    let manager = EntityManager::from_fresh_new_game_level_with_type_metadata(
        session.cache.level_desc().expect("world 13 descriptor"),
        &type_metadata,
        EntityConstructionResources::new(session.cache.terrain(), session.cache.terrain_objects()),
        0,
        &mut world_fx,
    )
    .expect("world 13 actors");
    (session, manager, world_fx)
}

/// Retail's lab moved the bodies `0x80` below the mouth with no velocity.
fn drop_in(manager: &mut EntityManager, id: u32, dx: i16) {
    manager
        .entity_mut(id)
        .unwrap()
        .set_motion_raw([MOUTH[0] + dx, MOUTH[1] - 0x80, MOUTH[2]], [0; 3]);
}

/// The mouth walk of one Hive visit of the lab's: 60000 us since the last.
fn visit(
    session: &mut GameSession,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    hull: &mut PlayerHull,
) -> HiveMouthPass {
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    apply_hive_mouth(
        hive,
        HiveMouthFrame {
            entities: manager,
            resources: &mut session.cache,
            static_damage: &mut StaticDamageScheduler::new(),
            player_hull: hull,
            world_fx,
            scheduler: &mut SpecializedActorTaskScheduler::new(),
            notifications: &mut GameplayNotifications::new(),
            retail_tick: 1697,
            elapsed_us: 60_000,
            extra_lives: 2,
            session_aborted: false,
        },
    )
}

fn motion(manager: &EntityManager, id: u32) -> ([u16; 3], [i16; 3], [u16; 3]) {
    let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
    (
        entity.position_raw().map(|word| word as u16),
        entity.velocity_raw(),
        entity
            .rotation_heading_pitch_roll_raw()
            .map(|word| word as u16),
    )
}

fn state(manager: &EntityManager, id: u32, bits: u32) -> RetailRuntimeValue<u32> {
    let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
    entity.collision.state_flags_at_0x08.masked(bits)
}

fn slots(manager: &EntityManager, hive: u32) -> [HiveEjectionSlot; 2] {
    *manager
        .iter_all()
        .find(|entity| entity.id == hive)
        .unwrap()
        .authored_radial_emitter
        .as_ref()
        .unwrap()
        .birth_runtime()
        .unwrap()
        .ejection_slots()
}

/// Retail's lab, world 13 pass 2199: the craft moved below the live Hive's
/// mouth dies on the Hive's visit (`FUN_00410C10`: its burst and death seed
/// take two words) and is thrown out (`FUN_0041C830`: three words, side
/// `0x25FF`) into a slot the visit's final `FUN_0041CA90` ages after the walk.
#[v2k_test_support::retail_test]
fn a_live_hives_mouth_kills_the_craft_and_throws_it_out() {
    let (mut session, mut manager, mut world_fx) = world13();
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    let craft = manager.player().expect("craft").id;
    drop_in(&mut manager, craft, 0);
    world_fx.set_shared_retail_random_state(0x05A0_76D9);
    let mut hull = PlayerHull::default();
    let pass = visit(&mut session, &mut manager, &mut world_fx, &mut hull);
    assert_eq!(
        pass.events,
        [
            HiveMouthEvent::Killed { hive, body: craft },
            HiveMouthEvent::Ejected {
                hive,
                body: craft,
                outcome: HiveEjectionOutcome::Launched { slot_index: 0 }
            }
        ]
    );
    assert_eq!(world_fx.shared_retail_random_state(), 0x52B5_F07C);
    assert_eq!(
        motion(&manager, craft),
        ([0xBBFF, 0x00B0, 0x8364], [149, 850, 181], [0, 0, 0])
    );
    assert!(hull.dying && hull.health_raw == 0);
    // Retail's state word 0x06078865 -> 0x06074865.
    assert_eq!(
        state(&manager, craft, 0xC000),
        RetailRuntimeValue::Known(DYING_STATE_BIT)
    );
    assert_eq!(
        slots(&manager, hive),
        [
            HiveEjectionSlot {
                child_handle: Some(craft),
                timer_us: HIVE_EJECTION_DELAY_US
            },
            HiveEjectionSlot::default()
        ]
    );
    // Thrown out, the craft is no longer in the mouth.
    assert!(visit(&mut session, &mut manager, &mut world_fx, &mut hull)
        .events
        .is_empty());
}

/// Retail's lab, world 13 pass 1900: a Type9 (no capability bit 3) and a
/// Type17 (bit 3) moved below the live mouth. The Type9 dies (one word) and
/// both are thrown out in walk order, each into its own slot; the Type17
/// keeps its health.
#[v2k_test_support::retail_test]
fn a_live_hives_mouth_kills_only_bodies_without_capability_bit_3() {
    let (mut session, mut manager, mut world_fx) = world13();
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    let order: Vec<_> = manager
        .iter_all()
        .map(|entity| (entity.id, entity.entity_type))
        .collect();
    let type9 = order.iter().find(|(_, kind)| *kind == 9).unwrap().0;
    let type17 = order
        .iter()
        .skip_while(|(id, _)| *id != type9)
        .find(|(_, kind)| *kind == 17)
        .expect("a Type17 after the Type9, as in retail's list")
        .0;
    let type17_health = manager
        .iter_all()
        .find(|entity| entity.id == type17)
        .unwrap()
        .collision
        .health_raw;
    drop_in(&mut manager, type9, 0x40);
    drop_in(&mut manager, type17, 0);
    world_fx.set_shared_retail_random_state(0x20CC_DB25);
    let mut hull = PlayerHull::default();
    let pass = visit(&mut session, &mut manager, &mut world_fx, &mut hull);
    let launched = |body, slot_index| HiveMouthEvent::Ejected {
        hive,
        body,
        outcome: HiveEjectionOutcome::Launched { slot_index },
    };
    assert_eq!(
        pass.events,
        [
            HiveMouthEvent::Killed { hive, body: type9 },
            launched(type9, 0),
            launched(type17, 1)
        ]
    );
    assert_eq!(world_fx.shared_retail_random_state(), 0x1E87_5D92);
    assert_eq!(
        motion(&manager, type9),
        ([0xBB32, 0x00B0, 0x8364], [-237, 850, 173], [0x8000, 0, 0])
    );
    assert_eq!(
        motion(&manager, type17),
        ([0xBAFA, 0x00AF, 0x8364], [-97, 850, 135], [0x8000, 0, 0])
    );
    assert_eq!(
        state(&manager, type9, 0xC000),
        RetailRuntimeValue::Known(DYING_STATE_BIT)
    );
    assert_eq!(
        state(&manager, type17, 0xC000),
        RetailRuntimeValue::Known(0)
    );
    assert_eq!(
        manager
            .iter_all()
            .find(|entity| entity.id == type17)
            .unwrap()
            .collision
            .health_raw,
        type17_health
    );
    assert!(!hull.dying);
    assert_eq!(
        slots(&manager, hive).map(|slot| (slot.child_handle, slot.timer_us)),
        [
            (Some(type9), HIVE_EJECTION_DELAY_US),
            (Some(type17), HIVE_EJECTION_DELAY_US)
        ]
    );
}

/// One actor pass (`FUN_00413500`) of world 13 in play: 60000 us.
fn actor_pass(
    session: &mut GameSession,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    scheduler: &mut SpecializedActorTaskScheduler,
    hull: &mut PlayerHull,
) -> crate::specialized_actor_task_production::SpecializedActorTaskProductionPass {
    use crate::specialized_actor_task_production::{
        HiveComponentProductionContext, SpecializedActorTaskProductionFrame,
        SpecializedActorTaskWorld,
    };
    let mut tally = crate::world_complete_results::WorldCompleteTally::default();
    scheduler.tick(
        manager,
        SpecializedActorTaskProductionFrame {
            world: SpecializedActorTaskWorld::Playing {
                player_hull: hull,
                extra_lives: RetailRuntimeValue::Known(2),
            },
            hive_components: Some(HiveComponentProductionContext {
                world_complete_tally: &mut tally,
            }),
            resources: &mut session.cache,
            world_fx,
            static_damage: &mut StaticDamageScheduler::new(),
            elapsed_micros: 60_000,
            global_elapsed_micros: 60_000,
            retail_tick: 1697,
            notification_phase: crate::gameplay_notifications::GameplayNotificationPhase::Playing,
            main_base_abort_active: false,
        },
        &mut GameplayNotifications::new(),
    )
}

/// The walk is the tail of the Hive's own visit in the actor pass: the
/// peasant before the Hive in the live list has had its own visit when the
/// walk kills and throws it out, the body after it is caught in the same
/// pass, and the same visit's final `FUN_0041CA90` ages both new slots to
/// retail's 440 000 (the lab's 60 000 us visit). Nothing moves either body
/// after the walk: both still sit where the ejection put them.
#[v2k_test_support::retail_test]
fn a_live_hives_mouth_walks_at_the_hives_place_in_the_actor_pass() {
    let (mut session, mut manager, mut world_fx) = world13();
    let mut scheduler = SpecializedActorTaskScheduler::new();
    scheduler
        .adopt_fresh_level1_type9_selected(&mut manager)
        .unwrap();
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    let order: Vec<u32> = manager.retail_live_order_ids().collect();
    let hive_at = order.iter().position(|id| *id == hive).unwrap();
    let kind = |id: &u32| {
        manager
            .iter_all()
            .find(|entity| entity.id == *id)
            .unwrap()
            .entity_type
    };
    // The peasant just before the Hive and the Type62 just after it.
    let earlier = order[..hive_at]
        .iter()
        .copied()
        .rfind(|id| kind(id) == 9)
        .unwrap();
    let later = order[hive_at + 1..]
        .iter()
        .copied()
        .find(|id| kind(id) == 62)
        .unwrap();
    drop_in(&mut manager, earlier, 0);
    drop_in(&mut manager, later, 0x40);
    let mut hull = PlayerHull::default();
    let pass = actor_pass(
        &mut session,
        &mut manager,
        &mut world_fx,
        &mut scheduler,
        &mut hull,
    );
    let launched = |body, slot_index| HiveMouthEvent::Ejected {
        hive,
        body,
        outcome: HiveEjectionOutcome::Launched { slot_index },
    };
    assert_eq!(
        pass.hive_mouth_events,
        [
            HiveMouthEvent::Killed {
                hive,
                body: earlier
            },
            launched(earlier, 0),
            HiveMouthEvent::Killed { hive, body: later },
            launched(later, 1)
        ]
    );
    // The peasant's own visit ran in this pass, before the Hive's.
    assert!(pass
        .outcomes
        .iter()
        .any(|outcome| format!("{outcome:?}").contains(&format!("entity_id: {earlier}"))));
    assert_eq!(
        slots(&manager, hive).map(|slot| (slot.child_handle, slot.timer_us)),
        [(Some(earlier), 440_000), (Some(later), 440_000)]
    );
    for body in [earlier, later] {
        let (position, velocity, _) = motion(&manager, body);
        assert_eq!((position[2], velocity[1]), (0x8364, 850), "body {body}");
        assert_eq!(
            state(&manager, body, 0xC000),
            RetailRuntimeValue::Known(DYING_STATE_BIT)
        );
    }
    assert!(!hull.dying);
}

/// Retail's lab, attract row 10 (world 24): the Hive `0x04700003` is placed
/// at `(5C00, F400, AA00)` from a spawn record whose Y is 0, and its mouth
/// (Sub-N `+54`) is `(5D80, F400, AB80)` from the world's start.
const MOUTH24: [i16; 3] = [23936, -3072, -21632];

/// Row 10's world as the demo builds it, with its craft; the craft and the
/// Hive whose mouth is [`MOUTH24`].
fn world24() -> (GameSession, EntityManager, WorldFx, u32, u32) {
    use crate::entity::{AttractCraftArrival, AttractWorld, AuthoredWorldConstruction};
    let row = crate::attract_demo::ATTRACT_ROWS[10];
    let mut session = GameSession::init(&v2k_test_support::retail_dir()).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(row.overlay_id(), 1).unwrap();
    let metadata: Vec<_> = (0..session.cache.global_entity_model_table().len())
        .map(|id| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    let terrain = session.cache.terrain().unwrap();
    let mut world_fx = WorldFx::new();
    let manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: session.cache.level_desc().unwrap(),
            logical_world_index: i32::from(row.logical_world),
            type_metadata: &metadata,
            player_arrival: None,
            retail_tick: 0,
            resources: EntityConstructionResources {
                terrain: Some(terrain),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
            },
        }
        .with_attract(
            0,
            AttractWorld {
                craft: Some(AttractCraftArrival {
                    position_raw: row.player_position_raw(terrain),
                    self_righting: 9,
                    sub_e_record: None,
                }),
            },
        ),
        &mut world_fx,
    )
    .unwrap();
    let craft = manager.attract_craft_id().unwrap();
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    (session, manager, world_fx, craft, hive)
}

/// `FUN_004381F0`'s `FUN_0041BC20` reads the placed body, so the mouth
/// takes the Hive's height, not its record's.
#[v2k_test_support::retail_test]
fn a_hives_mouth_takes_its_placed_height() {
    let (_, manager, _, _, hive) = world24();
    let entity = manager.iter_all().find(|entity| entity.id == hive).unwrap();
    assert_eq!(entity.position_raw(), [23552, -3072, -22016]);
    assert_eq!(manager.live_hive_mouth(hive), Some(MOUTH24));
}

/// Retail's lab, attract row 10 (world 24) pass 45403: the demo craft moved
/// `0x100` below the live Hive's mouth dies on the Hive's visit as the
/// player's craft does (`FUN_00410C10`, `FUN_0040DB80`, `FUN_00447280`: the
/// burst and the controller's seed take two words, then D9, which
/// `FUN_00456900` refuses) and is thrown out (`FUN_0041C830`: three words).
/// Its slot-0 timed object then runs out on the visit 151 ticks later
/// (`FUN_004478E0` stages it), and the walk's sweep frees it.
#[v2k_test_support::retail_test]
fn a_live_hives_mouth_kills_the_attract_craft_as_the_players() {
    use crate::intro2_flyers_live::{
        tick_intro2_flyer_scheduler_owner, Intro2FlyerFrame, Intro2FlyerSchedulerOwner,
        Intro2FlyerSchedulerProductionOutcome,
    };
    let (mut session, mut manager, mut world_fx, craft, hive) = world24();
    let owner = Intro2FlyerSchedulerOwner::adopt_published(
        manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap(),
    )
    .unwrap();
    manager
        .entity_mut(craft)
        .unwrap()
        .set_motion_raw([MOUTH24[0], MOUTH24[1] - 0x100, MOUTH24[2]], [0; 3]);
    world_fx.set_shared_retail_random_state(0x691B_6DF9);
    let mut hull = PlayerHull::default();
    let pass = apply_hive_mouth(
        hive,
        HiveMouthFrame {
            entities: &mut manager,
            resources: &mut session.cache,
            static_damage: &mut StaticDamageScheduler::new(),
            player_hull: &mut hull,
            world_fx: &mut world_fx,
            scheduler: &mut SpecializedActorTaskScheduler::new(),
            notifications: &mut GameplayNotifications::new(),
            retail_tick: 35820,
            elapsed_us: 40_000,
            extra_lives: 0,
            session_aborted: false,
        },
    );
    assert_eq!(
        pass.events,
        [
            HiveMouthEvent::Killed { hive, body: craft },
            HiveMouthEvent::Ejected {
                hive,
                body: craft,
                outcome: HiveEjectionOutcome::Launched { slot_index: 0 }
            }
        ]
    );
    // 410C10's entry, then 41C830's exit.
    assert_eq!(world_fx.shared_retail_random_state(), 0x6B1B_DD1C);
    assert_eq!(
        motion(&manager, craft),
        (
            [23808, -2672, -21148].map(|word: i16| word as u16),
            [-151, 850, 27],
            [0x8000, 0, 0]
        )
    );
    // Retail's state word 0x00278825 -> 0x00274825.
    assert_eq!(
        state(&manager, craft, 0xC000),
        RetailRuntimeValue::Known(DYING_STATE_BIT)
    );
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        panic!("style");
    };
    assert_eq!(context.active_style().style_address(), 0x004C_DAA8);
    assert_eq!(entity.model_index, entity.model_in_slot(1));
    assert!(!hull.dying);

    // The wreck's visits: slot 0's 3000 ms run out, then 4478E0 stages it.
    let mut owner = Some(owner);
    let mut visits = 0;
    let mut tick = 35820;
    let mut expired = false;
    while let Some(current) = owner.take() {
        tick += 1;
        visits += 1;
        assert!(visits < 200, "the wreck never expired");
        let result = tick_intro2_flyer_scheduler_owner(
            &mut manager,
            current,
            Intro2FlyerFrame {
                resources: &session.cache,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: tick,
            },
            &mut world_fx,
        );
        match result.outcome {
            Intro2FlyerSchedulerProductionOutcome::CraftWreckVisit { expired: now, .. } => {
                expired = now
            }
            Intro2FlyerSchedulerProductionOutcome::SchedulerWaiting { .. } => {}
            other => panic!("visit {visits}: {other:?}"),
        }
        owner = result.retained_owner;
    }
    assert!(expired);
    // Retail's demo went to the frontend 151 ticks after this death.
    assert_eq!(visits, 151);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.rotation_heading_pitch_roll_raw(), [-0x8000, 0, 0]);
    assert!(manager
        .cleanup_pending_actor_deferred_destroys()
        .contains(&craft));
    assert_eq!(manager.attract_craft_id(), None);
}
