//! `FUN_004258A0`'s own writes, the Main Base's pair hook in `FUN_00411AD0`.
//!
//! The accepted `20260727-235038-base-conversion-pair-tail.txt` trace proves
//! that notification and deferred destruction survive a failed spawn. The
//! callback closes the replacement's prerequisites before its first action, so
//! unknown live state stops before any write. The pair walk owns the contact,
//! the components and the physical response.

use crate::entity_collision_state::RetailRuntimeValue;
use crate::entity_pair_callbacks::{
    plan_main_base_conversion, EntityPairCallbackAction, EntityPairCallbackUnresolved,
    MainBaseConversionInput, PairCallbackEntitySnapshot, MAIN_BASE_CONVERSION_RESOURCE_EVENT_ID,
};

/// Runtime inputs sampled independently of the changing intrusive list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainBaseConversionRequest {
    pub main_base_entity_id: u32,
    /// Current Section-13 world-style field `+0x48`. This selects the replacement type;
    /// it is not an RNG result.
    pub world_style: RetailRuntimeValue<u32>,
}

/// Dependent tail operation represented by
/// [`EntityPairCallbackAction::SpawnMainBaseReplacement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainBaseReplacementSpawn {
    /// Source entity which the preceding callback action queued for deferred
    /// destruction. The dependent replacement transaction must validate this
    /// exact source before publishing the append.
    pub source_entity_id: u32,
    pub main_base_entity_id: u32,
    pub replacement_type: u32,
    pub position_raw: [i16; 3],
}

/// Phase whose live prerequisites could not be closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseConversionPhase {
    TargetSnapshot,
    ReplacementPreflight,
}

/// Explicit cutover boundary for one sequential visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainBaseConversionUnresolved<HostError> {
    Host {
        candidate_id: u32,
        phase: MainBaseConversionPhase,
        source: HostError,
    },
    Callback {
        candidate_id: u32,
        source: EntityPairCallbackUnresolved,
    },
    /// A future callback-plan change must be integrated deliberately rather
    /// than being silently ignored by this bounded executor.
    CallbackJournal { candidate_id: u32 },
}

/// Observable result of applying one callback action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainBaseConversionActionOutcome {
    Applied,
    ReplacementSpawned {
        replacement_entity_id: u32,
    },
    /// Retail spawn failure is not an error. Prior notification/destroy
    /// actions stay committed and the pair's components and response still run.
    ReplacementSpawnFailed,
}

/// The world the callback writes to.
pub trait MainBaseConversionHost {
    type ReplacementPlan;
    type Unresolved;

    fn target_snapshot(
        &self,
        candidate_id: u32,
    ) -> Result<PairCallbackEntitySnapshot, Self::Unresolved>;

    /// Close every non-allocation prerequisite of the dependent replacement
    /// before notification or deferred destruction can become visible. The
    /// returned plan may retain immutable world decisions, but must not consume
    /// initializer/shared RNG.
    fn plan_main_base_replacement(
        &self,
        request: MainBaseReplacementSpawn,
    ) -> Result<Self::ReplacementPlan, Self::Unresolved>;

    fn queue_resource_notification(&mut self, event_id: u8);
    fn queue_deferred_destroy(&mut self, entity_id: u32);

