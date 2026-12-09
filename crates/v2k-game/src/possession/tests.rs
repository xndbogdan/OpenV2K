use super::*;

use crate::player_hull::PlayerHull;
use crate::static_damage::StaticDamageScheduler;

fn words(text: &str) -> Vec<i32> {
    text.split(',').map(|word| word.parse().unwrap()).collect()
}

fn position(text: &str) -> [i16; 3] {
    let words = words(text);
    [words[0] as i16, words[1] as i16, words[2] as i16]
}

/// The record words +08..+20 as the lab dumps them.
fn record_words(flight: &MindBallFlight) -> Vec<i32> {
    let [x, y, z] = flight.offset_raw;
    vec![
        i32::from(x as u16) | (i32::from(y as u16) << 16),
        i32::from(z as u16),
        0,
        flight.phase,
        flight.elapsed_us,
        flight.duration_us,
        flight.fade,
    ]
}

/// The retail lab's MindBall, from its birth at the released Type17 to the
/// visit that ends its flight at the craft, 140 passes later.
#[test]
fn level1_mind_ball_matches_the_retail_lab_pass_for_pass() {
    let lines: Vec<&str> = include_str!("level1_mind_ball.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    let mut flight = MindBallFlight::born(1, 2);
    let mut ball = position(lines[0].split(' ').nth(2).unwrap());
    for (pass, line) in lines.iter().enumerate() {
        let fields: Vec<&str> = line.split(' ').collect();
        assert_eq!(ball, position(fields[2]), "ball at pass {pass}");
        assert_eq!(
            record_words(&flight),
            words(fields[3]),
            "record at pass {pass}"
        );
        let step = flight.advance(
            &mut ball,
            Some(position(fields[0])),
            Some(position(fields[1])),
            20_000,
            // The lab's return stays above the ground.
            |_, _| i16::MIN,
        );
        let expected = if pass + 1 == lines.len() {
            MindBallStep::Die
        } else {
            MindBallStep::Fly
        };
        assert_eq!(step, expected, "pass {pass}");
    }
}

#[test]
fn the_return_never_dips_under_the_ground() {
    let mut flight = MindBallFlight {
        phase: 2,
        elapsed_us: 0,
        duration_us: 1_000_000,
        offset_raw: [0x400, -0x200, 0],
        ..MindBallFlight::born(1, 2)
    };
    let mut ball = [0x400, -0x200, 0];
    flight.advance(&mut ball, None, Some([0, 0, 0]), 20_000, |_, _| -0x100);
    assert_eq!(ball[1], -0x100);
}

#[test]
fn a_gone_craft_ends_the_flight() {
    let mut flight = MindBallFlight::born(1, 2);
    let mut ball = [0; 3];
    assert_eq!(
        flight.advance(&mut ball, Some([1, 2, 3]), None, 20_000, |_, _| 0),
        MindBallStep::Die
    );
}

#[test]
fn the_countdown_releases_below_one_millisecond() {
    let mut possession = Possession::take_over(10, 20);
    for _ in 0..2999 {
        assert!(!possession.advance(true, 20_000));
    }
    assert_eq!(possession.countdown_ms, 20);
    assert!(possession.advance(true, 20_000));
    // A dying craft ends it at once, as a Hive swallowing the body does on
    // the next visit.
    let mut possession = Possession::take_over(10, 20);
    assert!(possession.advance(false, 20_000));
    let mut possession = Possession::take_over(10, 20);
    possession.swallowed();
    assert!(possession.advance(true, 20_000));
}

#[test]
fn the_draw_turns_two_rings_of_four() {
    let identity = [
        [0x7FFE_0000, 0, 0],
        [0, 0x7FFE_0000, 0],
        [0, 0, 0x7FFE_0000],
    ];
    let mut spin = MindBallSpin::default();
    // A zero spin leaves the matrix but for the table's rounding.
    let still = spin.draw(identity, 0x100, 0);
    assert_eq!(still.len(), 8);
    assert_eq!(still[0].size_word, 0xFEFF);
    assert_eq!(still[4].size_word, 0xFFFF - 0x20);
    let turned = spin.draw(identity, 0x100, 20_000);
    assert_eq!(spin, MindBallSpin(625));
    assert_ne!(turned[0].basis, turned[1].basis);
}

fn triple(text: &str) -> [i16; 3] {
    position(text)
}

/// Each captured Player Control visit from retail's entry state: the visits
/// that do not land on retail's next entry (a static contact's response aside,
/// which depends on Sub-H frames the capture does not carry).
fn replay_lab(
    manager: &mut crate::entity::EntityManager,
    cache: &mut crate::resource_cache::ResourceCache,
    id: u32,
    capture: &str,
    start_tick: u32,
    water_enabled: bool,
) -> Vec<String> {
    use crate::common_mover::type9_attitude::Type9BodyBasis;
    use crate::common_mover::SubAPropulsionRuntime;
    use crate::entity::PossessedBodyFrame;
    use crate::entity_collision_state::RetailRuntimeValue;

    let mut rows: Vec<Vec<&str>> = Vec::new();
    // Each visit's `S` lines.
    let mut shots: Vec<Vec<[[i16; 3]; 2]>> = Vec::new();
    // Each visit's `K` and `L` lines, as retail enters those callbacks.
    let mut posed: Vec<[Option<Vec<i32>>; 2]> = Vec::new();
    // `T x,z,type`: retail's body has changed that cell by this visit (a
    // crushed building), which the replay's world does not do itself.
    let mut crushed = Vec::new();
    // A windy world's `M` (body matrix at entry) and `W` (wind) lines.
    let mut windy: Vec<(Option<Type9BodyBasis>, Option<[i16; 3]>)> = Vec::new();
    // `I`: virus gas that reaches the body after the visit, by visit.
    let mut gas: Vec<Vec<([i16; 3], [i16; 3], u8, u32)>> = Vec::new();
    // Visits whose successor retail's later damage moved (`H` lines).
    let mut hit = std::collections::HashSet::new();
    let mut late = std::collections::HashSet::new();
    // `N units`: how far a capture's shot origins may sit from retail's.
    let mut near = 8;
    // A flyer's `P` (pitch), `U` (the tank) and `G` (Sub-G record) lines.
    let mut flights: Vec<Flight> = Vec::new();
    // A swimmer's `E` (frame time) and `F` (swim record) lines.
    let mut swim: Vec<(u32, Option<Vec<i32>>)> = Vec::new();
    for line in capture.lines().filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        if words[0] == "N" {
            near = words[1].parse().unwrap();
        } else if words[0] == "E" {
            swim.last_mut().expect("a visit before its time").0 = words[1].parse().unwrap();
        } else if words[0] == "B" {
            // Bits 0x06000000, which pick the first visit's attitude probes,
            // as retail's AI left them.
            let state = u32::from_str_radix(words[1], 16).unwrap();
            let mask = 0x0600_0000;
            manager
                .entity_mut(id)
                .unwrap()
                .collision
                .state_flags_at_0x08
                .overwrite(mask, state & mask);
        } else if words[0] == "D" {
            flights.last_mut().expect("a visit before its state").state =
                Some(u32::from_str_radix(words[1], 16).unwrap());
        } else if words[0] == "P" {
            flights.last_mut().expect("a visit before its pitch").pitch = words[1].parse().unwrap();
        } else if words[0] == "U" {
            flights.last_mut().expect("a visit before its tank").fuel =
                Some(words[1].parse().unwrap());
        } else if words[0] == "G" {
            flights.last_mut().expect("a visit before its record").sub_g =
                Some(self::words(words[1]));
        } else if words[0] == "F" {
            swim.last_mut().expect("a visit before its swim").1 = Some(self::words(words[1]));
        } else if words[..] == ["H", "shot"] {
            // Retail's damage moved the body before the shot was born.
            late.insert(shots.len() - 1);
        } else if words[0] == "H" || words[0] == "NARROW" {
            // NARROW: retail's sloped-ground penetration is a unit deeper
            // than the port's narrowphase finds.
            hit.insert(shots.len() - 1);
        } else if words[0] == "K" || words[0] == "L" {
            let row = posed.last_mut().expect("a visit before its words");
            row[usize::from(words[0] == "L")] = Some(self::words(words[1]));
        } else if words[0] == "I" {
            gas.last_mut().expect("a visit before its gas").push((
                triple(words[1]),
                triple(words[2]),
                words[3].parse().unwrap(),
                u32::from_str_radix(words[4], 16).unwrap(),
            ));
        } else if words[0] == "S" {
            let visit = shots.last_mut().expect("a visit before its shot");
            visit.push([triple(words[1]), triple(words[2])]);
        } else if words[0] == "T" {
            let t = self::words(words[1]);
            crushed.push((rows.len(), (t[0] * 256 + t[1]) as usize, t[2] as u8));
        } else if words[0] == "M" {
            let m = self::words(words[1]);
            let axis = |at: usize| [m[at], m[at + 1], m[at + 2]];
            windy.last_mut().expect("a visit before its matrix").0 = Some(Type9BodyBasis {
                lateral: axis(0),
                up: axis(3),
                forward: axis(6),
            });
        } else if words[0] == "W" {
            windy.last_mut().expect("a visit before its wind").1 = Some(triple(words[1]));
        } else {
            windy.push((None, None));
            swim.push((20_000, None));
            flights.push(Flight::default());
            rows.push(words);
            shots.push(Vec::new());
            gas.push(Vec::new());
            posed.push([None, None]);
        }
    }
    let mut weapons = crate::weapon_inventory::WeaponInventory::new();
    let mut fx = crate::world_fx::WorldFx::new();
    let mut mismatches = Vec::new();
    let mut fuel = 0;
    let first_flight = flights.iter().position(|flight| flight.sub_g.is_some());
    for (pass, pair) in rows.windows(2).enumerate() {
        let (row, next) = (&pair[0], &pair[1]);
        let angles = triple(row[2]);
        let [target, direction] = [words(row[4])[0], words(row[4])[1]];
        let channels = words(row[3]);
        for &(_, cell, terrain_type) in crushed.iter().filter(|(at, ..)| *at == pass) {
            cache.level_terrain_mut().unwrap().cells[cell].terrain_type = terrain_type;
        }
        let entity = manager.entity_mut(id).unwrap();
        entity.set_motion_raw(triple(row[0]), triple(row[1]));
        entity.set_rotation_heading_pitch_roll_raw(angles);
        let (matrix, wind) = windy[pass];
        entity.physical_body_basis_q31 =
            RetailRuntimeValue::Known(matrix.unwrap_or_else(|| {
                Type9BodyBasis::from_angle_words(angles[0], angles[1], angles[2])
            }));
        entity.sub_a_propulsion_runtime =
            RetailRuntimeValue::Known(Some(SubAPropulsionRuntime::from_retail_words(
                RetailRuntimeValue::Known(target),
                direction,
                100,
            )));
        fuel = flights[pass].fuel.unwrap_or(fuel);
        if let Some(state) = flights[pass].state {
            let mask = 0x0600_0000;
            manager
                .entity_mut(id)
                .unwrap()
                .collision
                .state_flags_at_0x08
                .overwrite(mask, state & mask);
        }
        if first_flight == Some(pass) {
            seed_flight(
                manager,
                id,
                channels[0] as i16,
                &flights[pass],
                &posed[pass],
            );
        }
        let frame = PossessedBodyFrame {
            turn_channel: channels[0] as i16,
            throttle_q16: channels[1],
            pitch_channel: flights[pass].pitch,
            fuel_raw: &mut fuel,
            fuel_warning: &mut Default::default(),
            fuel_cue: &mut None,
            elapsed_micros: swim[pass].0,
            terrain: cache.level_terrain().unwrap(),
            model_pool: cache,
            water_enabled,
            retail_tick: start_tick + pass as u32,
            fire_micros: row.get(5).map_or(0, |fire| fire.parse().unwrap()),
            weapons: &mut weapons,
            world_fx: &mut fx,
        };
        if let Some(wind) = wind {
            manager.set_current_wind_raw_for_test(wind);
        }
        // The draw restamps the muzzles every frame.
        manager.entity_mut(id).unwrap().emitter_muzzles = [None; 2];
        if swim[1].1.is_some() {
            seed_swim(manager, id, pass, channels[0] as i16, &swim[1].1);
        }
        let outcome = manager.possessed_body_player_control(id, frame);
        assert!(outcome.is_ok(), "pass {pass}: {outcome:?}");
        // Retail launches the queued shots after the pass's contacts.
        let static_contact = contact_pass(manager, cache, &mut fx, id, start_tick + pass as u32);
        let before = fx.particle_count();
        let beams_before: std::collections::HashSet<u32> =
            manager.iter_all().map(|entity| entity.id).collect();
        let drained = crate::intro2_projectiles::drain_intro2_projectile_source(
            manager,
            &mut fx,
            cache,
            crate::world_fx::ParticleEnvironment::Dry,
            start_tick + pass as u32,
            id,
        );
        assert!(
            drained.as_ref().is_none_or(Result::is_ok),
            "pass {pass}: {drained:?}"
        );
        // World units back to retail's words (position/256, velocity 2^28 a
        // second of microseconds).
        let born: Vec<[[i16; 3]; 2]> = fx.test_particles_in_virgin_birth_order()[before..]
            .iter()
            .map(|particle| {
                [
                    // The torus's far half is retail's negative words.
                    particle
                        .position
                        .map(|axis| (axis * 256.0).round() as i32 as i16),
                    particle
                        .velocity
                        .map(|axis| (axis * 268.435_46).round() as i16),
                ]
            })
            .collect();
        // A method-25 shot is a Type69 body rather than a particle.
        let born: Vec<[[i16; 3]; 2]> = born
            .into_iter()
            .chain(
                manager
                    .iter_all()
                    .filter(|entity| entity.entity_type == 69 && !beams_before.contains(&entity.id))
                    .map(|entity| [entity.position_raw(), entity.velocity_raw()]),
            )
            .collect();
        // Velocities are retail's words. A drawn actor's muzzle is retail's
        // camera-view stamp, which the transform pass used here lands within
        // a few units of (docs/re/GAME_MECHANICS.md, shot origins).
        let matches_retail = |(born, want): (&[[i16; 3]; 2], &[[i16; 3]; 2])| {
            born[1] == want[1]
                && (0..3)
                    .all(|axis| born[0][axis].wrapping_sub(want[0][axis]).unsigned_abs() <= near)
        };
        if born.len() != shots[pass].len()
            || !late.contains(&pass) && !born.iter().zip(&shots[pass]).all(matches_retail)
        {
            mismatches.push(format!("pass {pass}: born {born:?} want {:?}", shots[pass]));
        }
        // The particle walk follows the actors'.
        for &particle in &gas[pass] {
            gas_hit(
                manager,
                cache,
                &mut fx,
                id,
                start_tick + pass as u32,
                particle,
            );
        }
        // K and L: the bank words as the next visit enters them, the rest as
        // this one did. The first visit only takes retail's words.
        let bank = |row: &[Option<Vec<i32>>; 2], next: &[Option<Vec<i32>>; 2]| {
            let k = row[0].as_ref().map(|k| {
                let n = next[0].as_ref().unwrap();
                [n[0], n[1], k[2]]
            });
            let l = row[1].as_ref().map(|l| {
                let n = next[1].as_ref().unwrap();
                [n[0], n[1], l[2], l[3], l[4], l[5]]
            });
            (k, l)
        };
        // The tank as the next flight visit reads it.
        if let Some(want) = flights[pass + 1].fuel {
            if flights[pass].fuel.is_some() && fuel != want && !hit.contains(&pass) {
                mismatches.push(format!("pass {pass}: fuel {fuel} want {want}"));
            }
        }
        if first_flight.is_some() {
            if let Some(mismatch) = check_flight(manager, id, pass, &flights, &posed) {
                mismatches.push(mismatch);
            }
        } else if posed[pass].iter().any(Option::is_some) {
            let want = bank(&posed[pass], &posed[pass + 1]);
            let kl = crate::entity::kl_components(manager.entity_mut(id).unwrap())
                .expect("the capture's K or L");
            if pass == 0 {
                kl.set_retail_words(want.0, want.1);
            } else if kl.retail_words() != want {
                mismatches.push(format!(
                    "pass {pass}: K/L {:?} want {want:?}",
                    kl.retail_words()
                ));
            }
        }
        if swim[1].1.is_some() {
            if let Some(mismatch) = check_swim(manager, id, pass, &swim) {
                mismatches.push(mismatch);
            }
        }
        let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
        let got = [
            entity.position_raw(),
            entity.velocity_raw(),
            entity.rotation_heading_pitch_roll_raw(),
        ];
        let want = [triple(next[0]), triple(next[1]), triple(next[2])];
        if let Some(want) = windy[pass + 1].0 {
            if entity.physical_body_basis_q31 != RetailRuntimeValue::Known(want)
                && !hit.contains(&pass)
            {
                mismatches.push(format!(
                    "pass {pass}: matrix {:?} want {want:?}",
                    entity.physical_body_basis_q31
                ));
            }
        }
        if got != want && !static_contact && !hit.contains(&pass) {
            mismatches.push(format!(
                "pass {pass}: {outcome:?} got {got:?} want {want:?}"
            ));
        }
    }
    mismatches
}

