use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use super::*;
use crate::entity::{Entity, EntityKind};
use crate::entity_collision_state::EntityTypeRuntimeMetadata;
use crate::network::scoring::LineTable;
use crate::network::transport::{SearchTarget, SessionSearch};

fn tables() -> LineTables {
    LineTables {
        kill: LineTable(vec!["@2 fragged @1".into()]),
        die: LineTable(vec!["@1 died".into()]),
        self_kill: LineTable(vec!["@1 blew up".into()]),
        names: LineTable(vec![String::new()]),
        host: LineTable(vec!["50".into(), "@1 wins".into()]),
    }
}

fn metadata() -> Vec<EntityTypeRuntimeMetadata> {
    let mut metadata = vec![EntityTypeRuntimeMetadata::default(); 62];
    metadata[51].model_slots = [301; 4];
    metadata[51].capability_flags = 5;
    // Type 51's Sub-O: the fan FUN_00412DA0 runs for a peer's craft.
    metadata[51].common_mover_topology = crate::entity_collision_state::RetailRuntimeValue::Known(
        crate::entity_collision_state::CommonMoverComponentTopology {
            sub_o: true,
            ..Default::default()
        },
    );
    metadata[61].model_slots = [302; 4];
    metadata
}

fn world(position: [f32; 3]) -> EntityManager {
    let mut player = Entity::unresolved_port_entity(1, EntityKind::Player, 46);
    player.capability_flags = 5;
    player.position = position;
    player.velocity = [0.5, 0.0, 0.0];
    EntityManager::from_entities_with_type_metadata_for_test(vec![player], metadata(), false)
}

/// A host and a guest over loopback, each in world 13 with its player.
struct Pair {
    host: NetworkGame,
    guest: NetworkGame,
    host_world: EntityManager,
    guest_world: EntityManager,
    ticks: u32,
    throttle: bool,
}

impl Pair {
    fn new() -> Self {
        let host = NetworkGame::host("HOSTBOX", "ann", 0, tables()).unwrap();
        let port = host.port().unwrap();
        let mut search = SessionSearch::new(SearchTarget {
            broadcast: false,
            addresses: vec![SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))],
        })
        .unwrap();
        let mut host = host;
        let info = loop {
            host.poll(Instant::now());
            if let Some(info) = search.refresh(Instant::now()).pop() {
                break info;
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        let joining = std::thread::spawn(move || NetworkGame::join(&info, "bob", tables()));
        while !joining.is_finished() {
            host.poll(Instant::now());
            std::thread::sleep(Duration::from_millis(1));
        }
        let guest = joining.join().unwrap().unwrap();
        Self {
            host,
            guest,
            host_world: world([10.0, 1.0, 10.0]),
            guest_world: world([20.0, 1.0, 20.0]),
            ticks: 0,
            throttle: false,
        }
    }

    /// One 20 ms frame on both machines, with time for loopback.
    fn frame(&mut self) -> (Vec<NetworkEvent>, Vec<NetworkEvent>) {
        self.ticks += 1;
        let mut out = Vec::new();
        for (game, entities, name) in [
            (&mut self.host, &mut self.host_world, "Ann"),
            (&mut self.guest, &mut self.guest_world, "Bob"),
        ] {
            game.poll(Instant::now());
            game.advance_timer(20_000);
            // The world takes over the run's table once the slot is known,
            // and `FUN_00410BB0` re-handles it under that slot (a test world
            // records no births, so this gives its bodies their handles).
            if entities.body_slots().is_none() && game.local_slot() != 0 {
                entities.adopt_body_slots(crate::body_slots::BodySlots::start());
                entities.rehandle_body_slots(game.local_slot());
            }
            let mut fx = crate::world_fx::WorldFx::new();
            let resources = crate::resource_cache::ResourceCache::new(Vec::new());
            let mut frame = WorldFrame {
                entities,
                world: 13,
                world_active: true,
                elapsed_us: 20_000,
                ticks: self.ticks,
                fx: &mut fx,
                model_extent_raw: None,
                profile: (name, name),
                player: LocalBodyState {
                    model_variables: vec![1, 2, 3],
                    shield: 0,
                    throttle: self.throttle,
                    low_hull: false,
                },
                terrain: None,
                terrain_objects: None,
                resources: &resources,
            };
            game.world_frame(&mut frame);
            out.push(std::mem::take(&mut game.events));
        }
        std::thread::sleep(Duration::from_millis(3));
        let guest = out.pop().unwrap();
        (out.pop().unwrap(), guest)
    }

    fn run_until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        for _ in 0..400 {
            self.frame();
            if done(self) {
                return;
            }
        }
        panic!(
            "the session never settled: slots {} {} ids {:?} {:?} known {:?} {:?} peers {} {} expected {:?} {:?}",
            self.host.local_slot(),
            self.guest.local_slot(),
            self.host.slots.ids,
            self.guest.slots.ids,
            self.host.scoring.known,
            self.guest.scoring.known,
            peer_crafts(&self.host_world).len(),
            peer_crafts(&self.guest_world).len(),
            self.host.expected,
            self.guest.expected,
        );
    }
}

