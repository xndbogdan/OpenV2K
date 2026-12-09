//! Phase 4's craft against retail's lab: attract row 11 (world 26), whose
//! craft a shot kills at pass 29063 (tick 22201).

use super::*;
use crate::actor_task_owner::ActorTaskSlot;
use crate::entity_collision_state::EntityTypeRuntimeMetadata;
use crate::gameplay_notifications::GameplayNotifications;
use crate::intro2_contacts::Intro2ContactFrame;
use crate::intro2_flyer_contacts::resolve_native_flyer_contacts_with_playing;
use crate::intro2_flyers_live::{
    tick_intro2_flyer_scheduler_owner, Intro2FlyerFrame, Intro2FlyerSchedulerOwner,
};
use crate::native_actor_capture::pair::PlayingPlayerContact;
use crate::player_hull::PlayerHull;
use crate::session::GameSession;
use crate::specialized_actor_task_production::SpecializedActorTaskScheduler;
use crate::static_damage::StaticDamageScheduler;

/// Retail's craft at the start of passes 29064..=29142: position and velocity
/// words (`+96`, `+9C`). Its attitude stays `(4572, 0ACC, FD17)`.
const WRECK: [([i16; 3], [i16; 3]); 79] = [
    ([-29463, -1114, 32513], [1529, -658, -872]),
    ([-29434, -1128, 32496], [1526, -685, -870]),
    ([-29405, -1142, 32479], [1523, -712, -868]),
    ([-29377, -1157, 32462], [1520, -739, -866]),
    ([-29349, -1172, 32445], [1517, -766, -864]),
    ([-29321, -1188, 32428], [1514, -793, -862]),
    ([-29293, -1204, 32411], [1511, -820, -860]),
    ([-29265, -1221, 32394], [1508, -847, -858]),
    ([-29237, -1238, 32377], [1505, -873, -856]),
    ([-29209, -1256, 32360], [1502, -899, -854]),
    ([-29181, -1274, 32343], [1499, -925, -852]),
    ([-29153, -1293, 32326], [1496, -951, -850]),
    ([-29125, -1312, 32309], [1493, -977, -848]),
    ([-29097, -1332, 32292], [1490, -1003, -846]),
    ([-29069, -1352, 32275], [1487, -1029, -844]),
    ([-29041, -1373, 32258], [1484, -1055, -842]),
    ([-29013, -1394, 32241], [1481, -1081, -840]),
    ([-28985, -1416, 32225], [1478, -1107, -838]),
    ([-28957, -1438, 32209], [1475, -1133, -836]),
    ([-28929, -1461, 32193], [1472, -1159, -834]),
    ([-28901, -1484, 32177], [1469, -1185, -832]),
    ([-28874, -1508, 32161], [1466, -1211, -830]),
    ([-28847, -1532, 32145], [1463, -1237, -828]),
    ([-28820, -1557, 32129], [1460, -1263, -826]),
    ([-28793, -1582, 32113], [1457, -1289, -824]),
    ([-28766, -1608, 32097], [1454, -1314, -822]),
    ([-28739, -1634, 32081], [1451, -1339, -820]),
    ([-28712, -1661, 32065], [1448, -1364, -818]),
    ([-28685, -1688, 32049], [1445, -1389, -816]),
    ([-28658, -1715, 32033], [1442, -1414, -814]),
    ([-28631, -1743, 32017], [1439, -1439, -812]),
    ([-28604, -1771, 32001], [1436, -1464, -810]),
    ([-28577, -1800, 31985], [1433, -1489, -808]),
    ([-28550, -1829, 31969], [1430, -1514, -806]),
    ([-28523, -1859, 31953], [1427, -1539, -804]),
    ([-28496, -1889, 31937], [1424, -1564, -802]),
    ([-28469, -1920, 31921], [1421, -1589, -800]),
    ([-28442, -1951, 31905], [1418, -1614, -798]),
    ([-28416, -1983, 31895], [1415, -1639, 398]),
    ([-28390, -2015, 31902], [1412, -1664, 398]),
    ([-28364, -2048, 31909], [1409, -1689, 398]),
    ([-28338, -2081, 31916], [1406, -1714, 398]),
    ([-28312, -2112, 31923], [1403, 1000, 398]),
    ([-28286, -2094, 31930], [1400, 969, 398]),
    ([-28260, -2077, 31937], [1397, 938, 398]),
    ([-28234, -2060, 31944], [1394, 907, 398]),
    ([-28208, -2044, 31951], [1391, 876, 398]),
    ([-28182, -2028, 31958], [1388, 846, 398]),
    ([-28156, -2013, 31965], [1385, 816, 398]),
    ([-28130, -1999, 31972], [1382, 786, 398]),
    ([-28104, -1985, 31979], [1379, 756, 398]),
    ([-28078, -1972, 31986], [1376, 726, 398]),
    ([-28052, -1959, 31993], [1373, 696, 398]),
    ([-28026, -1947, 32000], [1370, 666, 398]),
    ([-28000, -1935, 32007], [1367, 636, 398]),
    ([-27974, -1924, 32014], [1364, 606, 398]),
    ([-27949, -1914, 32021], [1361, 576, 398]),
    ([-27924, -1904, 32028], [1358, 546, 398]),
    ([-27899, -1895, 32035], [1355, 516, 398]),
    ([-27874, -1886, 32042], [1352, 486, 398]),
    ([-27849, -1878, 32049], [1349, 456, 398]),
    ([-27824, -1870, 32056], [1346, 427, 398]),
    ([-27799, -1863, 32063], [1343, 398, 398]),
    ([-27774, -1856, 32070], [1340, 369, 398]),
    ([-27749, -1850, 32077], [1337, 340, 398]),
    ([-27724, -1845, 32084], [1334, 311, 398]),
    ([-27699, -1840, 32091], [1331, 282, 398]),
    ([-27674, -1836, 32098], [1328, 253, 398]),
    ([-27649, -1832, 32105], [1325, 224, 398]),
    ([-27624, -1829, 32112], [1322, 195, 398]),
    ([-27599, -1826, 32119], [1319, 166, 398]),
    ([-27574, -1824, 32126], [1316, 137, 398]),
    ([-27549, -1822, 32133], [1313, 108, 398]),
    ([-27525, -1821, 32140], [1310, 79, 398]),
    ([-27501, -1821, 32147], [1308, 50, 398]),
    ([-27477, -1821, 32154], [1306, 21, 398]),
    ([-27453, -1822, 32161], [1304, -7, 398]),
    ([-27429, -1823, 32168], [1302, -35, 398]),
    ([-27405, -1825, 32175], [1300, -63, 398]),
];

