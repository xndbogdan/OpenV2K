//! `FUN_004258A0`, the Main Base's pair hook, as the pair walk calls it.
//!
//! The walk (`native_actor_capture::pair`) finds the contact and runs the
//! components and response; this module runs the callback's own writes. The
//! native source authenticates Type9/78/86/95/123 and its completed task
//! owner. Worker outputs 8/79/90/91/116 retain their own initializer and
//! metadata; other profiles fail before event 1 until their exact output owner
//! is implemented.

use crate::entity::{Entity, EntityManager, MainBaseConversionDestroyQueueOutcome};
use crate::entity_collision_state::{RetailRuntimeValue, REMOTE_OWNED_STATE_BIT};
use crate::entity_pair_callbacks::{
    PairCallbackEntitySnapshot, MAIN_BASE_CONVERSION_RESOURCE_EVENT_ID,
};
use crate::gameplay_notifications::GameplayNotifications;
use crate::intro2_radial::Intro2RadialTaskCustody;
use crate::main_base_conversion::{
    MainBaseConversionHost, MainBaseConversionRequest, MainBaseReplacementSpawn,
};
use crate::main_base_conversion_runtime::{
    apply_prepared_first_world_main_base_replacement, prepare_first_world_main_base_replacement,
    MainBaseReplacementPreflightError, PreparedFirstWorldMainBaseReplacement,
};
use crate::main_base_person_contact::native_person_allocation_authenticates;
use crate::native_type86::NativePersonProfile;
use crate::specialized_actor_task_production::SpecializedActorTaskScheduler;
use crate::world_fx::WorldFx;
use v2k_formats::terrain::TerrainGrid;

const CALLBACK_DYING_STATE_BIT: u32 = 0x0000_4000;

#[cfg(test)]
mod level_one_walk_tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirstWorldMainBaseConversionUnresolved {
    CandidateRuntimeUnavailable {
        entity_id: u32,
    },
    UnsupportedSourceFamily {
        entity_id: u32,
        entity_type: u32,
    },
    SourceTaskCustodyUnavailable {
        entity_id: u32,
    },
    SourceAllocationUnavailable {
        entity_id: u32,
    },
    CallbackStateUnavailable {
        entity_id: u32,
    },
    Replacement(MainBaseReplacementPreflightError),
    /// The callback's own plan stopped in the pair walk.
    Callback(String),
}

/// `FUN_004258A0` in the pair walk: the Main Base `main_base_id` touching the
/// 0x800 body `person`, in whichever order the walk visits them. `Ok(None)`
/// when it converts nothing (a peer's body); otherwise the replacement,
/// `None` when its spawn failed. The walk runs the components and response.
pub(crate) fn convert_in_pair_walk(
    frame: &mut crate::intro2_contacts::Intro2ContactFrame<'_>,
    main_base_id: u32,
    person: u32,
) -> Result<Option<Option<u32>>, FirstWorldMainBaseConversionUnresolved> {
    // 42EB70 reads the current world's Section-13 +0x48 selector.
    let world_style = frame
        .resources
        .level_desc()
        .map_or(RetailRuntimeValue::Unresolved, |level| {
            RetailRuntimeValue::Known(level.world_style)
        });
    convert_with_world_style(frame, main_base_id, person, world_style)
}

fn convert_with_world_style(
    frame: &mut crate::intro2_contacts::Intro2ContactFrame<'_>,
    main_base_id: u32,
    person: u32,
    world_style: RetailRuntimeValue<u32>,
) -> Result<Option<Option<u32>>, FirstWorldMainBaseConversionUnresolved> {
    let candidate = frame
        .entities
        .iter_all()
        .find(|entity| entity.id == person)
        .ok_or(
            FirstWorldMainBaseConversionUnresolved::CandidateRuntimeUnavailable {
                entity_id: person,
            },
        )?;
    // 4258DD returns null before any write for a peer's body.
    match candidate
        .collision
        .state_flags_at_0x08
        .masked(REMOTE_OWNED_STATE_BIT)
    {
        RetailRuntimeValue::Known(0) => {}
        RetailRuntimeValue::Known(_) => return Ok(None),
        RetailRuntimeValue::Unresolved => {
            return Err(
                FirstWorldMainBaseConversionUnresolved::CallbackStateUnavailable {
                    entity_id: person,
                },
            )
        }
    }
    if !native_person_allocation_authenticates(frame.entities, person) {
        return Err(
            if matches!(candidate.entity_type, 9 | 123)
                || NativePersonProfile::from_entity_type(candidate.entity_type).is_some()
            {
                FirstWorldMainBaseConversionUnresolved::SourceAllocationUnavailable {
                    entity_id: person,
                }
            } else {
                FirstWorldMainBaseConversionUnresolved::UnsupportedSourceFamily {
                    entity_id: person,
                    entity_type: candidate.entity_type,
                }
            },
        );
    }
    if !frame
        .actor_tasks
        .main_base_person_completed_owner(frame.entities, person)
    {
        return Err(
            FirstWorldMainBaseConversionUnresolved::SourceTaskCustodyUnavailable {
                entity_id: person,
            },
        );
    }
    let mut host = FirstWorldMainBaseConversionHost {
        entities: frame.entities,
        actor_tasks: frame.actor_tasks,
        terrain: frame.resources.terrain(),
        world_fx: frame.world_fx,
        notifications: frame.notifications,
        retail_tick: frame.retail_tick,
    };
    let outcomes = crate::main_base_conversion::run_conversion_callback(
        &mut host,
        MainBaseConversionRequest {
            main_base_entity_id: main_base_id,
            world_style,
        },
        person,
    )
    .map_err(|error| match error {
        crate::main_base_conversion::MainBaseConversionUnresolved::Host { source, .. } => source,
        other => FirstWorldMainBaseConversionUnresolved::Callback(format!("{other:?}")),
    })?;
    Ok(outcomes.map(|outcomes| {
        outcomes.into_iter().find_map(|outcome| match outcome {
            crate::main_base_conversion::MainBaseConversionActionOutcome::ReplacementSpawned {
                replacement_entity_id,
            } => Some(replacement_entity_id),
            _ => None,
        })
    }))
}