fn peer_crafts(world: &EntityManager) -> Vec<&Entity> {
    world.iter_all().filter(|e| e.is_network_remote()).collect()
}

/// The guest takes slot 2 from the host's table; each machine then holds
/// the other's craft as a Type51 at its owner's position, with its names.
#[test]
fn two_machines_see_each_others_craft_and_names() {
    let mut pair = Pair::new();
    pair.run_until(|p| p.guest.local_slot() == 2 && p.host.local_slot() == 1);
    pair.run_until(|p| {
        peer_crafts(&p.guest_world).len() == 1
            && peer_crafts(&p.host_world).len() == 1
            && p.host.scoring.known[2]
            && p.guest.scoring.known[1]
    });
    let seen = peer_crafts(&pair.guest_world)[0];
    assert_eq!(seen.entity_type, 51);
    assert!((seen.position[0] - 10.0).abs() < 0.5);
    assert_eq!(seen.network_body().unwrap().model_variables, vec![1, 2, 3]);
    assert_eq!(pair.host.scoring.names[2], "Bob");
    assert_eq!(pair.guest.scoring.names[1], "Ann");
    assert_eq!(pair.host.scoring.frag_limit, 50);
}

/// Each craft goes out under its run-table handle: the menu pair moved to
/// 253 and 252 on the host and to slot 2's 255 and 254 on the guest, so the
/// first world body is the next fresh entry of each block.
#[test]
fn a_craft_goes_out_under_its_run_table_handle() {
    let mut pair = Pair::new();
    pair.run_until(|p| {
        peer_crafts(&p.guest_world).len() == 1 && peer_crafts(&p.host_world).len() == 1
    });
    assert_eq!(pair.host_world.body_handle(1), Some(0x04FB_0001));
    assert_eq!(pair.guest_world.body_handle(1), Some(0x08FD_0001));
    let host_copy = peer_crafts(&pair.guest_world)[0].id;
    let guest_copy = peer_crafts(&pair.host_world)[0].id;
    assert_eq!(pair.guest.handle_of(host_copy), Some(0x04FB_0001));
    assert_eq!(pair.host.handle_of(guest_copy), Some(0x08FD_0001));
    assert_eq!(pair.guest_world.body_handle(host_copy), Some(0x04FB_0001));
}