fn world26() -> (GameSession, EntityManager, WorldFx, u32) {
    attract_world(11, 26)
}

fn attract_world(row: usize, logical_world: u16) -> (GameSession, EntityManager, WorldFx, u32) {
    attract_world_on(row, logical_world, WorldFx::new())
}

fn attract_world_on(
    row: usize,
    logical_world: u16,
    mut world_fx: WorldFx,
) -> (GameSession, EntityManager, WorldFx, u32) {
    let row = crate::attract_demo::ATTRACT_ROWS[row];
    assert_eq!(u16::from(row.logical_world), logical_world);
    let mut session = GameSession::init(&v2k_test_support::retail_dir()).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(row.overlay_id(), 1).unwrap();
    let metadata: Vec<_> = (0..session.cache.global_entity_model_table().len())
        .map(|id| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    let terrain = session.cache.terrain().unwrap();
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
    (session, manager, world_fx, craft)
}

fn wreck_next_burst(manager: &EntityManager, craft: u32) -> i32 {
    manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .and_then(|entity| entity.intro2_flyer_frame_owner)
        .and_then(|owner| owner.craft_wreck)
        .unwrap()
        .next_burst_retail_tick
}

/// The wreck's visit (gravity, drag, motion) then its 11AD0 contacts, pass
/// by pass from retail's death to pass 29141: the static hit at 29101
/// (`FUN_00447C90`, then 11760 turns VZ), and the ground at 29105, whose
/// `FUN_00447AF0` bursts (the `+208` clock 22203 is due), reseeds from the
/// LCG word retail held (`128A9470`: 22243 + 3) and sets VY = 1000.
#[v2k_test_support::retail_test]
fn the_attract_craft_wreck_bounces_as_retails() {
    let (mut session, mut manager, mut fx, craft) = world26();
    let owner = Intro2FlyerSchedulerOwner::adopt_published(
        manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap(),
    )
    .unwrap();
    // Retail's craft at pass 29063 (state 06C78825, health 6000).
    let entity = manager.entity_mut(craft).unwrap();
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(u32::MAX, 0x06C7_8825);
    entity.collision.health_raw = RetailRuntimeValue::Known(6000);
    entity.set_rotation_heading_pitch_roll_raw([0x4672, 0x1B34, 0xFDDBu16 as i16]);
    entity.apply_d720_euler_body_basis();
    entity.set_motion_raw([-29490, -1098, 32524], [1436, -844, -576]);
    let mut hull = PlayerHull::default();
    let mut tasks = SpecializedActorTaskScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    // 410C10 -> 447280 at tick 22201: the burst, then the +208 seed.
    fx.set_shared_retail_random_state(0x57D6_B754);
    manager
        .kill_attract_craft(
            craft,
            PlayerCheckedDamageFrame {
                tasks: &mut tasks,
                hull: &mut hull,
                resources: &session.cache,
                world_fx: &mut fx,
                retail_tick: 22201,
                notifications: &mut notifications,
                extra_lives: 0,
            },
        )
        .unwrap();
    assert_eq!(fx.shared_retail_random_state(), 0x59DE_206E);
    assert_eq!(wreck_next_burst(&manager, craft), 22203);
    // The shot's impact reaction moved it; the wreck keeps this attitude.
    let entity = manager.entity_mut(craft).unwrap();
    entity.set_rotation_heading_pitch_roll_raw([0x4572, 0x0ACC, 0xFD17u16 as i16]);
    entity.apply_d720_euler_body_basis();
    entity.set_motion_raw(WRECK[0].0, WRECK[0].1);

    let mut owner = owner;
    let mut static_hits = Vec::new();
    let mut solid_hits = Vec::new();
    for (pass, expected) in (29064..).zip(&WRECK[1..]) {
        let tick = pass - 29063 + 22201;
        let visit = tick_intro2_flyer_scheduler_owner(
            &mut manager,
            owner,
            Intro2FlyerFrame {
                resources: &session.cache,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: tick,
            },
            &mut fx,
        );
        owner = visit
            .retained_owner
            .expect("the wreck outlives these passes");
        tasks.register_intro2_flyer(owner);
        if tick == 22243 {
            fx.set_shared_retail_random_state(0x128A_9470);
        }
        let contacts = resolve_native_flyer_contacts_with_playing(
            &mut Intro2ContactFrame {
                entities: &mut manager,
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut static_damage,
                notifications: &mut notifications,
                retail_tick: tick,
                actor_tasks: &mut tasks,
            },
            craft,
            Some(PlayingPlayerContact {
                hull: &mut hull,
                extra_lives: RetailRuntimeValue::Known(0),
                craft: None,
            }),
        );
        assert!(
            !contacts.blocks_later_contacts(),
            "pass {pass}: {contacts:?}"
        );
        if matches!(
            contacts.surface,
            crate::intro2_flyer_contacts::Intro2FlyerContactOutcome::Applied {
                solid_contact: true,
                ..
            }
        ) {
            solid_hits.push(pass);
        }
        if matches!(
            contacts.static_contact,
            Some(crate::native_ground_actor::contact::NativeGroundContactOutcome::Applied(_))
        ) {
            static_hits.push(pass);
        }
        if tick == 22243 {
            assert_eq!(wreck_next_burst(&manager, craft), 22246);
        }
        let entity = manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap();
        assert_eq!(
            (entity.position_raw(), entity.velocity_raw()),
            *expected,
            "after pass {pass}"
        );
        assert!(ActorTaskSlot::IN_RETAIL_TICK_ORDER
            .into_iter()
            .all(|slot| entity.actor_tasks.task_in_slot(slot).is_none()));
    }
    assert_eq!(static_hits, [29101]);
    assert_eq!(solid_hits, [29105]);
}

/// Retail's lab, attract row 11 (world 26) pass 169966 (tick 141298): the
/// craft shoots a Type39 whose death blast (type 39's record `+50..+67`,
/// origin below) reaches the craft through `FUN_00414AE0` ->
/// `FUN_00414E10`. `FUN_004484A0` passes 3936 unchanged and draws nothing.
/// With the craft's health set to 100 first, `FUN_00414E90` ->
/// `FUN_00410C10` -> `FUN_00447280` follow, from LCG word `415600E3` to
/// `14FDCE75`, leaving state `06C7C825`.
fn blast_on_craft(health: i32) -> (EntityManager, WorldFx, u32, Vec<u32>) {
    let (mut session, mut manager, mut fx, craft) = world26();
    let header = &session.cache.global_entity_type(39).unwrap().raw_header;
    let word = |at: usize| i16::from_le_bytes(header[at..at + 2].try_into().unwrap());
    let dword = |at: usize| i32::from_le_bytes(header[at..at + 4].try_into().unwrap());
    let template = crate::radial_damage::RadialDamageTemplate {
        inner_radius_raw: word(0x50),
        outer_radius_raw: word(0x52),
        impulse_raw: dword(0x54),
        packet: crate::damage::DamagePacket {
            channels: [dword(0x58), dword(0x5c)],
            amounts_raw: [dword(0x60), dword(0x64)],
        },
        trailing_raw: [39, 0],
    };
    // Retail's template words at 001AFA8C.
    assert_eq!(
        (
            template.inner_radius_raw,
            template.outer_radius_raw,
            template.impulse_raw
        ),
        (512, 1024, 2000)
    );
    assert_eq!(template.packet.channels, [1, 3]);
    // The craft after its visit (pass 169967's position) with the lab's
    // health and an empty buffer.
    let entity = manager.entity_mut(craft).unwrap();
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(u32::MAX, 0x06C7_8825);
    entity.collision.health_raw = RetailRuntimeValue::Known(health);
    entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    entity.set_rotation_heading_pitch_roll_raw([0x2690, 0x2063, 0x07AB]);
    entity.apply_d720_euler_body_basis();
    entity.set_motion_raw([-28485, -496, -26350], [1371, -222, 1371]);
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let mut hull = PlayerHull::default();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    fx.set_shared_retail_random_state(0x4156_00E3);
    let outcome = tasks.apply_playing_radial_damage(
        crate::specialized_actor_task_production::PlayingRadialFrame {
            entities: &mut manager,
            player_hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(0),
            origin_raw: [-28199, -976, -26052],
            template,
            world_fx: &mut fx,
            notifications: &mut notifications,
            retail_tick: 141298,
            resources: &mut session.cache,
            static_damage: &mut static_damage,
            active_terminal_calls: Vec::new(),
        },
    );
    assert!(outcome.blocked.is_none(), "{outcome:?}");
    (manager, fx, craft, outcome.completed_target_ids)
}

/// `FUN_004425D0`: a burning particle attached to the craft hands its owner
/// a checked hit (`FUN_00415040`), as for any other body. The request is the
/// one the five-minute sweeps logged: packet `004CC0F0`, source type -5,
/// ratio 1/255.
#[v2k_test_support::retail_test]
fn an_attached_particle_takes_its_hit_from_the_attract_craft() {
    let (mut session, mut manager, mut fx, craft) = world26();
    let entity = manager.entity_mut(craft).unwrap();
    entity.collision.health_raw = RetailRuntimeValue::Known(4000);
    entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let mut hull = PlayerHull::default();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    let taken = crate::attached_particle_damage::apply_attached_particle_damage(
        crate::attached_particle_damage::AttachedParticleDamageFrame {
            resources: &mut session.cache,
            entities: &mut manager,
            world_fx: &mut fx,
            static_damage: &mut static_damage,
            scheduler: &mut tasks,
            notifications: &mut notifications,
            retail_tick: 0,
            world: crate::attached_particle_damage::AttachedParticleDamageWorld::Playing {
                player_hull: &mut hull,
                extra_lives: RetailRuntimeValue::Known(0),
            },
        },
        crate::world_fx::AttachedParticleDamageRequest {
            target_handle: craft,
            packet_va: 0x004c_c0f0,
            source_entity_type_raw: (-5i32) as u32,
            current_emitter: None,
            ratio_numerator: 1,
            ratio_denominator: 255,
        },
    )
    .unwrap();
    assert!(taken > 0);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(
        entity.collision.health_raw,
        RetailRuntimeValue::Known(4000 - taken)
    );
}

#[v2k_test_support::retail_test]
fn a_blast_takes_retails_amount_from_the_attract_craft() {
    let (manager, _, craft, targets) = blast_on_craft(4000);
    assert_eq!(targets, [craft]);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(
        entity.collision.health_raw,
        RetailRuntimeValue::Known(4000 - 3936)
    );
}

#[v2k_test_support::retail_test]
fn a_lethal_blast_wrecks_the_attract_craft_as_retails() {
    let (manager, fx, craft, targets) = blast_on_craft(100);
    assert_eq!(targets, [craft]);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
    assert_eq!(
        entity.collision.state_flags_at_0x08.masked(u32::MAX),
        RetailRuntimeValue::Known(0x06C7_C825)
    );
    assert!(entity
        .intro2_flyer_frame_owner
        .is_some_and(|owner| owner.craft_wreck.is_some()));
    assert_eq!(fx.shared_retail_random_state(), 0x14FD_CE75);
}

/// Retail's lab, attract row 11 (world 26) pass 29063 (tick 22201): a Type103
/// shot (`FUN_00410EB0`, packet `004CC090`: channels 2 and 3, 4000 and 1500)
/// hits the craft at health 6000. The hit draws 8 words before
/// `FUN_00415040` (entry `1A9C250C`, then `57D6B754`), which takes 6800
/// through `FUN_004484A0` and kills it with nothing drawn in between.
#[v2k_test_support::retail_test]
fn a_lethal_shot_wrecks_the_attract_craft_as_retails() {
    let (mut session, mut manager, mut fx, craft) = world26();
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let entity = manager.entity_mut(craft).unwrap();
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(u32::MAX, 0x06C7_8825);
    entity.collision.health_raw = RetailRuntimeValue::Known(6000);
    entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    entity.set_rotation_heading_pitch_roll_raw([0x4672, 0x1B34, 0xFDDBu16 as i16]);
    entity.apply_d720_euler_body_basis();
    entity.set_motion_raw([-29490, -1098, 32524], [1436, -844, -576]);
    let mut hull = PlayerHull::default();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    fx.set_shared_retail_random_state(0x1A9C_250C);
    let outcome = crate::shared_actor_impact::apply_playing_actor_particle_hit(
        crate::shared_actor_impact::PlayingActorImpactFrame {
            resources: &mut session.cache,
            entities: &mut manager,
            world_fx: &mut fx,
            scheduler: &mut tasks,
            notifications: &mut notifications,
            static_damage: &mut static_damage,
            player_hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(0),
            retail_tick: 22201,
        },
        crate::world_fx::ParticleEntityImpact {
            no_packet: false,
            source_particle_class: 16,
            impact_position_argument_va: 0,
            target_entity_id: craft,
            position_world: [0.; 3],
            velocity_raw: [0, 0, 8192],
            damage: Some(crate::world_fx::BallisticDamageRequest {
                packet: crate::damage::DamagePacket {
                    channels: [2, 3],
                    amounts_raw: [4000, 1500],
                },
                source_entity_type_at_birth: Some(103),
                source_owner_id: Some(2),
            }),
        },
    )
    .unwrap();
    assert!(outcome.applied(), "{outcome:?}");
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
    assert!(entity
        .intro2_flyer_frame_owner
        .is_some_and(|owner| owner.craft_wreck.is_some()));
    assert_eq!(fx.shared_retail_random_state(), 0x59DE_206E);
    assert_eq!(wreck_next_burst(&manager, craft), 22203);
}

/// The same shot at health 7000: 6800 taken, as retail's `415040` returned.
#[v2k_test_support::retail_test]
fn a_shot_takes_retails_amount_from_the_attract_craft() {
    let (mut session, mut manager, mut fx, craft) = world26();
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let entity = manager.entity_mut(craft).unwrap();
    entity.collision.health_raw = RetailRuntimeValue::Known(7000);
    entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    let mut hull = PlayerHull::default();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    let outcome = crate::shared_actor_impact::apply_playing_actor_particle_hit(
        crate::shared_actor_impact::PlayingActorImpactFrame {
            resources: &mut session.cache,
            entities: &mut manager,
            world_fx: &mut fx,
            scheduler: &mut tasks,
            notifications: &mut notifications,
            static_damage: &mut static_damage,
            player_hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(0),
            retail_tick: 22201,
        },
        crate::world_fx::ParticleEntityImpact {
            no_packet: false,
            source_particle_class: 16,
            impact_position_argument_va: 0,
            target_entity_id: craft,
            position_world: [0.; 3],
            velocity_raw: [0, 0, 8192],
            damage: Some(crate::world_fx::BallisticDamageRequest {
                packet: crate::damage::DamagePacket {
                    channels: [2, 3],
                    amounts_raw: [4000, 1500],
                },
                source_entity_type_at_birth: Some(103),
                source_owner_id: Some(2),
            }),
        },
    )
    .unwrap();
    assert!(outcome.applied(), "{outcome:?}");
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(200));
}

