//! Real-data collision coverage for models observed by the retail pair-runtime census.

use v2k_formats::models::{AnimVars, CollisionModelPool, ModelEntry, ModelMaterializationContext};
use v2k_formats::terrain::{TerrainCell, TerrainGrid, GRID_SIZE};
use v2k_game::common_mover::type9_attitude::Type9BodyBasis;
use v2k_game::damage::PRIMARY_PROJECTILE_DAMAGE_PACKET;
use v2k_game::entity_collision_state::RetailRuntimeValue;
use v2k_game::native_model_frame::NativeModelFrame;
use v2k_game::player::{PlayerCraft, VehicleMode};
use v2k_game::player_hull::PlayerHull;
use v2k_game::session::GameSession;
use v2k_game::static_kind_catalog::{static_damage_profile, static_kind_descriptor};
use v2k_game::terrain_contact::{
    resolve_player_terrain_contact, PlayerTerrainStyleCallbackRequest,
    DEFAULT_PLAYER_TERRAIN_HAPTIC_SCALE_RAW,
};

const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const QUARTER_TURN_Y: [[f64; 3]; 3] = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];

/// A body context from its stored Q31 lateral/up/forward columns.
fn frame(lateral: [i32; 3], up: [i32; 3], forward: [i32; 3]) -> NativeModelFrame {
    NativeModelFrame::contact(Type9BodyBasis {
        lateral,
        up,
        forward,
    })
}

/// `QUARTER_TURN_Y` in the engine's form.
fn quarter_turn_y() -> NativeModelFrame {
    frame([0, 0, -i32::MAX], [0, i32::MAX, 0], [i32::MAX, 0, 0])
}

/// One model selected by the 2026-07-19 retail pair-runtime census.
///
/// `contact_slot` is the center of an authored sphere (and, for gated models,
/// a detailed sphere rather than the broad gate). Probes built from it
/// therefore exercise a real primitive and do not manufacture a giant sphere
/// merely to force a hit.
#[derive(Clone, Copy)]
struct CensusModel {
    global_id: usize,
    name: &'static str,
    radius_raw: u16,
    contact_slot: u16,
}

const CENSUS_MODELS: [CensusModel; 8] = [
    CensusModel {
        global_id: 38,
        name: "zebrafsh",
        radius_raw: 120,
        contact_slot: 0x40,
    },
    CensusModel {
        global_id: 82,
        name: "powerup",
        radius_raw: 384,
        contact_slot: 0,
    },
    CensusModel {
        global_id: 138,
        name: "trophy",
        radius_raw: 210,
        contact_slot: 2,
    },
    CensusModel {
        global_id: 256,
        name: "spider",
        radius_raw: 300,
        contact_slot: 0x2c,
    },
    CensusModel {
        global_id: 302,
        name: "newant",
        radius_raw: 140,
        contact_slot: 0x4c,
    },
    CensusModel {
        global_id: 341,
        name: "hive1xa",
        radius_raw: 1049,
        contact_slot: 0,
    },
    CensusModel {
        global_id: 558,
        name: "man2",
        radius_raw: 165,
        contact_slot: 6,
    },
    CensusModel {
        global_id: 560,
        name: "grock",
        radius_raw: 284,
        contact_slot: 0x20,
    },
];

fn census_session() -> GameSession {
    let dir = v2k_test_support::retail_dir();
    let mut session = GameSession::init(&dir).expect("present retail preload must parse");
    // The census uses the common pool plus the first-world biome. Variant 1
    // is the normal 640x480 runtime tier, not the low-resolution 0X data.
    session
        .load_auxiliary_ovl(3, 1)
        .expect("present normal-tier system overlay must parse");
    session
        .load_auxiliary_ovl(6, 1)
        .expect("present normal-tier first-world overlay must parse");
    session
}

