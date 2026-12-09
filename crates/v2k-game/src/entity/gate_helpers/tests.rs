use super::*;
use crate::entity::authored_world::AuthoredWorldLoadRequest;
use crate::session::GameSession;

fn fixture(level_id: u32) -> (GameSession, Vec<EntityTypeRuntimeMetadata>) {
    let data = v2k_test_support::retail_dir();
    assert!(
        data.join("PRELOAD.DAT").is_file(),
        "normal-tier corpus required"
    );
    let mut session = GameSession::init(&data).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(level_id, 1).unwrap();
    let metadata = session
        .cache
        .global_entity_model_table()
        .iter()
        .enumerate()
        .map(|(id, _)| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    (session, metadata)
}

#[test]
fn cleanup_uses_wrapped_distance_and_strict_horizontal_and_height_bounds() {
    assert!(helpers_overlap([32760, 0, 0], [-32760, 0, 0], false));
    assert!(helpers_overlap([0; 3], [511, 0, 0], false));
    assert!(!helpers_overlap([0; 3], [512, 0, 0], false));
    assert!(helpers_overlap([0; 3], [1023, 0, 0], true));
    assert!(!helpers_overlap([0; 3], [1024, 0, 0], true));
    assert!(helpers_overlap([0; 3], [0, 7999, 0], true));
    assert!(!helpers_overlap([0; 3], [0, 8000, 0], true));
    assert!(!helpers_overlap([0; 3], [i16::MIN; 3], true));
}

#[v2k_test_support::retail_test]
fn moved_marker_chain_consumes_every_birth_and_retains_last_helper() {
    let (session, metadata) = fixture(30);
    let data = v2k_test_support::retail_dir();
    let bytes = std::fs::read(data.join("Overlay/1X30XX.OVL")).unwrap();
    let ovl = v2k_formats::ovl::OvlFile::parse(&bytes).unwrap();
    let mut level = v2k_formats::levels::parse_level(&ovl.section(13).unwrap().data).unwrap();
    level.entities.clear();
    let mut terrain = session.cache.terrain().unwrap().clone();
    let marker = collect_authored_warp_markers(&terrain, session.cache.terrain_objects().unwrap())
        .unwrap()[0];
    for cell in &mut terrain.cells {
        cell.attribute = 0;
    }
    for x in 10..=12 {
        let cell = &mut terrain.cells[x * 256 + 20];
        cell.attribute = marker.attribute;
        cell.height = 0;
        cell.terrain_type = 8;
    }
    let mut fx = WorldFx::new();
    let mut expected_rng = WorldFx::new();
    let mut manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: &level,
            logical_world_index: 18,
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: Some(&terrain),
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
    for _ in 0..3 {
        expected_rng.next_shared_retail_random_u16();
    }
    assert_eq!(
        fx.next_shared_retail_random_u16(),
        expected_rng.next_shared_retail_random_u16()
    );
    assert_eq!(
        manager.next_common_body_ordinal(),
        RetailRuntimeValue::Known(4)
    );
    let gates = manager
        .iter_all()
        .filter(|entity| entity.entity_type == 111)
        .collect::<Vec<_>>();
    assert_eq!(gates.len(), 3);
    for (index, gate) in gates.iter().enumerate() {
        assert_eq!(
            gate.position_raw(),
            [((10 + index) * 256 + 128) as i16, 512, 20 * 256 + 128]
        );
        assert_eq!(
            gate.construction_stamp_at_0xb4,
            RetailRuntimeValue::Known(18 * 1024 + index as u16 + 1)
        );
        assert_eq!(gate.attached_to, None);
        assert_eq!(
            manager.native_class0_actors[&gate.id].gate_self_relation,
            Some(gate.id)
        );
        assert!(Class0ActorOwner::adopt(&manager, gate.id).is_ok());
        assert_eq!(gate.presentation_anim_vars(1234).dynamic[1], 0);
    }
    let ids = gates.iter().map(|gate| gate.id).collect::<Vec<_>>();
    assert_eq!(manager.pending_actor_deferred_destroy_ids(), &ids[..2]);
    assert_eq!(manager.cleanup_pending_actor_deferred_destroys(), ids[..2]);
    assert_eq!(
        manager
            .iter_all()
            .map(|entity| entity.id)
            .collect::<Vec<_>>(),
        vec![ids[2]]
    );
    assert_eq!(
        manager.next_common_body_ordinal(),
        RetailRuntimeValue::Known(4)
    );

    // A network client keeps every helper: its load skips FUN_0042EFB0.
    let client = EntityManager::from_authored_world(
        AuthoredWorldLoadRequest::from(AuthoredWorldConstruction {
            level: &level,
            logical_world_index: 18,
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: Some(&terrain),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| {
                    session.cache.global_model(id).map(|model| model.radius)
                }),
            },
            player_arrival: None,
            retail_tick: 0,
        })
        .for_network_client(),
        &mut WorldFx::new(),
    )
    .unwrap();
    assert!(client.pending_actor_deferred_destroy_ids().is_empty());
}