/// A sibling's class-5 virus gas as retail's `FUN_0043F780` takes it: the
/// port's own sweep finds the possessed body and its particle visit runs.
fn gas_hit(
    manager: &mut crate::entity::EntityManager,
    cache: &mut crate::resource_cache::ResourceCache,
    world_fx: &mut crate::world_fx::WorldFx,
    id: u32,
    retail_tick: u32,
    (position, velocity, age, owner): ([i16; 3], [i16; 3], u8, u32),
) {
    let entity = manager.iter_all().find(|entity| entity.id == id).unwrap();
    assert_eq!(
        crate::entity_collision_state::particle_model_collision_eligible(&entity.collision),
        crate::entity_collision_state::RetailRuntimeValue::Known(true)
    );
    let model_id = entity.model_index.expect("the body's model");
    let body = [crate::world_fx::EntityCollisionModel {
        entity_id: id,
        center_world: entity.position,
        radius_raw: cache.global_model(model_id).unwrap().collision_radius_raw,
        model_id,
        body_basis: entity.stored_or_angle_basis(),
        anim_vars: Default::default(),
        state_flags_at_0x08: None,
        capability_flags_at_0x64: entity.capability_flags,
    }];
    let previous_context = match entity.current_behavior_context {
        crate::entity_collision_state::RetailRuntimeValue::Known(Some(context)) => context,
        other => panic!("behavior context {other:?}"),
    };
    // 40120 steps the particle by velocity * (dt >> 5) >> 15 before its sweep.
    let from = std::array::from_fn(|axis| {
        position[axis].wrapping_sub(((i32::from(velocity[axis]) * 625) >> 15) as i16)
    });
    assert_ne!(owner, id, "retail's gas is never the body's own");
    let impact = world_fx
        .test_model_switch_entity_hit(
            crate::world_fx::DescriptorParticleRequest {
                source_class: 5,
                position_raw: position,
                velocity_raw: velocity,
                owner: Some(crate::world_fx::ParticleOwnerAtBirth {
                    entity_id: owner,
                    entity_type: 0,
                }),
                suppresses_impact_damage: false,
            },
            from,
            f32::from(age),
            retail_tick,
            crate::world_fx::ParticleCollisionContext {
                entities: &body,
                model_pool: cache,
            },
        )
        .expect("the gas reaches the body");
    assert_eq!(impact.target_entity_id, id);
    let released = live::hit_by_particle(
        &mut live::PossessionWorld {
            entities: manager,
            tasks: &mut Default::default(),
            world_fx,
            retail_tick,
        },
        cache,
        &mut Default::default(),
        impact,
        PossessionCustody {
            state: Possession::take_over(10, id),
            native_owner: true,
            previous_context,
        },
        blast(&mut Default::default(), &mut Default::default()),
    )
    .expect("the gas hit");
    assert!(released.is_none(), "channel 6 does not kill");
}

/// The possessed body's terrain, water and static phases of the pass's 11A80 walk.
fn contact_pass(
    manager: &mut crate::entity::EntityManager,
    cache: &mut crate::resource_cache::ResourceCache,
    world_fx: &mut crate::world_fx::WorldFx,
    id: u32,
    retail_tick: u32,
) -> bool {
    let previous_context = match manager.entity_mut(id).unwrap().current_behavior_context {
        crate::entity_collision_state::RetailRuntimeValue::Known(Some(context)) => context,
        other => panic!("behavior context {other:?}"),
    };
    let mut tasks = Default::default();
    let contact = crate::possession::live::resolve_possessed_contact(
        &mut crate::intro2_contacts::Intro2ContactFrame {
            entities: manager,
            resources: cache,
            world_fx,
            static_damage: &mut Default::default(),
            notifications: &mut Default::default(),
            retail_tick,
            actor_tasks: &mut tasks,
        },
        PossessionCustody {
            state: Possession::take_over(10, id),
            native_owner: true,
            previous_context,
        },
        crate::native_actor_capture::pair::PlayingPlayerContact {
            craft: None,
            hull: &mut Default::default(),
            extra_lives: crate::entity_collision_state::RetailRuntimeValue::Known(2),
        },
    );
    let (released, static_contact) = contact.expect("contact");
    assert_eq!(released, None, "contact");
    static_contact
}

/// The lab's first possessed visits ran 40 to 120 ms: the body keeps
/// `FUN_00412DA0`'s saved-up time, capped at 125 ms with the rest carried.
#[v2k_test_support::retail_test]
fn possessed_visit_takes_the_time_the_body_saved_up() {
    let (_, mut manager, _) = crate::native_type28::tests::fixture(21);
    let id = manager
        .iter_all()
        .find(|entity| entity.entity_type == 28)
        .unwrap()
        .id;
    let entity = manager.entity_mut(id).unwrap();
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(0x0600_0000, 0x0600_0000);
    entity.collision.callback_scheduler_accumulator_us_at_0x6c =
        crate::entity_collision_state::RetailRuntimeValue::Known(120_000);
    let mut fx = crate::world_fx::WorldFx::new();
    for want in [125_000, 35_000, 20_000] {
        assert_eq!(
            manager.possessed_body_visit_micros(id, 20_000, &mut fx),
            Ok(Some(want))
        );
    }
}

/// The retail lab's possessed Type17, from the takeover on, with the throttle
/// held for a second and then the left turn: each Player Control visit from
/// retail's entry state lands on retail's next entry.
#[v2k_test_support::retail_test]
fn level1_possessed_type17_matches_the_retail_lab_pass_for_pass() {
    use crate::entity::EntityManager;
    use crate::entity_collision_state::EntityTypeRuntimeMetadata;
    use crate::session::GameSession;
    use crate::world_fx::WorldFx;

    let mut session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail PRELOAD");
    session.load_auxiliary_ovl(3, 1).expect("system overlay");
    let type_metadata = session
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
                    ..EntityTypeRuntimeMetadata::default()
                })
        })
        .collect::<Vec<_>>();
    session.load_level_by_id(13, 1).expect("world 13");
    let mut world_fx = WorldFx::new();
    let mut manager = EntityManager::from_fresh_new_game_level_with_type_metadata(
        session.cache.level_desc().expect("world 13 descriptor"),
        &type_metadata,
        Some(session.cache.terrain().expect("world 13 terrain")),
        0,
        &mut world_fx,
    )
    .expect("world 13 actors");
    let id = manager
        .iter_all()
        .find(|entity| entity.entity_type == 17)
        .expect("a Type17")
        .id;
    let water_enabled = session
        .cache
        .level_desc()
        .and_then(|level| level.raw_u32(0x84))
        .unwrap_or(0)
        != 0;
    let mismatches = replay_lab(
        &mut manager,
        &mut session.cache,
        id,
        include_str!("level1_possessed.txt"),
        1453,
        water_enabled,
    );
    // Pass 65 ends in a contact of the later contact pass (11A80), which
    // this visit does not own. A static-model contact's response depends on
    // the legs' Sub-H frames, which the capture does not carry, so those
    // passes are compared only for their absence of a stop.
    let passes: Vec<&str> = mismatches
        .iter()
        .map(|line| line.split(':').next().unwrap())
        .collect();
    assert_eq!(
        passes,
        ["pass 65"],
        "{}",
        mismatches.join(
            "
"
        )
    );
}

fn level_water(session: &crate::session::GameSession) -> bool {
    session
        .cache
        .level_desc()
        .and_then(|level| level.raw_u32(0x84))
        .unwrap_or(0)
        != 0
}

#[derive(Default)]
struct Flight {
    /// The state word whenever its detail bits change.
    state: Option<u32>,
    pitch: i16,
    fuel: Option<i32>,
    sub_g: Option<Vec<i32>>,
}