fn census_model(session: &GameSession, expected: CensusModel) -> &ModelEntry {
    let model = session
        .cache
        .global_model(expected.global_id)
        .unwrap_or_else(|| panic!("missing census model {}", expected.global_id));
    assert_eq!(
        model.name.as_deref(),
        Some(expected.name),
        "global model {} identity drifted",
        expected.global_id
    );
    assert_eq!(
        model.collision_radius_raw, expected.radius_raw,
        "global model {} collision radius drifted",
        expected.global_id
    );
    assert!(
        !model.collision_program.is_empty(),
        "global model {} has no authored collision program",
        expected.global_id
    );
    model
}

fn apply_basis(basis: [[f64; 3]; 3], point: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        basis[row][0] * point[0] + basis[row][1] * point[1] + basis[row][2] * point[2]
    })
}

fn flat_terrain(height: i8) -> TerrainGrid {
    TerrainGrid {
        header: [0; 5],
        cells: vec![
            TerrainCell {
                height: height as u8,
                attribute: 0,
                terrain_type: 0,
            };
            GRID_SIZE * GRID_SIZE
        ],
    }
}

#[v2k_test_support::retail_test]
fn runtime_player_basis_keeps_nose_up_tail_out_of_flat_terrain() {
    let session = census_session();
    let player_model = session
        .cache
        .global_model(41)
        .expect("global player4 model");
    assert_eq!(player_model.name.as_deref(), Some("player4"));
    let terrain = flat_terrain(0);
    let vars = AnimVars::default();
    let identity = NativeModelFrame::unrotated();
    let origin = [128, 159, 128];
    assert!(i32::from(origin[1]) - i32::from(player_model.radius / 2) > 0);
    assert!(player_model
        .collide_terrain_raw_oriented(&terrain, origin, &identity, &vars)
        .expect("player4 terrain program")
        .is_none());

    // The captured normal mode-10 recurrence rests near -7572 under sustained
    // Down+Space. Feed that attainable signed-angle pose through PlayerCraft's
    // exact Q31 body columns, rather than a hand-authored test matrix.
    let mut craft = PlayerCraft::new();
    craft.body_pitch = -7572.0 / 65536.0 * std::f32::consts::TAU;
    let [lateral, up, forward] = craft.retail_body_basis_q31(std::f32::consts::FRAC_PI_2);
    let basis = Type9BodyBasis {
        lateral,
        up,
        forward,
    };
    let hit = player_model
        .collide_terrain_raw_oriented(&terrain, origin, &NativeModelFrame::contact(basis), &vars)
        .expect("player4 terrain program")
        .expect("the attainable nose-up pose must lower an authored tail sphere");
    assert!(hit.normal[1] > 0.0);

    let mut position_raw = origin;
    let mut velocity_raw = [0, -1000, 0];
    let position_before = position_raw;
    let mut hull = PlayerHull::default();
    let outcome = resolve_player_terrain_contact(
        &terrain,
        player_model,
        basis,
        &vars,
        PlayerTerrainStyleCallbackRequest {
            behavior_context: RetailRuntimeValue::Known(None),
            vehicle_mode: VehicleMode::Hover,
            entity_handle: 1,
            controlled_entity_handle: Some(1),
            ground_response_selectors: [0; 8],
            haptic_scale_raw: DEFAULT_PLAYER_TERRAIN_HAPTIC_SCALE_RAW,
        },
        &mut position_raw,
        &mut velocity_raw,
        &mut hull,
    )
    .expect("terrain response")
    .expect("oriented tail contact");
    assert!(position_raw[1] > position_before[1]);
    assert!(outcome.contact.normal_q12[1] > 0);
    assert!(velocity_raw[1] >= -1);
}

