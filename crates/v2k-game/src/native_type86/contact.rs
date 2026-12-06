//! Late `11AD0 -> 12CF0` static contact for the Type7 worker and the
//! Type78/86/95 people, through the workers' resolver: the same `27E20`
//! no-op, `A8B0` hooks and `D920 -> 11760`, with this family's receipt,
//! custody and standard death.

use super::{
    impact::run_native_type86_standard_death, native_type86_manager_allocation_authenticates,
    validate_four_choice_metadata, NativeFourChoiceProfile, Type86Block, Type86Owner,
};
use crate::{
    entity::{Entity, EntityManager},
    entity_collision_state::EntityTypeRuntimeMetadata,
    intro2_contacts::Intro2ContactFrame,
    intro2_type8::contact::{
        resolve_family_static_contact, StaticContactFamily, StaticContactOutcome,
    },
    live_actor_checked_damage::LiveActorDeathResult,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    world_fx::WorldFx,
};

pub type Type86StaticContactOutcome = StaticContactOutcome<Type86Block, Type86Owner>;

pub(crate) struct NativePeople;

impl StaticContactFamily for NativePeople {
    type Block = Type86Block;
    type Owner = Type86Owner;
    const ALLOCATION: &'static str = "native person allocation";
    fn admits(entity: &Entity) -> bool {
        NativeFourChoiceProfile::from_entity_type(entity.entity_type).is_some()
            && entity.native_type86_runtime.is_some()
    }
    fn allocation_authenticates(manager: &EntityManager, id: u32) -> bool {
        native_type86_manager_allocation_authenticates(manager, id)
    }
    fn validate_metadata(
        entity_type: u32,
        metadata: &EntityTypeRuntimeMetadata,
    ) -> Result<(), Self::Block> {
        validate_four_choice_metadata(entity_type, metadata)
    }
    fn begin_custody(
        tasks: &mut SpecializedActorTaskScheduler,
        manager: &EntityManager,
        id: u32,
    ) -> bool {
        tasks.begin_native_type86_external_mutation(manager, id)
    }
    fn park(tasks: &mut SpecializedActorTaskScheduler, id: u32) {
        tasks.park_native_type86_external_prefix(id)
    }
    fn register(tasks: &mut SpecializedActorTaskScheduler, owner: Self::Owner) {
        tasks.register_native_type86(owner)
    }
    fn standard_death(
        manager: &mut EntityManager,
        id: u32,
        fx: &mut WorldFx,
    ) -> Result<LiveActorDeathResult<Self::Owner>, Self::Block> {
        run_native_type86_standard_death(manager, id, fx)
    }
}

/// One person's static prefix. A block stops this subject's pair walk; a
/// failure after a committed write parks the person's owner.
pub fn resolve_type86_family_static_contact(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
) -> Type86StaticContactOutcome {
    resolve_family_static_contact::<NativePeople>(frame, id)
}
