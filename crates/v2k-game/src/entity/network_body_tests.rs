use super::*;

fn manager() -> EntityManager {
    let mut metadata = vec![EntityTypeRuntimeMetadata::default(); 60];
    metadata[REMOTE_CRAFT_TYPE as usize].model_slots = [301, 301, 301, 301];
    metadata[REMOTE_CRAFT_TYPE as usize].capability_flags = 5;
    EntityManager::from_entities_with_type_metadata_for_test(Vec::new(), metadata, false)
}

#[test]
fn a_peer_body_takes_its_types_models_and_the_remote_bit() {
    let mut em = manager();
    let id = em
        .append_network_body(REMOTE_CRAFT_TYPE, None, None)
        .unwrap()
        .id();
    let body = em.network_entity(id).unwrap();
    assert!(body.is_network_remote());
    assert_eq!(body.model_index, Some(301));
    assert_eq!(body.capability_flags, 5);
    assert_eq!(
        body.collision.state_flags_at_0x08.masked(REMOTE_STATE_BIT),
        RetailRuntimeValue::Known(REMOTE_STATE_BIT)
    );
    assert!(em.network_local_ids().is_empty());
    assert!(
        em.append_network_body(59, None, None).is_some(),
        "every type with a row"
    );
}

#[test]
fn a_sync_record_moves_the_body_and_its_velocity_carries_it_on() {
    let mut em = manager();
    let id = em
        .append_network_body(REMOTE_CRAFT_TYPE, None, None)
        .unwrap()
        .id();
    em.apply_network_sync(
        id,
        &BodySync {
            flags: 0x20 | 0x10 | 0x80 | 0x800,
            position: [256, 512, -256],
            velocity: [3200, 0, 0],
            model_variables: vec![1, 2, 3],
            ..BodySync::default()
        },
        &|_| None,
    );
    let body = em.network_entity(id).unwrap();
    assert_eq!(body.position_raw(), [256, 512, -256]);
    assert_eq!(body.network_body().unwrap().model_variables, vec![1, 2, 3]);
    let mut fx = WorldFx::new();
    // Without state bit 0x40000 it stays.
    assert!(em
        .advance_network_bodies(
            20_000,
            &mut fx,
            None,
            crate::world_fx::ParticleBirthContext::DRY
        )
        .is_empty());
    assert_eq!(
        em.network_entity(id).unwrap().position_raw(),
        [256, 512, -256]
    );
    detailed_and_moving(&mut em, id);
    // 20 ms: (20000 >> 5) * 3200 >> 15 = 61.
    assert!(em
        .advance_network_bodies(
            20_000,
            &mut fx,
            None,
            crate::world_fx::ParticleBirthContext::DRY
        )
        .is_empty());
    let body = em.network_entity(id).unwrap();
    assert_eq!(body.position_raw(), [317, 512, -256]);
    assert_eq!(
        body.collision.state_flags_at_0x08.masked(0x20),
        RetailRuntimeValue::Known(0x20)
    );
}

/// Motion on, and no random scheduler waits.
fn detailed_and_moving(em: &mut EntityManager, id: u32) {
    em.entity_mut(id)
        .unwrap()
        .collision
        .state_flags_at_0x08
        .overwrite(0x0204_0000, 0x0204_0000);
}

/// The bit-31 branch tests `+84` on every visit, until a newer record.
#[test]
fn a_change_word_smokes_each_visit_until_replaced() {
    let mut em = manager();
    let id = em
        .append_network_body(REMOTE_CRAFT_TYPE, None, None)
        .unwrap()
        .id();
    detailed_and_moving(&mut em, id);
    let record = |resend, extras| BodySync {
        flags: 0x2 | 0x4,
        resend,
        extras,
        ..BodySync::default()
    };
    let mut fx = WorldFx::new();
    em.apply_network_sync(id, &record(1, CHANGE_PLUME), &|_| None);
    em.advance_network_bodies(
        20_000,
        &mut fx,
        None,
        crate::world_fx::ParticleBirthContext::DRY,
    );
    em.advance_network_bodies(
        20_000,
        &mut fx,
        None,
        crate::world_fx::ParticleBirthContext::DRY,
    );
    assert_eq!(fx.particle_count(), 2);
    em.apply_network_sync(id, &record(2, 0), &|_| None);
    em.advance_network_bodies(
        20_000,
        &mut fx,
        None,
        crate::world_fx::ParticleBirthContext::DRY,
    );
    assert_eq!(fx.particle_count(), 2);
    // 20 ms of a 0x10 word: one class-31 particle a visit.
    em.apply_network_sync(id, &record(3, CHANGE_SMOKE_TRAIL), &|_| None);
    em.advance_network_bodies(
        20_000,
        &mut fx,
        None,
        crate::world_fx::ParticleBirthContext::DRY,
    );
    assert_eq!(fx.particle_count(), 3);
    // Code 0x28 is a class the copy may not birth: its owner sends them.
    em.apply_network_sync(id, &record(4, CHANGE_WAKE_TRAIL), &|_| None);
    em.advance_network_bodies(
        20_000,
        &mut fx,
        None,
        crate::world_fx::ParticleBirthContext::DRY,
    );
    assert_eq!(fx.particle_count(), 3);
}

#[test]
fn a_silent_body_lapses_and_is_removed() {
    let mut em = manager();
    let id = em
        .append_network_body(REMOTE_CRAFT_TYPE, None, None)
        .unwrap()
        .id();
    detailed_and_moving(&mut em, id);
    let mut fx = WorldFx::new();
    // The timeout runs by the scheduler's step, 125 ms at most a visit.
    for _ in 1..REMOTE_TIMEOUT_US / 125_000 {
        assert!(em
            .advance_network_bodies(
                125_000,
                &mut fx,
                None,
                crate::world_fx::ParticleBirthContext::DRY
            )
            .is_empty());
    }
    assert_eq!(
        em.advance_network_bodies(
            125_000,
            &mut fx,
            None,
            crate::world_fx::ParticleBirthContext::DRY
        ),
        vec![id]
    );
    assert!(em.remove_network_body(id));
    assert!(em.network_entity(id).is_none());
}

#[test]
fn the_basis_rows_survive_the_round_trip() {
    let basis = Type9BodyBasis::from_angle_words(0x1234, 0x0300, -0x0200);
    let rebuilt = basis_from_rows(basis_rows(&basis));
    for (a, b) in [
        (basis.forward, rebuilt.forward),
        (basis.lateral, rebuilt.lateral),
        (basis.up, rebuilt.up),
    ] {
        for axis in 0..3 {
            assert!((a[axis] - b[axis]).abs() < 1 << 21, "{a:?} vs {b:?}");
        }
    }
}