#[v2k_test_support::retail_test]
fn census_models_execute_authored_contact_and_miss_paths() {
    let session = census_session();
    let vars = AnimVars::default();

    for expected in CENSUS_MODELS {
        let model = census_model(&session, expected);
        let contact_center = model
            .resolve_slot_with_context(
                expected.contact_slot,
                ModelMaterializationContext::intrinsic(&vars, None),
            )
            .unwrap_or_else(|| {
                panic!(
                    "model {} cannot resolve authored contact slot {:#x}",
                    expected.global_id, expected.contact_slot
                )
            })
            .position_raw;

        for (label, basis, frame) in [
            ("identity", IDENTITY, NativeModelFrame::unrotated()),
            ("quarter-turn", QUARTER_TURN_Y, quarter_turn_y()),
        ] {
            let oriented_center = apply_basis(basis, contact_center);
            let hit = model
                .collide_sphere_raw(oriented_center, 1, &frame, &vars, &session.cache)
                .unwrap_or_else(|error| {
                    panic!(
                        "model {} ({}) {label} contact program failed: {error:?}",
                        expected.global_id, expected.name
                    )
                });
            assert!(
                hit.is_some(),
                "model {} ({}) missed its authored contact slot in {label}",
                expected.global_id,
                expected.name
            );
        }

        let miss_center = [f64::from(expected.radius_raw) * 3.0, 0.0, 0.0];
        let miss = model
            .collide_sphere_raw(miss_center, 1, &quarter_turn_y(), &vars, &session.cache)
            .unwrap_or_else(|error| {
                panic!(
                    "model {} ({}) miss path failed: {error:?}",
                    expected.global_id, expected.name
                )
            });
        assert_eq!(
            miss, None,
            "model {} ({}) broad miss produced a contact",
            expected.global_id, expected.name
        );
    }
}

#[v2k_test_support::retail_test]
fn census_models_execute_as_both_sides_of_pair_contacts() {
    let session = census_session();
    let vars = AnimVars::default();

    for query_expected in CENSUS_MODELS {
        let query = census_model(&session, query_expected);
        let query_center = query
            .resolve_slot_with_context(
                query_expected.contact_slot,
                ModelMaterializationContext::intrinsic(&vars, None),
            )
            .expect("validated query contact slot")
            .position_raw;
        let oriented_query_center = apply_basis(QUARTER_TURN_Y, query_center);

        for target_expected in CENSUS_MODELS {
            let target = census_model(&session, target_expected);
            let target_center = target
                .resolve_slot_with_context(
                    target_expected.contact_slot,
                    ModelMaterializationContext::intrinsic(&vars, None),
                )
                .expect("validated target contact slot")
                .position_raw;
            // Place the two authored detailed-sphere centers together. This is
            // a data-derived overlap and exercises the query model's gate and
            // detailed spheres against the target model's complete program.
            let query_origin =
                std::array::from_fn(|axis| target_center[axis] - oriented_query_center[axis]);
            let hit = query
                .collide_model_raw_world(
                    target,
                    query_origin,
                    &quarter_turn_y(),
                    &NativeModelFrame::unrotated(),
                    &vars,
                    &vars,
                    &session.cache,
                )
                .unwrap_or_else(|error| {
                    panic!(
                        "query {} ({}) -> target {} ({}) failed: {error:?}",
                        query_expected.global_id,
                        query_expected.name,
                        target_expected.global_id,
                        target_expected.name
                    )
                });
            assert!(
                hit.is_some(),
                "query {} ({}) -> target {} ({}) missed aligned authored primitives",
                query_expected.global_id,
                query_expected.name,
                target_expected.global_id,
                target_expected.name
            );
        }
    }
}

