use super::*;
use crate::{
    actor_task_dispatcher::ActorTaskRuntime,
    actor_task_owner::ActorTaskSlot,
    intro2_flyers_live::{
        tick_intro2_flyer_scheduler_owner, Intro2FlyerFrame, Intro2FlyerSchedulerProductionOutcome,
    },
    native_flying_surface_contact::{
        publish_native_flying_standard_death, NativeFlyingSurfaceDeathPublication,
    },
    session::GameSession,
};

fn fixture() -> (GameSession, EntityManager, WorldFx, HiveBirthRequest) {
    let data = v2k_test_support::retail_dir();
    assert!(
        data.join("PRELOAD.DAT").is_file(),
        "normal-tier corpus required"
    );
    let mut session = GameSession::init(&data).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(13, 1).unwrap();
    let rows: Vec<_> = session
        .cache
        .global_entity_model_table()
        .iter()
        .enumerate()
        .map(|(id, _)| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    let mut fx = WorldFx::new();
    let manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: session.cache.level_desc().unwrap(),
            logical_world_index: 1,
            type_metadata: &rows,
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
        .entities
        .iter()
        .find(|entity| entity.entity_type == 67)
        .unwrap();
    let request = HiveBirthRequest {
        entity_type: 15,
        position_raw: hive.position_raw(),
        objective: true,
        source_id: hive.id,
    };
    (session, manager, fx, request)
}

fn context(session: &GameSession) -> NativeHiveChildConstructionContext<'_> {
    NativeHiveChildConstructionContext {
        resources: EntityConstructionResources::new(
            session.cache.terrain(),
            session.cache.terrain_objects(),
        ),
        retail_tick: 123,
        waves_enabled: true,
    }
}

#[v2k_test_support::retail_test]
fn hive_wasp_actual_native_append_retains_body_process_history_and_class7() {
    let (session, mut manager, mut fx, request) = fixture();
    let RetailRuntimeValue::Known(ordinal) = manager.next_common_body_ordinal() else {
        panic!()
    };
    let seed = fx.next_sub_d_allocation_seed();
    let before_count = manager.entities.len();
    let mut expected = fx.fork_for_main_base_abort_transaction();
    let words: Vec<_> = (0..4)
        .map(|_| expected.next_shared_retail_random_u16())
        .collect();
    let owner = manager
        .append_native_hive_child(request, context(&session), &mut fx)
        .unwrap();
    let child = manager.entities.last().unwrap();
    assert_eq!(child.id, owner.entity_id());
    assert_eq!(manager.entities.len(), before_count + 1);
    assert_eq!(child.authored_spawn_index, None);
    assert_eq!(child.position_raw(), request.position_raw);
    assert_eq!(child.velocity_raw(), [0; 3]);
    assert_eq!(child.rotation_heading_pitch_roll_raw(), [0; 3]);
    assert_eq!(
        child.construction_stamp_at_0xb4,
        RetailRuntimeValue::Known(0x400_u16.wrapping_add(ordinal))
    );
    assert_eq!(
        manager.next_common_body_ordinal(),
        RetailRuntimeValue::Known(ordinal.wrapping_add(1))
    );
    assert_eq!(fx.next_sub_d_allocation_seed(), seed.wrapping_add(1));
    assert_eq!(
        child
            .intro2_flyer_frame_owner
            .unwrap()
            .sub_d_frame_owner
            .classifier_cache()
            .stagger_counter(),
        seed
    );
    let RetailRuntimeValue::Known(Some(sub_g)) = child.sub_g_06070_runtime else {
        panic!()
    };
    assert_eq!(
        sub_g.randomized_target_raw_at_0x38(),
        RetailRuntimeValue::Known(100 + i32::from(words[3] >> 8))
    );
    assert_eq!(
        fx.next_shared_retail_random_u16(),
        expected.next_shared_retail_random_u16()
    );
    assert_eq!(
        child.collision.recent_relation_id_at_0x60,
        RetailRuntimeValue::Known(None),
        "1BEB0 source suffix has not run"
    );
    assert_eq!(child.attached_to, None);
    assert_eq!(
        child.collision.state_flags_at_0x08.masked(0x0100_0000),
        RetailRuntimeValue::Known(0x0100_0000)
    );
    assert!(matches!(
        child.actor_task_state(ActorTaskSlot::Primary),
        Some(ActorTaskRuntime::SharedRetarget(_))
    ));
    assert!(matches!(
        child.actor_task_state(ActorTaskSlot::Secondary),
        Some(ActorTaskRuntime::TargetAcquisition(_))
    ));
    assert!(crate::intro2_flyers_live::flyer_manager_identity_authenticates(&manager, child.id));
}

