//! `FUN_0042E570` -> `FUN_0042E440` reads the live world word on every load
//! (`audits/lab_respawn.md` §2): a finished world comes back cleared, whatever
//! route entered it.

use v2k_game::entity::{
    AuthoredPlayerArrival, AuthoredWorldConstruction, CompletedWorldState,
    EntityConstructionResources, EntityManager,
};
use v2k_game::entity_collision_state::{
    EntityTypeRuntimeMetadata, RetailRuntimeValue, DEFERRED_DESTROY_PENDING_STATE_BIT,
};
use v2k_game::session::GameSession;
use v2k_game::world_fx::WorldFx;

struct Census {
    bit3_kept: usize,
    hive_health: Vec<RetailRuntimeValue<i32>>,
}

fn load(word: u32) -> Census {
    let dir = v2k_test_support::retail_dir();
    let mut session = GameSession::init(&dir).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(30, 1).unwrap();
    let metadata: Vec<_> = session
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
                    ..Default::default()
                })
        })
        .collect();
    let extent = |id| session.cache.global_model(id).map(|model| model.radius);
    let mut terrain = session.cache.level_terrain().unwrap().clone();
    let mut static_damage = v2k_game::static_damage::StaticDamageScheduler::new();
    let mut fx = WorldFx::new();
    let request = AuthoredWorldConstruction {
        level: session.cache.level_desc().unwrap(),
        logical_world_index: 18,
        type_metadata: &metadata,
        resources: EntityConstructionResources {
            terrain: session.cache.terrain(),
            terrain_objects: session.cache.terrain_objects(),
            model_extent_raw: Some(&extent),
        },
        // Away from the world's Hive, so its death radial misses the craft.
        player_arrival: Some(AuthoredPlayerArrival {
            position_raw: [0, -512, 0],
            heading_raw: 0,
        }),
        retail_tick: 148,
    }
    .with_exit_marker_bits(word)
    .with_completed_world(CompletedWorldState {
        terrain: &mut terrain,
        resources: &session.cache,
        static_damage: &mut static_damage,
    });
    let manager = EntityManager::from_authored_world(request, &mut fx).unwrap();
    Census {
        bit3_kept: manager
            .iter_all()
            .filter(|entity| entity.capability_flags & 8 != 0 && entity.entity_type != 67)
            .filter(|entity| {
                entity
                    .collision
                    .state_flags_at_0x08
                    .masked(DEFERRED_DESTROY_PENDING_STATE_BIT)
                    == RetailRuntimeValue::Known(0)
            })
            .count(),
        hive_health: manager
            .iter_all()
            .filter(|entity| entity.entity_type == 67)
            .map(|entity| entity.collision.health_raw)
            .collect(),
    }
}

#[v2k_test_support::retail_test]
fn finished_world_word_clears_spawners_and_kills_the_hive_on_any_load() {
    let fresh = load(0x4);
    let finished = load(0x5);
    assert!(!fresh.hive_health.is_empty(), "world 18 has a Hive");
    assert!(fresh
        .hive_health
        .iter()
        .all(|health| *health != RetailRuntimeValue::Known(0)));
    assert!(finished
        .hive_health
        .iter()
        .all(|health| *health == RetailRuntimeValue::Known(0)));
    assert!(
        fresh.bit3_kept > 0,
        "world 18 authors capability-bit-3 bodies"
    );
    assert_eq!(finished.bit3_kept, 0);
}