/// A full-scale word saturates before the row is normalized: `-0x1000`
/// would otherwise widen to `i32::MIN`, which `FUN_00457960` cannot take.
#[test]
fn a_full_scale_row_word_saturates() {
    let basis = basis_from_rows([-0x1000, 0, 0, 0, 0, 0x1000]);
    assert_eq!(
        basis.forward,
        normalize_retail_vector_q31([-i32::MAX, 0, 0])
    );
    assert_eq!(basis.lateral, normalize_retail_vector_q31([0, 0, i32::MAX]));
    assert!(basis.forward[0] < -0x7FF0_0000 && basis.up[1] > 0x7FF0_0000);
}

/// A player (type 46) with two cargo slots, the first drawn in place (its
/// first byte nonzero), and a peer's Type68.
fn cargo_manager() -> (EntityManager, u32, u32) {
    use v2k_formats::collision::{SubJAttachmentDescriptor, SubJAttachmentSlotDescriptor};
    let descriptor = SubJAttachmentDescriptor {
        reserved_at_0x01: 0,
        slots: vec![
            SubJAttachmentSlotDescriptor {
                policy_word_raw: 0x0101,
                local_offset_raw: [0; 3],
            },
            SubJAttachmentSlotDescriptor {
                policy_word_raw: 0x0100,
                local_offset_raw: [0; 3],
            },
        ]
        .into_boxed_slice(),
    };
    let mut metadata = vec![EntityTypeRuntimeMetadata::default(); 70];
    metadata[46].sub_j_attachment_descriptor = RetailRuntimeValue::Known(Some(descriptor.clone()));
    let mut player = Entity::unresolved_port_entity(1, EntityKind::Player, 46);
    player.set_position_raw([0x1200, 0x300, -0x0400]);
    player.sub_j_attachment_runtime = RetailRuntimeValue::Known(Some(
        crate::sub_j_attachment::SubJAttachmentRuntime::from_descriptor(&descriptor).unwrap(),
    ));
    let mut em =
        EntityManager::from_entities_with_type_metadata_for_test(vec![player], metadata, false);
    let cargo = em.append_network_body(68, None, None).unwrap().id();
    (em, 1, cargo)
}

fn sync(flags: u16) -> BodySync {
    BodySync {
        flags,
        position: [0x700, 0x80, 0x700],
        handle: 0x0800_0001,
        parent: 0x0400_0001,
        ..BodySync::default()
    }
}

#[test]
fn a_peer_body_attached_to_a_player_that_does_not_carry_it_is_dropped_by_kind_15() {
    let (mut em, player, cargo) = cargo_manager();
    // No position of its own: it takes the player's, and the player's X and
    // Z go back to its owner.
    let repair = em.apply_network_sync(cargo, &sync(0x1000 | 0x800), &|_| Some(player));
    assert_eq!(
        repair,
        Some(NetworkRelationRepair::Dropped {
            x_raw: 0x1200,
            z_raw: -0x0400
        })
    );
    let body = em.network_entity(cargo).unwrap();
    assert_eq!(body.attached_to, Some(player));
    assert_eq!(body.position_raw(), [0x1200, 0x300, -0x0400]);
    // Once the player carries it, nothing is sent.
    em.player_sub_j_runtime_mut()
        .unwrap()
        .append(cargo)
        .unwrap();
    assert_eq!(
        em.apply_network_sync(cargo, &sync(0x1000 | 0x820), &|_| Some(player)),
        None
    );
    assert_eq!(
        em.network_entity(cargo).unwrap().position_raw(),
        [0x700, 0x80, 0x700]
    );
}

#[test]
fn a_carried_peer_body_its_owner_released_is_hidden_and_asked_for_again() {
    let (mut em, player, cargo) = cargo_manager();
    em.player_sub_j_runtime_mut()
        .unwrap()
        .append(cargo)
        .unwrap();
    em.entity_mut(cargo).unwrap().attached_to = Some(player);
    assert_eq!(em.apply_network_sync(cargo, &sync(0x820), &|_| None), None);
    let body = em.network_entity(cargo).unwrap();
    assert_eq!(body.attached_to, None);
    assert_eq!(
        body.collision.state_flags_at_0x08.masked(0x800),
        RetailRuntimeValue::Known(0)
    );
    // Its slot is drawn in place: flags 2, the drawn bit untouched.
    em.entity_mut(cargo)
        .unwrap()
        .collision
        .state_flags_at_0x08
        .overwrite(0x800, 0x800);
    assert_eq!(em.network_player_cargo_rows(), vec![(cargo, 2)]);
    assert_eq!(
        em.network_entity(cargo)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(0x800),
        RetailRuntimeValue::Known(0x800)
    );
    // Attached by its owner: no request, and the row stays.
    em.entity_mut(cargo).unwrap().attached_to = Some(player);
    assert!(em.network_player_cargo_rows().is_empty());
    assert_eq!(
        em.player_sub_j_runtime().unwrap().ordered_entity_ids(),
        &[cargo]
    );
}

#[test]
fn cargo_rows_compact_and_the_next_peer_body_takes_the_freed_slot() {
    let (mut em, player, cargo) = cargo_manager();
    let other = em.append_network_body(68, None, None).unwrap().id();
    for id in [cargo, other] {
        em.player_sub_j_runtime_mut().unwrap().append(id).unwrap();
        em.entity_mut(id)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .overwrite(0x800, 0x800);
    }
    // The first body is attached to another body: its row goes, and the
    // second, unattached, is asked for in slot 0 (drawn, flags 2).
    em.entity_mut(cargo).unwrap().attached_to = Some(other);
    assert_eq!(em.network_player_cargo_rows(), vec![(other, 2)]);
    assert_eq!(
        em.player_sub_j_runtime().unwrap().ordered_entity_ids(),
        &[other]
    );
    // In slot 1 (its first byte zero) a body loses its drawn bit; a dying
    // one is asked for once more, then loses its row.
    em.entity_mut(cargo).unwrap().attached_to = None;
    em.player_sub_j_runtime_mut()
        .unwrap()
        .append(cargo)
        .unwrap();
    em.entity_mut(other).unwrap().attached_to = Some(player);
    em.entity_mut(cargo)
        .unwrap()
        .collision
        .state_flags_at_0x08
        .overwrite(0x4000, 0x4000);
    assert_eq!(em.network_player_cargo_rows(), vec![(cargo, 0)]);
    assert_eq!(
        em.network_entity(cargo)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(0x800),
        RetailRuntimeValue::Known(0)
    );
    assert_eq!(
        em.player_sub_j_runtime().unwrap().ordered_entity_ids(),
        &[other]
    );
}

