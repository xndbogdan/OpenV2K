//! `FUN_00450980`: a spare craft respawns the player at the level-entry
//! arrival in the same world (`audits/lab_respawn.md` §1).

use v2k_game::{
    entity::{
        AuthoredPlayerArrival, AuthoredWorldConstruction, CampaignCargoControllerState,
        CampaignCargoRestoreContext, EntityConstructionResources, EntityManager,
        PlayerCheckedDamageFrame,
    },
    entity_collision_state::EntityTypeRuntimeMetadata,
    entity_collision_state::{RetailRuntimeValue, ACTIVE_MODEL_SLOT_HIGH_STATE_BIT},
    gameplay_notifications::GameplayNotifications,
    player_hull::PlayerHull,
    player_respawn::{
        rebuild_player_at_stored_pose, respawn_player_at_entry, CraftPose, RespawnRefused,
    },
    power_up_contact::PlayerCampaignProgress,
    session::GameSession,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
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

/// The respawn's host state: the hold as last packed, and the restore's
/// world, scheduler and notifications.
struct Host {
    tasks: SpecializedActorTaskScheduler,
    fx: WorldFx,
    notifications: GameplayNotifications,
}

impl Host {
    fn new(manager: &EntityManager) -> Self {
        let mut tasks = SpecializedActorTaskScheduler::new();
        tasks.adopt_class0_actors(manager);
        Self {
            tasks,
            fx: WorldFx::new(),
            notifications: GameplayNotifications::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn respawn(
        &mut self,
        session: &GameSession,
        manager: &mut EntityManager,
        progress: &mut PlayerCampaignProgress,
        metadata: Option<&EntityTypeRuntimeMetadata>,
        stored: CraftPose,
        entry: CraftPose,
        cargo: CampaignCargoControllerState,
    ) -> Result<(), RespawnRefused> {
        let extent = |id| session.cache.global_model(id).map(|model| model.radius);
        respawn_player_at_entry(
            manager,
            progress,
            metadata,
            stored,
            entry,
            cargo,
            CampaignCargoRestoreContext {
                level: session.cache.level_desc().unwrap(),
                resources: EntityConstructionResources {
                    terrain: session.cache.terrain(),
                    terrain_objects: session.cache.terrain_objects(),
                    model_extent_raw: Some(&extent),
                },
                retail_tick: 0,
                scheduler: &mut self.tasks,
                world_fx: &mut self.fx,
                notifications: &mut self.notifications,
            },
        )
    }
}

fn hold(manager: &EntityManager) -> CampaignCargoControllerState {
    match manager.campaign_cargo_controller_state() {
        RetailRuntimeValue::Known(state) => state,
        RetailRuntimeValue::Unresolved => panic!("native controller state"),
    }
}

fn attached(manager: &EntityManager) -> Vec<u32> {
    let RetailRuntimeValue::Known(Some(runtime)) =
        &manager.player().unwrap().sub_j_attachment_runtime
    else {
        panic!("player Sub-J")
    };
    runtime.ordered_entity_ids().to_vec()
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
    let mut host = Host::new(&manager);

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
    let mut expected_random_state = host.fx.shared_retail_random_state();
    let cargo = hold(&manager);
    host.respawn(
        &session,
        &mut manager,
        &mut progress,
        metadata.get(46),
        stored,
        ENTRY_POSE,
        cargo,
    )
    .unwrap();
    // The world start's three words: Sub-G, Sub-A and the behavior selector.
    for _ in 0..3 {
        v2k_game::retail_rng::retail_random_u16(&mut expected_random_state);
    }
    assert_eq!(host.fx.shared_retail_random_state(), expected_random_state);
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
    let cargo = hold(&manager);
    host.respawn(
        &session,
        &mut manager,
        &mut progress,
        metadata.get(46),
        stored,
        ENTRY_POSE,
        cargo,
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
    let cargo = hold(&manager);
    assert!(matches!(
        host.respawn(
            &session,
            &mut manager,
            &mut progress,
            metadata.get(46),
            stored,
            ENTRY_POSE,
            cargo,
        ),
        Err(RespawnRefused::NoSpareCraft)
    ));
    assert_eq!(manager.player().unwrap().id, kept, "no life, no new craft");
}

/// `FUN_004438A0`'s record carries the stored velocity and attitude, which
/// `FUN_004104B0` copies before the constructor; `FUN_00443560` replaces
/// them with the entry pose afterwards.
#[v2k_test_support::retail_test]
fn the_new_craft_is_built_moving_at_the_stored_pose() {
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
    let stored = CraftPose {
        position_raw: [3_000, -700, 4_000],
        velocity_raw: [5, -7, 9],
        rotation_raw: [0x4000, 375, 149],
    };
    rebuild_player_at_stored_pose(
        &mut manager,
        metadata.get(46),
        stored,
        session.cache.terrain(),
        &mut WorldFx::new(),
        0,
    )
    .unwrap();
    let player = manager.player().unwrap();
    assert_eq!(player.velocity_raw(), stored.velocity_raw);
    assert_eq!(
        player.rotation_heading_pitch_roll_raw(),
        stored.rotation_raw
    );
}

/// World 22 is world style 6. The craft dies carrying its ballast: the
/// death drops it (`FUN_00447590`), so the hold packed after it is empty,
/// and the respawn's `FUN_00451C00` builds and attaches a fresh Type 68 (the
/// lab's world-22 respawn draws its one construction word). The dropped
/// ballast stays in the world, and the owned-object list is empty.
#[v2k_test_support::retail_test]
fn style_six_respawn_attaches_a_fresh_ballast() {
    let dir = v2k_test_support::retail_dir();
    let mut session = GameSession::init(&dir).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(22, 1).unwrap();
    assert_eq!(session.cache.level_desc().unwrap().world_style, 6);
    let metadata: Vec<_> = session
        .cache
        .global_entity_model_table()
        .iter()
        .enumerate()
        .map(|(id, slots)| {
            session
                .cache
                .global_entity_type(id)
                .map(EntityTypeRuntimeMetadata::from_section12)
                .unwrap_or(EntityTypeRuntimeMetadata {
                    model_slots: *slots,
                    ..Default::default()
                })
        })
        .collect();
    let extent = |id| session.cache.global_model(id).map(|model| model.radius);
    let mut manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: session.cache.level_desc().unwrap(),
            logical_world_index: 10,
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: session.cache.terrain(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&extent),
            },
            player_arrival: Some(ENTRY),
            retail_tick: 0,
        },
        &mut WorldFx::new(),
    )
    .unwrap();
    let mut host = Host::new(&manager);
    let mut progress = PlayerCampaignProgress::from_native_snapshot(0, [0; 37], 2, 0);

    // The world's load: an empty profile gets its ballast.
    let unlock = manager.player_cargo_unlock_raw();
    let entry = CraftPose::of(manager.player().unwrap());
    {
        let extent = |id| session.cache.global_model(id).map(|model| model.radius);
        manager
            .restore_campaign_cargo_controller_state(
                CampaignCargoControllerState::from_packed(unlock, []),
                CampaignCargoRestoreContext {
                    level: session.cache.level_desc().unwrap(),
                    resources: EntityConstructionResources {
                        terrain: session.cache.terrain(),
                        terrain_objects: session.cache.terrain_objects(),
                        model_extent_raw: Some(&extent),
                    },
                    retail_tick: 0,
                    scheduler: &mut host.tasks,
                    world_fx: &mut host.fx,
                    notifications: &mut host.notifications,
                },
            )
            .unwrap();
    }
    let [first] = attached(&manager)[..] else {
        panic!("one ballast")
    };
    assert_eq!(manager.entity_mut(first).unwrap().entity_type, 68);

    // Death: the hold drops before the wreck.
    let mut hull = PlayerHull::default();
    hull.health_raw = 0;
    hull.dying = true;
    manager.sync_player_hull_collision_state(&hull);
    assert!(manager
        .begin_player_dying(PlayerCheckedDamageFrame {
            tasks: &mut host.tasks,
            hull: &mut hull,
            resources: &session.cache,
            world_fx: &mut host.fx,
            retail_tick: 1,
            notifications: &mut host.notifications,
            extra_lives: 2,
        })
        .unwrap());
    let cargo = hold(&manager);
    assert_eq!(cargo.occupied_slots(), 0, "the death dropped the hold");
    let ballasts = |manager: &EntityManager| {
        manager
            .iter_all()
            .filter(|entity| entity.entity_type == 68)
            .count()
    };
    let before = ballasts(&manager);
    let stored = CraftPose::of(manager.player().unwrap());
    host.respawn(
        &session,
        &mut manager,
        &mut progress,
        metadata.get(46),
        stored,
        entry,
        cargo,
    )
    .unwrap();
    let [fresh] = attached(&manager)[..] else {
        panic!("one ballast aboard")
    };
    assert_ne!(fresh, first, "a fresh ballast");
    assert_eq!(manager.entity_mut(fresh).unwrap().entity_type, 68);
    assert_eq!(ballasts(&manager), before + 1, "one construction");
    assert!(
        manager.iter_all().any(|entity| entity.id == first),
        "the dropped ballast stays"
    );
    assert!(hold(&manager).auxiliary_owned_types().is_empty());
}
