//! Grazing static contacts against retail lab flights of possessed bodies,
//! pass for pass: the contact is taken exactly when retail takes it.

use crate::common_mover::type9_attitude::Type9BodyBasis;
use crate::common_mover::SubAPropulsionRuntime;
use crate::entity::PossessedBodyFrame;
use crate::entity_collision_state::RetailRuntimeValue;

struct Visit<'a> {
    words: Vec<&'a str>,
    shots: Vec<[[i16; 3]; 2]>,
    /// The `K` and `L` lines, as retail enters those callbacks.
    posed: [Option<Vec<i32>>; 2],
    /// `T x,z,type`: retail has changed that cell by this visit.
    crushed: Vec<[i32; 3]>,
    matrix: Option<Type9BodyBasis>,
    /// `H`: retail's later pass moved the body.
    hit: bool,
    shot_late: bool,
    /// `C`: retail's static contact hook ran.
    contact: bool,
}

fn words(text: &str) -> Vec<i32> {
    text.split(',').map(|word| word.parse().unwrap()).collect()
}

fn triple(text: &str) -> [i16; 3] {
    let words = words(text);
    [words[0] as i16, words[1] as i16, words[2] as i16]
}

fn parse(capture: &str) -> (u32, Vec<Visit<'_>>) {
    let mut near = 8;
    let mut visits: Vec<Visit> = Vec::new();
    let mut crushed = Vec::new();
    for line in capture.lines().filter(|line| !line.starts_with('#')) {
        let parts: Vec<&str> = line.split(' ').collect();
        if parts[0] == "N" {
            near = parts[1].parse().unwrap();
            continue;
        }
        if parts[0] == "T" {
            let t = words(parts[1]);
            crushed.push([t[0], t[1], t[2]]);
            continue;
        }
        if parts[0].starts_with(|first: char| first == '-' || first.is_ascii_digit()) {
            visits.push(Visit {
                words: parts,
                shots: Vec::new(),
                posed: [None, None],
                crushed: std::mem::take(&mut crushed),
                matrix: None,
                hit: false,
                shot_late: false,
                contact: false,
            });
            continue;
        }
        let visit = visits.last_mut().expect("a visit before its lines");
        match parts[0] {
            "H" if parts.len() == 2 => visit.shot_late = true,
            "H" => visit.hit = true,
            "C" => visit.contact = true,
            "S" => visit.shots.push([triple(parts[1]), triple(parts[2])]),
            "K" => visit.posed[0] = Some(words(parts[1])),
            "L" => visit.posed[1] = Some(words(parts[1])),
            "M" => {
                let m = words(parts[1]);
                visit.matrix = Some(Type9BodyBasis {
                    lateral: [m[0], m[1], m[2]],
                    up: [m[3], m[4], m[5]],
                    forward: [m[6], m[7], m[8]],
                });
            }
            other => panic!("unknown capture line {other}"),
        }
    }
    (near, visits)
}