/// Retail's lab, attract row 7 (world 12) pass 19040 (tick 13826): the
/// craft's only damaging hit on the ground or a static in 240,000 demo
/// passes, here a static model. The Primary's hook `FUN_00402CA0` draws two
/// words (`A2BE6F0C` to `6FC655E6`); `FUN_00411760` (read on entry below)
/// returns 551 into `FUN_00415040`, `FUN_004484A0` passes it and nothing
/// draws until `FUN_00410C10`. With health 256 the wreck follows to
/// `036E0390`, at pass 19041's pose.
fn crash(
    health: i32,
) -> (
    EntityManager,
    WorldFx,
    u32,
    crate::intro2_flyer_contacts::NativeFlyerContactOutcome,
) {
    let (mut session, mut manager, mut fx, craft) = attract_world(7, 12);
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let entity = manager.entity_mut(craft).unwrap();
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(u32::MAX, 0x06C7_8825);
    entity.collision.health_raw = RetailRuntimeValue::Known(health);
    entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    entity.set_rotation_heading_pitch_roll_raw([7239, 9399, -19]);
    entity.apply_d720_euler_body_basis();
    entity.set_motion_raw([-10465, -2151, 8971], [1544, 121, 1536]);
    let mut hull = PlayerHull::default();
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    fx.set_shared_retail_random_state(0xA2BE_6F0C);
    let contacts = resolve_native_flyer_contacts_with_playing(
        &mut Intro2ContactFrame {
            entities: &mut manager,
            resources: &mut session.cache,
            world_fx: &mut fx,
            static_damage: &mut static_damage,
            notifications: &mut notifications,
            retail_tick: 13826,
            actor_tasks: &mut tasks,
        },
        craft,
        Some(PlayingPlayerContact {
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(0),
            craft: None,
        }),
    );
    assert!(!contacts.blocks_later_contacts(), "{contacts:?}");
    (manager, fx, craft, contacts)
}