/// A replayed flyer takes the words its AI had left before the takeover: the
/// Sub-G record, and Sub-K's and Sub-L's before the first flight visit's own
/// easing.
fn seed_flight(
    manager: &mut crate::entity::EntityManager,
    id: u32,
    channel: i16,
    first: &Flight,
    posed: &[Option<Vec<i32>>; 2],
) {
    use crate::entity_collision_state::RetailRuntimeValue;
    let entity_type = manager.entity_mut(id).unwrap().entity_type;
    let RetailRuntimeValue::Known(Some(sub_d)) = manager
        .type_runtime_metadata(entity_type)
        .unwrap()
        .sub_d_steering_descriptor
    else {
        panic!("flyer Sub-D");
    };
    let entity = manager.entity_mut(id).unwrap();
    let RetailRuntimeValue::Known(Some(sub_g)) = &mut entity.sub_g_06070_runtime else {
        panic!("flyer Sub-G");
    };
    sub_g.set_retail_record(first.sub_g.as_ref().unwrap());
    let parts = crate::entity::flight_parts(entity).expect("flyer K/L");
    let step = i32::from(crate::hover::steering_step_raw(
        channel,
        20_000,
        sub_d.steering_divisor_raw,
    ));
    if let (Some(k), Some((smoothed, output))) = (&posed[0], parts.sub_k) {
        *output = [k[0] as i16, k[1] as i16];
        *smoothed = (k[2] - 4096..k[2] + 4096)
            .find(|word| word + ((step - word) >> 2) == k[2])
            .expect("a smoothed word");
    }
    if let (Some(l), Some((target, _, output))) = (&posed[1], parts.sub_l) {
        *output = [l[0] as i16, l[1] as i16];
        *target = [l[2] as i16, l[3] as i16, l[4] as i16];
    }
}

/// After visit `pass`: Sub-G's lasting words and the K/L bank words as the
/// next flight visit enters them, the rest as this one did.
fn check_flight(
    manager: &mut crate::entity::EntityManager,
    id: u32,
    pass: usize,
    flights: &[Flight],
    posed: &[[Option<Vec<i32>>; 2]],
) -> Option<String> {
    use crate::entity_collision_state::RetailRuntimeValue;
    let (Some(this), Some(next)) = (&flights[pass].sub_g, &flights[pass + 1].sub_g) else {
        return None;
    };
    let entity = manager.entity_mut(id).unwrap();
    let RetailRuntimeValue::Known(Some(sub_g)) = entity.sub_g_06070_runtime else {
        panic!("flyer Sub-G");
    };
    let mut want = vec![next[2], next[3]];
    want.extend_from_slice(&next[4..10]);
    want.push(next[11]);
    want.extend_from_slice(&next[12..18]);
    let got = sub_g.retail_record();
    let pitch_step = sub_g.angle_raw_at_0x1e();
    if got != want || pitch_step != RetailRuntimeValue::Known(this[1] as i16) {
        return Some(format!(
            "pass {pass}: Sub-G {got:?} {pitch_step:?} want {want:?} {}",
            this[1]
        ));
    }
    let parts = crate::entity::flight_parts(entity).expect("flyer K/L");
    if let (Some(k), Some(after), Some((smoothed, output))) =
        (&posed[pass][0], &posed[pass + 1][0], parts.sub_k)
    {
        let got = [i32::from(output[0]), i32::from(output[1]), *smoothed];
        if got != [after[0], after[1], k[2]] {
            return Some(format!(
                "pass {pass}: K {got:?} want {:?}",
                [after[0], after[1], k[2]]
            ));
        }
    }
    if let (Some(l), Some(after), Some((target, exact, output))) =
        (&posed[pass][1], &posed[pass + 1][1], parts.sub_l)
    {
        let got = [
            i32::from(output[0]),
            i32::from(output[1]),
            i32::from(target[0]),
            i32::from(target[1]),
            i32::from(target[2]),
            *exact,
        ];
        let want = [after[0], after[1], l[2], l[3], l[4], l[5]];
        if got != want {
            return Some(format!("pass {pass}: L {got:?} want {want:?}"));
        }
    }
    None
}

/// A replayed swimmer takes retail's record, which its own task had run
/// before the takeover: the constants before the first visit, the running
/// words before the first swim step. `F` is phase, bias, smoothed turn,
/// forward and vertical acceleration, clearance, speed, reversal, follow,
/// target, K's smoothed turn and the model words.
fn seed_swim(
    manager: &mut crate::entity::EntityManager,
    id: u32,
    pass: usize,
    channel: i16,
    first: &Option<Vec<i32>>,
) {
    let f = first.as_ref().expect("the first swim step's record");
    let entity_type = manager.entity_mut(id).unwrap().entity_type;
    let divisor = match manager
        .type_runtime_metadata(entity_type)
        .unwrap()
        .sub_d_steering_descriptor
    {
        crate::entity_collision_state::RetailRuntimeValue::Known(Some(d)) => d.steering_divisor_raw,
        other => panic!("swimmer Sub-D {other:?}"),
    };
    let fish = manager
        .entity_mut(id)
        .unwrap()
        .shared_fish_runtime
        .as_mut()
        .expect("a swimmer");
    if pass == 0 {
        fish.sub_f.phase_bias_raw = f[1];
        fish.sub_f.clearance_raw = f[5];
        fish.sub_f.target_speed_raw = f[6];
        fish.sub_f.reversal_raw = f[7] as u8;
        fish.sub_f.follow_target_mode_raw = f[8] as u8;
        fish.sub_f.target_position_raw = [f[9] as i16, f[10] as i16, f[11] as i16];
    } else if pass == 1 {
        fish.sub_f.phase_raw = f[0] as u32;
        fish.sub_f.forward_acceleration_raw = f[3];
        fish.sub_f.vertical_acceleration_raw = f[4];
        for (word, want) in fish.variables[1..].iter_mut().zip(&f[13..]) {
            *word = *want as u16;
        }
        // Any word the visit's own smoothing turns into retail's.
        let step = i32::from(crate::hover::steering_step_raw(channel, 20_000, divisor));
        let before = |after: i32, shift: u32| {
            (after - 4096..after + 4096)
                .find(|word| word + ((step - word) >> shift) == after)
                .expect("a smoothed word")
        };
        fish.sub_f.smoothed_turn_raw = before(f[2], 4);
        fish.sub_k_smoothed_raw = before(f[12], 2);
    }
}

/// The swim record after visit `pass`: the smoothed words and Sub-K's as the
/// visit's swim step entered them, the rest as the next one does.
fn check_swim(
    manager: &mut crate::entity::EntityManager,
    id: u32,
    pass: usize,
    swim: &[(u32, Option<Vec<i32>>)],
) -> Option<String> {
    let (Some(this), Some(next)) = (&swim[pass].1, &swim[pass + 1].1) else {
        return None;
    };
    let entity_type = manager.entity_mut(id).unwrap().entity_type;
    let k_words: Vec<usize> = match manager
        .type_runtime_metadata(entity_type)
        .unwrap()
        .common_mover_gkl_payloads
    {
        crate::entity_collision_state::RetailRuntimeValue::Known(gkl) => gkl
            .sub_k
            .map_or(Vec::new(), |words| words.map(usize::from).to_vec()),
        other => panic!("swimmer Sub-K {other:?}"),
    };
    let fish = manager
        .entity_mut(id)
        .unwrap()
        .shared_fish_runtime
        .as_mut()
        .expect("a swimmer");
    // The first swim step's K words were read after its own K had run.
    if pass == 1 {
        for &word in &k_words {
            fish.variables[word] = this[12 + word] as u16;
        }
    }
    let mut got = vec![
        fish.sub_f.phase_raw as i32,
        fish.sub_f.forward_acceleration_raw,
        fish.sub_f.vertical_acceleration_raw,
        fish.sub_f.smoothed_turn_raw,
        if k_words.is_empty() {
            0
        } else {
            fish.sub_k_smoothed_raw
        },
    ];
    let mut want = vec![
        next[0],
        next[3],
        next[4],
        this[2],
        if k_words.is_empty() { 0 } else { this[12] },
    ];
    for word in 1..=this.len() - 13 {
        got.push(i32::from(fish.variables[word]));
        want.push(if k_words.contains(&word) {
            this[12 + word]
        } else {
            next[12 + word]
        });
    }
    (got != want).then(|| format!("pass {pass}: swim {got:?} want {want:?}"))
}

/// A body no level places (10, 57 and 87 here), born by the world's Hive as
/// retail's is.
fn hive_born(
    session: &crate::session::GameSession,
    manager: &mut crate::entity::EntityManager,
    world_fx: &mut crate::world_fx::WorldFx,
    entity_type: u32,
) -> crate::entity::NativeHiveNewborn {
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .expect("the world's Hive");
    let request = crate::hive_birth::HiveBirthRequest {
        entity_type,
        position_raw: hive.position_raw(),
        objective: false,
        source_id: hive.id,
    };
    manager
        .append_native_hive_child(
            request,
            crate::entity::NativeHiveChildConstructionContext {
                resources: crate::entity::EntityConstructionResources::new(
                    session.cache.terrain(),
                    session.cache.terrain_objects(),
                ),
                retail_tick: 0,
                waves_enabled: level_water(session),
            },
            world_fx,
        )
        .expect("the birth")
}

/// A Type56 or Type105, which only a splitting parent births: built by that
/// birth at the world's first parent, as the lab's kill does.
fn split_born(
    session: &crate::session::GameSession,
    manager: &mut crate::entity::EntityManager,
    fx: &mut crate::world_fx::WorldFx,
    tasks: Option<&mut crate::specialized_actor_task_production::SpecializedActorTaskScheduler>,
    entity_type: u32,
) -> u32 {
    use crate::native_ground_actor::NativeGroundTaskCustody;
    let parent_type = if entity_type == 56 { 40 } else { 31 };
    let parent = manager
        .iter_all()
        .find(|entity| entity.entity_type == parent_type)
        .expect("the world's splitting parent");
    let request = crate::split_and_explode::SplitChildRequest {
        requested_entity_handle_raw: 0,
        entity_type,
        position_raw: parent.position_raw(),
        objective: false,
        velocity_raw: [0; 3],
        rotation_heading_pitch_roll_raw: [0; 3],
    };
    if entity_type == 56 {
        let birth = manager
            .construct_native_type56(request, &session.cache, fx, 0)
            .expect("the birth");
        let id = birth.owner.entity_id();
        if let Some(tasks) = tasks {
            tasks.register_split_type56_child(birth.owner).unwrap();
        }
        id
    } else {
        let birth = manager
            .construct_native_type31_family_child(request, &session.cache, fx, 0)
            .expect("the birth");
        let id = birth.owner.entity_id();
        if let Some(tasks) = tasks {
            tasks
                .register_split_type31_family_child(birth.owner)
                .unwrap();
        }
        id
    }
}

/// The first retail-built body of `entity_type` in world `level`, flown as
/// the lab flew it: the visits that part from retail's.
fn flown_world(level: u32, entity_type: u32, capture: &str, start_tick: u32) -> Vec<String> {
    let (mut session, mut manager, mut fx) = crate::native_type28::tests::fixture(level);
    let placed = manager
        .iter_all()
        .find(|entity| entity.entity_type == entity_type)
        .map(|entity| entity.id);
    let id = placed.unwrap_or_else(|| match entity_type {
        56 | 105 => split_born(&session, &mut manager, &mut fx, None, entity_type),
        _ => hive_born(&session, &mut manager, &mut fx, entity_type).entity_id(),
    });
    let water_enabled = level_water(&session);
    replay_lab(
        &mut manager,
        &mut session.cache,
        id,
        capture,
        start_tick,
        water_enabled,
    )
}

/// Each swimmer the port possesses, flown in the flight style after its first
/// visit: the swim record, the pose and the armed ones' shots.
#[v2k_test_support::retail_test]
fn possessed_swimmers_swim_and_fire_like_the_retail_lab() {
    macro_rules! run {
        ($level:literal, $entity_type:literal, $start_tick:literal) => {{
            let mismatches = flown_world(
                $level,
                $entity_type,
                include_str!(concat!(
                    "world",
                    stringify!($level),
                    "_possessed_type",
                    stringify!($entity_type),
                    ".txt"
                )),
                $start_tick,
            );
            assert!(
                mismatches.is_empty(),
                "Type{}: {} mismatches, first {:#?}",
                $entity_type,
                mismatches.len(),
                &mismatches[..mismatches.len().min(8)]
            );
        }};
    }
    run!(22, 19, 826);
    run!(22, 20, 825);
    run!(22, 21, 826);
    run!(22, 25, 825);
    run!(22, 37, 826);
    run!(23, 117, 875);
}