/// `FUN_00451AF0` in a network game: the craft's three words (`0x41B903`,
/// `0x420475`, `0x4256CF`), then X (`0x451B44`) and Z (`0x451B4D`).
#[v2k_test_support::retail_test]
fn a_network_entry_draws_its_arrival_after_the_crafts_words() {
    let (session, metadata) = fixture(30);
    let mut level = session.cache.level_desc().unwrap().clone();
    level.entities.clear();
    let controller = crate::campaign_transition::RETAIL_CONTROLLER_DEFAULT_ARRIVAL;
    let mut expected = WorldFx::new();
    for _ in 0..3 {
        expected.next_shared_retail_random_u16();
    }
    let x = expected.next_shared_retail_random_u16() as i16;
    let z = expected.next_shared_retail_random_u16() as i16;
    let manager = EntityManager::from_authored_world(
        AuthoredWorldLoadRequest::from(AuthoredWorldConstruction {
            level: &level,
            logical_world_index: 18,
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: session.cache.terrain(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| {
                    session.cache.global_model(id).map(|model| model.radius)
                }),
            },
            player_arrival: Some(crate::entity::AuthoredPlayerArrival {
                position_raw: controller.position_raw,
                heading_raw: controller.heading_raw,
            }),
            retail_tick: 0,
        })
        .for_network_client()
        .with_player_build_map(crate::entity::PlayerBuildMap {
            map: None,
            controller_position_raw: controller.position_raw,
            network_entry: true,
        }),
        &mut WorldFx::new(),
    )
    .unwrap();
    let position = manager.player().unwrap().position_raw();
    assert_eq!([position[0], position[2]], [x, z]);
    assert_ne!(position[1], controller.position_raw[1]);
}

