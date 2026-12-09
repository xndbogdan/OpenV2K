//! `FUN_0044FEB0`'s world teardown (`FUN_0042E980`): only bodies of type 0
//! or 1 outlive a game over, so the record selector that follows in the same
//! tick counts no scientists or peasants and Level 1's `0x86` row aborts
//! (lab g120-gameover, pass 1479).

use v2k_game::{
    entity::{
        AuthoredPlayerArrival, AuthoredWorldConstruction, EntityConstructionResources,
        EntityManager,
    },
    entity_collision_state::EntityTypeRuntimeMetadata,
    session::GameSession,
    world_fx::WorldFx,
};

#[v2k_test_support::retail_test]
fn a_game_over_leaves_only_type_zero_and_one_bodies() {
    let mut session = GameSession::init(&v2k_test_support::retail_dir()).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(14, 1).unwrap();
    let metadata: Vec<_> = session
        .cache
        .global_entity_model_table()
        .iter()
        .copied()
        .enumerate()
        .map(|(id, model_slots)| {
            session
                .cache
                .global_entity_type(id)
                .map(EntityTypeRuntimeMetadata::from_section12)
                .unwrap_or(EntityTypeRuntimeMetadata {
                    model_slots,
                    ..Default::default()
                })
        })
        .collect();
    let mut manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: session.cache.level_desc().unwrap(),
            logical_world_index: 2,
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: session.cache.terrain(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| {
                    session.cache.global_model(id).map(|model| model.radius)
                }),
            },
            player_arrival: Some(AuthoredPlayerArrival {
                position_raw: [1_000, -500, 2_000],
                heading_raw: 0x4000,
            }),
            retail_tick: 0,
        },
        &mut WorldFx::new(),
    )
    .unwrap();
    let census = manager.fun_0042e210_capability_census();
    assert!(
        census.cap_0x400 + census.cap_0x800 > 0,
        "Level 1 has people"
    );

    manager.remove_player_and_attached_entities();
    manager.remove_game_over_bodies();

    assert!(manager.iter_all().all(|entity| entity.entity_type <= 1));
    let census = manager.fun_0042e210_capability_census();
    assert_eq!(census.cap_0x400 + census.cap_0x800, 0);
}