#[test]
fn a_local_cargo_row_goes_once_a_peer_carries_the_body() {
    let (mut em, player, peer) = cargo_manager();
    let own = em.append_network_body(68, None, None).unwrap().id();
    em.entity_mut(own).unwrap().network_body = None;
    em.player_sub_j_runtime_mut().unwrap().append(own).unwrap();
    em.entity_mut(own).unwrap().attached_to = Some(player);
    assert!(em.network_player_cargo_rows().is_empty());
    assert_eq!(
        em.player_sub_j_runtime().unwrap().ordered_entity_ids(),
        &[own]
    );
    // A peer's kind 13 gave it to the peer's body.
    em.entity_mut(own).unwrap().attached_to = Some(peer);
    assert!(em.network_player_cargo_rows().is_empty());
    assert!(em
        .player_sub_j_runtime()
        .unwrap()
        .ordered_entity_ids()
        .is_empty());
}

#[test]
fn dropping_a_peer_body_sends_it_to_its_owner_without_a_materialiser() {
    let (mut em, player, cargo) = cargo_manager();
    em.player_sub_j_runtime_mut()
        .unwrap()
        .append(cargo)
        .unwrap();
    // Its owner has not attached it: the row still names it.
    em.entity_mut(cargo).unwrap().attached_to = None;
    let terrain = TerrainGrid {
        header: [0; 5],
        cells: vec![
            v2k_formats::terrain::TerrainCell {
                height: 2,
                attribute: 0,
                terrain_type: 0,
            };
            v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
        ],
    };
    let live = em.iter_all().count();
    em.queue_beam(BeamCommand::Drop);
    let outcome = em
        .tick_beam_with_drop_context(
            81_000,
            Some(CargoDropContext {
                carrier_orientation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                terrain: &terrain,
            }),
        )
        .unwrap();
    assert_eq!(outcome, BeamOutcome::Dropped { entity_id: cargo });
    assert_eq!(em.iter_all().count(), live, "no Type93");
    assert!(em.player_sub_j_runtime().unwrap().is_empty());
    let events = em.take_cargo_proxy_events();
    let [CargoProxyEvent::PeerDropped {
        parent_id,
        cargo_id,
        target_raw,
        sound_id,
        ..
    }] = events.as_slice()
    else {
        panic!("{events:?}");
    };
    assert_eq!((*parent_id, *cargo_id, *sound_id), (player, cargo, 8));
    // The terrain under the drop point (height 2, 0x40 raw).
    assert_eq!(target_raw[1], 0x40);
}

/// Arena 6 (world 32) as a host builds it, with the RNG at a known state.
fn arena_world() -> (crate::session::GameSession, Vec<EntityTypeRuntimeMetadata>) {
    let mut session = crate::session::GameSession::init(&v2k_test_support::retail_dir()).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(44, 1).unwrap();
    let metadata = (0..session.cache.global_entity_model_table().len())
        .map(|id| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    (session, metadata)
}

fn arena_manager(
    session: &crate::session::GameSession,
    metadata: &[EntityTypeRuntimeMetadata],
    fx: &mut WorldFx,
) -> EntityManager {
    EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: session.cache.level_desc().unwrap(),
            logical_world_index: 32,
            type_metadata: metadata,
            resources: EntityConstructionResources {
                terrain: session.cache.terrain(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
            },
            player_arrival: Some(AuthoredPlayerArrival {
                position_raw: [0x4000, 0x400, 0x4000],
                heading_raw: 0,
            }),
            retail_tick: 0,
        },
        fx,
    )
    .unwrap()
}