    /// Attempt one dependent allocation transaction. On success the host must
    /// tail-append it, set replacement `+0x60` to the Main Base, and emit
    /// operation `0x33` from the replacement. On failure it must do none of
    /// those dependent steps and return `None`. Initializer/shared RNG belongs
    /// inside this apply phase, never preflight.
    fn spawn_main_base_replacement(&mut self, plan: Self::ReplacementPlan) -> Option<u32>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PlannedMainBaseConversionAction<ReplacementPlan> {
    QueueResourceNotification { event_id: u8 },
    QueueDeferredDestroy { entity_id: u32 },
    SpawnMainBaseReplacement(ReplacementPlan),
}

/// Plan `FUN_004258A0`'s actions for one touching body, closing the
/// replacement's prerequisites before any of them is applied.
fn plan_callback_actions<H: MainBaseConversionHost>(
    host: &H,
    request: MainBaseConversionRequest,
    candidate_id: u32,
) -> Result<
    Vec<PlannedMainBaseConversionAction<H::ReplacementPlan>>,
    MainBaseConversionUnresolved<H::Unresolved>,
> {
    let target = host.target_snapshot(candidate_id).map_err(|source| {
        MainBaseConversionUnresolved::Host {
            candidate_id,
            phase: MainBaseConversionPhase::TargetSnapshot,
            source,
        }
    })?;
    let callback = plan_main_base_conversion(MainBaseConversionInput {
        main_base_entity_id: request.main_base_entity_id,
        target: RetailRuntimeValue::Known(Some(target)),
        world_style: request.world_style,
    })
    .map_err(|source| MainBaseConversionUnresolved::Callback {
        candidate_id,
        source,
    })?;
    validate_bounded_journal(request.main_base_entity_id, candidate_id, &callback.actions)
        .map_err(|()| MainBaseConversionUnresolved::CallbackJournal { candidate_id })?;
    let mut planned_actions = Vec::with_capacity(callback.actions.len());
    for action in callback.actions {
        let planned = match action {
            EntityPairCallbackAction::QueueResourceNotification { event_id } => {
                PlannedMainBaseConversionAction::QueueResourceNotification { event_id }
            }
            EntityPairCallbackAction::QueueDeferredDestroy { entity_id } => {
                PlannedMainBaseConversionAction::QueueDeferredDestroy { entity_id }
            }
            EntityPairCallbackAction::SpawnMainBaseReplacement {
                main_base_entity_id,
                replacement_type,
                position_raw,
            } => {
                let replacement = host
                    .plan_main_base_replacement(MainBaseReplacementSpawn {
                        source_entity_id: candidate_id,
                        main_base_entity_id,
                        replacement_type,
                        position_raw,
                    })
                    .map_err(|source| MainBaseConversionUnresolved::Host {
                        candidate_id,
                        phase: MainBaseConversionPhase::ReplacementPreflight,
                        source,
                    })?;
                PlannedMainBaseConversionAction::SpawnMainBaseReplacement(replacement)
            }
            _ => unreachable!("bounded Main Base journal was validated above"),
        };
        planned_actions.push(planned);
    }
    Ok(planned_actions)
}

/// `FUN_004258A0`'s own writes for one body touching the Main Base, in the
/// pair walk, which runs the contact's components and response itself.
/// Returns `None` when the callback converts nothing (a peer's body).
pub(crate) fn run_conversion_callback<H: MainBaseConversionHost>(
    host: &mut H,
    request: MainBaseConversionRequest,
    candidate_id: u32,
) -> Result<Option<Vec<MainBaseConversionActionOutcome>>, MainBaseConversionUnresolved<H::Unresolved>>
{
    let actions = plan_callback_actions(host, request, candidate_id)?;
    Ok((!actions.is_empty()).then(|| {
        actions
            .into_iter()
            .map(|action| apply_action(host, candidate_id, action))
            .collect()
    }))
}

fn validate_bounded_journal(
    main_base_entity_id: u32,
    candidate_id: u32,
    actions: &[EntityPairCallbackAction],
) -> Result<(), ()> {
    match actions {
        [] => Ok(()),
        [EntityPairCallbackAction::QueueResourceNotification {
            event_id: MAIN_BASE_CONVERSION_RESOURCE_EVENT_ID,
        }, EntityPairCallbackAction::QueueDeferredDestroy { entity_id }, EntityPairCallbackAction::SpawnMainBaseReplacement {
            main_base_entity_id: action_main_base_id,
            ..
        }] if *entity_id == candidate_id && *action_main_base_id == main_base_entity_id => Ok(()),
        _ => Err(()),
    }
}

fn apply_action<H: MainBaseConversionHost>(
    host: &mut H,
    _candidate_id: u32,
    action: PlannedMainBaseConversionAction<H::ReplacementPlan>,
) -> MainBaseConversionActionOutcome {
    match action {
        PlannedMainBaseConversionAction::QueueResourceNotification { event_id } => {
            host.queue_resource_notification(event_id);
            MainBaseConversionActionOutcome::Applied
        }
        PlannedMainBaseConversionAction::QueueDeferredDestroy { entity_id } => {
            host.queue_deferred_destroy(entity_id);
            MainBaseConversionActionOutcome::Applied
        }
        PlannedMainBaseConversionAction::SpawnMainBaseReplacement(plan) => {
            match host.spawn_main_base_replacement(plan) {
                Some(replacement_entity_id) => {
                    MainBaseConversionActionOutcome::ReplacementSpawned {
                        replacement_entity_id,
                    }
                }
                None => MainBaseConversionActionOutcome::ReplacementSpawnFailed,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN_BASE_ID: u32 = 0x04B5_0001;
    const PEASANT_ID: u32 = 0x04C2_0001;
    const REPLACEMENT_ID: u32 = 0x0497_0001;
    const PEASANT_POSITION_RAW: [i16; 3] = [0x50BA, -0x02FE, 0x39EC];

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum HostEvent {
        Resource(u8),
        DeferredDestroy(u32),
        Spawn(MainBaseReplacementSpawn),
    }

    struct Host {
        capability_flags_raw: u32,
        replacement_fails: bool,
        spawn_succeeds: bool,
        events: Vec<HostEvent>,
    }

    impl Host {
        fn new() -> Self {
            Self {
                capability_flags_raw: 0x0800,
                replacement_fails: false,
                spawn_succeeds: true,
                events: Vec::new(),
            }
        }
    }

    impl MainBaseConversionHost for Host {
        type ReplacementPlan = MainBaseReplacementSpawn;
        type Unresolved = ();

        fn target_snapshot(&self, candidate_id: u32) -> Result<PairCallbackEntitySnapshot, ()> {
            Ok(PairCallbackEntitySnapshot {
                id: candidate_id,
                position_raw: PEASANT_POSITION_RAW,
                state_flags_raw: 0x06C6_8825,
                capability_flags_raw: self.capability_flags_raw,
            })
        }

        fn plan_main_base_replacement(
            &self,
            request: MainBaseReplacementSpawn,
        ) -> Result<MainBaseReplacementSpawn, ()> {
            if self.replacement_fails {
                Err(())
            } else {
                Ok(request)
            }
        }

        fn queue_resource_notification(&mut self, event_id: u8) {
            self.events.push(HostEvent::Resource(event_id));
        }

        fn queue_deferred_destroy(&mut self, entity_id: u32) {
            self.events.push(HostEvent::DeferredDestroy(entity_id));
        }

        fn spawn_main_base_replacement(
            &mut self,
            request: MainBaseReplacementSpawn,
        ) -> Option<u32> {
            self.events.push(HostEvent::Spawn(request));
            self.spawn_succeeds.then_some(REPLACEMENT_ID)
        }
    }

    fn convert(
        host: &mut Host,
        world_style: RetailRuntimeValue<u32>,
    ) -> MainBaseConversionCallbackResult {
        run_conversion_callback(
            host,
            MainBaseConversionRequest {
                main_base_entity_id: MAIN_BASE_ID,
                world_style,
            },
            PEASANT_ID,
        )
    }

    type MainBaseConversionCallbackResult =
        Result<Option<Vec<MainBaseConversionActionOutcome>>, MainBaseConversionUnresolved<()>>;

    const EVENTS: [HostEvent; 3] = [
        HostEvent::Resource(MAIN_BASE_CONVERSION_RESOURCE_EVENT_ID),
        HostEvent::DeferredDestroy(PEASANT_ID),
        HostEvent::Spawn(MainBaseReplacementSpawn {
            source_entity_id: PEASANT_ID,
            main_base_entity_id: MAIN_BASE_ID,
            replacement_type: 8,
            position_raw: PEASANT_POSITION_RAW,
        }),
    ];

    #[test]
    fn conversion_notifies_destroys_then_spawns_where_the_peasant_stood() {
        let mut host = Host::new();
        assert_eq!(
            convert(&mut host, RetailRuntimeValue::Known(1)),
            Ok(Some(vec![
                MainBaseConversionActionOutcome::Applied,
                MainBaseConversionActionOutcome::Applied,
                MainBaseConversionActionOutcome::ReplacementSpawned {
                    replacement_entity_id: REPLACEMENT_ID,
                },
            ]))
        );
        assert_eq!(host.events, EVENTS);
    }

    #[test]
    fn spawn_failure_keeps_the_notification_and_destroy() {
        let mut host = Host::new();
        host.spawn_succeeds = false;
        let outcomes = convert(&mut host, RetailRuntimeValue::Known(1))
            .unwrap()
            .unwrap();
        assert_eq!(
            outcomes[2],
            MainBaseConversionActionOutcome::ReplacementSpawnFailed
        );
        assert_eq!(host.events, EVENTS);
    }

    #[test]
    fn unresolved_world_style_or_replacement_stops_before_any_write() {
        let mut host = Host::new();
        assert_eq!(
            convert(&mut host, RetailRuntimeValue::Unresolved),
            Err(MainBaseConversionUnresolved::Callback {
                candidate_id: PEASANT_ID,
                source: EntityPairCallbackUnresolved::MainBaseWorldStyle,
            })
        );
        host.replacement_fails = true;
        assert_eq!(
            convert(&mut host, RetailRuntimeValue::Known(1)),
            Err(MainBaseConversionUnresolved::Host {
                candidate_id: PEASANT_ID,
                phase: MainBaseConversionPhase::ReplacementPreflight,
                source: (),
            })
        );
        assert!(host.events.is_empty());
    }

    #[test]
    fn a_body_without_the_target_capability_converts_nothing() {
        let mut host = Host::new();
        host.capability_flags_raw = 0;
        assert_eq!(convert(&mut host, RetailRuntimeValue::Known(1)), Ok(None));
        assert!(host.events.is_empty());
    }
}