/// Each visit from retail's entry state. Returns the visits that part from
/// retail's, and the visits in which the port took a static contact.
fn replay(
    level: u32,
    entity_type: u32,
    near: u32,
    visits: &[Visit],
    start_tick: u32,
) -> (Vec<String>, Vec<usize>) {
    let (mut session, mut manager, _) = crate::native_type28::tests::fixture(level);
    // The body of the type that stands nearest to the flight's first visit.
    let start = triple(visits[0].words[0]);
    let id = manager
        .iter_all()
        .filter(|entity| entity.entity_type == entity_type)
        .min_by_key(|entity| {
            let position = entity.position_raw();
            [0, 2]
                .map(|axis| u32::from(position[axis].wrapping_sub(start[axis]).unsigned_abs()))
                .iter()
                .sum::<u32>()
        })
        .expect("a body of the type")
        .id;
    let water_enabled = session
        .cache
        .level_desc()
        .and_then(|level| level.raw_u32(0x84))
        .unwrap_or(0)
        != 0;
    let mut weapons = crate::weapon_inventory::WeaponInventory::new();
    let mut fx = crate::world_fx::WorldFx::new();
    let mut mismatches = Vec::new();
    let mut contacts = Vec::new();
    for (pass, pair) in visits.windows(2).enumerate() {
        let (visit, next) = (&pair[0], &pair[1]);
        let row = &visit.words;
        let angles = triple(row[2]);
        let channels = words(row[3]);
        for &[x, z, terrain_type] in &visit.crushed {
            session.cache.level_terrain_mut().unwrap().cells[(x * 256 + z) as usize].terrain_type =
                terrain_type as u8;
        }
        let entity = manager.entity_mut(id).unwrap();
        entity.set_motion_raw(triple(row[0]), triple(row[1]));
        entity.set_rotation_heading_pitch_roll_raw(angles);
        entity.physical_body_basis_q31 =
            RetailRuntimeValue::Known(visit.matrix.unwrap_or_else(|| {
                Type9BodyBasis::from_angle_words(angles[0], angles[1], angles[2])
            }));
        let target = words(row[4]);
        entity.sub_a_propulsion_runtime =
            RetailRuntimeValue::Known(Some(SubAPropulsionRuntime::from_retail_words(
                RetailRuntimeValue::Known(target[0]),
                target[1],
                100,
            )));
        entity.emitter_muzzles = [None; 2];
        let frame = PossessedBodyFrame {
            turn_channel: channels[0] as i16,
            throttle_q16: channels[1],
            pitch_channel: 0,
            fuel_raw: &mut 0,
            fuel_warning: &mut Default::default(),
            fuel_cue: &mut None,
            elapsed_micros: 20_000,
            terrain: session.cache.terrain().unwrap(),
            model_pool: &session.cache,
            water_enabled,
            retail_tick: start_tick + pass as u32,
            fire_micros: row.get(5).map_or(0, |fire| fire.parse().unwrap()),
            weapons: &mut weapons,
            world_fx: &mut fx,
        };
        let outcome = manager.possessed_body_player_control(id, frame);
        outcome.unwrap_or_else(|error| panic!("pass {pass}: {error:?}"));
        let model = manager.entity_mut(id).unwrap().model_index.unwrap();
        let outcome = manager
            .possessed_static_contact(id, model, &session.cache, start_tick + pass as u32)
            .unwrap_or_else(|error| panic!("pass {pass}: {error:?}"));
        if outcome.is_some() {
            contacts.push(pass);
        }
        let before = fx.particle_count();
        let drained = crate::intro2_projectiles::drain_intro2_projectile_source(
            &mut manager,
            &mut fx,
            &mut session.cache,
            crate::world_fx::ParticleEnvironment::Dry,
            start_tick + pass as u32,
            id,
        );
        assert!(
            drained.as_ref().is_none_or(Result::is_ok),
            "pass {pass}: {drained:?}"
        );
        // World units back to retail's words.
        let born: Vec<[[i16; 3]; 2]> = fx.test_particles_in_virgin_birth_order()[before..]
            .iter()
            .map(|particle| {
                [
                    particle
                        .position
                        .map(|axis| (axis * 256.0).round() as i32 as i16),
                    particle
                        .velocity
                        .map(|axis| (axis * 268.435_46).round() as i16),
                ]
            })
            .collect();
        let shot_matches = |(born, want): (&[[i16; 3]; 2], &[[i16; 3]; 2])| {
            born[1] == want[1]
                && (0..3).all(|axis| {
                    u32::from(born[0][axis].wrapping_sub(want[0][axis]).unsigned_abs()) <= near
                })
        };
        if born.len() != visit.shots.len()
            || !visit.shot_late && !born.iter().zip(&visit.shots).all(shot_matches)
        {
            mismatches.push(format!("pass {pass}: born {born:?} want {:?}", visit.shots));
        }
        if pass == 0 && visit.posed[0].is_some() {
            let (k, l) = (visit.posed[0].as_ref().unwrap(), visit.posed[1].as_ref());
            let n = next.posed[0].as_ref().unwrap();
            crate::entity::kl_components(manager.entity_mut(id).unwrap())
                .expect("the capture's K or L")
                .set_retail_words(
                    Some([n[0], n[1], k[2]]),
                    l.map(|l| {
                        let n = next.posed[1].as_ref().unwrap();
                        [n[0], n[1], l[2], l[3], l[4], l[5]]
                    }),
                );
        }
        let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
        let got = [
            entity.position_raw(),
            entity.velocity_raw(),
            entity.rotation_heading_pitch_roll_raw(),
        ];
        let want = [
            triple(next.words[0]),
            triple(next.words[1]),
            triple(next.words[2]),
        ];
        if got != want && !visit.hit {
            mismatches.push(format!(
                "pass {pass}: contact {} got {got:?} want {want:?}",
                outcome.is_some()
            ));
        }
    }
    (mismatches, contacts)
}

/// World 17's Type40 `047E0001` walks against a building: 153 retail static
/// contacts in 468 visits, and shots born between them.
#[v2k_test_support::retail_test]
fn a_type40_against_a_building_takes_exactly_retails_contacts() {
    let (near, visits) = parse(include_str!(
        "static_graze_replay_tests/world17_type40_building.txt"
    ));
    let (mismatches, contacts) = replay(17, 40, near, &visits, 1035);
    let retail: Vec<usize> = (0..visits.len() - 1)
        .filter(|&pass| visits[pass].contact)
        .collect();
    let port_only: Vec<_> = contacts.iter().filter(|p| !retail.contains(p)).collect();
    let retail_only: Vec<_> = retail.iter().filter(|p| !contacts.contains(p)).collect();
    assert!(
        port_only.is_empty() && retail_only.is_empty() && mismatches.is_empty(),
        "port-only {} {port_only:?}\nretail-only {} {retail_only:?}\n{} mismatches {:#?}",
        port_only.len(),
        retail_only.len(),
        mismatches.len(),
        &mismatches[..mismatches.len().min(8)]
    );
}

/// World 46's Type119 grazes a building by about one unit before it crushes
/// it (visit 38). The possession flight leaves those visits uncompared.
#[v2k_test_support::retail_test]
fn a_type119_grazing_a_building_moves_as_retails() {
    let (near, mut visits) = parse(include_str!("possession/world46_possessed_type119.txt"));
    for visit in &mut visits[..38] {
        visit.hit = false;
    }
    let (mismatches, contacts) = replay(46, 119, near, &visits, 856);
    assert!(
        mismatches.is_empty(),
        "contacts {contacts:?}\n{} mismatches {:#?}",
        mismatches.len(),
        &mismatches[..mismatches.len().min(8)]
    );
}