fn peer_craft(
    session: &crate::session::GameSession,
    manager: &mut EntityManager,
    fx: &mut WorldFx,
) -> u32 {
    let birth = manager
        .append_network_body(
            REMOTE_CRAFT_TYPE,
            Some([0x5000, 0x600, 0x5000]),
            Some(PeerBirthWorld {
                terrain: session.cache.terrain().unwrap(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
                resources: &session.cache,
                world_fx: fx,
                retail_tick: 0,
            }),
        )
        .unwrap();
    let PeerBirth::Native(id) = birth else {
        panic!("{birth:?}");
    };
    id
}

fn advanced(mut fx: WorldFx, words: usize) -> u16 {
    for _ in 0..words {
        fx.next_shared_retail_random_u16();
    }
    fx.next_shared_retail_random_u16()
}

/// `FUN_00417680`'s birth of a peer's craft is `FUN_00438080`'s for type 51:
/// type 51's components and class 7 chosen at birth, from four shared words
/// (Sub-G's, the selector, and B6C0's two task constructors' Sub-G words),
/// with state bit 31 beside the constructor's `0x06000000`.
#[v2k_test_support::retail_test]
fn a_peers_craft_is_built_by_its_constructor() {
    let (session, metadata) = arena_world();
    let mut fx = WorldFx::new();
    let mut manager = arena_manager(&session, &metadata, &mut fx);
    fx.set_shared_retail_random_state(0x1234_5678);
    let expected = fx.fork_for_main_base_abort_transaction();
    let id = peer_craft(&session, &mut manager, &mut fx);
    assert_eq!(fx.next_shared_retail_random_u16(), advanced(expected, 4));
    // The bit-31 branch moves it by the replicated velocity.
    assert_eq!(
        manager
            .network_entity(id)
            .unwrap()
            .collision
            .state_flags_at_0x08
            .masked(0x0804_0000),
        RetailRuntimeValue::Known(0x0004_0000)
    );
    let craft = manager.network_entity(id).unwrap();
    assert_eq!(craft.entity_type, REMOTE_CRAFT_TYPE);
    assert!(craft.is_network_remote());
    assert_eq!(
        craft
            .collision
            .state_flags_at_0x08
            .masked(REMOTE_STATE_BIT | 0x0600_0000),
        RetailRuntimeValue::Known(REMOTE_STATE_BIT | 0x0600_0000)
    );
    assert_eq!(craft.model_slots, [41, 67, 41, 41].map(Some));
    assert_eq!(
        craft.collision.health_raw,
        RetailRuntimeValue::Known(40_000)
    );
    assert_eq!(
        craft.collision.pair_callbacks.damage_modifier_address,
        RetailRuntimeValue::Known(None)
    );
    assert!(craft.intro2_flyer_frame_owner.is_some());
    let RetailRuntimeValue::Known(Some(context)) = craft.current_behavior_context else {
        panic!("class 7 chosen at birth");
    };
    let crate::entity_behavior::ActiveBehaviorStyle::Audited(style) = context.active_style() else {
        panic!("audited style");
    };
    assert_eq!(style.class_id, 7);
}

/// A particle's hit on a peer's craft runs `FUN_00410EB0` on the copy:
/// class 7's `FUN_0040C690` chooses again (three words), `FUN_00411030`
/// jolts the copy (three more) and sends the same deltas (kind 10), then
/// the damage goes to the owner (kind 9).
#[v2k_test_support::retail_test]
fn a_hit_on_a_peers_craft_jolts_its_copy_and_sends_kind_10_then_kind_9() {
    let (session, metadata) = arena_world();
    let mut fx = WorldFx::new();
    let mut manager = arena_manager(&session, &metadata, &mut fx);
    let id = peer_craft(&session, &mut manager, &mut fx);
    let player = manager.player().unwrap().id;
    fx.set_network_sends(true);
    let expected = fx.fork_for_main_base_abort_transaction();
    let impact = crate::world_fx::ParticleEntityImpact {
        source_particle_class: 2,
        impact_position_argument_va: 0,
        target_entity_id: id,
        position_world: [0x50 as f32, 6.0, 0x50 as f32],
        velocity_raw: [0x4000, 0, 0],
        damage: Some(crate::world_fx::BallisticDamageRequest {
            packet: crate::damage::DamagePacket {
                channels: [2, 0],
                amounts_raw: [2000, 0],
            },
            source_entity_type_at_birth: Some(46),
            source_owner_id: Some(player),
        }),
        no_packet: false,
    };
    let mut notifications = crate::gameplay_notifications::GameplayNotifications::new();
    let outcome = crate::intro2_flyer_impact::apply_peer_craft_particle_hit(
        &mut manager,
        &session.cache,
        &mut fx,
        &mut notifications,
        7,
        impact,
    );
    let crate::intro2_flyer_impact::PeerCraftImpactOutcome::Applied {
        filtered_damage_raw,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert!(filtered_damage_raw > 0);
    assert_eq!(fx.next_shared_retail_random_u16(), advanced(expected, 6));
    let sends = fx.take_network_sends();
    let [crate::world_fx::NetworkSend::Impact { entity_id, deltas }, crate::world_fx::NetworkSend::Damage {
        entity_id: damaged,
        amount,
        attacker_type: 46,
    }] = sends[..]
    else {
        panic!("{sends:?}");
    };
    assert_eq!((entity_id, damaged), (id, id));
    assert_eq!(i32::from(amount), filtered_damage_raw);
    let craft = manager.network_entity(id).unwrap();
    // The copy moves by what the owner is sent.
    assert_eq!(
        craft.network_body().unwrap().velocity_raw,
        [deltas[0], deltas[1], deltas[2]]
    );
    assert_eq!(craft.velocity_raw(), [deltas[0], deltas[1], deltas[2]]);
    assert_eq!(
        craft.rotation_heading_pitch_roll_raw(),
        [deltas[3], deltas[4], deltas[5]]
    );
    assert!(deltas[0] > 0);
    assert_eq!(
        craft.collision.last_hit_presentation_tick_at_0x34,
        RetailRuntimeValue::Known(7)
    );
}

/// A particle's hit on a peer's copy other than a class-7 flyer runs the
/// wrapper on the copy: the stamp, `FUN_00411030`'s jolt (three shared
/// words) whose deltas go to the owner as kind 10, then `FUN_00415040`'s
/// filtered damage as kind 9. The copy's type hit hook stays held (a
/// separate port per class), so it draws no shared words of its own.
#[v2k_test_support::retail_test]
fn a_hit_on_a_peers_non_flyer_copy_jolts_and_sends_kind_10_then_kind_9() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    let birth = peer_copy(&session, &mut manager, &mut fx, 9);
    let PeerBirth::Native(id) = birth else {
        panic!("{birth:?}");
    };
    let player = manager.player().unwrap().id;
    // The copy's jolt-enable detail bit and checked-damage gate, as its
    // type's full-detail state carries them.
    {
        let copy = manager.entity_mut(id).unwrap();
        copy.collision
            .state_flags_at_0x08
            .overwrite(0x0600_0000, 0x0600_0000);
        copy.collision.state_flags_at_0x08.overwrite(0x0800_0000, 0);
        copy.collision.state_flags_at_0x08.overwrite(
            crate::entity_collision_state::CHECKED_DAMAGE_ENABLED_STATE_BIT,
            crate::entity_collision_state::CHECKED_DAMAGE_ENABLED_STATE_BIT,
        );
    }
    fx.set_network_sends(true);
    let expected = fx.fork_for_main_base_abort_transaction();
    let impact = crate::world_fx::ParticleEntityImpact {
        source_particle_class: 2,
        impact_position_argument_va: 0,
        target_entity_id: id,
        position_world: [0x50 as f32, 6.0, 0x50 as f32],
        velocity_raw: [0x4000, 0, 0],
        damage: Some(crate::world_fx::BallisticDamageRequest {
            packet: crate::damage::DamagePacket {
                channels: [2, 0],
                amounts_raw: [2000, 0],
            },
            source_entity_type_at_birth: Some(46),
            source_owner_id: Some(player),
        }),
        no_packet: false,
    };
    let outcome = crate::peer_copy_impact::apply_peer_copy_particle_hit(
        &mut manager,
        &session.cache,
        &mut fx,
        7,
        impact,
    );
    let crate::peer_copy_impact::PeerCopyImpactOutcome::Applied {
        filtered_damage_raw,
        held,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert!(filtered_damage_raw > 0);
    // The hook is held, so only the jolt's three words are drawn.
    assert_eq!(fx.next_shared_retail_random_u16(), advanced(expected, 3));
    let sends = fx.take_network_sends();
    let [crate::world_fx::NetworkSend::Impact { entity_id, deltas }, crate::world_fx::NetworkSend::Damage {
        entity_id: damaged,
        amount,
        attacker_type: 46,
    }] = sends[..]
    else {
        panic!("{sends:?}");
    };
    assert_eq!((entity_id, damaged), (id, id));
    assert_eq!(i32::from(amount), filtered_damage_raw);
    let copy = manager.network_entity(id).unwrap();
    // The copy moves by what the owner is sent.
    assert_eq!(
        copy.network_body().unwrap().velocity_raw,
        [deltas[0], deltas[1], deltas[2]]
    );
    assert_eq!(copy.velocity_raw(), [deltas[0], deltas[1], deltas[2]]);
    assert_eq!(
        copy.rotation_heading_pitch_roll_raw(),
        [deltas[3], deltas[4], deltas[5]]
    );
    assert!(deltas[0] > 0);
    assert_eq!(
        copy.collision.last_hit_presentation_tick_at_0x34,
        RetailRuntimeValue::Known(7)
    );
    // The only held piece is the copy's type hit hook.
    assert_eq!(
        held,
        vec!["a hit on a peer's Type9 copy's hit hook (a separate port per class)".to_string(),]
    );
}

/// Arena 1 (world 13) as a client builds it: no authored bodies.
fn client_arena_one(fx: &mut WorldFx) -> (crate::session::GameSession, EntityManager) {
    client_arena(13, fx)
}

pub(crate) fn client_arena(
    world: u16,
    fx: &mut WorldFx,
) -> (crate::session::GameSession, EntityManager) {
    let mut session = crate::session::GameSession::init(&v2k_test_support::retail_dir()).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    let overlay = world + crate::network::arena::OVERLAY_OFFSET;
    session.load_level_by_id(overlay.into(), 1).unwrap();
    let metadata: Vec<_> = (0..session.cache.global_entity_model_table().len())
        .map(|id| {
            EntityTypeRuntimeMetadata::from_section12(session.cache.global_entity_type(id).unwrap())
        })
        .collect();
    let mut level = session.cache.level_desc().unwrap().clone();
    level.entities.clear();
    let manager = EntityManager::from_authored_world(
        AuthoredWorldConstruction {
            level: &level,
            logical_world_index: world.into(),
            type_metadata: &metadata,
            resources: EntityConstructionResources {
                terrain: session.cache.terrain(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
            },
            player_arrival: Some(AuthoredPlayerArrival {
                position_raw: [0x4000, 0x400, 0x4000],
                heading_raw: 0,
            }),
            retail_tick: 0,
        },
        fx,
    )
    .unwrap();
    (session, manager)
}

/// A type a host sends, at the position of its first authored record in
/// arena 1 (a birth's otherwise).
fn peer_copy(
    session: &crate::session::GameSession,
    manager: &mut EntityManager,
    fx: &mut WorldFx,
    entity_type: u32,
) -> PeerBirth {
    let position = session
        .cache
        .level_desc()
        .unwrap()
        .entities
        .iter()
        .find(|spawn| spawn.entity_type == entity_type)
        .map_or([0x5000, 0x600, 0x5000], |spawn| spawn.position_raw());
    manager
        .append_network_body(
            entity_type,
            Some(position),
            Some(PeerBirthWorld {
                terrain: session.cache.terrain().unwrap(),
                terrain_objects: session.cache.terrain_objects(),
                model_extent_raw: Some(&|id| session.cache.global_model(id).map(|m| m.radius)),
                resources: &session.cache,
                world_fx: fx,
                retail_tick: 0,
            }),
        )
        .unwrap()
}

/// `FUN_00417680`'s birth is `FUN_00438080` with a record that holds only
/// the handle, the type and the position: the constructor `FUN_0042E440`
/// runs for an authored record. Every type a host sends is built so (state
/// bit 31 from `FUN_004104B0`, its own components and behavior).
#[v2k_test_support::retail_test]
fn a_peers_copies_are_built_from_a_zeroed_record() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    for entity_type in [
        8, 9, 15, 39, 60, 61, 66, 67, 68, 71, 79, 82, 90, 91, 102, 103, 111, 116, 126, 128,
    ] {
        let mut before = fx.fork_for_main_base_abort_transaction();
        let birth = peer_copy(&session, &mut manager, &mut fx, entity_type);
        let PeerBirth::Native(id) = birth else {
            panic!("Type{entity_type}: {birth:?}");
        };
        let copy = manager.network_entity(id).unwrap();
        assert_eq!(copy.entity_type, entity_type);
        assert!(copy.is_network_remote());
        assert_eq!(
            copy.collision.state_flags_at_0x08.masked(REMOTE_STATE_BIT),
            RetailRuntimeValue::Known(REMOTE_STATE_BIT)
        );
        // A ring and a gate are never built from a record, so they carry none.
        if !matches!(entity_type, 60 | 111) {
            assert!(copy.authored_spawn_index >= Some(PEER_COPY_RECORD_INDEX));
        }
        assert!(
            copy.current_behavior_context != RetailRuntimeValue::Unresolved,
            "Type{entity_type} behavior"
        );
        // AC60's selector at least: the constructor drew shared words.
        assert_ne!(
            fx.fork_for_main_base_abort_transaction()
                .next_shared_retail_random_u16(),
            before.next_shared_retail_random_u16(),
            "Type{entity_type} draws"
        );
    }
    // No animation data: no emitter. The ring is the body's own model and no
    // cleanup holds the gate.
    let hive = manager
        .iter_all()
        .find(|entity| entity.entity_type == 67 && entity.is_network_remote())
        .unwrap();
    assert!(hive.authored_radial_emitter.is_none());
    assert!(fx.exploding_rings().is_empty());
    assert!(manager.pending_actor_deferred_destroy_ids().is_empty());
}

/// A hollow copy carries retail's zeroed null-template Sub-M instead of
/// unresolved words, so a later worker copy's Job Nearby search skips it
/// the way retail's null template does instead of stopping the whole
/// construction on unknown state.
#[v2k_test_support::retail_test]
fn a_hollow_copy_does_not_poison_a_worker_copy() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    // A record without its position cannot be built and stays hollow.
    for entity_type in [60, 67] {
        let birth = manager
            .append_network_body(entity_type, None, None)
            .unwrap();
        let PeerBirth::Hollow { id, .. } = birth else {
            panic!("Type{entity_type} stays hollow");
        };
        let copy = manager.network_entity(id).unwrap();
        assert!(
            matches!(copy.base_factory_runtime, RetailRuntimeValue::Known(_)),
            "Type{entity_type} resolved Sub-M"
        );
    }
    for entity_type in [79, 90, 91, 116] {
        let birth = peer_copy(&session, &mut manager, &mut fx, entity_type);
        let PeerBirth::Native(id) = birth else {
            panic!("Type{entity_type}: {birth:?}");
        };
        let copy = manager.network_entity(id).unwrap();
        assert_eq!(copy.entity_type, entity_type);
        assert!(copy.is_network_remote());
        assert!(
            copy.current_behavior_context != RetailRuntimeValue::Unresolved,
            "Type{entity_type} behavior"
        );
    }
}

/// `FUN_00438080` with the null template for a Main Base: the zeroed Sub-M
/// keeps its words but for +50 (word 20), which becomes the `FUN_0044C830`
/// voice 0x1F at gain 0. The copy carries its Sub-M (control and scientists
/// zero); its behavior is chosen at birth and it draws shared words.
#[v2k_test_support::retail_test]
fn a_peers_main_base_copy_takes_the_null_template() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    let mut before = fx.fork_for_main_base_abort_transaction();
    let birth = peer_copy(&session, &mut manager, &mut fx, 6);
    let PeerBirth::Native(id) = birth else {
        panic!("Type6: {birth:?}");
    };
    let copy = manager.network_entity(id).unwrap();
    assert_eq!(copy.entity_type, 6);
    assert!(copy.is_network_remote());
    assert_eq!(
        copy.collision.state_flags_at_0x08.masked(REMOTE_STATE_BIT),
        RetailRuntimeValue::Known(REMOTE_STATE_BIT)
    );
    assert!(copy.authored_spawn_index >= Some(PEER_COPY_RECORD_INDEX));
    assert!(
        copy.current_behavior_context != RetailRuntimeValue::Unresolved,
        "Type6 behavior"
    );
    assert!(
        copy.main_base_runtime.is_some(),
        "Type6 native Main Base owner"
    );
    let RetailRuntimeValue::Known(Some(sub_m)) = &copy.base_factory_runtime else {
        panic!("Type6 Sub-M");
    };
    assert_eq!((sub_m.control_value_raw, sub_m.required_scientists), (0, 0));
    // AC60's selector at least: the constructor drew shared words.
    assert_ne!(
        fx.fork_for_main_base_abort_transaction()
            .next_shared_retail_random_u16(),
        before.next_shared_retail_random_u16(),
        "Type6 draws"
    );
}