/// Each flyer the port possesses: the hover first visit, then the flight style
/// with its lift, fuel, Sub-G, K/L and the armed ones' shots.
#[v2k_test_support::retail_test]
fn possessed_flyers_fly_and_fire_like_the_retail_lab() {
    let mut failed = Vec::new();
    for (level, entity_type, capture, start_tick) in [
        (42, 5, include_str!("world42_possessed_type5.txt"), 48),
        (42, 5, include_str!("world42_possessed_type5_dry.txt"), 48),
        (24, 13, include_str!("world24_possessed_type13.txt"), 48),
        (24, 29, include_str!("world24_possessed_type29.txt"), 48),
        (20, 14, include_str!("world20_possessed_type14.txt"), 48),
        (20, 15, include_str!("world20_possessed_type15.txt"), 48),
        (22, 41, include_str!("world22_possessed_type41.txt"), 49),
        (42, 108, include_str!("world42_possessed_type108.txt"), 48),
        (19, 55, include_str!("world19_possessed_type55.txt"), 49),
        (25, 126, include_str!("world25_possessed_type126.txt"), 49),
        (31, 39, include_str!("world31_possessed_type39.txt"), 49),
        (38, 81, include_str!("world38_possessed_type81.txt"), 49),
        (39, 80, include_str!("world39_possessed_type80.txt"), 49),
        (20, 57, include_str!("world20_possessed_type57.txt"), 178),
        (20, 87, include_str!("world20_possessed_type87.txt"), 1609),
        (39, 10, include_str!("world39_possessed_type10.txt"), 1608),
        (17, 11, include_str!("world17_possessed_type11.txt"), 6309),
        (42, 43, include_str!("world42_possessed_type43.txt"), 48),
    ] {
        let mismatches = flown_world(level, entity_type, capture, start_tick);
        if !mismatches.is_empty() {
            failed.push(format!(
                "Type{entity_type}: {} mismatches, first {:#?}",
                mismatches.len(),
                &mismatches[..mismatches.len().min(8)]
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{}",
        failed.join(
            "
"
        )
    );
}

/// Each armed body the port possesses, flown with the fire key, thrust and
/// both turns.
#[v2k_test_support::retail_test]
fn possessed_armed_bodies_fly_and_fire_like_the_retail_lab() {
    macro_rules! run {
        ($level:literal, $entity_type:literal, $start_tick:literal) => {
            let mismatches = flown_world(
                $level,
                $entity_type,
                include_str!(concat!(
                    "world",
                    $level,
                    "_possessed_type",
                    $entity_type,
                    ".txt"
                )),
                $start_tick,
            );
            assert_eq!(mismatches, Vec::<String>::new(), "Type{}", $entity_type);
        };
    }
    run!(18, 16, 976);
    run!(16, 18, 994);
    run!(14, 58, 1017);
    run!(26, 76, 906);
    run!(26, 77, 906);
    run!(24, 94, 917);
    run!(24, 122, 917);
    run!(28, 128, 1073);
    run!(14, 47, 1116);
    run!(28, 71, 1073);
    run!(17, 40, 1034);
    run!(16, 31, 1044);
    run!(26, 109, 1104);
    run!(17, 56, 984);
    run!(16, 105, 994);
}

/// The bodies with Sub-K or Sub-L: motion, every shot and the model words the
/// two callbacks write.
#[v2k_test_support::retail_test]
fn possessed_sub_k_and_sub_l_bodies_fly_like_the_retail_lab() {
    macro_rules! flight {
        ($level:literal, $entity_type:literal, $start_tick:literal) => {
            (
                $level,
                $entity_type,
                include_str!(concat!(
                    "world",
                    $level,
                    "_possessed_type",
                    $entity_type,
                    ".txt"
                )),
                $start_tick,
            )
        };
    }
    let mut failed = Vec::new();
    for (level, entity_type, capture, start_tick) in [
        flight!(17, 30, 984),
        flight!(27, 127, 1022),
        flight!(31, 12, 884),
        flight!(32, 32, 878),
        flight!(41, 129, 1023),
        flight!(42, 33, 795),
        flight!(42, 38, 793),
        flight!(46, 119, 856),
        flight!(47, 2, 844),
    ] {
        let mismatches = flown_world(level, entity_type, capture, start_tick);
        if !mismatches.is_empty() {
            let first = mismatches[..mismatches.len().min(5)].to_vec();
            failed.push((entity_type, mismatches.len(), first));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// World 21's Type28 under Player Control: coasting, the throttle, both
/// turns and the throttle with a turn, to the TAB release.
#[v2k_test_support::retail_test]
fn a_possessed_type28_matches_the_retail_lab_pass_for_pass() {
    let mismatches = flown_world(21, 28, include_str!("world21_possessed_type28.txt"), 170);
    assert_eq!(mismatches, Vec::<String>::new());
}

/// World 14's Type53 the same way, until it runs into another body, which
/// the later contact pass moves.
#[v2k_test_support::retail_test]
fn a_possessed_type53_matches_the_retail_lab_pass_for_pass() {
    let mismatches = flown_world(14, 53, include_str!("world14_possessed_type53.txt"), 239);
    assert_eq!(mismatches, Vec::<String>::new());
}

/// World 18's Type73 (no legs, no hold) the same way, and its Type26, which
/// meets a static object: its contact passes land too, until retail's crush
/// has removed the object (visit 186), which the replay then does.
#[v2k_test_support::retail_test]
fn a_possessed_type26_and_type73_match_the_retail_lab_pass_for_pass() {
    const GONE: usize = 186;
    let type73 = flown_world(18, 73, include_str!("world18_possessed_type73.txt"), 199);
    assert_eq!(type73, Vec::<String>::new(), "Type73");

    let (mut session, mut manager, _) = crate::native_type28::tests::fixture(18);
    let id = manager
        .iter_all()
        .find(|entity| entity.entity_type == 26)
        .expect("a Type26")
        .id;
    let rows: Vec<&str> = include_str!("world18_possessed_type26.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();
    let water = level_water(&session);
    let touched = rows[..=GONE].join(
        "
",
    );
    let mismatches = replay_lab(&mut manager, &mut session.cache, id, &touched, 200, water);
    assert_eq!(mismatches, Vec::<String>::new(), "Type26 up to the crush");
    let terrain = session.cache.level_terrain_mut().expect("world 18 terrain");
    terrain.cells[111 * v2k_formats::terrain::GRID_SIZE + 92].attribute = 0;
    let clear = rows[GONE..].join(
        "
",
    );
    let start = 200 + GONE as u32;
    let mismatches = replay_lab(&mut manager, &mut session.cache, id, &clear, start, water);
    assert_eq!(mismatches, Vec::<String>::new(), "Type26 after the crush");
}

/// The controls list reads each body's parts as its visit does: a driver, an
/// armed driver, a flyer, a swimmer, an armed swimmer and Type43, which has
/// no Sub-D and only fires.
#[v2k_test_support::retail_test]
fn the_controls_list_reads_what_reaches_each_possessed_body() {
    use crate::entity::{PossessedControls, PossessedMovement::*};
    let control = |turns, movement, fires| PossessedControls {
        turns,
        movement,
        fires,
        carries: false,
    };
    for (level, entity_type, expected) in [
        (18, 26, control(true, Drives, false)),
        (14, 58, control(true, Drives, true)),
        (22, 41, control(true, Flies, false)),
        (22, 20, control(true, Neither, false)),
        (22, 19, control(true, Neither, true)),
        (42, 43, control(false, Neither, true)),
    ] {
        let (session, mut manager, mut fx) = crate::native_type28::tests::fixture(level);
        let placed = manager
            .iter_all()
            .find(|entity| entity.entity_type == entity_type)
            .map(|entity| entity.id);
        let id = placed
            .unwrap_or_else(|| hive_born(&session, &mut manager, &mut fx, entity_type).entity_id());
        assert_eq!(
            manager.possessed_controls(id),
            Some(expected),
            "Type{entity_type}"
        );
    }
}

/// `FUN_004480E0`'s install as the session makes it, on a body in its own
/// native owner's custody.
fn possess(
    manager: &mut crate::entity::EntityManager,
    tasks: &mut crate::specialized_actor_task_production::SpecializedActorTaskScheduler,
    body: u32,
) -> PossessionCustody {
    let entity = manager.iter_all().find(|entity| entity.id == body).unwrap();
    assert!(native_allocation_authenticates(entity));
    assert!(live::takeover_keeps_hold(manager, body));
    let crate::entity_collision_state::RetailRuntimeValue::Known(Some(previous_context)) =
        entity.current_behavior_context
    else {
        panic!("a context")
    };
    let context = manager.player_control_context(body).expect("a context");
    assert!(tasks.release_body_for_possession(body));
    manager.possess_body_tasks(body, context);
    let craft = manager.player().expect("the craft").id;
    let custody = PossessionCustody {
        state: Possession::take_over(craft, body),
        native_owner: true,
        previous_context,
    };
    tasks.possession = Some(custody);
    custody
}

/// Each body flown over its world with the pair walk, then released into its
/// own owner, taken again and killed: class12 (the swimmers' on their own
/// owner), class1 or class63, the lethal
/// split and quiet death of Types 73 and 109, or the class18 split of Types
/// 31 and 40.
#[v2k_test_support::retail_test]
fn possessed_bodies_fly_release_and_die_under_their_own_owners() {
    use crate::entity::PossessedBodyFrame;
    use crate::gameplay_notifications::GameplayNotifications;
    use crate::native_type28::tests::{adopt_world, fixture, lethal_hit, tick};
    use crate::specialized_actor_task_production::SpecializedActorTaskFamily as Family;
    use crate::static_damage::StaticDamageScheduler;

    for (level, entity_type, family) in [
        (18, 16, Family::Intro2Type16),
        (28, 128, Family::Intro2Type16),
        (14, 47, Family::Intro2Type47Scheduler),
        (28, 71, Family::Intro2Type47Scheduler),
        (17, 40, Family::NativeType40),
        (16, 31, Family::NativeType31Family),
        (26, 109, Family::NativeType31Family),
        (16, 18, Family::NativeType18),
        (14, 58, Family::Intro2Type58),
        (26, 76, Family::NativeType76Family),
        (26, 77, Family::NativeType76Family),
        (24, 94, Family::Intro2Type94),
        (24, 122, Family::NativeType122),
        (21, 28, Family::NativeType28),
        (14, 53, Family::Intro2Type53),
        (18, 26, Family::Intro2Type26),
        (18, 73, Family::NativeType31Family),
        (17, 30, Family::NativeType30),
        (42, 33, Family::NativeType30),
        (31, 12, Family::NativeType12Family),
        (27, 127, Family::NativeType12Family),
        (32, 32, Family::NativeType38Family),
        (42, 38, Family::NativeType38Family),
        (46, 119, Family::NativeType38Family),
        (41, 129, Family::NativeType38Family),
        (47, 2, Family::NativeType38Family),
        (22, 19, Family::SharedFish),
        (22, 20, Family::SharedFish),
        (22, 21, Family::SharedFish),
        (22, 25, Family::SharedFish),
        (22, 37, Family::SharedFish),
        (23, 117, Family::SharedFish),
        (42, 5, Family::Intro2Type10),
        (24, 29, Family::Intro2Type10),
        (19, 55, Family::Intro2Type10),
        (25, 126, Family::Intro2Type10),
        (38, 81, Family::Intro2Type10),
        (39, 80, Family::Intro2Type10),
        (24, 13, Family::Intro2Type13SearchAttack),
        (20, 14, Family::Intro2FlyerScheduler),
        (20, 15, Family::Intro2FlyerScheduler),
        (31, 39, Family::Intro2FlyerScheduler),
        (22, 41, Family::Intro2FlyerScheduler),
        (42, 108, Family::Intro2FlyerScheduler),
        (20, 57, Family::Intro2Type57),
        (20, 87, Family::Intro2FlyerScheduler),
        (39, 10, Family::Intro2Type10),
        (17, 11, Family::Intro2Type10),
        (42, 43, Family::NativeType43),
        (17, 56, Family::NativeType56),
        (16, 105, Family::NativeType31Family),
    ] {
        let (mut session, mut manager, mut fx) = fixture(level);
        let mut tasks = adopt_world(&mut manager);
        let mut static_damage = StaticDamageScheduler::new();
        let mut notifications = GameplayNotifications::new();
        let placed = manager
            .iter_all()
            .find(|entity| entity.entity_type == entity_type)
            .map(|entity| entity.id);
        let body = placed.unwrap_or_else(|| {
            if matches!(entity_type, 56 | 105) {
                return split_born(
                    &session,
                    &mut manager,
                    &mut fx,
                    Some(&mut tasks),
                    entity_type,
                );
            }
            let newborn = hive_born(&session, &mut manager, &mut fx, entity_type);
            let id = newborn.entity_id();
            tasks.register_native_newborn(newborn);
            id
        });
        assert_eq!(tasks.family_for(body), Some(family));
        let custody = possess(&mut manager, &mut tasks, body);
        assert_eq!(tasks.family_for(body), None);
        for t in 5000..5200 {
            let pass = tick(
                &mut tasks,
                &mut manager,
                &mut session,
                &mut fx,
                &mut static_damage,
                &mut notifications,
                t,
            );
            assert!(pass.block.is_none(), "world{level} {t}: {:?}", pass.block);
            manager
                .possessed_body_player_control(
                    body,
                    PossessedBodyFrame {
                        turn_channel: if t % 100 < 50 { 2303 } else { 0 },
                        throttle_q16: 65536,
                        pitch_channel: 0,
                        fuel_raw: &mut 200_000,
                        fuel_warning: &mut Default::default(),
                        fuel_cue: &mut None,
                        elapsed_micros: 20_000,
                        terrain: session.cache.level_terrain().unwrap(),
                        model_pool: &session.cache,
                        water_enabled: false,
                        retail_tick: t,
                        // The armed bodies fire for part of the flight.
                        fire_micros: if t % 80 < 40 { 20_000 } else { 0 },
                        weapons: &mut crate::weapon_inventory::WeaponInventory::new(),
                        world_fx: &mut fx,
                    },
                )
                .unwrap_or_else(|block| panic!("world{level} {t}: {block:?}"));
            let model = manager.entity_mut(body).unwrap().model_index.unwrap();
            let contact = manager
                .possessed_static_contact(body, model, &session.cache, t)
                .unwrap_or_else(|block| panic!("world{level} {t}: {block:?}"));
            if let Some(contact) = contact {
                // Types 16, 26, 28, 30, 31, 32, 109, 119 and 128 hold 0x400 in +C0.
                assert_eq!(
                    contact.crush,
                    matches!(entity_type, 16 | 26 | 28 | 30 | 31 | 32 | 109 | 119 | 128)
                );
            }
            let pairs = crate::native_actor_capture::pair::resolve_native_captor_active_contacts(
                &mut crate::intro2_contacts::Intro2ContactFrame {
                    entities: &mut manager,
                    resources: &mut session.cache,
                    world_fx: &mut fx,
                    static_damage: &mut static_damage,
                    notifications: &mut notifications,
                    retail_tick: t,
                    actor_tasks: &mut tasks,
                },
                body,
                crate::native_actor_capture::pair::CaptureFeedbackPolicy::Gameplay,
            );
            assert!(
                !matches!(
                    pairs,
                    crate::native_actor_capture::pair::NativeCaptorPairOutcome::Blocked { .. }
                ),
                "world{level} {t}: {pairs:?}"
            );
        }
        let released = live::release(
            &mut live::PossessionWorld {
                entities: &mut manager,
                tasks: &mut tasks,
                world_fx: &mut fx,
                retail_tick: 5200,
            },
            &mut session.cache,
            custody,
        );
        tasks.possession = None;
        assert_eq!(released.behavior_stop, None, "world{level}");
        assert!(released.mind_ball.is_ok(), "world{level}");
        assert_eq!(tasks.family_for(body), Some(family), "world{level}");
        for t in 5201..5300 {
            let pass = tick(
                &mut tasks,
                &mut manager,
                &mut session,
                &mut fx,
                &mut static_damage,
                &mut notifications,
                t,
            );
            assert!(pass.block.is_none(), "world{level} {t}: {:?}", pass.block);
        }

        let custody = possess(&mut manager, &mut tasks, body);
        // 416820 births two of a 73 or 109; class18 splits a 31 into eight
        // 105s and a 40 into eight 56s.
        let child = match entity_type {
            31 => 105,
            40 => 56,
            other => other,
        };
        let split_bodies = |manager: &crate::entity::EntityManager| {
            manager
                .iter_all()
                .filter(|entity| entity.entity_type == child)
                .count()
        };
        let before = split_bodies(&manager);
        // Hit on a channel the type takes damage from; a type whose damage
        // multipliers are all zero takes none, so its death is run directly.
        let channel = manager
            .type_runtime_metadata(entity_type)
            .and_then(|metadata| metadata.damage_profile)
            .and_then(|profile| profile.multipliers_q8.iter().position(|&q8| q8 != 0));
        let mut impact = lethal_hit(body);
        impact.damage.as_mut().unwrap().packet.channels = [channel.unwrap_or(1) as i32, 0];
        let mut world = live::PossessionWorld {
            entities: &mut manager,
            tasks: &mut tasks,
            world_fx: &mut fx,
            retail_tick: 5300,
        };
        let mut hull = PlayerHull::default();
        let hit = live::hit_by_particle(
            &mut world,
            &mut session.cache,
            &mut notifications,
            impact,
            custody,
            blast(&mut static_damage, &mut hull),
        )
        .expect("the hit");
        assert_eq!(
            hit.is_none(),
            channel.is_none(),
            "world{level} Type{entity_type}"
        );
        let released = hit.unwrap_or_else(|| {
            live::die(
                &mut world,
                &mut session.cache,
                &mut notifications,
                custody,
                blast(&mut static_damage, &mut hull),
            )
            .expect("the death runs")
        });
        assert_eq!(released.behavior_stop, None, "world{level}");
        if matches!(entity_type, 21 | 25 | 37) {
            // Class12's flip, still under the fish owner, which runs it.
            assert_eq!(tasks.family_for(body), Some(Family::SharedFish));
            for t in 5301..5400 {
                let pass = tick(
                    &mut tasks,
                    &mut manager,
                    &mut session,
                    &mut fx,
                    &mut static_damage,
                    &mut notifications,
                    t,
                );
                assert!(pass.block.is_none(), "world{level} {t}: {:?}", pass.block);
            }
        } else if entity_type == 57 {
            assert_eq!(tasks.family_for(body), Some(Family::Intro2Type57Tumble));
        } else if matches!(entity_type, 5 | 10 | 11 | 29 | 55) {
            // Class11's tumble out of the sky.
            assert_eq!(tasks.family_for(body), Some(Family::Intro2Type10Tumble));
        } else if matches!(entity_type, 15 | 87 | 108) {
            // Class2's quiet end.
            assert_eq!(tasks.family_for(body), None);
        } else if entity_type == 41 {
            // Class12, under the flyer owner.
            assert_eq!(tasks.family_for(body), Some(Family::Intro2FlyerScheduler));
        } else if matches!(
            entity_type,
            2 | 12
                | 13
                | 14
                | 19
                | 20
                | 32
                | 38
                | 39
                | 43
                | 71
                | 80
                | 81
                | 117
                | 119
                | 126
                | 127
                | 128
                | 129
        ) {
            // The class1/class63 alternate has run its explosion.
            assert_eq!(tasks.family_for(body), None);
            assert!(
                crate::class49_death::finished_terminal_hit_authenticates(&manager, body),
                "world{level} Type{entity_type}"
            );
        } else if entity_type == 56 {
            // Class2's quiet end.
            assert_eq!(tasks.family_for(body), None);
            assert!(crate::native_type56::death::finished_terminal_authenticates(&manager, body));
        } else if entity_type == 105 {
            assert_eq!(tasks.family_for(body), None);
            assert!(crate::native_type31::death::finished_terminal_authenticates(&manager, body));
        } else if matches!(entity_type, 73 | 109) {
            // 416820's two births, then FUN_0040C470.
            assert_eq!(split_bodies(&manager), before + 2);
            assert_eq!(tasks.family_for(body), None);
            assert!(crate::native_type31::death::finished_terminal_authenticates(&manager, body));
        } else if entity_type == 31 {
            assert_eq!(split_bodies(&manager), before + 8);
            assert_eq!(tasks.family_for(body), None);
            assert!(crate::native_type31::death::finished_terminal_authenticates(&manager, body));
        } else if entity_type == 40 {
            assert_eq!(split_bodies(&manager), before + 8);
            assert_eq!(tasks.family_for(body), None);
            assert!(crate::native_type40::death::finished_terminal_authenticates(&manager, body));
        } else {
            assert_eq!(
                tasks.family_for(body),
                Some(Family::Intro2CommonDying),
                "world{level} Type{entity_type}"
            );
        }
    }
}

/// `FUN_0040D9B0` ahead of the style hook: a `0x400` body's contact damages
/// the touched cell even with no impact of its own.
#[v2k_test_support::retail_test]
fn a_possessed_crushing_body_damages_what_it_touches() {
    use crate::entity::PossessedStaticContact;
    use crate::gameplay_notifications::GameplayNotifications;
    use crate::static_damage::StaticDamageScheduler;

    let (mut session, mut manager, mut fx) = crate::native_type28::tests::fixture(21);
    let mut tasks = crate::native_type28::tests::adopt_world(&mut manager);
    let body = manager
        .iter_all()
        .find(|entity| entity.entity_type == 28)
        .unwrap()
        .id;
    let custody = possess(&mut manager, &mut tasks, body);
    let cell = (0..=u16::MAX)
        .map(u16::to_le_bytes)
        .find(|&cell| {
            matches!(
                crate::static_damage_live::resolve_current_static_damage_target(
                    &session.cache,
                    cell
                ),
                Ok(Some(_))
            )
        })
        .expect("a static object");
    for crush in [false, true] {
        let mut static_damage = StaticDamageScheduler::new();
        let contact = PossessedStaticContact {
            contact: crate::static_contact::StaticModelContact {
                cell,
                attribute: 0,
                terrain_type: 0,
                model_id: 0,
                kind_index: 0,
                normal_q12: [0; 3],
                penetration_raw: 0,
                response_raw: 0,
            },
            contact_sound: None,
            velocity_before_raw: [0; 3],
            impact_raw: 0,
            crush,
        };
        live::deliver_static_contact(
            &mut live::PossessionWorld {
                entities: &mut manager,
                tasks: &mut tasks,
                world_fx: &mut fx,
                retail_tick: 5000,
            },
            &mut session.cache,
            blast(&mut static_damage, &mut PlayerHull::default()),
            &mut GameplayNotifications::new(),
            contact,
            custody,
            true,
        )
        .expect("delivered");
        assert_eq!(static_damage.contains_cell(cell), crush);
    }
}

#[test]
fn passive_smoke_takes_one_word_in_health_over_8192() {
    // 20000 health: 20000 >> 13 = 2; 16383 and below: 2; 19999: 2.
    assert!(!passive_player_smokes(20_000, || unreachable!()));
    let mut words = vec![3u16, 4];
    assert!(!passive_player_smokes(19_999, || words.remove(0)));
    assert!(passive_player_smokes(19_999, || words.remove(0)));
    // A wrecked craft below 0x4000 masks to the floor of two.
    assert!(passive_player_smokes(100, || 6));
    assert!(!passive_player_smokes(-5, || 7));
}

/// Retail's lab: a lethal hit on the possessed Type17 (`FUN_00414E90` ->
/// `FUN_00410C10`) installs its Type46 source while dying, whose initializer
/// (`FUN_00447280`) bursts the body and releases it (`FUN_00446D70`): the
/// craft takes the controller back, the body its own dying alternate, and a
/// MindBall is born at it. The player does not die.
#[v2k_test_support::retail_test]
fn a_possessed_type17_that_dies_is_released_into_its_own_death() {
    use crate::entity::EntityManager;
    use crate::entity_collision_state::{
        EntityTypeRuntimeMetadata, RetailRuntimeValue, DYING_STATE_BIT,
    };
    use crate::session::GameSession;
    use crate::specialized_actor_task_production::{
        SpecializedActorTaskFamily, SpecializedActorTaskScheduler,
    };
    use crate::world_fx::WorldFx;

    let mut session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail PRELOAD");
    session.load_auxiliary_ovl(3, 1).expect("system overlay");
    let type_metadata = session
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
                    ..EntityTypeRuntimeMetadata::default()
                })
        })
        .collect::<Vec<_>>();
    session.load_level_by_id(13, 1).expect("world 13");
    let mut world_fx = WorldFx::new();
    let mut manager = EntityManager::from_fresh_new_game_level_with_type_metadata(
        session.cache.level_desc().expect("world 13 descriptor"),
        &type_metadata,
        Some(session.cache.terrain().expect("world 13 terrain")),
        0,
        &mut world_fx,
    )
    .expect("world 13 actors");
    let craft = manager.player().expect("craft").id;
    let body = manager
        .iter_all()
        .find(|entity| entity.entity_type == 17)
        .expect("a Type17")
        .id;
    let mut tasks = SpecializedActorTaskScheduler::new();
    let previous_context = match manager
        .iter_all()
        .find(|entity| entity.id == body)
        .unwrap()
        .current_behavior_context
    {
        RetailRuntimeValue::Known(Some(context)) => context,
        _ => panic!("a context"),
    };
    let context = manager.player_control_context(body).expect("a context");
    manager.possess_body_tasks(body, context);
    let at = manager
        .iter_all()
        .find(|entity| entity.id == body)
        .unwrap()
        .position_raw();
    let released = live::die(
        &mut live::PossessionWorld {
            entities: &mut manager,
            tasks: &mut tasks,
            world_fx: &mut world_fx,
            retail_tick: 1597,
        },
        &mut session.cache,
        &mut crate::gameplay_notifications::GameplayNotifications::new(),
        PossessionCustody {
            state: Possession::take_over(craft, body),
            native_owner: false,
            previous_context,
        },
        blast(
            &mut StaticDamageScheduler::new(),
            &mut PlayerHull::default(),
        ),
    )
    .expect("the death runs");
    assert_eq!((released.body, released.craft), (body, craft));
    assert_eq!(released.behavior_stop, None);
    let ball = released.mind_ball.expect("the MindBall is born");
    let ball = manager.iter_all().find(|entity| entity.id == ball).unwrap();
    assert_eq!(
        (ball.entity_type, ball.position_raw()),
        (MIND_BALL_TYPE, at)
    );
    let entity = manager.iter_all().find(|entity| entity.id == body).unwrap();
    assert_eq!(entity.collision.health_raw, RetailRuntimeValue::Known(0));
    assert_eq!(
        entity.collision.state_flags_at_0x08.masked(DYING_STATE_BIT),
        RetailRuntimeValue::Known(DYING_STATE_BIT)
    );
    assert_eq!(
        tasks.family_for(body),
        Some(SpecializedActorTaskFamily::Type17CommonDying)
    );
    assert!(manager.player().is_some_and(|player| player.id == craft));
}

/// Retail's lab, world 13: once the Hive dies, a body moved `0x80` below its
/// mouth (the marker cell's centre at the Hive's height) is swallowed on its
/// next visit: the possessed Type17 through `FUN_00448760`, any other body
/// staged for the sweep (`FUN_00410B70`).
#[v2k_test_support::retail_test]
fn a_dying_hives_mouth_swallows_every_body_and_releases_the_possessed_one() {
    use crate::entity::{EntityManager, HiveMouthSwallow};
    use crate::entity_collision_state::{
        EntityTypeRuntimeMetadata, RetailRuntimeValue, DEFERRED_DESTROY_PENDING_STATE_BIT,
        DYING_STATE_BIT,
    };
    use crate::session::GameSession;

    let mut session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail PRELOAD");
    session.load_auxiliary_ovl(3, 1).expect("system overlay");
    let type_metadata = session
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
                    ..EntityTypeRuntimeMetadata::default()
                })
        })
        .collect::<Vec<_>>();
    session.load_level_by_id(13, 1).expect("world 13");
    let mut world_fx = crate::world_fx::WorldFx::new();
    let mut manager = EntityManager::from_fresh_new_game_level_with_type_metadata(
        session.cache.level_desc().expect("world 13 descriptor"),
        &type_metadata,
        crate::entity::EntityConstructionResources::new(
            session.cache.terrain(),
            session.cache.terrain_objects(),
        ),
        0,
        &mut world_fx,
    )
    .expect("world 13 actors");
    // The lab's world 13 Hive: Sub-N +4C set, its mouth at (BB80, FF00, 8180).
    let mouth: [i16; 3] = [-17536, -256, -32384];
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67)
        .unwrap()
        .id;
    let spiders: Vec<u32> = manager
        .iter_all()
        .filter(|entity| entity.entity_type == 17)
        .map(|entity| entity.id)
        .take(2)
        .collect();
    for (index, id) in spiders.iter().enumerate() {
        let entity = manager.entity_mut(*id).unwrap();
        entity.set_motion_raw(
            [mouth[0] + 0x40 * index as i16, mouth[1] - 0x80, mouth[2]],
            [0; 3],
        );
    }
    // Alive, the Hive's mouth is crate::hive_mouth's.
    assert_eq!(
        manager.apply_hive_mouth_swallows(hive, Some(spiders[0])),
        []
    );
    manager
        .entity_mut(hive)
        .unwrap()
        .collision
        .state_flags_at_0x08
        .overwrite(DYING_STATE_BIT, DYING_STATE_BIT);
    assert_eq!(
        manager.apply_hive_mouth_swallows(hive, Some(spiders[0])),
        [
            HiveMouthSwallow::Controlled(spiders[0]),
            HiveMouthSwallow::Staged(spiders[1])
        ]
    );
    let staged = |manager: &EntityManager, id: u32| {
        manager
            .iter_all()
            .find(|entity| entity.id == id)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(DEFERRED_DESTROY_PENDING_STATE_BIT)
            != RetailRuntimeValue::Known(0)
    };
    assert!(!staged(&manager, spiders[0]));
    assert!(staged(&manager, spiders[1]));
    assert_eq!(manager.pending_actor_deferred_destroy_ids(), [spiders[1]]);
    // FUN_00448760 sets +70 to 1 only while a countdown runs.
    let mut state = Possession::take_over(1, spiders[0]);
    state.swallowed();
    assert_eq!(state.countdown_ms, 1);
}

