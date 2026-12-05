//! `FUN_00450980`: a spare craft respawns the player at the level-entry
//! arrival in the same world (`audits/lab_respawn.md` §1).

use v2k_game::{
    entity::{
        AuthoredPlayerArrival, AuthoredWorldConstruction, EntityConstructionResources,
        EntityManager,
    },
    entity_collision_state::EntityTypeRuntimeMetadata,
    entity_collision_state::{RetailRuntimeValue, ACTIVE_MODEL_SLOT_HIGH_STATE_BIT},
    player_respawn::{respawn_player_at_entry, CraftPose, RespawnRefused},
    power_up_contact::PlayerCampaignProgress,
    session::GameSession,
    world_fx::WorldFx,
};

const ENTRY: AuthoredPlayerArrival = AuthoredPlayerArrival {
    position_raw: [1_000, -500, 2_000],
    heading_raw: 0x4000,
};

/// The entry record as Skip to World leaves it: moving, pitched and rolled.
const ENTRY_POSE: CraftPose = CraftPose {
    position_raw: ENTRY.position_raw,
    velocity_raw: [2, 10, -129],
    rotation_raw: [0x4000, 251, -12],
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

    // The dead craft was elsewhere when it died, over a cell whose terrain
    // type has bit 0x10 (the entry's has not).
    let terrain = session.cache.terrain().unwrap();
    let cell_has_bit = |x: i16, z: i16| {
        terrain
            .cell((x as u16 >> 8) as usize, (z as u16 >> 8) as usize)
            .unwrap()
            .terrain_type
            & 0x10
            != 0
    };
    assert!(!cell_has_bit(ENTRY.position_raw[0], ENTRY.position_raw[2]));
    let death_cell = (0..256 * 256)
        .map(|i| {
            [
                ((i % 256) << 8 | 0x80) as i16,
                ((i / 256) << 8 | 0x80) as i16,
            ]
        })
        .find(|&[x, z]| cell_has_bit(x, z))
        .expect("a terrain-type 0x10 cell");
    manager
        .player_mut()
        .unwrap()
        .set_motion_raw([death_cell[0], 0, death_cell[1]], [0; 3]);
    let stored = CraftPose::of(manager.player().unwrap());
    let mut progress = PlayerCampaignProgress::from_native_snapshot(0, [0; 37], 2, 0);
    respawn_player_at_entry(
        &mut manager,
        &mut progress,
        metadata.get(46),
        stored,
        ENTRY_POSE,
        session.cache.terrain(),
        &mut fx,
        0,
    )
    .unwrap();
    assert_eq!(progress.extra_lives(), 1);
    let player = manager.player().unwrap();
    assert_ne!(player.id, old, "a new type-46 entity");
    // FUN_004438A0 built it at the stored pose: the stored cell's infected
    // bit stays. FUN_00443560 then gives it the entry pose, which
    // FUN_00451C00 lifts 0x200 above the ground.
    assert_eq!(
        player
            .collision
            .state_flags_at_0x08
            .masked(ACTIVE_MODEL_SLOT_HIGH_STATE_BIT),
        RetailRuntimeValue::Known(ACTIVE_MODEL_SLOT_HIGH_STATE_BIT)
    );
    let [x, _, z] = ENTRY.position_raw;
    let lifted = ENTRY.position_raw[1].max(terrain.bilinear_height_raw(x, z) + 0x200);
    assert_eq!(player.position_raw(), [x, lifted, z]);
    assert_eq!(player.velocity_raw(), ENTRY_POSE.velocity_raw);
    assert_eq!(
        player.rotation_heading_pitch_roll_raw(),
        ENTRY_POSE.rotation_raw
    );
    assert_eq!(manager.iter_all().count(), bodies, "nothing else rebuilt");
    // FUN_00451C00 classifies the unlifted entry pose against the sea.
    assert!(matches!(
        player
            .collision
            .state_flags_at_0x08
            .masked(v2k_game::entity_collision_state::SURFACE_STATE_MASK),
        v2k_game::entity_collision_state::RetailRuntimeValue::Known(_)
    ));

    // One spare craft left: it spends the last one and lives stay 0.
    // A death at the entry: the plain cell's bit is clear.
    let stored = CraftPose::of(manager.player().unwrap());
    respawn_player_at_entry(
        &mut manager,
        &mut progress,
        metadata.get(46),
        stored,
        ENTRY_POSE,
        session.cache.terrain(),
        &mut fx,
        0,
    )
    .unwrap();
    assert_eq!(
        manager
            .player()
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(ACTIVE_MODEL_SLOT_HIGH_STATE_BIT),
        RetailRuntimeValue::Known(0)
    );
    assert_eq!(progress.extra_lives(), 0);
    let kept = manager.player().unwrap().id;
    assert_eq!(
        respawn_player_at_entry(
            &mut manager,
            &mut progress,
            metadata.get(46),
            stored,
            ENTRY_POSE,
            session.cache.terrain(),
            &mut fx,
            0,
        ),
        Err(RespawnRefused::NoSpareCraft)
    );
    assert_eq!(manager.player().unwrap().id, kept, "no life, no new craft");
}
