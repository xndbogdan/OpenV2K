//! Level 1 (a fresh New Game's native first world): the Main Base's conversion and the factory's
//! intake in the late walk, against retail's Level 1 lab.

use super::*;
use crate::{
    common_mover::type9_attitude::Type9BodyBasis,
    entity::EntityConstructionResources,
    entity_collision_state::{EntityTypeRuntimeMetadata, RetailStateWord},
    intro2_contacts::Intro2ContactFrame,
    native_actor_capture::pair::{
        resolve_native_captor_active_contacts, CaptureFeedbackPolicy,
        NativeCaptorPairBehaviorResult as Hook, NativeCaptorPairOutcome, NativeCaptorPairStage,
        NativeCaptorPairVisit,
    },
    session::GameSession,
    specialized_actor_task_production::SpecializedActorTaskProductionFrame,
    static_damage::StaticDamageScheduler,
};

struct World {
    session: GameSession,
    entities: EntityManager,
    effects: WorldFx,
    notifications: GameplayNotifications,
    scheduler: SpecializedActorTaskScheduler,
    static_damage: StaticDamageScheduler,
}

impl World {
    /// A fresh New Game's Level 1, its selected peasants run three ticks.
    fn fresh() -> Self {
        let data = v2k_test_support::retail_dir();
        let mut session = GameSession::init(&data).expect("load PRELOAD");
        session.load_auxiliary_ovl(3, 1).unwrap();
        session.load_level_by_id(13, 1).unwrap();
        let metadata: Vec<_> = session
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
                        ..Default::default()
                    })
            })
            .collect();
        let mut effects = WorldFx::new();
        let mut entities = EntityManager::from_authored_world(
            crate::entity::AuthoredWorldConstruction {
                level: session.cache.level_desc().unwrap(),
                logical_world_index: 1,
                type_metadata: &metadata,
                resources: EntityConstructionResources {
                    terrain: session.cache.terrain(),
                    terrain_objects: session.cache.terrain_objects(),
                    model_extent_raw: Some(&|id| {
                        session.cache.global_model(id).map(|model| model.radius)
                    }),
                },
                player_arrival: None,
                retail_tick: 0,
            },
            &mut effects,
        )
        .unwrap();
        // The game builds Level 1 natively, never the captured fixture.
        assert!(entities.is_fresh_new_game_first_world());
        assert!(!entities.has_captured_first_world_construction());
        let mut notifications = GameplayNotifications::new();
        let mut scheduler = SpecializedActorTaskScheduler::new();
        let mut static_damage = StaticDamageScheduler::new();
        assert_eq!(
            scheduler
                .adopt_fresh_level1_type9_selected(&mut entities)
                .unwrap(),
            6
        );
        // main's load order: Level 1's owners, then every native owner.
        scheduler.adopt_fresh_level1_type17_follow_beacons(&entities);
        scheduler.adopt_level_one_factory_arrival(&entities);
        scheduler
            .adopt_fresh_level1_type47_scheduler(&mut entities)
            .unwrap();
        crate::native_type28::tests::adopt_world_into(&mut scheduler, &mut entities);
        for retail_tick in 0..10 {
            scheduler.tick(
                &mut entities,
                SpecializedActorTaskProductionFrame {
                    world: crate::specialized_actor_task_production::SpecializedActorTaskWorld::Cinematic,
                    hive_components: None,
                    notification_phase:
                        crate::gameplay_notifications::GameplayNotificationPhase::Playing,
                    resources: &mut session.cache,
                    world_fx: &mut effects,
                    static_damage: &mut static_damage,
                    elapsed_micros: 20_000,
                    global_elapsed_micros: 20_000,
                    retail_tick,
                    main_base_abort_active: false,
                },
                &mut notifications,
            );
        }
        Self {
            session,
            entities,
            effects,
            notifications,
            scheduler,
            static_damage,
        }
    }

    fn frame(&mut self, retail_tick: u32) -> Intro2ContactFrame<'_> {
        Intro2ContactFrame {
            entities: &mut self.entities,
            resources: &mut self.session.cache,
            world_fx: &mut self.effects,
            static_damage: &mut self.static_damage,
            notifications: &mut self.notifications,
            retail_tick,
            actor_tasks: &mut self.scheduler,
        }
    }

    /// One subject's visit in the late walk.
    fn walk(&mut self, subject: u32, retail_tick: u32) -> NativeCaptorPairOutcome {
        resolve_native_captor_active_contacts(
            &mut self.frame(retail_tick),
            subject,
            CaptureFeedbackPolicy::Gameplay,
        )
    }

    fn base(&self) -> u32 {
        self.entities
            .iter_all()
            .find(|e| e.entity_type == 6 && e.authored_spawn_index == Some(6))
            .unwrap()
            .id
    }

    /// The first Type9 after the Main Base in the live order, so the Base's
    /// visit meets it, as retail's peasant 04AC.
    fn peasant_after_base(&self) -> u32 {
        let base = self.base();
        let order: Vec<_> = self.entities.retail_live_order_ids().collect();
        let place = |id: u32| order.iter().position(|x| *x == id).unwrap();
        self.entities
            .iter_all()
            .filter(|e| e.entity_type == 9 && place(e.id) > place(base))
            .map(|e| e.id)
            .next()
            .unwrap()
    }

    /// Retail's peasant 04AC as 12760 found it: written 300 in front of the
    /// Main Base, still, with its state, heading word and matrix.
    fn place_peasant_at_base(&mut self, peasant: u32) {
        let base = self.base();
        assert_eq!(
            self.entities
                .entity_mut(base)
                .unwrap()
                .physical_body_basis_q31(),
            RetailRuntimeValue::Known(Type9BodyBasis {
                lateral: [1_913_257_984, 0, -974_258_176],
                up: [0, 2_147_352_576, 0],
                forward: [974_258_176, 0, 1_913_257_984],
            })
        );
        let body = self.entities.entity_mut(peasant).unwrap();
        body.collision.state_flags_at_0x08 = RetailStateWord::exact(0x00d0_8825);
        body.set_motion_raw([20480, -768, 15060], [0, 0, 0]);
        body.set_rotation_heading_pitch_roll_raw([10636, 0, 0]);
        body.physical_body_basis_q31 = RetailRuntimeValue::Known(Type9BodyBasis {
            lateral: [498_466_816, 0, -2_088_501_248],
            up: [0, 2_147_352_576, 0],
            forward: [2_088_501_248, 0, 498_466_816],
        });
        assert!(self
            .scheduler
            .observe_written_type9_for_test(&self.entities, peasant));
    }
}