/// `FUN_004381F0` hands `FUN_00418A90` a null template: the zeroed Sub-M
/// keeps no scientists, output or timers, and only the primary
/// `FUN_0044C830` voice (0x1F, at gain 0).
#[v2k_test_support::retail_test]
fn a_peers_factory_copy_takes_the_null_template() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    let PeerBirth::Native(id) = peer_copy(&session, &mut manager, &mut fx, 66) else {
        panic!("Type66");
    };
    let RetailRuntimeValue::Known(Some(factory)) =
        manager.network_entity(id).unwrap().base_factory_runtime
    else {
        panic!("Sub-M");
    };
    assert_eq!(
        (factory.control_value_raw, factory.required_scientists),
        (0, 0)
    );
    let production = factory.production.unwrap();
    assert_eq!(
        production
            .primary_voice
            .map(|voice| (voice.sound_id, voice.gain_raw_16_16)),
        Some((0x1F, 0))
    );
    assert_eq!(production.secondary_voice, None);

    // The owner's loop flags raise the copy's silent loop, which then plays.
    let sync = BodySync {
        flags: 2,
        extras: 4,
        sequence: 1,
        ..BodySync::default()
    };
    manager.apply_network_sync(id, &sync, &|_| None);
    let copy = manager.network_entity(id).unwrap();
    assert_eq!(copy.factory_loop_flags(), Some(1));
    let RetailRuntimeValue::Known(Some(factory)) = copy.base_factory_runtime else {
        panic!("Sub-M");
    };
    assert_eq!(
        factory
            .production
            .unwrap()
            .primary_voice
            .unwrap()
            .gain_raw_16_16,
        0x1_0000
    );
    assert!(crate::intro2_type66::type66_manager_allocation_authenticates(&manager, id));
}