#[v2k_test_support::retail_test]
fn hive_wasp_unowned_type_metadata_or_resource_rejects_without_body_sub_d_rng_or_list() {
    let (session, manager, mut fx, request) = fixture();
    for case in 0..4 {
        let mut manager = manager.fork_for_main_base_abort_transaction();
        let before_count = manager.entities.len();
        let before_stamp = manager.next_common_body_ordinal();
        let before_id = manager.next_entity_id;
        let before_seed = fx.next_sub_d_allocation_seed();
        let mut expected = fx.fork_for_main_base_abort_transaction();
        let mut request = request;
        let mut context = context(&session);
        match case {
            // The craft (Type46) has no native Hive constructor.
            0 => request.entity_type = 46,
            1 => {
                manager.type_metadata[15].projectile_emitter_descriptor =
                    RetailRuntimeValue::Unresolved
            }
            2 => context.resources.terrain = None,
            3 => manager.common_body_stamps = None,
            _ => unreachable!(),
        }
        let after_override_stamp = manager.next_common_body_ordinal();
        assert!(
            manager
                .append_native_hive_child(request, context, &mut fx)
                .is_err(),
            "case {case}"
        );
        assert_eq!(manager.entities.len(), before_count);
        assert_eq!(manager.next_entity_id, before_id);
        assert_eq!(manager.next_common_body_ordinal(), after_override_stamp);
        if case != 3 {
            assert_eq!(after_override_stamp, before_stamp);
        }
        assert_eq!(fx.next_sub_d_allocation_seed(), before_seed);
        assert_eq!(
            fx.next_shared_retail_random_u16(),
            expected.next_shared_retail_random_u16()
        );
    }
}

#[v2k_test_support::retail_test]
fn hive_wasp_native_source_suffix_runs_class7_and_quiet_death_clears_tasks() {
    let (session, mut manager, mut fx, request) = fixture();
    let owner = manager
        .append_native_hive_child(request, context(&session), &mut fx)
        .unwrap();
    let NativeHiveNewborn::Flyer(owner) = owner else {
        panic!("Type15 births a Wasp owner");
    };
    let id = owner.entity_id();
    for entity in &mut manager.entities {
        if entity.id != id {
            entity.collision.state_flags_at_0x08 = RetailStateWord::exact(0);
        }
    }
    let child = manager.entity_mut(id).unwrap();
    child.collision.recent_relation_id_at_0x60 = RetailRuntimeValue::Known(Some(request.source_id));
    child.set_position_raw([request.position_raw[0], 400, request.position_raw[2]]);
    crate::entity_view_detail::RetailViewDetailContext::from_raw(
        child.position_raw().map(i32::from),
        0,
        (52, 30),
    )
    .publish(
        child.position_raw(),
        &mut child.collision.state_flags_at_0x08,
    );
    let tick = tick_intro2_flyer_scheduler_owner(
        &mut manager,
        owner,
        Intro2FlyerFrame {
            resources: &session.cache,
            elapsed_micros: 20_000,
            global_elapsed_micros: 20_000,
            retail_tick: 123,
        },
        &mut fx,
    );
    assert!(
        matches!(
            tick.outcome,
            Intro2FlyerSchedulerProductionOutcome::B6c0Visit { .. }
        ),
        "{:?}",
        tick.outcome
    );
    assert!(tick.retained_owner.is_some());
    let child = manager.entity_mut(id).unwrap();
    assert_eq!(
        child.collision.recent_relation_id_at_0x60,
        RetailRuntimeValue::Known(Some(request.source_id))
    );
    let death = publish_native_flying_standard_death(&mut manager, id, &mut fx).unwrap();
    assert!(
        matches!(death.publication, Some(NativeFlyingSurfaceDeathPublication::QuietDeath(lease)) if lease.entity_id == id)
    );
    assert!(manager.pending_actor_deferred_destroy_ids().contains(&id));
    let child = manager.entity_mut(id).unwrap();
    assert_eq!(child.collision.health_raw, RetailRuntimeValue::Known(0));
    assert_eq!(
        child.collision.constructor_sound_attachment_id_at_0x8c,
        RetailRuntimeValue::Known(None)
    );
    assert!(ActorTaskSlot::IN_RETAIL_TICK_ORDER
        .into_iter()
        .all(|slot| child.actor_tasks.task_in_slot(slot).is_none()));
}

