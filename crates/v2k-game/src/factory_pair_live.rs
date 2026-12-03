//! Factory-as-subject pair walker for Working Factory intake.
//!
//! Retail `FUN_00411A80` visits the factory after the actor-task pass. The
//! caller selects one actual type-66 allocation, then this adapter classifies
//! workers walking to a job or wandering. Retail's 425850 never reads the
//! task or its target: any capability-0x400 body that touches is delivered.
//! Contact uses the shared oriented Section-8 probe with the factory as the
//! moving (query) model, as in retail. Arrival is never inferred
//! from distance. Applying the delivery journal and the remaining `0xA300`
//! pair visit stays with the scheduler owner.

use crate::active_pair::{ActivePairContact, ActivePairUnresolved};
use crate::entity::{Entity, EntityManager};
use crate::entity_behavior::PairContactCallbackPolicy;
use crate::entity_collision_state::{RetailRuntimeValue, DYING_STATE_BIT, REMOTE_OWNED_STATE_BIT};
use crate::player_active_contact::classify_oriented_active_pair_contact;
use v2k_formats::models::CollisionModelPool;

const SCIENTIST_FACTORY_CAPABILITY_BIT: u32 = 0x400;
const FACTORY_CALLBACK_STATE_MASK: u32 = DYING_STATE_BIT | REMOTE_OWNED_STATE_BIT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactoryPairUnresolved {
    FactoryBehaviorUnavailable { factory_id: u32 },
    FactoryBehaviorMismatch { factory_id: u32 },
    FactoryOwner(crate::factory_activation_live::FactoryActivationLiveError),
    ActivePair(ActivePairUnresolved),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactoryPairRequest {
    pub factory_id: u32,
    pub retail_tick: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactoryPairContact {
    pub scientist_id: u32,
    pub contact: ActivePairContact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryPairPass {
    pub factory_id: u32,
    pub contacts: Vec<FactoryPairContact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactoryPairPassResult {
    FactoryAbsent,
    Resolved(FactoryPairPass),
}

/// Classify factory/scientist contacts. Does not apply delivery or infer range.
pub fn resolve_factory_pair_arrivals<P: CollisionModelPool + ?Sized>(
    entities: &EntityManager,
    model_pool: &P,
    request: FactoryPairRequest,
) -> Result<FactoryPairPassResult, FactoryPairUnresolved> {
    let FactoryPairRequest {
        factory_id,
        retail_tick,
    } = request;
    let Some(factory) = entities
        .iter_all()
        .find(|entity| entity.id == factory_id && entity.active)
    else {
        return Ok(FactoryPairPassResult::FactoryAbsent);
    };
    {
        match factory.current_behavior_context {
            RetailRuntimeValue::Known(Some(context))
                if context.active_style().pair_contact_callback_policy()
                    == PairContactCallbackPolicy::LifterDelivery => {}
            // A wreck's class0 style (`0x4C7468`, installed by `FUN_00419B50`'s
            // finish) has no pair callback: `FUN_0040D8D0` returns 0 and
            // nothing is delivered.
            RetailRuntimeValue::Known(Some(context))
                if context.active_style().pair_contact_callback_policy()
                    == PairContactCallbackPolicy::None =>
            {
                return Ok(FactoryPairPassResult::Resolved(FactoryPairPass {
                    factory_id,
                    contacts: Vec::new(),
                }));
            }
            RetailRuntimeValue::Known(_) => {
                return Err(FactoryPairUnresolved::FactoryBehaviorMismatch { factory_id })
            }
            RetailRuntimeValue::Unresolved => {
                return Err(FactoryPairUnresolved::FactoryBehaviorUnavailable { factory_id })
            }
        }
    }
    crate::factory_activation_live::validate_factory_delivery_owner(entities, factory_id)
        .map_err(FactoryPairUnresolved::FactoryOwner)?;

    // 11AD0 samples the subject's model and state once, at pass entry.
    let factory_entry =
        crate::player_active_contact::active_pair_body_from_entity(factory, model_pool);
    let candidate_ids = entities
        .retail_live_order_ids()
        .filter(|id| *id != factory_id)
        .collect::<Vec<_>>();
    let mut contacts = Vec::new();
    for candidate_id in candidate_ids {
        let eligible = {
            let Some(candidate) = entities.iter_all().find(|entity| entity.id == candidate_id)
            else {
                continue;
            };
            scientist_is_factory_arrival_candidate(entities, candidate)
        };
        if !eligible {
            continue;
        }
        let factory = entities
            .iter_all()
            .find(|entity| entity.id == factory_id)
            .expect("factory remains live during the pair walk");
        let candidate = entities
            .iter_all()
            .find(|entity| entity.id == candidate_id)
            .expect("candidate was just observed");
        // Retail's walk visits the factory as subject: its lifter program's
        // `0x8F` box queries the scientist through the box table.
        match classify_oriented_active_pair_contact(
            crate::player_active_contact::OrientedActivePairContactRequest {
                subject: factory,
                candidate,
                subject_entry: &factory_entry,
                retail_tick,
            },
            model_pool,
        ) {
            Ok(Some(contact)) => contacts.push(FactoryPairContact {
                scientist_id: candidate_id,
                contact,
            }),
            Ok(None) => {}
            Err(source) => return Err(FactoryPairUnresolved::ActivePair(source)),
        }
    }
    Ok(FactoryPairPassResult::Resolved(FactoryPairPass {
        factory_id,
        contacts,
    }))
}

pub(crate) fn scientist_is_factory_arrival_candidate(
    entities: &EntityManager,
    scientist: &Entity,
) -> bool {
    if entities
        .pending_factory_scientist_destroy_ids()
        .contains(&scientist.id)
    {
        return false;
    }
    if !scientist.active || scientist.capability_flags & SCIENTIST_FACTORY_CAPABILITY_BIT == 0 {
        return false;
    }
    // shortcut: a Type7 fleeing or approaching the craft is still skipped;
    // the component suffix only knows these two tasks' private state.
    if crate::factory_pair_suffix::worker_private_state(scientist, scientist.id).is_err() {
        return false;
    }
    match scientist
        .collision
        .state_flags_at_0x08
        .masked(FACTORY_CALLBACK_STATE_MASK)
    {
        RetailRuntimeValue::Known(0)
            if scientist.collision.state_flags_at_0x08.known_value_bits() != 0 =>
        {
            true
        }
        _ => false,
    }
}