/// `FUN_00412DA0` runs none of a peer's body's callbacks: no task owner
/// adopts its copy.
#[v2k_test_support::retail_test]
fn no_task_owner_adopts_a_peers_copy() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    for entity_type in [8, 66] {
        assert!(matches!(
            peer_copy(&session, &mut manager, &mut fx, entity_type),
            PeerBirth::Native(_)
        ));
    }
    let mut tasks = crate::specialized_actor_task_production::SpecializedActorTaskScheduler::new();
    assert_eq!(tasks.adopt_intro2_type8(&mut manager), 0);
    assert_eq!(tasks.adopt_live_type8_go_to_job(&manager), 0);
    assert_eq!(tasks.adopt_native_type86(&mut manager), 0);
    assert_eq!(tasks.adopt_level_one_factory_arrival(&manager), 0);
}

/// A hit on a dying peer's craft: class 7's `FUN_0040C690` reaches
/// `FUN_0040AC60` with the dying bit, which installs the craft's alternate,
/// class 25, whose `FUN_00447280` finds no controller for the copy and draws
/// nothing; `FUN_00411030`'s jolt and the damage follow as for a live one.
#[v2k_test_support::retail_test]
fn a_hit_on_a_dying_peers_craft_takes_class_25() {
    let (session, metadata) = arena_world();
    let mut fx = WorldFx::new();
    let mut manager = arena_manager(&session, &metadata, &mut fx);
    let id = peer_craft(&session, &mut manager, &mut fx);
    let player = manager.player().unwrap().id;
    manager.apply_network_sync(
        id,
        &BodySync {
            flags: 0x8000 | 0x4000 | 0x80,
            model_variables: vec![1, 2, 3, 4, 5, 6, 7],
            ..BodySync::default()
        },
        &|_| None,
    );
    fx.set_network_sends(true);
    let expected = fx.fork_for_main_base_abort_transaction();
    let impact = crate::world_fx::ParticleEntityImpact {
        source_particle_class: 2,
        impact_position_argument_va: 0,
        target_entity_id: id,
        position_world: [0x50 as f32, 6.0, 0x50 as f32],
        velocity_raw: [0x4000, 0, 0],
        damage: Some(crate::world_fx::BallisticDamageRequest {
            packet: crate::damage::DamagePacket {
                channels: [2, 0],
                amounts_raw: [2000, 0],
            },
            source_entity_type_at_birth: Some(46),
            source_owner_id: Some(player),
        }),
        no_packet: false,
    };
    let mut notifications = crate::gameplay_notifications::GameplayNotifications::new();
    let outcome = crate::intro2_flyer_impact::apply_peer_craft_particle_hit(
        &mut manager,
        &session.cache,
        &mut fx,
        &mut notifications,
        7,
        impact,
    );
    assert!(
        matches!(
            outcome,
            crate::intro2_flyer_impact::PeerCraftImpactOutcome::Applied { .. }
        ),
        "{outcome:?}"
    );
    // Only the jolt's three words: class 25 draws none.
    assert_eq!(fx.next_shared_retail_random_u16(), advanced(expected, 3));
    let craft = manager.network_entity(id).unwrap();
    let RetailRuntimeValue::Known(Some(context)) = craft.current_behavior_context else {
        panic!("class 25");
    };
    let crate::entity_behavior::ActiveBehaviorStyle::Audited(style) = context.active_style() else {
        panic!("audited style");
    };
    assert_eq!(style.class_id, 25);
    assert!(crate::actor_task_owner::ActorTaskSlot::IN_RETAIL_TICK_ORDER
        .into_iter()
        .all(|slot| craft.actor_task_state(slot).is_none()));
    assert_eq!(
        craft.network_body().unwrap().model_variables,
        vec![1, 2, 3, 4, 5, 6, 0]
    );
    let sends = fx.take_network_sends();
    assert!(
        matches!(
            sends[..],
            [
                crate::world_fx::NetworkSend::Impact { .. },
                crate::world_fx::NetworkSend::Damage { .. }
            ]
        ),
        "{sends:?}"
    );
    // Class 25's hit slots are null: a later hit only jolts and damages.
    let expected = fx.fork_for_main_base_abort_transaction();
    let outcome = crate::intro2_flyer_impact::apply_peer_craft_particle_hit(
        &mut manager,
        &session.cache,
        &mut fx,
        &mut notifications,
        8,
        impact,
    );
    assert!(
        matches!(
            outcome,
            crate::intro2_flyer_impact::PeerCraftImpactOutcome::Applied { .. }
        ),
        "{outcome:?}"
    );
    assert_eq!(fx.next_shared_retail_random_u16(), advanced(expected, 3));
    assert_eq!(fx.take_network_sends().len(), 2);
}