#[v2k_test_support::retail_test]
fn canonical_spider_pen_keeps_intrinsic_collision_slots_and_authored_damage() {
    let mut session = census_session();
    session
        .load_level_by_id(13, 1)
        .expect("present first-level overlay must parse");
    let objects = session.cache.terrain_objects().expect("level object table");
    let terrain = session.cache.terrain().expect("level terrain");
    let vars = AnimVars::default();

    // Every intact spike variant actually placed around level 13's pen,
    // including the three authored x variants. The ordinary fence family
    // (492..499) instead uses convex-plane collision programs.
    for (attribute, global_id, name) in [
        (53, 512, "spikes"),
        (54, 514, "spikes2"),
        (56, 518, "spikes4"),
        (57, 520, "spikes5"),
        (58, 522, "spikes6"),
        (63, 540, "spikes7x"),
        (64, 532, "spikes3x"),
        (68, 542, "spikes8x"),
    ] {
        assert!(terrain.cells.iter().any(|cell| cell.attribute == attribute));
        let descriptor = &objects.records[usize::from(attribute)];
        assert_eq!(descriptor.kind_index, 9);
        assert_eq!(usize::from(descriptor.model_id_for(0)), global_id);
        let model = session.cache.global_model(global_id).expect("pen model");
        assert_eq!(model.name.as_deref(), Some(name));
        assert_eq!(model.collision_radius_raw, 512);

        // 6AF20 always installs the intrinsic table at 4D4A78: its tf12
        // entry 4D4B20 is 6E9F0's XYZ alias, unlike the terrain-grounded
        // render table installed by 33FA0. Slot14 is the midpoint of slot0
        // and slot8; the tf12 -> tf6 dependency therefore retains Y192 in
        // collision even after the renderer correctly lowers the fence.
        let endpoint = model.records[2];
        let start = model.records[1];
        let center = [
            f64::from(endpoint[1] + start[1]) / 2.0,
            192.0,
            f64::from(endpoint[3] + start[3]) / 2.0,
        ];
        let mut probe = center;
        probe[1] -= 263.0;
        let hit = model
            .collide_sphere_raw(
                probe,
                8,
                &NativeModelFrame::unrotated(),
                &vars,
                &session.cache,
            )
            .unwrap_or_else(|error| panic!("{name} collision failed: {error:?}"))
            .expect("one raw unit of detailed-sphere penetration");
        assert_eq!(hit.penetration_raw, 1.0, "{name}");
        assert_eq!(hit.normal, [0.0, -1.0, 0.0], "{name}");

        // Still inside the root sphere, but tangent to the detailed sphere:
        // the broad gate cannot become a final contact or damage event.
        probe[1] -= 1.0;
        assert_eq!(
            model.collide_sphere_raw(
                probe,
                8,
                &NativeModelFrame::unrotated(),
                &vars,
                &session.cache
            ),
            Ok(None),
            "{name} promoted a broad gate or tangent into a hit"
        );
        let broken = session
            .cache
            .global_model(usize::from(descriptor.model_id_for(8)))
            .expect("broken pen model");
        assert_eq!(broken.collision_radius_raw, 0);
        assert!(broken.collision_program.is_empty());

        // Retail globals 4CBF70/4CBF88 both contain channel2 amount 2000;
        // kind9's 4C9C90 profile uses threshold1000 and multiplier512.
        // An admitted hit is destructible: geometry must not be repaired
        // by inventing primary-weapon immunity for this material.
        let kind = static_kind_descriptor(descriptor.kind_index).expect("pen kind");
        let profile = static_damage_profile(kind.damage_profile_va())
            .expect("pen damage profile")
            .decoded();
        assert_eq!(profile.filter(PRIMARY_PROJECTILE_DAMAGE_PACKET), 2000);
    }
}

/// Every shipped collision program walks without an unported opcode, as the
/// moving side of a sphere query and as a staged effect walk: the nukesub
/// (180) and the Queen and her parts carry opcode 0x30, and the Queen's
/// code-6 children copy the mount it writes.
#[v2k_test_support::retail_test]
fn every_shipped_collision_program_walks_including_mount_ops() {
    use v2k_formats::models::{ModelCollisionError, StagedEffectError};

    let level = NativeModelFrame::world([0; 3], Type9BodyBasis::from_angle_words(0, 0, 0));
    let dir = v2k_test_support::retail_dir();
    let vars = AnimVars::default();
    let mut with_mount_op = std::collections::BTreeSet::new();
    for biome in 5..=11u32 {
        let mut session = GameSession::init(&dir).unwrap();
        session.load_auxiliary_ovl(3, 1).unwrap();
        session.load_auxiliary_ovl(biome, 1).unwrap();
        let cache = &session.cache;
        for id in 0..4096 {
            let Some(model) = cache.global_model(id) else {
                continue;
            };
            if model.collision_program.is_empty() {
                continue;
            }
            if model.collision_program.contains(&0x30) {
                with_mount_op.insert(id);
            }
            match model.collide_sphere_raw([0.0; 3], 50, &level, &vars, cache) {
                Err(ModelCollisionError::UnsupportedOpcode { pc, opcode }) => {
                    panic!("model {id}: opcode {opcode:#x} at {pc} unported")
                }
                _ => {}
            }
            match model.staged_effect_points_raw(&level, &vars, cache) {
                Err(StagedEffectError::UnsupportedOpcode { pc, opcode }) => {
                    panic!("model {id}: staged opcode {opcode:#x} at {pc} unported")
                }
                Err(error @ StagedEffectError::UnresolvedSlot { .. }) => {
                    panic!("model {id}: {error:?}")
                }
                _ => {}
            }
        }
    }
    for id in [180, 1113] {
        assert!(with_mount_op.contains(&id), "{with_mount_op:?}");
    }
}