#[v2k_test_support::retail_test]
fn a_crash_takes_retails_amount_from_the_attract_craft() {
    let (manager, fx, craft, contacts) = crash(1000);
    assert_eq!(fx.shared_retail_random_state(), 0x6FC6_55E6);
    let Some(crate::native_ground_actor::contact::NativeGroundContactOutcome::Applied(hit)) =
        contacts.static_contact
    else {
        panic!("{contacts:?}");
    };
    assert_eq!(hit.contact.normal_q12, [-3884, 154, -1309]);
    assert_eq!(hit.actor_damage.unwrap().filtered_damage_raw, 551);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(
        entity.collision.health_raw,
        RetailRuntimeValue::Known(1000 - 551)
    );
}

#[v2k_test_support::retail_test]
fn a_lethal_crash_wrecks_the_attract_craft_as_retails() {
    let (manager, fx, craft, _) = crash(256);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
    assert_eq!(
        entity.collision.state_flags_at_0x08.masked(u32::MAX),
        RetailRuntimeValue::Known(0x06C7_C825)
    );
    assert!(entity
        .intro2_flyer_frame_owner
        .is_some_and(|owner| owner.craft_wreck.is_some()));
    assert_eq!(fx.shared_retail_random_state(), 0x036E_0390);
    assert_eq!(
        (entity.position_raw(), entity.velocity_raw()),
        ([-10493, -2150, 8961], [-1231, 231, 601])
    );
}