#[test]
fn only_a_newer_record_takes_the_send_count_and_change_word() {
    let mut em = manager();
    let id = em
        .append_network_body(REMOTE_CRAFT_TYPE, None, None)
        .unwrap()
        .id();
    let record = |resend, extras| BodySync {
        resend,
        flags: 0x2,
        extras,
        ..BodySync::default()
    };
    let stored = |em: &EntityManager| {
        let body = em.network_entity(id).unwrap().network_body().unwrap();
        (body.resend, body.change)
    };
    em.apply_network_sync(id, &record(5, 8), &|_| None);
    assert_eq!(stored(&em), (5, 8));
    em.apply_network_sync(id, &record(3, 0x10), &|_| None);
    assert_eq!(stored(&em), (5, 8));
    em.apply_network_sync(id, &record(6, 0), &|_| None);
    assert_eq!(stored(&em), (6, 0));
}

#[test]
fn a_record_names_the_models_the_relation_and_an_unknown_parent() {
    let mut metadata = vec![EntityTypeRuntimeMetadata::default(); 60];
    metadata[REMOTE_CRAFT_TYPE as usize].model_variable_count_raw = RetailRuntimeValue::Known(2);
    let mut em =
        EntityManager::from_entities_with_type_metadata_for_test(Vec::new(), metadata, false);
    let id = em
        .append_network_body(REMOTE_CRAFT_TYPE, None, None)
        .unwrap()
        .id();
    let sync = BodySync {
        flags: 0x1000 | 0x80 | 0x2,
        extras: 0x3,
        words: [965, 967, 965, 967],
        owner: 77,
        parent: 88,
        model_variables: vec![1, 2, 3],
        ..BodySync::default()
    };
    em.apply_network_sync(id, &sync, &|handle| (handle == 77).then_some(9));
    let body = em.network_entity(id).unwrap();
    assert_eq!(
        body.model_slots,
        [Some(965), Some(967), Some(965), Some(967)]
    );
    assert_eq!(body.model_index, Some(965));
    assert_eq!(
        body.collision.recent_relation_id_at_0x60,
        RetailRuntimeValue::Known(Some(9))
    );
    let network = body.network_body().unwrap();
    assert_eq!(network.model_variables, vec![1, 2]);
    assert_eq!(
        (body.attached_to, network.unresolved_parent),
        (None, Some(88))
    );
}

/// Arena 5 (world 29) has the Type35 launchers whose meteors a host sends.
/// The copy is the meteor's own birth: class19, one selector word, no owner.
#[v2k_test_support::retail_test]
fn a_peers_meteor_is_built_by_the_meteor_constructor() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena(29, &mut fx);
    let mut expected = fx.fork_for_main_base_abort_transaction();
    expected.next_shared_retail_random_u16();
    let birth = peer_copy(&session, &mut manager, &mut fx, 34);
    let PeerBirth::Native(id) = birth else {
        panic!("{birth:?}");
    };
    assert_eq!(
        fx.next_shared_retail_random_u16(),
        expected.next_shared_retail_random_u16()
    );
    let copy = manager.network_entity(id).unwrap();
    assert_eq!(copy.entity_type, 34);
    assert_eq!(copy.position_raw(), [0x5000, 0x600, 0x5000]);
    assert_eq!(
        copy.collision.state_flags_at_0x08.masked(REMOTE_STATE_BIT),
        RetailRuntimeValue::Known(REMOTE_STATE_BIT)
    );
    assert!(crate::native_entity_weapons::entity_authenticates(copy));
    assert!(copy
        .actor_tasks
        .task_in_slot(crate::actor_task_owner::ActorTaskSlot::Primary)
        .is_some());
    // The harmful sea's radial does not stop on it for want of a task owner.
    assert!(
        crate::native_checked_damage::prepare_native_actor_damage_mutation(
            &manager,
            id,
            crate::native_checked_damage::NativeMutationCaller::Radial,
            &mut |_: &EntityManager, _: u32| false,
        )
    );
    // No weapon lane claims it: the late walk takes the craft's pair with it.
    let copy = manager.network_entity(id).unwrap();
    assert!(crate::player_active_contact::player_pair_unvisited(
        &manager, copy
    ));
}

/// The Power Up style's hit slots are null: a hit on a peer's power-up
/// holds nothing.
#[v2k_test_support::retail_test]
fn a_hit_on_a_peers_power_up_holds_nothing() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    let birth = peer_copy(&session, &mut manager, &mut fx, 61);
    let PeerBirth::Native(id) = birth else {
        panic!("{birth:?}");
    };
    let outcome = crate::peer_copy_impact::apply_peer_copy_particle_hit(
        &mut manager,
        &session.cache,
        &mut fx,
        7,
        crate::world_fx::ParticleEntityImpact {
            source_particle_class: 2,
            impact_position_argument_va: 0,
            target_entity_id: id,
            position_world: [0x50 as f32, 6.0, 0x50 as f32],
            velocity_raw: [0x4000, 0, 0],
            damage: None,
            no_packet: true,
        },
    );
    assert!(
        matches!(&outcome, crate::peer_copy_impact::PeerCopyImpactOutcome::Applied { held, .. } if held.is_empty()),
        "{outcome:?}"
    );
}