/// A native captor possessed while it carries (world 14's Type17 holding the
/// Type9 it captured): `FUN_004480E0` keeps the row, the Player Control
/// visit's common tail hangs the body at the row's slot (`FUN_00418640`),
/// and the drop key's `FUN_00446D30` pops it through its row callback CAD0
/// (`16750` with the captor), leaving it where it hangs.
#[v2k_test_support::retail_test]
fn a_possessed_captor_carries_its_captured_body_and_drops_it() {
    use crate::entity::PossessedBodyFrame;
    use crate::entity_collision_state::RetailRuntimeValue;
    let Some(mut f) = crate::intro2_type17::capture::tests::fixture() else {
        return;
    };
    let (body, child) = (f.parent, f.child);
    assert!(live::takeover_keeps_hold(&f.manager, body));
    let context = f.manager.player_control_context(body).expect("a context");
    assert!(f.scheduler.release_body_for_possession(body));
    f.manager.possess_body_tasks(body, context);
    let mass = f.manager.attached_mass_for_entity(body);
    assert_eq!(
        mass,
        u32::from(
            f.manager
                .iter_all()
                .find(|entity| entity.id == child)
                .unwrap()
                .mass_raw
        )
    );
    let frame = PossessedBodyFrame {
        turn_channel: 0,
        pitch_channel: 0,
        fuel_raw: &mut 0,
        fuel_warning: &mut Default::default(),
        fuel_cue: &mut None,
        throttle_q16: 0,
        elapsed_micros: 20_000,
        terrain: f.session.cache.level_terrain().unwrap(),
        model_pool: &f.session.cache,
        water_enabled: false,
        retail_tick: 301,
        fire_micros: 0,
        weapons: &mut crate::weapon_inventory::WeaponInventory::new(),
        world_fx: &mut crate::world_fx::WorldFx::new(),
    };
    f.manager
        .possessed_body_player_control(body, frame)
        .expect("the visit carries");
    let hanging = f
        .manager
        .iter_all()
        .find(|entity| entity.id == child)
        .unwrap();
    assert_eq!(hanging.attached_to, Some(body));
    assert_eq!(hanging.velocity_raw(), [0; 3]);
    let at = hanging.position_raw();
    let parent = f
        .manager
        .iter_all()
        .find(|entity| entity.id == body)
        .unwrap();
    // The row's slot is 110 ahead and 10 up of the pre-integration origin.
    let reach = (0..3)
        .map(|axis| (i32::from(at[axis]) - i32::from(parent.position_raw()[axis])).pow(2))
        .sum::<i32>();
    assert!((100 * 100..=130 * 130).contains(&reach), "{reach}");
    assert!(f.manager.possessed_controls(body).unwrap().carries);

    let dropped = live::drop_cargo(
        &mut live::PossessionWorld {
            entities: &mut f.manager,
            tasks: &mut f.scheduler,
            world_fx: &mut f.fx,
            retail_tick: 301,
        },
        &f.session.cache,
        &mut f.notifications,
        body,
    )
    .expect("the drop runs");
    assert_eq!(dropped, Some(child));
    let parent = f
        .manager
        .iter_all()
        .find(|entity| entity.id == body)
        .unwrap();
    assert!(matches!(&parent.sub_j_attachment_runtime,
        RetailRuntimeValue::Known(Some(hold)) if hold.is_empty()));
    assert!(parent.native_capture_relation.is_none());
    let set_down = f
        .manager
        .iter_all()
        .find(|entity| entity.id == child)
        .unwrap();
    assert_eq!(set_down.attached_to, None);
    assert_eq!(set_down.position_raw(), at);
    assert_eq!(
        set_down.collision.state_flags_at_0x08.masked(0x1000),
        RetailRuntimeValue::Known(0)
    );
    assert!(!f.manager.possessed_controls(body).unwrap().carries);
    // An empty hold drops nothing.
    assert_eq!(
        live::drop_cargo(
            &mut live::PossessionWorld {
                entities: &mut f.manager,
                tasks: &mut f.scheduler,
                world_fx: &mut f.fx,
                retail_tick: 301,
            },
            &f.session.cache,
            &mut f.notifications,
            body,
        ),
        Ok(None)
    );
}