fn visit_with(outcome: &NativeCaptorPairOutcome, candidate: u32) -> &NativeCaptorPairVisit {
    let NativeCaptorPairOutcome::Resolved { visits } = outcome else {
        panic!("{outcome:?}")
    };
    visits
        .iter()
        .find(|visit| visit.candidate_id == candidate)
        .unwrap_or_else(|| panic!("no visit of {candidate}: {outcome:?}"))
}

fn hook(visit: &NativeCaptorPairVisit, owner: u32) -> Hook {
    visit
        .stages
        .iter()
        .find_map(|stage| match stage {
            NativeCaptorPairStage::Behavior {
                owner: hook,
                result,
                ..
            } if *hook == owner => Some(*result),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no hook of {owner}: {visit:?}"))
}

/// Retail's Level 1 lab (New Game, peasant 04AC written 300 in front of the
/// Main Base). At Level 1 tick 10 the Main Base's visit runs 4258A0 (a Type8
/// scientist where the peasant stood), both A900s, then 12760 (normal
/// [0, -3224, 2538], penetration 198) and 14D30's zero. At tick 98, with the
/// scientist at [21032, -768, 14850], the factory's visit runs 425850's A300:
/// 418D30 takes it and queues its destroy, both A900s follow, no response.
#[v2k_test_support::retail_test]
fn level_one_converts_and_delivers_in_the_walk_as_retail() {
    let mut world = World::fresh();
    let base = world.base();
    let factory = world
        .entities
        .iter_all()
        .find(|e| e.entity_type == 66)
        .unwrap()
        .id;
    assert_eq!(
        world.entities.entity_mut(base).unwrap().position_raw(),
        [20480, -768, 15360]
    );
    let peasant = world.peasant_after_base();
    world.place_peasant_at_base(peasant);
    let outcome = world.walk(base, 10);
    let visit = visit_with(&outcome, peasant);
    assert_eq!(visit.contact.normal_q12, [0, -3224, 2538]);
    assert_eq!(visit.contact.penetration_raw, 198);
    let Hook::Converted {
        replacement: Some(scientist),
    } = hook(visit, base)
    else {
        panic!("{visit:?}")
    };
    assert_eq!(
        visit.stages.last(),
        Some(&NativeCaptorPairStage::Physical {
            capped_damage_raw: 0
        }),
        "{visit:?}"
    );
    assert_eq!(
        world.entities.pending_main_base_conversion_destroy_ids(),
        [peasant]
    );
    let body = world.entities.entity_mut(scientist).unwrap();
    assert_eq!(body.entity_type, 8);
    assert_eq!(body.position_raw(), [20480, -768, 15060]);
    assert_eq!(
        body.collision.recent_relation_id_at_0x60,
        RetailRuntimeValue::Known(Some(base))
    );

    // main's next-frame adoption of a new worker.
    assert_eq!(
        world.scheduler.adopt_intro2_type8(&mut world.entities)
            + world.scheduler.adopt_live_type8_go_to_job(&world.entities),
        1
    );
    assert_eq!(
        world
            .entities
            .entity_mut(factory)
            .unwrap()
            .physical_body_basis_q31(),
        RetailRuntimeValue::Known(Type9BodyBasis {
            lateral: [0, 0, -2_147_352_576],
            up: [0, 2_147_352_576, 0],
            forward: [2_147_352_576, 0, 0],
        })
    );
    // The scientist as 12530 found it at tick 98, after its Go-To-Job walk.
    let body = world.entities.entity_mut(scientist).unwrap();
    body.collision.state_flags_at_0x08 = RetailStateWord::exact(0x06c6_8825);
    body.set_motion_raw([21032, -768, 14850], [327, 0, 4]);
    body.set_rotation_heading_pitch_roll_raw([54, 0, 0]);
    body.physical_body_basis_q31 = RetailRuntimeValue::Known(Type9BodyBasis {
        lateral: [10_616_832, 0, -2_147_352_576],
        up: [0, 2_147_352_576, 0],
        forward: [2_147_352_576, 0, 10_616_832],
    });
    let outcome = world.walk(factory, 98);
    let visit = visit_with(&outcome, scientist);
    assert_eq!(hook(visit, factory), Hook::FactoryDeliveryA300, "{visit:?}");
    assert!(
        !visit
            .stages
            .iter()
            .any(|stage| matches!(stage, NativeCaptorPairStage::Physical { .. })),
        "{visit:?}"
    );
    let factory = world.entities.entity_mut(factory).unwrap();
    let RetailRuntimeValue::Known(Some(state)) = factory.base_factory_runtime else {
        panic!("factory runtime");
    };
    assert_eq!(state.production.unwrap().current_scientists_raw, 1);
}

/// A peasant whose behavior the port cannot read stops its pair before the
/// conversion writes anything.
#[v2k_test_support::retail_test]
fn contacting_unknown_behavior_still_stops_before_conversion() {
    let mut world = World::fresh();
    let base = world.base();
    let peasant = world.peasant_after_base();
    world.place_peasant_at_base(peasant);
    world
        .entities
        .entity_mut(peasant)
        .unwrap()
        .current_behavior_context = RetailRuntimeValue::Unresolved;
    let scientists = world
        .entities
        .iter_all()
        .filter(|e| e.entity_type == 8)
        .count();
    let outcome = world.walk(base, 10);
    let visit = visit_with(&outcome, peasant);
    assert!(
        matches!(visit.stages.as_slice(), [NativeCaptorPairStage::Held(_)]),
        "{visit:?}"
    );
    assert!(world
        .entities
        .pending_main_base_conversion_destroy_ids()
        .is_empty());
    assert_eq!(
        world
            .entities
            .iter_all()
            .filter(|e| e.entity_type == 8)
            .count(),
        scientists
    );
}

/// 42EB70's selector, read from Section 13 +0x48: style 0 has no
/// replacement constructor, so 4258A0 stops before its notification or
/// deferred destroy.
#[v2k_test_support::retail_test]
fn unsupported_world_style_rejects_without_falling_back_to_a_first_world_scientist() {
    use crate::main_base_conversion_runtime::MainBaseReplacementPreflightError;
    let mut world = World::fresh();
    let base = world.base();
    let peasant = world.peasant_after_base();
    world.place_peasant_at_base(peasant);
    let entities_before: Vec<_> = world
        .entities
        .iter_all()
        .map(|e| (e.id, e.entity_type, e.position, e.collision.health_raw))
        .collect();
    let effects_before = format!("{:?}", world.effects);
    let notifications_before = format!("{:?}", world.notifications);
    let error = convert_with_world_style(
        &mut world.frame(10),
        base,
        peasant,
        RetailRuntimeValue::Known(0),
    )
    .expect_err("a distinct output constructor must own this path");
    assert_eq!(
        error,
        FirstWorldMainBaseConversionUnresolved::Replacement(
            MainBaseReplacementPreflightError::UnsupportedReplacementType {
                replacement_type: 0
            }
        )
    );
    assert!(world
        .entities
        .pending_main_base_conversion_destroy_ids()
        .is_empty());
    assert_eq!(
        world
            .entities
            .iter_all()
            .map(|e| (e.id, e.entity_type, e.position, e.collision.health_raw))
            .collect::<Vec<_>>(),
        entities_before
    );
    assert_eq!(format!("{:?}", world.effects), effects_before);
    assert_eq!(format!("{:?}", world.notifications), notifications_before);
}

/// Style 6 (the divers' worlds) gives the converted peasant a native Type7
/// four-choice worker instead of a first-world scientist.
#[v2k_test_support::retail_test]
fn explicit_diver_world_style_converts_one_peasant_to_a_native_four_choice_worker() {
    let mut world = World::fresh();
    let base = world.base();
    let peasant = world.peasant_after_base();
    world.place_peasant_at_base(peasant);
    let before_ids: Vec<_> = world.entities.retail_live_order_ids().collect();
    let scientists_before = world
        .entities
        .iter_all()
        .filter(|e| e.entity_type == 8)
        .count();
    assert!(!world.entities.iter_all().any(|e| e.entity_type == 7));
    let replacement = convert_with_world_style(
        &mut world.frame(10),
        base,
        peasant,
        RetailRuntimeValue::Known(6),
    )
    .expect("style6 has its native diver constructor")
    .expect("a converting callback")
    .expect("the diver's spawn");
    let diver = world.entities.entity_mut(replacement).unwrap();
    assert_eq!(diver.entity_type, 7);
    assert_eq!(diver.model_slots, [Some(1249); 4]);
    assert_eq!(diver.capability_flags, 0x1404);
    assert_eq!(diver.authored_spawn_index, None);
    assert!(diver.native_type86_runtime.is_some());
    assert!(diver.intro2_type8_runtime.is_none());
    assert_eq!(diver.attached_to, None);
    assert_eq!(
        diver.collision.recent_relation_id_at_0x60,
        RetailRuntimeValue::Known(Some(base))
    );
    assert_eq!(
        world
            .entities
            .iter_all()
            .filter(|e| e.entity_type == 8)
            .count(),
        scientists_before
    );
    assert_eq!(
        world
            .entities
            .retail_live_order_ids()
            .filter(|id| !before_ids.contains(id))
            .collect::<Vec<_>>(),
        [replacement]
    );
    assert_eq!(
        world.entities.pending_main_base_conversion_destroy_ids(),
        [peasant]
    );
    assert_ne!(world.notifications.save_tail_seen_mask() & (1 << 1), 0);
    assert!(
        world
            .entities
            .pending_fresh_level1_type9_resource_text_receipts()
            .is_empty(),
        "any BA40 receipt must be drained by the conversion host"
    );
    // Adoption authenticates the actual allocation and consumes the
    // constructor graph once.
    assert_eq!(world.scheduler.adopt_native_type86(&mut world.entities), 1);
    assert_eq!(world.scheduler.adopt_native_type86(&mut world.entities), 0);
    assert_eq!(
        world
            .entities
            .cleanup_pending_main_base_conversion_destroys(),
        [peasant]
    );
}

/// A peasant whose native receipt is gone is not the allocation its owner
/// holds: the conversion stops before any write, without a fixture fallback.
#[v2k_test_support::retail_test]
fn missing_native_receipt_stops_before_any_write() {
    let mut world = World::fresh();
    let base = world.base();
    let peasant = world.peasant_after_base();
    world.place_peasant_at_base(peasant);
    let receipt = world
        .entities
        .entity_mut(peasant)
        .unwrap()
        .ordinary_type9_native_receipt
        .take();
    assert!(receipt.is_some());
    let collision = world
        .entities
        .entity_mut(peasant)
        .unwrap()
        .collision
        .clone();
    let order: Vec<_> = world.entities.retail_live_order_ids().collect();
    let notifications_before = format!("{:?}", world.notifications);
    assert_eq!(
        convert_in_pair_walk(&mut world.frame(10), base, peasant),
        Err(
            FirstWorldMainBaseConversionUnresolved::SourceAllocationUnavailable {
                entity_id: peasant
            }
        )
    );
    assert_eq!(
        world.entities.entity_mut(peasant).unwrap().collision,
        collision
    );
    assert_eq!(
        world.entities.retail_live_order_ids().collect::<Vec<_>>(),
        order
    );
    assert!(world
        .entities
        .pending_main_base_conversion_destroy_ids()
        .is_empty());
    assert_eq!(format!("{:?}", world.notifications), notifications_before);
}

/// 4258DD: a peer's body (state bit 0x80000000) takes nothing. The hook
/// returns null before any write, and the pair's response goes on.
#[v2k_test_support::retail_test]
fn a_peer_body_is_not_converted() {
    let mut world = World::fresh();
    let base = world.base();
    let peasant = world.peasant_after_base();
    world.place_peasant_at_base(peasant);
    world
        .entities
        .entity_mut(peasant)
        .unwrap()
        .collision
        .state_flags_at_0x08
        .overwrite(REMOTE_OWNED_STATE_BIT, REMOTE_OWNED_STATE_BIT);
    assert!(world
        .scheduler
        .observe_written_type9_for_test(&world.entities, peasant));
    let count = world.entities.iter_all().count();
    let notifications_before = format!("{:?}", world.notifications);
    let outcome = world.walk(base, 10);
    let visit = visit_with(&outcome, peasant);
    assert_eq!(hook(visit, base), Hook::Null, "{visit:?}");
    assert_eq!(world.entities.iter_all().count(), count);
    assert!(world
        .entities
        .pending_main_base_conversion_destroy_ids()
        .is_empty());
    assert_eq!(format!("{:?}", world.notifications), notifications_before);
}