/// A Type71 gunner's and a Type126 carrier's style slots are `FUN_0040C690`:
/// a hit on either copy chooses its behavior again with shared draws, before
/// the jolt, and holds nothing.
#[v2k_test_support::retail_test]
fn a_hit_on_a_peers_gunner_or_carrier_reselects_its_behavior() {
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    for entity_type in [71, 126] {
        let birth = peer_copy(&session, &mut manager, &mut fx, entity_type);
        let PeerBirth::Native(id) = birth else {
            panic!("Type{entity_type}: {birth:?}");
        };
        let mut before = fx.fork_for_main_base_abort_transaction();
        let outcome = crate::peer_copy_impact::apply_peer_copy_particle_hit(
            &mut manager,
            &session.cache,
            &mut fx,
            7,
            crate::world_fx::ParticleEntityImpact {
                source_particle_class: 2,
                impact_position_argument_va: 0,
                target_entity_id: id,
                position_world: [0x50 as f32, 6.0, 0x50 as f32],
                velocity_raw: [0x4000, 0, 0],
                damage: None,
                no_packet: true,
            },
        );
        assert!(
            matches!(&outcome, crate::peer_copy_impact::PeerCopyImpactOutcome::Applied { held, .. } if held.is_empty()),
            "Type{entity_type}: {outcome:?}"
        );
        assert_ne!(
            fx.fork_for_main_base_abort_transaction()
                .next_shared_retail_random_u16(),
            before.next_shared_retail_random_u16(),
            "Type{entity_type}: C690's draws"
        );
    }
}

/// A player's rocket, missile, mine, grenade or depth charge arrives as an
/// ordinary record: `FUN_00438080` runs the weapon's own constructor, with
/// the same draws as a local birth, and a hit on the copy has no style hook
/// to hold. Its owner's destroy is the only death it takes.
#[v2k_test_support::retail_test]
fn a_peers_weapon_bodies_are_built_by_their_constructors() {
    use crate::actor_task_owner::ActorTaskSlot;
    use crate::native_entity_weapons::{EntityWeaponConstructionRequest, EntityWeaponKind};
    let mut fx = WorldFx::new();
    let (session, mut manager) = client_arena_one(&mut fx);
    for kind in [
        EntityWeaponKind::Rocket,
        EntityWeaponKind::GuidedMissile,
        EntityWeaponKind::ProximityMine,
        EntityWeaponKind::Grenade,
    ] {
        let entity_type = kind.entity_type() as u32;
        let mut local_fx = fx.fork_for_main_base_abort_transaction();
        let mut local_world = client_arena_one(&mut WorldFx::new()).1;
        local_world
            .construct_entity_weapon(
                EntityWeaponConstructionRequest {
                    kind,
                    source_actor_id: 0,
                    position_raw: [0x5000, 0x600, 0x5000],
                    velocity_raw: [0; 3],
                    rotation_raw: [0; 3],
                },
                &session.cache,
                &mut local_fx,
                0,
            )
            .unwrap();
        let birth = peer_copy(&session, &mut manager, &mut fx, entity_type);
        let PeerBirth::Native(id) = birth else {
            panic!("Type{entity_type}: {birth:?}");
        };
        assert_eq!(
            fx.next_shared_retail_random_u16(),
            local_fx.next_shared_retail_random_u16(),
            "Type{entity_type} draws"
        );
        let copy = manager.network_entity(id).unwrap();
        assert!(copy.is_network_remote());
        assert!(crate::native_entity_weapons::entity_authenticates(copy));
        assert!(copy
            .actor_tasks
            .task_in_slot(ActorTaskSlot::Primary)
            .is_some());
        for slot in ActorTaskSlot::IN_RETAIL_TICK_ORDER {
            assert!(
                crate::native_actor_descriptor_contact::peer_slot_contact_ported(
                    &manager, id, slot
                )
            );
        }
        assert_eq!(
            copy.collision.pair_callbacks.damage_modifier_address,
            RetailRuntimeValue::Known(None)
        );
        // FUN_00410C10 returns at once on a copy.
        assert!(crate::class49_death::begin_class49_standard_death(
            &mut manager,
            id,
            &session.cache,
            &mut fx,
            0
        )
        .unwrap()
        .is_none());
        let outcome = crate::peer_copy_impact::apply_peer_copy_particle_hit(
            &mut manager,
            &session.cache,
            &mut fx,
            7,
            crate::world_fx::ParticleEntityImpact {
                source_particle_class: 2,
                impact_position_argument_va: 0,
                target_entity_id: id,
                position_world: [0x50 as f32, 6.0, 0x50 as f32],
                velocity_raw: [0x4000, 0, 0],
                damage: None,
                no_packet: true,
            },
        );
        assert!(
            matches!(&outcome, crate::peer_copy_impact::PeerCopyImpactOutcome::Applied { held, .. } if held.is_empty()),
            "Type{entity_type}: {outcome:?}"
        );
        // FUN_00414AE0 moves the copy (the words it integrates), and its
        // owner gets the damage (kind 9) and the held kind 10.
        let origin = manager.network_entity(id).unwrap().position_raw();
        fx.set_network_sends(true);
        let blasted = manager.apply_native_playing_radial_target(
            id,
            &mut crate::entity::DynamicRadialLiveRequest {
                origin_raw: [origin[0].wrapping_sub(0x40), origin[1], origin[2]],
                template: crate::radial_damage::RadialDamageTemplate {
                    inner_radius_raw: 0x100,
                    outer_radius_raw: 0x200,
                    impulse_raw: 2_000,
                    packet: crate::damage::DamagePacket {
                        channels: [1, 3],
                        amounts_raw: [1_000, 1_000],
                    },
                    trailing_raw: [46, 0],
                },
                world_fx: &mut fx,
                retail_tick: 0,
                notifications: &mut Default::default(),
                callbacks: &mut |_: &EntityManager, _: u32| false,
            },
            &mut Default::default(),
        );
        assert!(
            matches!(blasted, Ok(true)),
            "Type{entity_type}: {blasted:?}"
        );
        let moved = manager.network_entity(id).unwrap();
        assert_ne!(moved.network_body().unwrap().velocity_raw, [0; 3]);
        let sends = fx.take_network_sends();
        assert!(
            matches!(sends[0], crate::world_fx::NetworkSend::BlastImpulse { entity_id } if entity_id == id)
                && sends.iter().any(|send| matches!(send, crate::world_fx::NetworkSend::Damage { entity_id, .. } if *entity_id == id)),
            "Type{entity_type}: {sends:?}"
        );
        fx.set_network_sends(false);
        // Only the mine has Sub-K words to send.
        assert_eq!(
            manager.weapon_model_words(id).is_some(),
            kind == EntityWeaponKind::ProximityMine
        );
    }
}