/// Pair.rs's flyer arm: one direction of the general pair's 15040.
fn pair_hit(
    session: &mut GameSession,
    manager: &mut EntityManager,
    fx: &mut WorldFx,
    tasks: &mut SpecializedActorTaskScheduler,
    target: u32,
    delivery: crate::damage::DamageDeliveryRecord,
) -> i32 {
    let mut notifications = GameplayNotifications::new();
    let mut static_damage = StaticDamageScheduler::new();
    let mut hull = PlayerHull::default();
    let outcome = crate::live_actor_checked_damage::apply_live_actor_checked_damage(
        manager,
        fx,
        crate::live_actor_checked_damage::LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            entity_id: target,
            delivery,
            entry: crate::live_actor_checked_damage::LiveActorDamageEntry::Checked,
            feedback: Some(crate::live_actor_checked_damage::LiveActorDamageFeedback {
                notifications: &mut notifications,
                retail_tick: 184_189,
            }),
        },
        |manager, world_fx, feedback| {
            crate::native_flying_surface_contact::run_native_flying_standard_death(
                crate::class49_terminal::Class49TerminalFrame {
                    entities: manager,
                    resources: &mut session.cache,
                    world_fx,
                    static_damage: &mut static_damage,
                    notifications: crate::live_actor_checked_damage::death_sink(feedback),
                    retail_tick: 184_189,
                    world: crate::class49_terminal::Class49WorldContext::for_contact(
                        tasks,
                        Some(PlayingPlayerContact {
                            hull: &mut hull,
                            extra_lives: RetailRuntimeValue::Known(0),
                            craft: None,
                        }),
                    ),
                },
                target,
            )
        },
    )
    .unwrap_or_else(|error| panic!("{error:?}"));
    outcome.filtered_damage_raw
}

