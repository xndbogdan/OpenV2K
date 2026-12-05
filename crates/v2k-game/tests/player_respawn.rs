//! `FUN_00450980`: a spare craft respawns the player at the level-entry
//! arrival in the same world (`audits/lab_respawn.md` §1).

use v2k_game::{
    entity::{
        AuthoredPlayerArrival, AuthoredWorldConstruction, EntityConstructionResources,
        EntityManager,
    },
    entity_collision_state::EntityTypeRuntimeMetadata,
    player_respawn::{respawn_player_at_entry, RespawnRefused},
    power_up_contact::PlayerCampaignProgress,
    session::GameSession,
    world_fx::WorldFx,
};

const ENTRY: AuthoredPlayerArrival = AuthoredPlayerArrival {
    position_raw: [1_000, -500, 2_000],
    heading_raw: 0x4000,
};

fn world(session: &GameSession, metadata: &[EntityTypeRuntimeMetadata]) -> EntityManager {
    // No authored bodies: only the player's allocation is under test.
    let mut level = session.cache.level_desc().unwrap().clone();
    level.entities.clear();
    let level = &level;
    EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level,
            logical_world_index: 2,
            type_metadata: metadata,
            resources: EntityConstructionResources::new(
                session.cache.terrain(),
                session.cache.terrain_objects(),
            ),
            player_arrival: Some(ENTRY),
            retail_tick: 0,
        },
        &mut WorldFx::new(),
    )
    .unwrap()
}

#[v2k_test_support::retail_test]
fn spare_craft_respawns_at_entry_and_costs_a_life() {
    let dir = v2k_test_support::retail_dir();
    let mut session = GameSession::init(&dir).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(14, 1).unwrap();
    let metadata: Vec<_> = (0..session.cache.global_entity_model_table().len())
        .map(|id| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    let mut manager = world(&session, &metadata);
    let old = manager.player().unwrap().id;
    let bodies = manager.iter_all().count();
    let mut fx = WorldFx::new();

    // The dead craft was elsewhere when it died.
    manager
        .player_mut()
        .unwrap()
        .set_motion_raw([8_188, 0, 9_177], [0; 3]);
    let mut progress = PlayerCampaignProgress::from_native_snapshot(0, [0; 37], 2, 0);
    respawn_player_at_entry(
        &mut manager,
        &mut progress,
        metadata.get(46),
        ENTRY,
        session.cache.terrain(),
        &mut fx,
        0,
    )
    .unwrap();
    assert_eq!(progress.extra_lives(), 1);
    let player = manager.player().unwrap();
    assert_ne!(player.id, old, "a new type-46 entity");
    assert_eq!(player.position_raw()[0], ENTRY.position_raw[0]);
    assert_eq!(player.position_raw()[2], ENTRY.position_raw[2]);
    assert_eq!(manager.iter_all().count(), bodies, "nothing else rebuilt");
    // FUN_004104B0 classifies the new body against the sea at construction.
    assert!(matches!(
        player
            .collision
            .state_flags_at_0x08
            .masked(v2k_game::entity_collision_state::SURFACE_STATE_MASK),
        v2k_game::entity_collision_state::RetailRuntimeValue::Known(_)
    ));

    // One spare craft left: it spends the last one and lives stay 0.
    respawn_player_at_entry(
        &mut manager,
        &mut progress,
        metadata.get(46),
        ENTRY,
        session.cache.terrain(),
        &mut fx,
        0,
    )
    .unwrap();
    assert_eq!(progress.extra_lives(), 0);
    let kept = manager.player().unwrap().id;
    assert_eq!(
        respawn_player_at_entry(
            &mut manager,
            &mut progress,
            metadata.get(46),
            ENTRY,
            session.cache.terrain(),
            &mut fx,
            0,
        ),
        Err(RespawnRefused::NoSpareCraft)
    );
    assert_eq!(manager.player().unwrap().id, kept, "no life, no new craft");
}