/// Each worker row's own Hive births its worker through the shared native
/// constructor, seeing the whole live list, and the owner keeps it ticking.
#[v2k_test_support::retail_test]
fn hive_workers_take_the_authored_constructor_with_a_zeroed_record() {
    use crate::{
        gameplay_notifications::{GameplayNotificationPhase, GameplayNotifications},
        specialized_actor_task_production::{
            SpecializedActorTaskProductionFrame, SpecializedActorTaskScheduler,
            SpecializedActorTaskWorld,
        },
        static_damage::StaticDamageScheduler,
    };
    for (level, hive_spawn, entity_type) in [
        (25, 86, 8),
        (27, 40, 91),
        (28, 2, 90),
        (29, 0, 79),
        (41, 1, 116),
    ] {
        let (mut session, mut manager, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(level);
        let hive = manager
            .entities
            .iter()
            .find(|entity| entity.authored_spawn_index == Some(hive_spawn))
            .unwrap();
        assert_eq!(hive.entity_type, 67, "world{level}");
        let request = HiveBirthRequest {
            entity_type,
            position_raw: hive.position_raw(),
            objective: false,
            source_id: hive.id,
        };
        let before = manager.entities.len();
        let newborn = manager
            .append_native_hive_child(request, context(&session), &mut fx)
            .unwrap_or_else(|block| panic!("world{level} Type{entity_type}: {block:?}"));
        let NativeHiveNewborn::Worker(owner) = newborn else {
            panic!("world{level}: {newborn:?}");
        };
        assert_eq!(manager.entities.len(), before + 1);
        let child = manager.entities.last().unwrap();
        assert_eq!(child.id, owner.entity_id());
        assert_eq!(child.entity_type, entity_type);
        assert_eq!(child.authored_spawn_index, None);
        assert_eq!(child.rotation_heading_pitch_roll_raw(), [0; 3]);
        assert!(
            crate::intro2_type8::intro2_type8_manager_allocation_authenticates(&manager, child.id)
        );
        let id = child.id;
        let mut tasks = SpecializedActorTaskScheduler::new();
        tasks.adopt_intro2_type8(&mut manager);
        tasks.register_intro2_type8(owner);
        let mut static_damage = StaticDamageScheduler::new();
        let mut notifications = GameplayNotifications::new();
        for t in 1..=100u32 {
            let pass = tasks.tick(
                &mut manager,
                SpecializedActorTaskProductionFrame {
                    world: SpecializedActorTaskWorld::Cinematic,
                    hive_components: None,
                    notification_phase: GameplayNotificationPhase::Playing,
                    resources: &mut session.cache,
                    world_fx: &mut fx,
                    static_damage: &mut static_damage,
                    elapsed_micros: 20_000,
                    global_elapsed_micros: t * 20_000,
                    retail_tick: t,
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
                assert!(
                    outcome.entity_id() != id || !format!("{outcome:?}").contains("Block"),
                    "world{level} tick{t}: {outcome:?}"
                );
            }
        }
        assert!(manager.entities.iter().any(|entity| entity.id == id));
    }
}

/// World24's Hive30 births Type94 (an objective row) through its ordinary
/// constructor with a zeroed record; the owner adopts the allocation.
#[v2k_test_support::retail_test]
fn hive_type94_takes_its_ordinary_constructor_with_a_zeroed_record() {
    let (session, mut manager, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(24);
    let hive = manager
        .entities
        .iter()
        .find(|entity| entity.authored_spawn_index == Some(30))
        .unwrap();
    assert_eq!(hive.entity_type, 67);
    let request = HiveBirthRequest {
        entity_type: 94,
        position_raw: hive.position_raw(),
        objective: true,
        source_id: hive.id,
    };
    let newborn = manager
        .append_native_hive_child(request, context(&session), &mut fx)
        .unwrap();
    let NativeHiveNewborn::Type94(owner) = newborn else {
        panic!("{newborn:?}");
    };
    let child = manager.entities.last().unwrap();
    assert_eq!(child.id, owner.entity_id());
    assert_eq!(child.authored_spawn_index, None);
    assert!(crate::intro2_type94::type94_manager_allocation_authenticates(&manager, child.id));
    // The objective bit reaches 104B0's spawn-parameter state.
    assert_eq!(
        child.collision.state_flags_at_0x08.masked(0x0100_0000),
        RetailRuntimeValue::Known(0x0100_0000)
    );
}

/// A player's shot reaches a Hive-born bat in a playing world, and its Tumble
/// meets the ground and finishes through the playing blast.
#[v2k_test_support::retail_test]
fn a_shot_hive_born_bat_falls_and_blows_up_in_a_playing_world() {
    use crate::{
        damage::DamagePacket,
        intro2_flyer_contacts::resolve_native_flyer_contacts_with_playing,
        native_actor_capture::pair::PlayingPlayerContact,
        shared_actor_impact::{
            apply_playing_actor_particle_hit, PlayingActorImpactFrame, SharedActorImpactOutcome,
        },
        world_fx::{BallisticDamageRequest, ParticleEntityImpact},
    };
    let (mut session, mut manager, mut fx, mut request) = fixture();
    request.entity_type = 57;
    let [x, _, z] = request.position_raw;
    let ground = session
        .cache
        .terrain()
        .unwrap()
        .cell(usize::from((x as u16) >> 8), usize::from((z as u16) >> 8))
        .map(|cell| i16::from(cell.height as i8) * 32)
        .unwrap();
    let id = manager
        .append_native_hive_child(request, context(&session), &mut fx)
        .unwrap()
        .entity_id();
    // Only the bat is in the blast: nothing else here has a scheduler owner.
    for other in &mut manager.entities {
        if other.id != id {
            other.collision.state_flags_at_0x08 = RetailStateWord::exact(0);
        }
    }
    let mut tasks = crate::specialized_actor_task_production::SpecializedActorTaskScheduler::new();
    assert_eq!(tasks.adopt_intro2_type57(&manager), 1);
    let mut notifications = crate::gameplay_notifications::GameplayNotifications::new();
    let mut static_damage = crate::static_damage::StaticDamageScheduler::new();
    let mut hull = crate::player_hull::PlayerHull::default();
    let outcome = apply_playing_actor_particle_hit(
        PlayingActorImpactFrame {
            resources: &mut session.cache,
            entities: &mut manager,
            world_fx: &mut fx,
            scheduler: &mut tasks,
            notifications: &mut notifications,
            static_damage: &mut static_damage,
            player_hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
            retail_tick: 200,
        },
        ParticleEntityImpact {
            no_packet: false,
            source_particle_class: 38,
            impact_position_argument_va: 0,
            target_entity_id: id,
            position_world: [0.0; 3],
            velocity_raw: [0, 0, 8192],
            damage: Some(BallisticDamageRequest {
                packet: DamagePacket {
                    channels: [1, 0],
                    amounts_raw: [24_000, 0],
                },
                source_entity_type_at_birth: Some(46),
                source_owner_id: Some(1),
            }),
        },
    );
    let Some(SharedActorImpactOutcome::Type57(outcome)) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(
        matches!(
            &outcome,
            crate::intro2_type57::Intro2Type57ImpactOutcome::Applied(_)
        ),
        "{outcome:?}"
    );
    let bat = manager.entity_mut(id).unwrap();
    assert_eq!(bat.collision.health_raw, RetailRuntimeValue::Known(0));
    bat.set_position_raw([x, ground, z]);
    bat.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
    let contacts = resolve_native_flyer_contacts_with_playing(
        &mut crate::intro2_contacts::Intro2ContactFrame {
            entities: &mut manager,
            resources: &mut session.cache,
            actor_tasks: &mut tasks,
            world_fx: &mut fx,
            static_damage: &mut static_damage,
            notifications: &mut notifications,
            retail_tick: 220,
        },
        id,
        Some(PlayingPlayerContact {
            craft: None,
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(3),
        }),
    );
    assert!(!contacts.blocks_later_contacts(), "{contacts:?}");
    let report = format!("{contacts:?}");
    assert!(report.contains("radial: Playing"), "{report}");
    assert!(report.contains("finalized: true"), "{report}");
}

/// One authored creature row born by its Hive, with retail's values: the
/// ejected body, then its pose after the 41st visit.
struct RetailHiveBirth {
    level: u32,
    entity_type: u32,
    clock: u32,
    /// Retail's RNG word before construction, ejection and the delay draw.
    words: [u32; 3],
    /// Retail's RNG word before each of visits 2..=41.
    visits: [u32; 40],
    health: i32,
    /// Ejected position and velocity.
    ejected: [[i16; 3]; 2],
    /// `+B2` as the first visit reads it: retail leaves allocator residue
    /// there, the port a zero.
    residue_b2: Option<u16>,
    /// Position, velocity and heading/pitch/roll after visit 41.
    pose: [[i16; 3]; 3],
}

fn assert_retail_hive_birth(retail: RetailHiveBirth) {
    use crate::gameplay_notifications::{GameplayNotificationPhase, GameplayNotifications};
    use crate::hive_birth::{HiveBirthAttempt, HiveBirthHost, HiveEjectionRequest};
    use crate::specialized_actor_task_production::{
        SpecializedActorTaskProductionFrame, SpecializedActorTaskScheduler,
        SpecializedActorTaskWorld,
    };
    let (mut session, mut manager, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(retail.level);
    let hive = manager.iter_all().find(|e| e.entity_type == 67).unwrap();
    let (hive, position_raw) = (hive.id, hive.position_raw());
    let mut runtime = manager
        .entity_mut(hive)
        .unwrap()
        .authored_radial_emitter
        .as_mut()
        .unwrap()
        .take_birth_runtime()
        .unwrap();
    let word = |fx: &WorldFx| {
        fx.fork_for_main_base_abort_transaction()
            .next_shared_retail_random_u16()
    };
    let at = |state: u32| {
        let mut fx = WorldFx::new();
        fx.set_shared_retail_random_state(state);
        word(&fx)
    };
    fx.set_shared_retail_random_state(retail.words[0]);
    let extent = |id| session.cache.global_model(id).map(|model| model.radius);
    macro_rules! host {
        () => {
            crate::entity::HiveBirthManagerHost::new(
                &mut manager,
                crate::entity::HiveBirthManagerContext {
                    resources: EntityConstructionResources {
                        terrain: session.cache.level_terrain(),
                        terrain_objects: session.cache.terrain_objects(),
                        model_extent_raw: Some(&extent),
                    },
                    retail_tick: retail.clock,
                    waves_enabled: RetailRuntimeValue::Known(true),
                },
                &mut fx,
            )
        };
    }
    let mut host = host!();
    let attempt = host.construct_hive_child(HiveBirthRequest {
        entity_type: retail.entity_type,
        position_raw,
        objective: true,
        source_id: hive,
    });
    let Ok(HiveBirthAttempt::Created(child)) = attempt else {
        panic!("{attempt:?}");
    };
    host.publish_hive_child_source(child, hive);
    let newborn = host.take_newborn_owners().pop().unwrap();
    drop(host);
    assert_eq!(word(&fx), at(retail.words[1]));
    let mut host = host!();
    runtime
        .eject_child(
            HiveEjectionRequest {
                source_id: hive,
                child_handle: child,
            },
            &mut host,
        )
        .unwrap();
    drop(host);
    assert_eq!(word(&fx), at(retail.words[2]));

    let body = manager.entity_mut(child).unwrap();
    assert_eq!(
        body.collision.health_raw,
        RetailRuntimeValue::Known(retail.health)
    );
    assert_eq!([body.position_raw(), body.velocity_raw()], retail.ejected);
    if let Some(residue) = retail.residue_b2 {
        body.collision.animation_offset_at_0xb2 = RetailRuntimeValue::Known(residue);
    }
    let others: Vec<u32> = manager
        .iter_all()
        .map(|e| e.id)
        .filter(|&id| id != child)
        .collect();
    for id in others {
        manager.entity_mut(id).unwrap().active = false;
    }
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_native_newborn(newborn);
    let mut static_damage = crate::static_damage::StaticDamageScheduler::new();
    let mut notifications = GameplayNotifications::new();
    for visit in 0..=retail.visits.len() {
        if visit > 0 {
            fx.set_shared_retail_random_state(retail.visits[visit - 1]);
            // Retail's view pass has cleared the birth's view bits by now.
            let body = manager.entity_mut(child).unwrap();
            body.collision.state_flags_at_0x08.overwrite(0x0600_0000, 0);
        }
        let retail_tick = retail.clock + visit as u32;
        let pass = tasks.tick(
            &mut manager,
            SpecializedActorTaskProductionFrame {
                world: SpecializedActorTaskWorld::Cinematic,
                hive_components: None,
                notification_phase: GameplayNotificationPhase::Playing,
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut static_damage,
                elapsed_micros: 20_000,
                global_elapsed_micros: retail_tick.into(),
                retail_tick,
                main_base_abort_active: false,
            },
            &mut notifications,
        );
        assert!(pass.block.is_none(), "visit {visit}: {:?}", pass.block);
    }
    let body = manager.entity_mut(child).unwrap();
    assert_eq!(
        [
            body.position_raw(),
            body.velocity_raw(),
            body.rotation_heading_pitch_roll_raw()
        ],
        retail.pose
    );
}

const HIVE_TYPE28_RNG: [u32; 40] = [
    0x8cc3f10a, 0x31b17471, 0x9a7f3abc, 0x435de929, 0xc5af81c6, 0x5ad3dfad, 0x12bc5ade, 0x1fb322a6,
    0x2216888f, 0x59f710bd, 0x82473639, 0x58c11ae8, 0x4ace5a76, 0xc34e6871, 0x6cfdf44c, 0xc96369ee,
    0x2e5057e0, 0x2ef43606, 0x551566ce, 0xc1b7af34, 0x106c00ad, 0x04e95343, 0x5249e7a6, 0xc93a8616,
    0x141941fa, 0x9963985a, 0x5f37c774, 0x924d0cf9, 0x8d13f7a1, 0x364c5caa, 0xb0244856, 0x58cde288,
    0xe0d6d879, 0xa52cafac, 0x83a13c4e, 0x7630d881, 0xa327aa1f, 0xac69d87c, 0xa0674908, 0xcc7b905d,
];
const HIVE_TYPE31_RNG: [u32; 40] = [
    0xa3bb4398, 0x45a9a572, 0x39bb9f61, 0x2bd676bc, 0xfbb0925c, 0x67655c56, 0xf71c8f06, 0xe88a3e37,
    0xca84fc1d, 0xc2bdbaa9, 0x80e01468, 0xd0ca77b2, 0x6d39f939, 0xc8a6e156, 0xf4d2569c, 0xd6206296,
    0xde62dd1d, 0xe714577a, 0xc0719164, 0x9f3dc104, 0x6a1d966a, 0x8230d429, 0x7b7c95a2, 0x471c3115,
    0x4a84be1d, 0xba032182, 0xa537d65d, 0xa739cbd0, 0xbce6f071, 0xf1b7fcd4, 0xd2a5025b, 0x8dcee34a,
    0xd3b14828, 0xbe9c6658, 0xe2ee2b2a, 0x936743c2, 0x6b352171, 0x82f1578c, 0xfca03117, 0x95527388,
];
const HIVE_TYPE30_RNG: [u32; 40] = [
    0xf9a8f7f5, 0x9f8ec82d, 0x74629d46, 0x81b0193d, 0x5791ad5d, 0x8e5533df, 0x522dae6a, 0x9f0b6e1f,
    0xb51dada2, 0xc119cbaf, 0xeee7979b, 0xc698eabb, 0xe2c73af8, 0xd1f3d0ae, 0x74f64477, 0x70cb669b,
    0xd1fc17e0, 0xdaa3ce8e, 0xa6f4170a, 0x7b122ac4, 0xb9f7deda, 0x83360c83, 0xc3b5680d, 0xc0e263c1,
    0xc59132e0, 0xeabf3c78, 0x24347593, 0xf13bc79d, 0x70641e2f, 0xe7e88d99, 0xbae11c25, 0x3673bcf2,
    0x5ccf7114, 0x321f01b2, 0xf212fd6f, 0xc7325f27, 0xa75ae9ca, 0xc92229bf, 0x2cb2309c, 0x3250ca59,
];

#[v2k_test_support::retail_test]
fn world_16_type28_hive_birth_matches_retail() {
    assert_retail_hive_birth(RetailHiveBirth {
        level: 16,
        entity_type: 28,
        clock: 6020,
        words: [0x878e_f5b2, 0x062d_098f, 0xec92_ed40],
        visits: HIVE_TYPE28_RNG,
        health: 5000,
        ejected: [[22954, -309, 29796], [-98, 850, 146]],
        residue_b2: Some(0x2000),
        pose: [[22588, -167, 29755], [-531, -364, -98], [-30805, 532, -469]],
    });
}

#[v2k_test_support::retail_test]
fn world_38_type31_hive_birth_matches_retail() {
    assert_retail_hive_birth(RetailHiveBirth {
        level: 38,
        entity_type: 31,
        clock: 5019,
        words: [0x9935_52ed, 0x6061_6dc1, 0x2b54_f3fa],
        visits: HIVE_TYPE31_RNG,
        health: 8000,
        ejected: [[-27116, -1732, -32412], [-38, 850, 84]],
        residue_b2: None,
        pose: [
            [-27037, -1607, -32419],
            [-63, -160, 0],
            [-30412, -9555, 1786],
        ],
    });
}

#[v2k_test_support::retail_test]
fn world_38_type30_hive_birth_matches_retail() {
    // Retail never births this row (its retained cap is 0): the values
    // come from a tampered run with the cap raised to 1.
    assert_retail_hive_birth(RetailHiveBirth {
        level: 38,
        entity_type: 30,
        clock: 2517,
        words: [0xa382_0b9e, 0x97ae_49ab, 0x6cd5_fa4c],
        visits: HIVE_TYPE30_RNG,
        health: 12000,
        ejected: [[-27054, -1732, -32412], [-137, 850, 213]],
        residue_b2: Some(0x2000),
        pose: [
            [-27156, -1545, -32430],
            [-297, -71, -36],
            [-30050, -8023, 1699],
        ],
    });
}