/// Retail's lab, attract row 11 (world 26) pass 220502 (tick 184189): a
/// Type81 carrier's pair hit on the craft. Untouched, one 12280 packet
/// filters to 6280 on the craft and 10280 on the carrier. With the craft's
/// health set to 1000, `FUN_00414D30` caps it to 7001: the craft takes 1001
/// from source 81 and dies inside that `FUN_00415040` (`AA6E124D` to
/// `AC417B2F`), and the carrier still takes 5001 from source 46, the dying
/// craft's handle, drawing nothing.
#[v2k_test_support::retail_test]
fn a_lethal_pair_hit_wrecks_the_attract_craft_as_retails() {
    use crate::damage::{
        cap_pair_damage_raw, DamageDeliveryRecord, DamagePacket, PairDamageCapTarget,
    };
    let (mut session, mut manager, mut fx, craft) = world26();
    let carrier = manager
        .iter_all()
        .find(|entity| entity.entity_type == 81)
        .unwrap()
        .id;
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let profile = |manager: &EntityManager, id: u32| match manager
        .iter_all()
        .find(|entity| entity.id == id)
        .unwrap()
        .collision
        .damage_profile
    {
        RetailRuntimeValue::Known(profile) => profile,
        RetailRuntimeValue::Unresolved => panic!("damage profile"),
    };
    let (craft_profile, carrier_profile) = (profile(&manager, craft), profile(&manager, carrier));
    let cap = |craft_health| {
        cap_pair_damage_raw(
            1,
            12_280,
            [
                PairDamageCapTarget {
                    health_raw: craft_health,
                    profile: &craft_profile,
                },
                PairDamageCapTarget {
                    health_raw: 32_000,
                    profile: &carrier_profile,
                },
            ],
        )
    };
    assert_eq!(cap(27_700), 12_280);
    assert_eq!(craft_profile.filter(DamagePacket::collision(12_280)), 6_280);
    assert_eq!(
        carrier_profile.filter(DamagePacket::collision(12_280)),
        10_280
    );
    assert_eq!(cap(1_000), 7_001);

    let entity = manager.entity_mut(craft).unwrap();
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(u32::MAX, 0x06C7_8825);
    entity.collision.health_raw = RetailRuntimeValue::Known(1_000);
    entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    entity.set_rotation_heading_pitch_roll_raw([32477, -5537, 383]);
    entity.apply_d720_euler_body_basis();
    entity.set_motion_raw([-29952, -721, -31692], [1533, -415, 1184]);
    let carrier_entity = manager.entity_mut(carrier).unwrap();
    carrier_entity.collision.health_raw = RetailRuntimeValue::Known(32_000);
    carrier_entity.collision.pre_health_damage_buffer_raw = RetailRuntimeValue::Known(0);
    fx.set_shared_retail_random_state(0xAA6E_124D);
    let packet = DamagePacket::collision(7_001);
    let taken = pair_hit(
        &mut session,
        &mut manager,
        &mut fx,
        &mut tasks,
        craft,
        DamageDeliveryRecord {
            packet,
            source_entity_type_raw: 81,
            owner_handle: carrier,
        },
    );
    assert_eq!(taken, 1_001);
    assert_eq!(fx.shared_retail_random_state(), 0xAC41_7B2F);
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
    assert!(entity
        .intro2_flyer_frame_owner
        .is_some_and(|owner| owner.craft_wreck.is_some()));
    let taken = pair_hit(
        &mut session,
        &mut manager,
        &mut fx,
        &mut tasks,
        carrier,
        DamageDeliveryRecord {
            packet,
            source_entity_type_raw: 46,
            owner_handle: craft,
        },
    );
    assert_eq!(taken, 5_001);
    assert_eq!(fx.shared_retail_random_state(), 0xAC41_7B2F);
    let carrier_entity = manager
        .iter_all()
        .find(|entity| entity.id == carrier)
        .unwrap();
    assert_eq!(
        carrier_entity.collision.health_raw,
        RetailRuntimeValue::Known(26_999)
    );
}