#[v2k_test_support::retail_test]
fn ordinary_corpus_publishes_markers_before_authored_bodies_and_hive_cleanup() {
    let (mut session, _) = fixture(13);
    let mut fx = WorldFx::new();
    let mut worlds_with_helpers = 0;
    for level_id in 13..=48 {
        session.load_level_by_id(level_id, 1).unwrap();
        let metadata = session
            .cache
            .global_entity_model_table()
            .iter()
            .enumerate()
            .map(|(id, _)| {
                EntityTypeRuntimeMetadata::from_section12(
                    session.cache.global_entity_type(id).unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let terrain = session.cache.terrain().unwrap();
        let markers =
            collect_authored_warp_markers(terrain, session.cache.terrain_objects().unwrap())
                .unwrap();
        let level = session.cache.level_desc().unwrap();
        let mut manager = EntityManager::from_authored_world(
            AuthoredWorldConstruction {
                level,
                logical_world_index: (level_id - 12) as i32,
                type_metadata: &metadata,
                resources: EntityConstructionResources {
                    terrain: Some(terrain),
                    terrain_objects: session.cache.terrain_objects(),
                    model_extent_raw: Some(&|id| {
                        session.cache.global_model(id).map(|model| model.radius)
                    }),
                },
                player_arrival: None,
                retail_tick: 0,
            }
            .with_exit_marker_bits(0x1f0),
            &mut fx,
        )
        .unwrap();
        let helpers = manager
            .iter_all()
            .filter(|entity| entity.entity_type == 111)
            .collect::<Vec<_>>();
        assert_eq!(helpers.len(), markers.len(), "world{level_id}");
        worlds_with_helpers += usize::from(!helpers.is_empty());
        for (helper, marker) in helpers.iter().zip(&markers) {
            assert_eq!(helper.position_raw(), marker.position_raw);
            assert_eq!(helper.attached_to, None);
            assert_ne!(helper.capability_flags & 0x8000, 0);
            assert_eq!(
                helper.collision.state_flags_at_0x08.masked(0x800),
                RetailRuntimeValue::Known(if marker.terrain_type & 8 == 0 {
                    0
                } else {
                    0x800
                })
            );
        }
        if level_id == 13 {
            assert_eq!(helpers.len(), 2);
            assert_eq!(manager.pending_actor_deferred_destroy_ids().len(), 1);
            manager.cleanup_pending_actor_deferred_destroys();
            assert_eq!(
                manager
                    .iter_all()
                    .find(|entity| entity.entity_type == 111)
                    .unwrap()
                    .position_raw(),
                [-27264, -2080, -4224]
            );
        }
        assert_eq!(
            manager.next_common_body_ordinal(),
            RetailRuntimeValue::Known((1 + markers.len() + level.entities.len()) as u16)
        );
    }
    assert!(worlds_with_helpers > 2);
}

/// Lab (New Game, Intro2's build from `004F7308` = F7578F9D): the helper is
/// the first body, its birth draws the build's first word (0B1C), and the
/// records follow it, so Intro2 and the Level 1 after it take retail's
/// handles (Intro2 253..191).
#[v2k_test_support::retail_test]
fn intro2_births_its_warp_helper_before_the_records() {
    const LAB_TYPES: [u32; 63] = [
        111, 13, 57, 9, 9, 17, 16, 47, 47, 47, 9, 26, 9, 8, 8, 52, 8, 9, 9, 9, 9, 53, 122, 52, 52,
        67, 26, 53, 52, 52, 52, 17, 34, 52, 34, 34, 34, 66, 52, 53, 52, 58, 53, 16, 94, 15, 77, 87,
        52, 52, 9, 9, 66, 92, 102, 102, 10, 10, 52, 9, 9, 9, 115,
    ];
    let (session, metadata) = fixture(50);
    let extent = |id| session.cache.global_model(id).map(|model| model.radius);
    let resources = EntityConstructionResources {
        terrain: session.cache.terrain(),
        terrain_objects: session.cache.terrain_objects(),
        model_extent_raw: Some(&extent),
    };
    let mut helper_only = EntityManager::from_level_with_type_metadata(
        session.cache.level_desc().unwrap(),
        &metadata,
        resources,
    );
    helper_only.entities.clear();
    let mut state = 0xF757_8F9D;
    let mut words = Vec::new();
    helper_only
        .construct_authored_gate_helpers(resources, 431, 0, &mut || {
            let word = u32::from(crate::retail_rng::retail_random_u16(&mut state));
            words.push(word);
            word
        })
        .unwrap();
    assert_eq!(words, [0x0B1C]);

    let mut fx = WorldFx::new();
    fx.set_shared_retail_random_state(0xF757_8F9D);
    let mut manager = EntityManager::from_native_intro2_frontend(
        session.cache.level_desc().unwrap(),
        &metadata,
        resources,
        431,
        &mut fx,
    )
    .unwrap();
    // Lab: the build's 169 words end at 1B5879D4.
    assert_eq!(fx.shared_retail_random_state(), 0x1B58_79D4);
    let helper = manager.iter_all().next().unwrap();
    assert_eq!(helper.position_raw(), [-27264, -1600, -4224]);
    let types: Vec<u32> = manager
        .iter_all()
        .map(|entity| u32::from(entity.entity_type))
        .collect();
    assert_eq!(types, LAB_TYPES);
    manager.adopt_body_slots(crate::body_slots::BodySlots::start());
    let entries: Vec<u32> = manager
        .retail_live_order_ids()
        .map(|id| crate::body_slots::handle_entry(manager.body_handle(id).unwrap()))
        .collect();
    assert_eq!(entries, (191..=253).rev().collect::<Vec<_>>());
}

/// Lab (cold attract rotation, row 10 first): Intro2 is the sixth world built,
/// when the Sub-D counter at 0x004DB0B0 stands at A6, and its walkers carry
/// that count on (04C50002's +3A is B2 one pass in). The capture tables' seeds
/// are the same count in a process whose first world was Intro2.
#[v2k_test_support::retail_test]
fn intro2_sub_d_seeds_follow_the_process_counter() {
    let (session, metadata) = fixture(50);
    let extent = |id| session.cache.global_model(id).map(|model| model.radius);
    let resources = EntityConstructionResources {
        terrain: session.cache.terrain(),
        terrain_objects: session.cache.terrain_objects(),
        model_extent_raw: Some(&extent),
    };
    let seeds = |base: u8| {
        let mut fx = WorldFx::new();
        fx.set_shared_retail_random_state(0xF757_8F9D);
        for _ in 0..base {
            fx.construct_entity_sub_d(crate::common_mover::sub_d::ORDINARY_TYPE9_SUB_D);
        }
        let manager = EntityManager::from_native_intro2_frontend(
            session.cache.level_desc().unwrap(),
            &metadata,
            resources,
            431,
            &mut fx,
        )
        .unwrap();
        manager
            .iter_all()
            .filter_map(|entity| entity.ordinary_type9_selected_component_runtime)
            .map(|runtime| {
                runtime
                    .components()
                    .sub_d_frame_owner
                    .classifier_cache()
                    .stagger_counter()
            })
            .collect::<Vec<u8>>()
    };
    let fresh = seeds(0);
    assert_eq!(fresh[..3], [0x02, 0x03, 0x09]);
    assert_eq!(
        seeds(0xA6),
        fresh.iter().map(|seed| seed + 0xA6).collect::<Vec<u8>>()
    );
}