/// The possessed captor's death (`FUN_00447280`) drops its hold
/// (`FUN_00447590`) before the burst and the release, so the release finds
/// an empty hold; a countdown's release keeps the captive in the hold, and
/// the body takes its own behavior and carries it on.
#[v2k_test_support::retail_test]
fn a_possessed_captor_drops_its_captive_when_it_dies_and_keeps_it_when_released() {
    use crate::entity_collision_state::RetailRuntimeValue;
    for dies in [true, false] {
        let Some(mut f) = crate::intro2_type17::capture::tests::fixture() else {
            return;
        };
        let (body, child) = (f.parent, f.child);
        let previous_context = match f
            .manager
            .iter_all()
            .find(|entity| entity.id == body)
            .unwrap()
            .current_behavior_context
        {
            RetailRuntimeValue::Known(Some(context)) => context,
            _ => panic!("a context"),
        };
        let context = f.manager.player_control_context(body).expect("a context");
        assert!(f.scheduler.release_body_for_possession(body));
        f.manager.possess_body_tasks(body, context);
        let custody = PossessionCustody {
            state: Possession::take_over(0, body),
            native_owner: true,
            previous_context,
        };
        let mut world = live::PossessionWorld {
            entities: &mut f.manager,
            tasks: &mut f.scheduler,
            world_fx: &mut f.fx,
            retail_tick: 301,
        };
        let released = if dies {
            live::die(
                &mut world,
                &mut f.session.cache,
                &mut f.notifications,
                custody,
                blast(
                    &mut StaticDamageScheduler::new(),
                    &mut PlayerHull::default(),
                ),
            )
            .expect("the death runs")
        } else {
            live::release(&mut world, &mut f.session.cache, custody)
        };
        assert!(released.mind_ball.is_ok());
        assert_eq!(released.behavior_stop, None);
        let captive = f
            .manager
            .iter_all()
            .find(|entity| entity.id == child)
            .unwrap();
        assert_eq!(captive.attached_to, (!dies).then_some(body));
        if !dies {
            the_released_carrier_moves_dies_and_takes_its_captive(&mut f);
        }
    }
}

/// The released body's own owner walks it with the captive in its hold; killed,
/// its corpse keeps the row (`FUN_00418640` poses it) until the sweep's
/// `FUN_00443D10` releases and destroys the captive with it.
fn the_released_carrier_moves_dies_and_takes_its_captive(
    f: &mut crate::intro2_type17::capture::tests::Fixture,
) {
    use crate::specialized_actor_task_production::{
        SpecializedActorTaskProductionFrame, SpecializedActorTaskWorld,
    };
    let (body, child) = (f.parent, f.child);
    let at = |f: &crate::intro2_type17::capture::tests::Fixture, id| {
        f.manager
            .iter_all()
            .find(|entity| entity.id == id)
            .map(|entity| entity.position_raw())
    };
    let mut static_damage = crate::static_damage::StaticDamageScheduler::default();
    let mut tick = |f: &mut crate::intro2_type17::capture::tests::Fixture, frame: u32| {
        let pass = f.scheduler.tick(
            &mut f.manager,
            SpecializedActorTaskProductionFrame {
                world: SpecializedActorTaskWorld::Cinematic,
                hive_components: None,
                notification_phase:
                    crate::gameplay_notifications::GameplayNotificationPhase::NonGameplay,
                resources: &mut f.session.cache,
                world_fx: &mut f.fx,
                static_damage: &mut static_damage,
                elapsed_micros: 20_000,
                global_elapsed_micros: 20_000,
                retail_tick: 302 + frame,
                main_base_abort_active: false,
            },
            &mut f.notifications,
        );
        assert_eq!(pass.block, None);
    };
    let start = at(f, body);
    for frame in 0..100 {
        tick(f, frame);
    }
    assert_ne!(at(f, body), start);
    let near = |f: &crate::intro2_type17::capture::tests::Fixture| {
        let (body, child) = (at(f, body).unwrap(), at(f, child).unwrap());
        (0..3).all(|axis| (i32::from(body[axis]) - i32::from(child[axis])).abs() < 300)
    };
    assert!(near(f));

    let owner = crate::native_actor_capture::publish_native_captor_standard_death(
        &mut f.manager,
        body,
        &mut crate::native_actor_capture::CaptureContext {
            resources: Some(&f.session.cache),
            tasks: &mut f.scheduler,
            world_fx: &mut f.fx,
            notifications: &mut f.notifications,
            retail_tick: 402,
            result_screen: crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
            hive_dying: Default::default(),
        },
    )
    .expect("the death runs")
    .expect("class12");
    f.scheduler.register_intro2_common_dying(owner);
    let mut frame = 100;
    while !f
        .manager
        .pending_actor_deferred_destroy_ids()
        .contains(&body)
    {
        tick(f, frame);
        // The pose is from the origin before the tick's integration, and the
        // corpse's falling speed moves only its own y past it.
        let (a, b) = (at(f, body).unwrap(), at(f, child).unwrap());
        assert!(
            [0, 2].iter().all(|&i| a[i].abs_diff(b[i]) < 300),
            "frame {frame} {a:?} {b:?}"
        );
        frame += 1;
        assert!(frame < 2_000, "the corpse ends");
    }
    crate::native_actor_capture::release_swept_captor_rows(
        &mut f.manager,
        &mut crate::native_actor_capture::CaptureContext {
            resources: Some(&f.session.cache),
            tasks: &mut f.scheduler,
            world_fx: &mut f.fx,
            notifications: &mut f.notifications,
            retail_tick: 302 + frame,
            result_screen: crate::main_base_type9_abort::MainBaseType9ResultScreenState::NotShown,
            hive_dying: Default::default(),
        },
    )
    .unwrap();
    f.manager.cleanup_pending_actor_deferred_destroys();
    assert_eq!(at(f, body), None);
    assert_eq!(at(f, child), None);
}