/// P116, retail's lab row 10 (logical world 24): once no body is left for the
/// craft's radius-0, filter-8 search, `FUN_00422CD0` succeeds without a write
/// and 402080 hands the slot's old word to C7D0/C6B0(1). ADE0 builds Aim and
/// Chase, the same-pass Aim misses that handle, and 425680's pick puts the
/// craft back in its search: every tick (169 of the world's 185 searches),
/// 9 draws from the search (the lab's 406070 x2, the pick, 406070 x2).
#[v2k_test_support::retail_test]
fn an_empty_search_puts_the_attract_craft_back_in_its_search() {
    use crate::aim_and_fire::AimAndFireFrameOutcome;
    use crate::intro2_flyers_live::Intro2FlyerSchedulerProductionOutcome;
    use crate::search_attack_acquisition::{
        TargetAcquisitionCallbackResult, TargetAcquisitionTaggedSingleton, UNWRITTEN_TARGET_ID,
    };
    use crate::search_attack_live::SearchAttackLiveAcquisitionOutcome;
    let (session, mut manager, mut fx, craft) = attract_world(10, 24);
    let others: Vec<u32> = manager
        .iter_all()
        .filter(|entity| entity.id != craft)
        .map(|entity| entity.id)
        .collect();
    for id in others {
        manager.entity_mut(id).unwrap().capability_flags &= !8;
    }
    let mut owner = Intro2FlyerSchedulerOwner::adopt_published(
        manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap(),
    )
    .unwrap();
    for tick in 1..=20 {
        let visit = tick_intro2_flyer_scheduler_owner(
            &mut manager,
            owner,
            Intro2FlyerFrame {
                resources: &session.cache,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: tick,
            },
            &mut fx,
        );
        let Intro2FlyerSchedulerProductionOutcome::B6c0Visit {
            reselected: true,
            acquisition:
                SearchAttackLiveAcquisitionOutcome::Applied {
                    result:
                        TargetAcquisitionCallbackResult::TaggedTargetAccepted {
                            target,
                            singleton: TargetAcquisitionTaggedSingleton::TargetAccepted,
                        },
                    ..
                },
            aim: Some(aim),
            ..
        } = visit.outcome
        else {
            panic!("tick {tick}: {:?}", visit.outcome);
        };
        assert_eq!(target.id, UNWRITTEN_TARGET_ID);
        assert!(matches!(
            aim.resolution.outcome,
            AimAndFireFrameOutcome::RequestOwnerTransition { .. }
        ));
        owner = visit.retained_owner.unwrap();
        let body = manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap();
        assert!(matches!(
            body.actor_tasks
                .task_in_slot(ActorTaskSlot::Secondary)
                .and_then(|task| body.actor_tasks.task_state(task)),
            Some(crate::actor_task_dispatcher::ActorTaskRuntime::TargetAcquisition(_))
        ));
    }
}

/// Retail's lab, row 10 then the warm row-2 demo: `FUN_00401BB0` writes
/// 0x8000 to type 46's shared flight table (0x281204A0 `+1C`, authored
/// 0x4000) at pass 3054, and the next demo's craft still reads 0x8000 at its
/// first Sub-G step (pass 6437), not a fresh 0x4000.
#[v2k_test_support::retail_test]
fn the_crafts_flight_table_limit_outlives_its_world_as_retails() {
    fn first_visit_limit(fx: WorldFx) -> Option<i32> {
        let (session, mut manager, mut fx, craft) = attract_world_on(2, 2, fx);
        let owner = Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap();
        tick_intro2_flyer_scheduler_owner(
            &mut manager,
            owner,
            Intro2FlyerFrame {
                resources: &session.cache,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: 1,
            },
            &mut fx,
        );
        let flyer = manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .and_then(|entity| entity.intro2_flyer_frame_owner)
            .unwrap();
        flyer.sub_g_target_limit_raw
    }
    let (session, mut manager, mut fx, craft) = attract_world(10, 24);
    let mut owner = Intro2FlyerSchedulerOwner::adopt_published(
        manager
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap(),
    )
    .unwrap();
    let mut tick = 0;
    while fx.flyer_sub_g_target_limit(TYPE46_ENTITY_TYPE).is_none() {
        tick += 1;
        assert!(tick <= 200, "no 401BB0 write in 200 ticks");
        let visit = tick_intro2_flyer_scheduler_owner(
            &mut manager,
            owner,
            Intro2FlyerFrame {
                resources: &session.cache,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: tick,
            },
            &mut fx,
        );
        owner = visit.retained_owner.unwrap();
    }
    assert_eq!(
        fx.flyer_sub_g_target_limit(TYPE46_ENTITY_TYPE),
        Some(0x8000)
    );
    assert_eq!(first_visit_limit(fx), Some(0x8000));
    assert_eq!(first_visit_limit(WorldFx::new()), None);
}

/// `FUN_00411400` drains the craft's turret shot through 44E770, which births
/// it through `FUN_004410B0`. Retail's lab on row 10 (world 24, sea 1011)
/// births pass 3843's bolt from y 897 as class 81; above the sea it stays 55.
#[v2k_test_support::retail_test]
fn a_craft_shot_at_or_below_the_sea_is_born_underwater_as_retails() {
    use crate::intro2_native_ballistic_aim::PossessedFire;
    use crate::world_fx::{ParticleEnvironment, TerrainCollisionContext};
    for (y, class) in [(897, 81), (1011, 81), (1012, 55)] {
        let (session, mut manager, mut world_fx, craft) = attract_world(10, 24);
        let metadata = flyer_runtime_metadata(&manager, TYPE46_ENTITY_TYPE);
        // FUN_004503C0 arms the craft from its row on every visit.
        assert!(
            manager.arm_attract_craft(craft, crate::attract_demo::ATTRACT_ROWS[10].craft_arming())
        );
        let body = manager.entity_mut(craft).unwrap();
        body.set_position_raw([19712, y, 14848]);
        body.emitter_muzzles = [None; 2];
        let fire = PossessedFire {
            fire_micros: 20_000,
            elapsed_micros: 20_000,
            interval_micros: 75_000,
            budget: 1,
            direction_raw: [0, 0, i32::MAX],
        };
        let (shots, _) =
            crate::intro2_flyer_aim::fire_possessed_flyer(body, metadata.as_ref(), fire).unwrap();
        assert_eq!(shots, 1);
        let drained = crate::intro2_flyer_aim::drain_intro2_flyer_shots(
            &mut manager,
            &mut world_fx,
            craft,
            ParticleEnvironment::Terrain(
                TerrainCollisionContext::from_current_level_cache(&session.cache).unwrap(),
            ),
            1,
        )
        .unwrap();
        assert_eq!(drained.materialized_particle_classes, [class], "y {y}");
    }
}