struct FirstWorldMainBaseConversionHost<'a> {
    entities: &'a mut EntityManager,
    actor_tasks: &'a mut SpecializedActorTaskScheduler,
    terrain: Option<&'a TerrainGrid>,
    world_fx: &'a mut WorldFx,
    notifications: &'a mut GameplayNotifications,
    retail_tick: u32,
}

impl FirstWorldMainBaseConversionHost<'_> {
    fn entity(&self, id: u32) -> Option<&Entity> {
        self.entities.iter_all().find(|entity| entity.id == id)
    }
}

impl MainBaseConversionHost for FirstWorldMainBaseConversionHost<'_> {
    type ReplacementPlan = PreparedFirstWorldMainBaseReplacement;
    type Unresolved = FirstWorldMainBaseConversionUnresolved;

    fn target_snapshot(
        &self,
        candidate_id: u32,
    ) -> Result<PairCallbackEntitySnapshot, Self::Unresolved> {
        let candidate = self.entity(candidate_id).ok_or(
            FirstWorldMainBaseConversionUnresolved::CandidateRuntimeUnavailable {
                entity_id: candidate_id,
            },
        )?;
        let mask = CALLBACK_DYING_STATE_BIT | REMOTE_OWNED_STATE_BIT;
        let state_flags_raw = match candidate.collision.state_flags_at_0x08.masked(mask) {
            RetailRuntimeValue::Known(flags) => flags,
            RetailRuntimeValue::Unresolved => {
                return Err(
                    FirstWorldMainBaseConversionUnresolved::CallbackStateUnavailable {
                        entity_id: candidate_id,
                    },
                )
            }
        };
        Ok(PairCallbackEntitySnapshot {
            id: candidate.id,
            position_raw: candidate.position_raw(),
            state_flags_raw,
            capability_flags_raw: candidate.capability_flags,
        })
    }

    fn plan_main_base_replacement(
        &self,
        request: MainBaseReplacementSpawn,
    ) -> Result<Self::ReplacementPlan, Self::Unresolved> {
        prepare_first_world_main_base_replacement(
            self.entities,
            self.terrain,
            request,
            self.retail_tick,
        )
        .map_err(FirstWorldMainBaseConversionUnresolved::Replacement)
    }

    fn queue_resource_notification(&mut self, event_id: u8) {
        debug_assert_eq!(event_id, MAIN_BASE_CONVERSION_RESOURCE_EVENT_ID);
        self.notifications
            .queue_main_base_conversion(self.retail_tick as i32);
    }

    fn queue_deferred_destroy(&mut self, entity_id: u32) {
        if native_person_allocation_authenticates(self.entities, entity_id) {
            // Preflight proved completed custody. Consume Type9's retained
            // observation before 410B70 changes the source's state words.
            assert!(self
                .actor_tasks
                .prepare_native_actor_mutation(self.entities, entity_id));
        }
        assert_eq!(
            self.entities.queue_main_base_conversion_destroy(entity_id),
            MainBaseConversionDestroyQueueOutcome::Queued {
                source_id: entity_id
            },
            "preflighted source must accept the deferred destroy exactly once"
        );
    }

    fn spawn_main_base_replacement(&mut self, plan: Self::ReplacementPlan) -> Option<u32> {
        let spawned = apply_prepared_first_world_main_base_replacement(
            self.entities,
            self.terrain,
            self.world_fx,
            plan,
        );
        self.notifications
            .drain_attract_attention_receipts(self.entities, self.retail_tick as i32)
            .expect("native constructor receipts contain the audited BA40 event");
        Some(spawned.replacement_id)
    }
}