/// `FUN_0044FEB0` sweeps the world before it leaves the session: each local
/// body's removal goes into the open message in list order, a full message
/// goes out, and what is left stays unsent.
#[test]
fn a_closing_world_sends_only_the_removals_that_fill_a_message() {
    let mut host = NetworkGame::host("HOSTBOX", "ann", 0, tables()).unwrap();
    for _ in 0..500 {
        if host.local_slot() != 0 {
            break;
        }
        host.poll(Instant::now());
        host.advance_timer(20_000);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(host.local_slot(), 1);
    let bodies = (1..=300)
        .map(|id| Entity::unresolved_port_entity(id, EntityKind::Player, 61))
        .collect();
    let mut world =
        EntityManager::from_entities_with_type_metadata_for_test(bodies, metadata(), false);
    world.adopt_body_slots(crate::body_slots::BodySlots::start());
    world.rehandle_body_slots(1);
    let handles: Vec<u32> = (1..=300).map(|id| world.body_handle(id).unwrap()).collect();
    host.sweep_world(&mut world);
    let message = host.game_out.take().unwrap();
    let mut unsent = Vec::new();
    framing::walk_records(&message, 12, KINDS, |kind, data| {
        assert_eq!(kind, 8);
        unsent.push(u32::from_le_bytes(data[..4].try_into().unwrap()));
        4
    });
    assert!(!unsent.is_empty() && unsent.len() < handles.len());
    assert_eq!(unsent, handles[handles.len() - unsent.len()..]);
}

/// A copy takes its owner's four models, not its type row's: an arena's
/// Hives are buildings of that world's style.
#[test]
fn a_peer_copy_takes_its_owners_models() {
    let mut pair = Pair::new();
    let models = [Some(965), Some(967), Some(965), Some(967)];
    pair.host_world.entity_mut(1).unwrap().model_slots = models;
    pair.run_until(|p| peer_crafts(&p.guest_world).len() == 1);
    assert_eq!(peer_crafts(&pair.guest_world)[0].model_slots, models);
    assert_eq!(peer_crafts(&pair.guest_world)[0].model_index, Some(965));
}

/// A peer craft's record carries the owner's throttle (state bit `0x40`), and
/// the bit-31 branch runs its fans from it.
#[test]
fn a_peer_crafts_fans_follow_its_throttle() {
    let mut pair = Pair::new();
    pair.throttle = true;
    pair.run_until(|p| {
        p.guest_world
            .network_peer_fans()
            .iter()
            .any(|(_, _, fan)| fan.upper_start_gain_q16 == 0x1_0000)
    });
    pair.throttle = false;
    pair.run_until(|p| p.guest_world.network_peer_fans()[0].2.upper_start_gain_q16 < 0x1_0000);
}

/// The guest's hit on the host's craft reaches the host as damage from slot
/// 2; the host's death to that hit names the guest, scores the kill and
/// tells the guest.
#[test]
fn damage_goes_to_the_owner_and_a_kill_is_scored_and_announced() {
    let mut pair = Pair::new();
    pair.run_until(|p| {
        peer_crafts(&p.guest_world).len() == 1
            && p.host.scoring.known[2]
            && p.guest.scoring.known[1]
    });
    let target = peer_crafts(&pair.guest_world)[0].id;
    pair.guest.forward_damage(target, 1800, 46);
    let mut damage = None;
    for _ in 0..100 {
        let (host_events, _) = pair.frame();
        damage = host_events.into_iter().find_map(|event| match event {
            NetworkEvent::Damage {
                entity_id,
                amount,
                attacker_type,
                attacker_slot,
            } => Some((entity_id, amount, attacker_type, attacker_slot)),
            _ => None,
        });
        if damage.is_some() {
            break;
        }
    }
    assert_eq!(damage, Some((1, 1800, 46, 2)));
    pair.host.player_damaged(2, true, 0);
    pair.run_until(|p| p.guest.scoring.table[2].kills == 1);
    assert_eq!(pair.guest.scoring.table[1].deaths, 1);
    assert_eq!(pair.guest.scoring.table[2].score, 20);
    pair.run_until(|p| {
        p.guest
            .scoring
            .lines
            .iter()
            .any(|line| line.1 == "Bob fragged Ann")
    });
}

/// Kills past the frag limit name the winner on both machines.
#[test]
fn the_frag_limit_names_the_winner_everywhere() {
    let mut pair = Pair::new();
    pair.run_until(|p| p.host.scoring.known[2] && p.guest.scoring.known[1]);
    for _ in 0..3 {
        pair.host.player_damaged(2, true, 0);
    }
    let mut flashed = false;
    for _ in 0..200 {
        let (_, guest) = pair.frame();
        flashed |= guest.contains(&NetworkEvent::WinnerFlash);
        if flashed {
            break;
        }
    }
    assert!(flashed);
    assert_eq!(pair.host.scoring.winner, 2);
    assert_eq!(pair.guest.scoring.winner, 2);
}

/// A peer's pickup of the host's power-up (`FUN_00425AF0`'s kind 8) asks
/// the host to destroy it (`FUN_00417D90`); once gone on both machines it
/// does not come back.
#[test]
fn a_power_up_a_peer_picks_up_leaves_the_host_too() {
    let mut pair = Pair::new();
    let mut player = Entity::unresolved_port_entity(1, EntityKind::Player, 46);
    player.capability_flags = 5;
    player.position = [10.0, 1.0, 10.0];
    let mut power_up = Entity::unresolved_port_entity(2, EntityKind::Enemy, 61);
    power_up.position = [30.0, 1.0, 30.0];
    power_up.power_up_payload_packed = Some(0x0C + 100 * 0x100);
    pair.host_world = EntityManager::from_entities_with_type_metadata_for_test(
        vec![player, power_up],
        metadata(),
        false,
    );
    let proxy = |world: &EntityManager| {
        world
            .iter_all()
            .find(|entity| entity.is_network_remote() && entity.entity_type == 61)
            .map(|entity| (entity.id, entity.power_up_payload_packed))
    };
    pair.run_until(|p| proxy(&p.guest_world).is_some());
    let (id, payload) = proxy(&pair.guest_world).unwrap();
    assert_eq!(payload, Some(0x0C + 100 * 0x100));

    // The guest's pickup: kind 8 for the proxy, then its own destroy.
    let handle = pair.guest.handle_of(id).unwrap();
    pair.guest.send(GameRecord::Removed(handle));
    pair.guest_world.queue_power_up_destroys(&[id]);
    pair.guest_world.cleanup_pending_power_up_destroys();
    let mut destroyed = None;
    for _ in 0..100 {
        let (host_events, _) = pair.frame();
        destroyed = host_events.into_iter().find_map(|event| match event {
            NetworkEvent::Destroy { entity_id } => Some(entity_id),
            _ => None,
        });
        if destroyed.is_some() {
            break;
        }
    }
    assert_eq!(destroyed, Some(2));
    pair.host_world.queue_power_up_destroys(&[2]);
    pair.host_world.cleanup_pending_power_up_destroys();
    for _ in 0..200 {
        pair.frame();
    }
    assert_eq!(proxy(&pair.guest_world), None);
}

/// A peer carrying one of this machine's bodies asks for it (kind 13,
/// `FUN_00418030`) and drops it (kind 15, `FUN_00418290`): the owner gets
/// its own body and the peer's craft as the parent, and the drop point.
#[test]
fn a_peers_attach_and_drop_name_the_owners_body_and_the_peers_craft() {
    let mut pair = Pair::new();
    pair.run_until(|p| {
        peer_crafts(&p.guest_world).len() == 1 && peer_crafts(&p.host_world).len() == 1
    });
    let host_craft = peer_crafts(&pair.guest_world)[0].id;
    let body = pair.guest.handle_of(host_craft).unwrap();
    let guest_craft = pair.guest.handle_of(1).unwrap();
    let carrier = peer_crafts(&pair.host_world)[0].id;
    pair.guest.send(GameRecord::Attach([guest_craft, body, 1]));
    pair.guest
        .send(GameRecord::Dropped([guest_craft, body, 0x1200_0340]));
    let mut events = Vec::new();
    for _ in 0..100 {
        let (host_events, _) = pair.frame();
        events.extend(host_events.into_iter().filter(|event| {
            matches!(
                event,
                NetworkEvent::PeerAttach { .. } | NetworkEvent::PeerDrop { .. }
            )
        }));
        if events.len() == 2 {
            break;
        }
    }
    assert_eq!(
        events,
        [
            NetworkEvent::PeerAttach {
                entity_id: 1,
                parent: Some(carrier),
                flags: 1,
            },
            NetworkEvent::PeerDrop {
                entity_id: 1,
                parent: Some(carrier),
                x_raw: 0x340,
                z_raw: 0x1200,
            },
        ]
    );
}

/// `FUN_00469520` keeps one of the 64 slots empty.
#[test]
fn the_inbound_ring_holds_63_messages() {
    let mut ring = std::collections::VecDeque::new();
    for message in 0..=64u8 {
        push_inbound(&mut ring, vec![message]);
    }
    assert_eq!((ring.len(), ring.back()), (63, Some(&vec![62])));
}

/// D10: `FUN_00439C90` takes its line's word inside `if (winner == 0)`, so a
/// death after the match is won draws nothing.
#[test]
fn a_death_after_the_win_draws_no_word() {
    let mut pair = Pair::new();
    pair.run_until(|p| p.host.scoring.known[2] && p.guest.scoring.known[1]);
    let lethal = || {
        vec![crate::entity::network_body::PlayerHitReport {
            lethal: true,
            attacker_type: 0,
            attacker_slot: None,
        }]
    };
    let mut draws = 0;
    pair.guest.report_player_hits(lethal(), &mut || {
        draws += 1;
        0
    });
    assert_eq!(draws, 1);
    pair.guest.scoring.winner = 2;
    pair.guest.report_player_hits(lethal(), &mut || {
        draws += 1;
        0
    });
    assert_eq!(draws, 1);
}