/// Retail's lab, cold start forced to row 10 (world 24, sea 1011): the craft
/// is built at the boot pose (19712, -500, 14848) before the world's terrain
/// loads, and its first visit reads state `06478805`, fully above.
#[v2k_test_support::retail_test]
fn the_attract_craft_starts_fully_above_as_retails() {
    use crate::entity_collision_state::{FULLY_ABOVE_SURFACE_STATE_BIT, SURFACE_STATE_MASK};
    let (_, manager, _, craft) = attract_world(10, 24);
    let body = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap();
    assert_eq!(
        body.collision
            .state_flags_at_0x08
            .masked(SURFACE_STATE_MASK),
        RetailRuntimeValue::Known(FULLY_ABOVE_SURFACE_STATE_BIT)
    );
}

/// P110, retail's lab, cold start forced to row 11 (world 26): the world's
/// one Power-Up (the hidden 0x3F) held on the craft for passes 3100..3104.
/// `425AF0` returns its A300 once, at pass 3104, and nothing else runs:
/// Type46's `40DB20` finds the Move style's `+30` null, so `445A90` never
/// takes it. No sound, no removal, no body moves, and the controller, the
/// campaign record, the craft and the Power-Up keep their words.
#[v2k_test_support::retail_test]
fn the_attract_craft_takes_nothing_from_a_power_up() {
    use crate::native_actor_capture::pair::{
        resolve_native_captor_active_contacts_with_playing, CaptureFeedbackPolicy,
        NativeCaptorPairBehaviorResult, NativeCaptorPairOutcome, NativeCaptorPairStage,
    };
    let (mut session, mut manager, mut fx, craft) = world26();
    let power_up = manager
        .iter_all()
        .find(|entity| entity.entity_type == 61)
        .unwrap()
        .id;
    let mut tasks = SpecializedActorTaskScheduler::new();
    tasks.register_intro2_flyer(
        Intro2FlyerSchedulerOwner::adopt_published(
            manager
                .iter_all()
                .find(|entity| entity.id == craft)
                .unwrap(),
        )
        .unwrap(),
    );
    let at = manager
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap()
        .position_raw();
    manager
        .entity_mut(power_up)
        .unwrap()
        .set_motion_raw(at, [0; 3]);
    let words = |manager: &EntityManager| {
        [craft, power_up].map(|id| {
            let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
            (
                entity.active,
                entity.position_raw(),
                entity.velocity_raw(),
                entity.collision.health_raw,
                entity.collision.state_flags_at_0x08.masked(u32::MAX),
                entity.capability_flags,
            )
        })
    };
    let before = words(&manager);
    let subject = manager
        .retail_live_order_ids()
        .find(|&id| id == craft || id == power_up)
        .unwrap();
    let other = if subject == craft { power_up } else { craft };
    let mut hull = PlayerHull::default();
    let player_craft = crate::player::PlayerCraft::new();
    let mut static_damage = StaticDamageScheduler::new();
    let mut notifications = GameplayNotifications::new();
    let outcome = resolve_native_captor_active_contacts_with_playing(
        &mut Intro2ContactFrame {
            entities: &mut manager,
            resources: &mut session.cache,
            world_fx: &mut fx,
            static_damage: &mut static_damage,
            notifications: &mut notifications,
            retail_tick: 4794,
            actor_tasks: &mut tasks,
        },
        subject,
        CaptureFeedbackPolicy::Gameplay,
        Some(PlayingPlayerContact {
            craft: Some(&player_craft),
            hull: &mut hull,
            extra_lives: RetailRuntimeValue::Known(0),
        }),
    );
    assert!(outcome.general_stop_lines().is_empty(), "{outcome:?}");
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("{outcome:?}")
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == other)
        .expect("the pair is visited");
    assert!(visit.stages.iter().any(|stage| matches!(
        stage,
        NativeCaptorPairStage::Behavior {
            owner,
            result: NativeCaptorPairBehaviorResult::PowerUpUnsupportedRecipientA300,
            ..
        } if *owner == power_up
    )));
    assert!(
        visit.physical_suppressed
            && !visit.stages.iter().any(|stage| matches!(
                stage,
                NativeCaptorPairStage::Physical { .. }
                    | NativeCaptorPairStage::DispatchPowerUpPickup
            )),
        "{visit:?}"
    );
    assert!(tasks.pending_power_up_pickup.is_none());
    assert_eq!(words(&manager), before);
}