/// The possessed body's pairs take Player Control's `FUN_00447D70` on a body
/// without capability bit 0 (world 14's captor, possessed): a body it can
/// pick up (a person, capability `0xC00`, with room in its hold) goes into
/// its hold by `FUN_00443B50` with no physical response, and the drop key
/// sets a Type93 down for it (`FUN_00443D30`); against another spider the
/// hook returns null and the visit's response and collision damage run, a
/// lethal hit releasing the body inside the walk.
#[v2k_test_support::retail_test]
fn a_possessed_bodys_pairs_take_player_controls_pair_hook() {
    use crate::entity_collision_state::RetailRuntimeValue;
    use crate::intro2_type17::pair::tests::{ChildOrder, Fixture};
    use crate::native_actor_capture::pair::{NativeCaptorPairOutcome, NativeCaptorPairStage};

    let possess = |f: &mut Fixture| {
        let previous_context = match f
            .entities
            .iter_all()
            .find(|entity| entity.id == f.spider)
            .unwrap()
            .current_behavior_context
        {
            RetailRuntimeValue::Known(Some(context)) => context,
            _ => panic!("a context"),
        };
        let context = f.entities.player_control_context(f.spider).unwrap();
        assert!(f.scheduler.release_body_for_possession(f.spider));
        f.entities.possess_body_tasks(f.spider, context);
        f.scheduler.possession = Some(PossessionCustody {
            state: Possession::take_over(u32::MAX, f.spider),
            native_owner: true,
            previous_context,
        });
    };

    // A person in reach: it is picked up and neither body is pushed.
    let mut f = Fixture::ready(14, None, ChildOrder::First);
    possess(&mut f);
    let position = |f: &Fixture, id| {
        f.entities
            .iter_all()
            .find(|entity| entity.id == id)
            .unwrap()
            .position_raw()
    };
    let before = [f.spider, f.child].map(|id| position(&f, id));
    let NativeCaptorPairOutcome::Resolved { visits } =
        f.pair(crate::intro2_type17::pair::CaptureFeedbackPolicy::Gameplay)
    else {
        panic!("the walk resolves");
    };
    assert!(visits
        .iter()
        .any(|visit| visit.physical_suppressed && !visit.stages.is_empty()));
    assert_eq!(before, [f.spider, f.child].map(|id| position(&f, id)));
    let held = |f: &Fixture| {
        f.entities
            .iter_all()
            .find(|entity| entity.id == f.child)
            .unwrap()
            .attached_to
    };
    assert_eq!(held(&f), Some(f.spider));
    assert!(crate::native_actor_capture::holds_captured_child(
        &f.entities,
        f.spider
    ));

    // The drop key: FUN_00443D30 hands the person to a Type93.
    let dropped = live::drop_cargo(
        &mut live::PossessionWorld {
            entities: &mut f.entities,
            tasks: &mut f.scheduler,
            world_fx: &mut f.fx,
            retail_tick: 301,
        },
        &f.session.cache,
        &mut f.notifications,
        f.spider,
    );
    assert_eq!(dropped, Ok(Some(f.child)));
    let proxy = held(&f).expect("the Type93 holds the person");
    assert_ne!(proxy, f.spider);
    assert!(f
        .entities
        .iter_all()
        .any(|entity| entity.id == proxy && entity.entity_type == 93));

    // The Type93 falls, settles and releases the person.
    for pass in 0..400 {
        let blocked =
            f.entities
                .update_late_tail_materialisers(crate::entity::LateTailMaterialiserFrame {
                    elapsed_micros: 20_000,
                    terrain: f.session.cache.level_terrain().unwrap(),
                    world_fx: &mut f.fx,
                    scheduler: &mut f.scheduler,
                    notifications: &mut f.notifications,
                    retail_tick: 302 + pass,
                });
        assert_eq!(blocked, []);
        if held(&f).is_none() {
            break;
        }
    }
    assert_eq!(held(&f), None);

    // Another spider: the visit runs, and a lethal collision releases.
    let mut f = Fixture::ready(14, None, ChildOrder::First);
    // World 14's native gunner (Type47) in contact; the earlier of the two in
    // live order walks the pair.
    let other = f
        .entities
        .iter_all()
        .find(|entity| entity.entity_type == 47)
        .expect("a gunner")
        .id;
    let person = f.child;
    let y = f
        .entities
        .iter_all()
        .find(|entity| entity.id == person)
        .unwrap()
        .position_raw()[1];
    f.entities
        .entity_mut(person)
        .unwrap()
        .set_position_raw([0, y, 0]);
    f.child = other;
    let gunner = f.entities.entity_mut(other).unwrap();
    gunner
        .collision
        .state_flags_at_0x08
        .overwrite(0x8000, 0x8000);
    gunner.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
    f.scheduler.adopt_intro2_type47_guards(&f.entities);
    let order = f.entities.retail_live_order_ids().collect::<Vec<_>>();
    let rank = |id: u32| order.iter().position(|at| *at == id).unwrap();
    (f.subject, f.candidate) = if rank(f.spider) < rank(other) {
        (f.spider, other)
    } else {
        (other, f.spider)
    };
    f.place_oriented_contact();
    possess(&mut f);
    let body = f.entities.entity_mut(f.spider).unwrap();
    body.collision.health_raw = RetailRuntimeValue::Known(1);
    let at = body.position_raw();
    body.set_motion_raw(at, [8_000, 0, 0]);
    let gunner = f.entities.entity_mut(other).unwrap();
    let at = gunner.position_raw();
    gunner.set_motion_raw(at, [-8_000, 0, 0]);
    let outcome = f.pair(crate::intro2_type17::pair::CaptureFeedbackPolicy::Gameplay);
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the walk resolves: {outcome:?}");
    };
    let visit = visits
        .iter()
        .find(|visit| visit.candidate_id == f.candidate)
        .expect("the spider pair");
    assert!(
        visit.stages.iter().any(|stage| matches!(stage,
            NativeCaptorPairStage::Physical { capped_damage_raw } if *capped_damage_raw > 0)),
        "{visit:?}"
    );
    assert_eq!(f.scheduler.possession, None);
    let released = f.scheduler.possession_released.take().expect("released");
    assert_eq!(released.body, f.spider);
    assert!(released.mind_ball.is_ok());
}

/// The craft's pairs while a body is possessed take Passive Player's
/// `FUN_00447D70`: it fails `443AF0` and returns `0x4C20C0` against a body
/// without `0xC00`, so the other hook is skipped, the response and collision
/// damage run, and the pass (`11A80`) ends after the pair. A body with `0xC00` keeps
/// the held stop.
#[v2k_test_support::retail_test]
fn a_possessed_crafts_pairs_take_passive_players_pair_hook() {
    use crate::entity_collision_state::RetailRuntimeValue;
    use crate::intro2_contacts::Intro2ContactFrame;
    use crate::native_actor_capture::pair::{
        CaptureFeedbackPolicy, NativeCaptorPairOutcome, NativeCaptorPairStage, PlayingPlayerContact,
    };
    use crate::player_active_contact::{
        active_pair_body_from_entity, classify_oriented_active_pair_contact,
    };
    use crate::player_hull::{HullDamageProfile, PlayerHull};

    let (mut session, mut entities, mut fx) =
        crate::native_type122::construction_tests::native_fixture_with_player(14);
    let mut scheduler =
        crate::specialized_actor_task_production::SpecializedActorTaskScheduler::new();
    assert!(scheduler.adopt_intro2_type17(&entities) > 0);
    assert!(
        scheduler
            .adopt_fresh_level1_type9_selected(&mut entities)
            .unwrap()
            > 0
    );
    let craft = entities.player().expect("a player").id;
    let order = entities.retail_live_order_ids().collect::<Vec<_>>();
    let rank = |id: u32| order.iter().position(|at| *at == id).unwrap();
    let spiders: Vec<u32> = entities
        .iter_all()
        .filter(|entity| entity.entity_type == 17)
        .map(|entity| entity.id)
        .collect();
    assert!(!spiders.is_empty(), "world 14 authors a spider");
    let spider = spiders[0];
    // A person after the craft: capability `0xC00`, so the craft's pair with
    // it is ordinary while the spider's ends the pass.
    let people: Vec<u32> = entities
        .iter_all()
        .filter(|entity| entity.entity_type == 9 && rank(entity.id) > rank(craft))
        .map(|entity| entity.id)
        .collect();
    // The second one meets the parked craft alone.
    let (person, lone_person) = (people[0], people[1]);
    // Both touchers after the craft, so the craft's own walk meets them in
    // rank order.
    assert!(
        rank(spider) > rank(craft),
        "the spider follows the craft in live order"
    );
    let touchers = [spider, person];

    // The takeover with the real craft, as the existing pair test does it.
    let previous_context = match entities
        .iter_all()
        .find(|entity| entity.id == spider)
        .unwrap()
        .current_behavior_context
    {
        RetailRuntimeValue::Known(Some(context)) => context,
        _ => panic!("a context"),
    };
    let context = entities.player_control_context(spider).expect("a context");
    assert!(scheduler.release_body_for_possession(spider));
    entities.possess_body_tasks(spider, context);
    scheduler.possession = Some(PossessionCustody {
        state: Possession::take_over(craft, spider),
        native_owner: true,
        previous_context,
    });

    // Park every body, put the craft and each toucher together, then nudge
    // each toucher until the oriented probe reports a real overlap.
    entities.entity_mut(craft).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
        crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
    );
    let center = [4096i16, 6000, 4096];
    for id in entities.retail_live_order_ids().collect::<Vec<_>>() {
        entities.entity_mut(id).unwrap().set_motion_raw(
            if id == craft || touchers.contains(&id) {
                center
            } else {
                [16000, 16000, 16000]
            },
            [0; 3],
        );
    }
    let probe = |entities: &crate::entity::EntityManager,
                 cache: &crate::resource_cache::ResourceCache,
                 candidate: u32| {
        let subject = entities
            .iter_all()
            .find(|entity| entity.id == craft)
            .unwrap();
        let candidate = entities
            .iter_all()
            .find(|entity| entity.id == candidate)
            .unwrap();
        classify_oriented_active_pair_contact(
            crate::player_active_contact::OrientedActivePairContactRequest {
                subject,
                candidate,
                subject_entry: &active_pair_body_from_entity(subject, cache),
                retail_tick: 4794,
            },
            cache,
        )
        .unwrap()
    };
    let touch = |entities: &mut crate::entity::EntityManager,
                 cache: &crate::resource_cache::ResourceCache,
                 toucher: u32,
                 sign: i16| {
        let mut touched = false;
        'scan: for dy in [-150i16, -75, 0, 75, 150] {
            for step in [80i16, 160, 240, 320, 400] {
                for dz in [80i16, 160, -80, -160, 0] {
                    entities.entity_mut(toucher).unwrap().set_position_raw([
                        center[0].wrapping_add(sign * step),
                        center[1].wrapping_add(dy),
                        center[2].wrapping_add(dz),
                    ]);
                    if probe(entities, cache, toucher)
                        .is_some_and(|contact| contact.penetration_raw >= 32)
                    {
                        touched = true;
                        break 'scan;
                    }
                }
            }
        }
        assert!(touched, "toucher {toucher} overlaps the craft");
    };
    touch(&mut entities, &session.cache, spider, 1);
    touch(&mut entities, &session.cache, person, -1);

    // A head-on pass so the response separates the pair.
    let at = entities
        .iter_all()
        .find(|entity| entity.id == craft)
        .unwrap()
        .position_raw();
    entities
        .entity_mut(craft)
        .unwrap()
        .set_motion_raw(at, [8_000, 0, 0]);
    for toucher in &touchers {
        let at = entities
            .iter_all()
            .find(|entity| entity.id == *toucher)
            .unwrap()
            .position_raw();
        entities
            .entity_mut(*toucher)
            .unwrap()
            .set_motion_raw(at, [-8_000, 0, 0]);
    }

    let mut hull = PlayerHull::new(HullDamageProfile::from_type_record(
        session.cache.global_entity_type(46).unwrap(),
    ));
    hull.readback_entity_damage_state(&entities.player().unwrap().collision);
    let before: std::collections::HashMap<u32, [i16; 3]> = std::iter::once(craft)
        .chain(touchers.iter().copied())
        .map(|id| {
            (
                id,
                entities
                    .iter_all()
                    .find(|entity| entity.id == id)
                    .unwrap()
                    .position_raw(),
            )
        })
        .collect();
    let outcome =
        crate::native_actor_capture::pair::resolve_native_captor_active_contacts_with_playing(
            &mut Intro2ContactFrame {
                entities: &mut entities,
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut crate::static_damage::StaticDamageScheduler::new(),
                notifications: &mut crate::gameplay_notifications::GameplayNotifications::new(),
                retail_tick: 4794,
                actor_tasks: &mut scheduler,
            },
            craft,
            CaptureFeedbackPolicy::Gameplay,
            Some(PlayingPlayerContact {
                craft: None,
                hull: &mut hull,
                extra_lives: RetailRuntimeValue::Known(3),
            }),
        );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the walk resolves: {outcome:?}");
    };
    // The spider lacks 0xC00: 447D70 returns 0x4C20C0 and ends the pass. The
    // person has it: 447D70 returns null and the walk goes on. So the walk
    // reaches the spider alone, or the person and then the spider.
    let reached: Vec<u32> = visits.iter().map(|visit| visit.candidate_id).collect();
    if rank(spider) < rank(person) {
        assert_eq!(reached, [spider], "the walk ends: {reached:?}");
    } else {
        assert_eq!(reached, [person, spider], "{reached:?}");
    }
    let resolved = |visit: &crate::native_actor_capture::pair::NativeCaptorPairVisit| {
        assert!(
            !visit
                .stages
                .iter()
                .any(|stage| matches!(stage, NativeCaptorPairStage::Held(_))),
            "{visit:?}"
        );
        assert!(
            visit
                .stages
                .iter()
                .any(|stage| matches!(stage, NativeCaptorPairStage::Physical { .. })),
            "the response runs: {visit:?}"
        );
    };
    visits.iter().for_each(resolved);
    let after = entities
        .iter_all()
        .find(|entity| entity.id == spider)
        .unwrap()
        .position_raw();
    assert_ne!(after, before[&spider], "12760 separates the pair");
    // 11A80 stops at the first non-null 11AD0: the lab's pass ran 3 walks
    // on those ticks, not ~40.
    assert!(scheduler.possession_pair_pass_ended, "the whole pass ends");

    // A person's pair alone leaves the pass running (the lab's pass ran
    // its ~40 walks, and 447D70 returned zero).
    let mut away = center;
    away[0] = away[0].wrapping_add(0x4000);
    entities
        .entity_mut(spider)
        .unwrap()
        .set_motion_raw(away, [0; 3]);
    entities
        .entity_mut(craft)
        .unwrap()
        .set_motion_raw(center, [0; 3]);
    entities
        .entity_mut(person)
        .unwrap()
        .set_motion_raw(away, [0; 3]);
    entities
        .entity_mut(lone_person)
        .unwrap()
        .set_motion_raw(center, [0; 3]);
    touch(&mut entities, &session.cache, lone_person, -1);
    let at = entities
        .iter_all()
        .find(|entity| entity.id == lone_person)
        .unwrap()
        .position_raw();
    entities
        .entity_mut(lone_person)
        .unwrap()
        .set_motion_raw(at, [-8_000, 0, 0]);
    scheduler.possession_pair_pass_ended = false;
    // The head-on pass killed the spider, which released the possession.
    scheduler.possession = Some(PossessionCustody {
        state: Possession::take_over(craft, spider),
        native_owner: true,
        previous_context,
    });
    let outcome =
        crate::native_actor_capture::pair::resolve_native_captor_active_contacts_with_playing(
            &mut Intro2ContactFrame {
                entities: &mut entities,
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut crate::static_damage::StaticDamageScheduler::new(),
                notifications: &mut crate::gameplay_notifications::GameplayNotifications::new(),
                retail_tick: 4794,
                actor_tasks: &mut scheduler,
            },
            craft,
            CaptureFeedbackPolicy::Gameplay,
            Some(PlayingPlayerContact {
                craft: None,
                hull: &mut hull,
                extra_lives: RetailRuntimeValue::Known(3),
            }),
        );
    let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
        panic!("the walk resolves: {outcome:?}");
    };
    let reached: Vec<u32> = visits.iter().map(|visit| visit.candidate_id).collect();
    assert_eq!(reached, [lone_person]);
    visits.iter().for_each(resolved);
    assert!(!scheduler.possession_pair_pass_ended, "the pass goes on");
}