fn tier_overlay(name: &str) -> v2k_formats::ovl::OvlFile {
    let path = v2k_test_support::retail_dir().join("Overlay").join(name);
    let data = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    v2k_formats::ovl::OvlFile::parse(&data)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

struct Level3ModelPool<'a>(&'a v2k_formats::models::ModelCollection);

impl CollisionModelPool for Level3ModelPool<'_> {
    fn collision_model(&self, global_id: usize) -> Option<&ModelEntry> {
        // System level 2 contributes the first 13 entries to DAT_004FE640;
        // 0X3XX begins at global model id 13.
        self.0.all_entries.get(global_id.checked_sub(13)?)
    }
}

fn named<'a>(models: &'a v2k_formats::models::ModelCollection, name: &str) -> &'a ModelEntry {
    models
        .all_entries
        .iter()
        .find(|model| model.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("missing {name} model"))
}

#[v2k_test_support::retail_test]
fn section8_player4_model_pair_executes_first_world_static_programs() {
    let ovl = tier_overlay("0X3XX.OVL");
    let models = v2k_formats::sections::parse_models(&ovl).unwrap();
    let pool = Level3ModelPool(&models);
    let vars = AnimVars::default();
    let player = named(&models, "player4");
    for (name, expected_normal, expected_penetration) in [
        ("weight", [0.0, -1.0, 0.0], 105.0),
        ("college", [0.0, 1.0, 0.0], 400.0),
        ("lifter", [1.0, 0.0, 0.0], 490.0),
    ] {
        let hit = player
            .collide_model_raw_world(
                named(&models, name),
                [0.0; 3],
                &NativeModelFrame::unrotated(),
                &NativeModelFrame::unrotated(),
                &vars,
                &vars,
                &pool,
            )
            .unwrap_or_else(|error| panic!("{name} model pair failed: {error:?}"))
            .unwrap_or_else(|| panic!("{name} should overlap player4 at a shared origin"));
        assert_eq!(hit.normal, expected_normal, "{name} normal");
        assert_eq!(
            hit.penetration_raw, expected_penetration,
            "{name} penetration"
        );
    }
}

#[v2k_test_support::retail_test]
fn section8_player4_pitched_detail_contacts_terrain_before_scalar_clearance() {
    let ovl = tier_overlay("1X3XX.OVL");
    let models = v2k_formats::sections::parse_models(&ovl).unwrap();
    let player = named(&models, "player4");
    let vars = AnimVars::default();
    // The 20260719-123523 guided retail survey's dry-ground response at tick
    // 6184 has origin Y=-344, scalar bottom Y=-484, and interpolated terrain
    // Y=-580. A flat -576 fixture preserves its decisive 92-raw scalar gap.
    let terrain = flat_terrain(-18);
    let captured = frame(
        [-2_147_090_432, 0, 37_027_840],
        [-36_175_872, -460_062_720, -2_097_086_464],
        [7_929_856, -2_097_414_144, 459_931_648],
    );
    let origin = [-25_086, -344, 32_287];

    // The legacy scalar check used half the model header/LOD radius. It still
    // reports 92 raw units of clearance here, and the unpitched detailed
    // spheres agree that there is no contact.
    assert_eq!(
        i32::from(origin[1]) - i32::from(player.radius / 2) - (-576),
        92
    );
    assert!(player
        .collide_terrain_raw_oriented(&terrain, origin, &NativeModelFrame::unrotated(), &vars)
        .expect("player4 terrain program should be supported")
        .is_none());

    // Retail's captured pitch rotates authored detailed geometry into the
    // terrain despite that positive scalar clearance.
    let hit = player
        .collide_terrain_raw_oriented(&terrain, origin, &captured, &vars)
        .expect("player4 terrain program should be supported")
        .expect("pitched detailed player4 sphere must contact flat terrain");
    assert!(hit.normal[1] > 0.0);
    assert!(hit.penetration_raw >= 1.0);
}