/// A Power-Up under the parked craft: `425AF0`'s pickup fails `443AF0`, so it
/// takes nothing and returns its A300. A Power-Up before the craft in the live
/// list (the lab relinked one there) gets no response and the walk goes on; the
/// craft's own walk skips the Power-Up's hook, bounces off it and ends the pass.
#[v2k_test_support::retail_test]
fn a_parked_crafts_power_up_pair_takes_nothing() {
    use crate::entity_collision_state::RetailRuntimeValue;
    use crate::intro2_contacts::Intro2ContactFrame;
    use crate::native_actor_capture::pair::{
        CaptureFeedbackPolicy, NativeCaptorPairBehaviorResult, NativeCaptorPairOutcome,
        NativeCaptorPairStage, PlayingPlayerContact,
    };
    use crate::player_hull::{HullDamageProfile, PlayerHull};

    for power_up_first in [true, false] {
        let (mut session, mut entities, mut fx) =
            crate::native_type122::construction_tests::native_fixture_with_player(13);
        let mut scheduler =
            crate::specialized_actor_task_production::SpecializedActorTaskScheduler::new();
        let craft = entities.player().expect("a player").id;
        let find = |entities: &crate::entity::EntityManager, kind: u32| {
            entities
                .iter_all()
                .find(|entity| entity.entity_type == kind)
                .unwrap()
                .id
        };
        let power_up = find(&entities, 61);
        let body = find(&entities, 17);
        let RetailRuntimeValue::Known(Some(previous_context)) = entities
            .iter_all()
            .find(|entity| entity.id == body)
            .unwrap()
            .current_behavior_context
        else {
            panic!("a context")
        };
        scheduler.possession = Some(PossessionCustody {
            state: Possession::take_over(craft, body),
            native_owner: false,
            previous_context,
        });
        if power_up_first {
            entities.test_move_to_live_tail(craft);
        }
        entities.entity_mut(craft).unwrap().physical_body_basis_q31 = RetailRuntimeValue::Known(
            crate::common_mover::type9_attitude::Type9BodyBasis::from_angle_words(0, 0, 0),
        );
        let before = entities
            .iter_all()
            .find(|entity| entity.id == power_up)
            .unwrap();
        let (at, health) = (before.position_raw(), before.collision.health_raw);
        entities
            .entity_mut(craft)
            .unwrap()
            .set_motion_raw([at[0], at[1].wrapping_sub(40), at[2]], [0, 2_000, 0]);
        let mut hull = PlayerHull::new(HullDamageProfile::from_type_record(
            session.cache.global_entity_type(46).unwrap(),
        ));
        hull.readback_entity_damage_state(&entities.player().unwrap().collision);
        let (subject, other) = if power_up_first {
            (power_up, craft)
        } else {
            (craft, power_up)
        };
        let outcome =
            crate::native_actor_capture::pair::resolve_native_captor_active_contacts_with_playing(
                &mut Intro2ContactFrame {
                    entities: &mut entities,
                    resources: &mut session.cache,
                    world_fx: &mut fx,
                    static_damage: &mut crate::static_damage::StaticDamageScheduler::new(),
                    notifications: &mut crate::gameplay_notifications::GameplayNotifications::new(),
                    retail_tick: 4794,
                    actor_tasks: &mut scheduler,
                },
                subject,
                CaptureFeedbackPolicy::Gameplay,
                Some(PlayingPlayerContact {
                    craft: None,
                    hull: &mut hull,
                    extra_lives: RetailRuntimeValue::Known(3),
                }),
            );
        let NativeCaptorPairOutcome::Resolved { visits } = &outcome else {
            panic!("the walk resolves: {outcome:?}");
        };
        let visit = visits
            .iter()
            .find(|visit| visit.candidate_id == other)
            .expect("the pair");
        assert!(
            !visit
                .stages
                .iter()
                .any(|stage| matches!(stage, NativeCaptorPairStage::Held(_))),
            "{visit:?}"
        );
        let refused = visit.stages.iter().any(|stage| {
            matches!(
                stage,
                NativeCaptorPairStage::Behavior {
                    result: NativeCaptorPairBehaviorResult::PowerUpUnsupportedRecipientA300,
                    ..
                }
            )
        });
        let moved = visit
            .stages
            .iter()
            .any(|stage| matches!(stage, NativeCaptorPairStage::Physical { .. }));
        assert_eq!((refused, moved), (power_up_first, !power_up_first));
        assert_eq!(scheduler.possession_pair_pass_ended, !power_up_first);
        let after = entities
            .iter_all()
            .find(|entity| entity.id == power_up)
            .unwrap();
        assert!(after.active && !entities.is_power_up_destroy_pending(power_up));
        assert_eq!(
            (after.position_raw(), after.collision.health_raw),
            (at, health),
            "the Power-Up takes no response and no damage"
        );
    }
}

/// A death's explosion context.
fn blast<'a>(
    static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
    player_hull: &'a mut PlayerHull,
) -> live::PossessionBlast<'a> {
    live::PossessionBlast {
        static_damage,
        player: Some((
            player_hull,
            crate::entity_collision_state::RetailRuntimeValue::Known(0),
        )),
        active_terminal_calls: Vec::new(),
    }
}

/// Retail's lab: a flyer driven into the ground at 8000 with one health left,
/// beside a building. The ground phase kills and releases it, and the same
/// walk goes on under its dying style: water, then the building contact.
/// Each row: world, type, position and angles at the ground phase, then the
/// position and velocity the walk leaves and whether it touched the building.
#[v2k_test_support::retail_test]
fn a_possessed_body_killed_by_the_ground_finishes_its_contact_walk() {
    use crate::common_mover::type9_attitude::Type9BodyBasis;
    use crate::entity_collision_state::RetailRuntimeValue;
    for (level, entity_type, position, angles, after, velocity, building) in [
        // Class11: no building once the ground has pushed it out.
        (
            19,
            55,
            [21888, -497, 21888],
            [2037, 1207, 55],
            [21888, -393, 21888],
            Some([0, -1, 0]),
            false,
        ),
        // Class63 explodes inside the ground phase, then enters the water.
        (
            25,
            126,
            [2944, -777, -26240],
            [-3532, 784, -33],
            [2926, -639, -26258],
            None,
            false,
        ),
        // Class12: the dying body takes the building contact.
        (
            22,
            41,
            [2944, -113, -10624],
            [-2482, 607, 527],
            [2944, 15, -10624],
            Some([0, 500, 0]),
            true,
        ),
    ] {
        let (mut session, mut manager, mut fx) = crate::native_type28::tests::fixture(level);
        let mut tasks = crate::native_type28::tests::adopt_world(&mut manager);
        let body = manager
            .iter_all()
            .find(|entity| entity.entity_type == entity_type)
            .expect("placed")
            .id;
        let custody = possess(&mut manager, &mut tasks, body);
        let entity = manager.entity_mut(body).unwrap();
        entity.set_motion_raw(position, [0, -8010, 0]);
        entity.set_rotation_heading_pitch_roll_raw(angles);
        entity.physical_body_basis_q31 = RetailRuntimeValue::Known(
            Type9BodyBasis::from_angle_words(angles[0], angles[1], angles[2]),
        );
        entity.collision.health_raw = RetailRuntimeValue::Known(1);
        let (released, touched) = crate::possession::live::resolve_possessed_contact(
            &mut crate::intro2_contacts::Intro2ContactFrame {
                entities: &mut manager,
                resources: &mut session.cache,
                world_fx: &mut fx,
                static_damage: &mut Default::default(),
                notifications: &mut Default::default(),
                retail_tick: 5000,
                actor_tasks: &mut tasks,
            },
            custody,
            crate::native_actor_capture::pair::PlayingPlayerContact {
                craft: None,
                hull: &mut Default::default(),
                extra_lives: RetailRuntimeValue::Known(2),
            },
        )
        .unwrap_or_else(|block| panic!("world{level} type{entity_type}: {block:?}"));
        let released = released.expect("released");
        assert_eq!(released.behavior_stop, None, "type{entity_type}");
        assert_eq!(touched, building, "type{entity_type}");
        let entity = manager.iter_all().find(|entity| entity.id == body).unwrap();
        assert_eq!(entity.position_raw(), after, "type{entity_type}");
        if let Some(velocity) = velocity {
            assert_eq!(entity.velocity_raw(), velocity, "type{entity_type}");
        }
    }
}