#[v2k_test_support::retail_test]
fn section8_player4_nose_up_tail_contacts_terrain_before_scalar_clearance() {
    let ovl = tier_overlay("1X3XX.OVL");
    let models = v2k_formats::sections::parse_models(&ovl).unwrap();
    let player = named(&models, "player4");
    let vars = AnimVars::default();
    let terrain = flat_terrain(0);
    // player4's nose points along local -Z. This quarter-turn raises the nose
    // and rotates the authored tail spheres down toward the terrain.
    let nose_up_90 = frame([i32::MAX, 0, 0], [0, 0, i32::MAX], [0, -i32::MAX, 0]);
    let origin = [128, 190, 128];

    assert_eq!(i32::from(origin[1]) - i32::from(player.radius / 2), 50);
    assert!(player
        .collide_terrain_raw_oriented(&terrain, origin, &NativeModelFrame::unrotated(), &vars)
        .expect("player4 terrain program should be supported")
        .is_none());

    let hit = player
        .collide_terrain_raw_oriented(&terrain, origin, &nose_up_90, &vars)
        .expect("player4 terrain program should be supported")
        .expect("nose-up player4 tail sphere must contact flat terrain");
    assert!(hit.normal[1] > 0.0);
    assert!(hit.penetration_raw >= 1.0);
}

/// The intrinsic table pins `ptero`'s slots 2 and 3 at height -0x7FFF
/// (`FUN_0046EB60`). With the fix off a world-20 Type29 at ground level takes
/// retail's contact with them, some 32,000 units deep (the retail lab's flyer
/// goes from y -8 to 32475 in one pass).
#[v2k_test_support::retail_test]
fn a_ptero_on_the_ground_takes_its_pinned_points_only_with_the_fix_off() {
    let mut session = census_session();
    session
        .load_level_by_id(20, 1)
        .expect("present world-20 overlay must parse");
    let model = session.cache.global_model(258).expect("ptero model");
    assert_eq!(model.name.as_deref(), Some("ptero"));
    let terrain = session.cache.terrain().expect("level terrain");
    let level = NativeModelFrame::contact(Type9BodyBasis::from_angle_words(0, 0, 0));
    let depth = || {
        model
            .collide_terrain_raw_oriented(
                terrain,
                [32000, -24, 25088],
                &level,
                &AnimVars::default(),
            )
            .expect("ptero terrain program")
            .map_or(0.0, |hit| hit.penetration_raw)
    };
    assert!(depth() < 1_000.0, "{}", depth());
    v2k_formats::models::set_ignore_pinned_collision_points(false);
    let retail = depth();
    v2k_formats::models::set_ignore_pinned_collision_points(true);
    assert!(retail > 30_000.0, "{retail}");
}

#[v2k_test_support::retail_test]
fn section8_first_world_collision_programs_execute_on_real_models() {
    let ovl = tier_overlay("0X3XX.OVL");
    let models = v2k_formats::sections::parse_models(&ovl).unwrap();
    let pool = Level3ModelPool(&models);
    let vars = AnimVars::default();

    for name in ["player4", "weight", "college", "lifter"] {
        let model = named(&models, name);
        assert!(
            !model.collision_program.is_empty(),
            "{name} collision bytes"
        );
        assert!(
            model
                .collide_sphere_raw(
                    [0.0; 3],
                    u16::MAX,
                    &NativeModelFrame::unrotated(),
                    &vars,
                    &pool,
                )
                .unwrap_or_else(|error| panic!("{name} collision program failed: {error:?}"))
                .is_some(),
            "{name} should resolve at least one authored primitive"
        );
    }
}
