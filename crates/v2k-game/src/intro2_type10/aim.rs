//! Native Type10-family Aim (method 10; Type29 method 24): actor-specific custody over the shared transaction.

use super::{search::pursuing_graph_authenticates, type10_profile, Type10Profile};
use crate::{
    common_mover::component_dispatch::CommonMoverDispatchMode,
    entity::{Entity, EntityManager},
    entity_collision_state::EntityTypeRuntimeMetadata,
    generic_projectile_emitter::GenericEmitterRuntime,
    intro2_native_ballistic_aim::{
        self as shared, NativeBallisticProfile, NativeBallisticProfileId,
    },
    world_fx::{ParticleEnvironment, WorldFx},
};

pub use shared::{
    NativeBallisticAimError as Intro2Type10AimError, NativeBallisticAimRuntime as Type10AimRuntime,
    NativeBallisticAimTickOutcome as Intro2Type10AimTickOutcome,
    NativeBallisticShotDrainError as Intro2Type10ShotDrainError,
    NativeBallisticShotDrainOutcome as Intro2Type10ShotDrainOutcome,
};

/// Each row's emitter is its own source profile; the FIFO records which.
macro_rules! family_aim_profile {
    ($name:ident, $id:ident, $profile:expr) => {
        struct $name;
        impl shared::sealed::Sealed for $name {}
        impl NativeBallisticProfile for $name {
            const ID: NativeBallisticProfileId = NativeBallisticProfileId::$id;
            fn allocation_authenticates(entity: &Entity) -> bool {
                type10_profile(entity) == Some($profile)
            }
            fn graph_authenticates(entity: &Entity) -> bool {
                pursuing_graph_authenticates(entity)
            }
            fn metadata_authenticates(metadata: &EntityTypeRuntimeMetadata) -> bool {
                super::native::authenticate_metadata($profile, metadata).is_ok()
            }
            fn emitter(entity: &Entity) -> Option<&GenericEmitterRuntime> {
                entity
                    .intro2_type10_runtime
                    .as_ref()
                    .map(|runtime| &runtime.sub_e_runtime)
            }
            fn emitter_mut(entity: &mut Entity) -> Option<&mut GenericEmitterRuntime> {
                entity
                    .intro2_type10_runtime
                    .as_mut()
                    .map(|runtime| &mut runtime.sub_e_runtime)
            }
            fn queue(entity: &Entity) -> Option<&Type10AimRuntime> {
                entity.intro2_type10_aim_runtime.as_ref()
            }
            fn queue_slot_mut(entity: &mut Entity) -> &mut Option<Type10AimRuntime> {
                &mut entity.intro2_type10_aim_runtime
            }
        }
    };
}

family_aim_profile!(Type10AimProfile, Type10, Type10Profile::Type10);
family_aim_profile!(Type5AimProfile, Type5, Type10Profile::Type5);
family_aim_profile!(Type80AimProfile, Type80, Type10Profile::Type80);
family_aim_profile!(Type126AimProfile, Type126, Type10Profile::Type126);
family_aim_profile!(Type55AimProfile, Type55, Type10Profile::Type55);
family_aim_profile!(Type81AimProfile, Type81, Type10Profile::Type81);
family_aim_profile!(Type29AimProfile, Type29, Type10Profile::Type29);
family_aim_profile!(Type11AimProfile, Type11, Type10Profile::Type11);

fn manager_profile(manager: &EntityManager, entity_id: u32) -> Option<Type10Profile> {
    manager
        .iter_all()
        .find(|entity| entity.id == entity_id)
        .and_then(type10_profile)
}

/// [`shared::fire_possessed`] through the body's own row.
pub(crate) fn fire_possessed_type10_family(
    entity: &mut Entity,
    metadata: Option<&EntityTypeRuntimeMetadata>,
    fire: shared::PossessedFire,
) -> Result<(usize, Option<u16>), Intro2Type10AimError> {
    match type10_profile(entity) {
        Some(Type10Profile::Type10) => {
            shared::fire_possessed::<Type10AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type5) => {
            shared::fire_possessed::<Type5AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type80) => {
            shared::fire_possessed::<Type80AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type126) => {
            shared::fire_possessed::<Type126AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type55) => {
            shared::fire_possessed::<Type55AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type81) => {
            shared::fire_possessed::<Type81AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type29) => {
            shared::fire_possessed::<Type29AimProfile>(entity, metadata, fire)
        }
        Some(Type10Profile::Type11) => {
            shared::fire_possessed::<Type11AimProfile>(entity, metadata, fire)
        }
        None => Err(Intro2Type10AimError::GraphMismatch),
    }
}

pub fn ensure_intro2_type10_aim_runtime(
    entity: &mut Entity,
    metadata: Option<&EntityTypeRuntimeMetadata>,
) -> Result<(), Intro2Type10AimError> {
    match type10_profile(entity) {
        Some(Type10Profile::Type5) => {
            shared::ensure_native_aim_runtime::<Type5AimProfile>(entity, metadata)
        }
        Some(Type10Profile::Type80) => {
            shared::ensure_native_aim_runtime::<Type80AimProfile>(entity, metadata)
        }
        Some(Type10Profile::Type126) => {
            shared::ensure_native_aim_runtime::<Type126AimProfile>(entity, metadata)
        }
        Some(Type10Profile::Type55) => {
            shared::ensure_native_aim_runtime::<Type55AimProfile>(entity, metadata)
        }
        Some(Type10Profile::Type81) => {
            shared::ensure_native_aim_runtime::<Type81AimProfile>(entity, metadata)
        }
        Some(Type10Profile::Type29) => {
            shared::ensure_native_aim_runtime::<Type29AimProfile>(entity, metadata)
        }
        Some(Type10Profile::Type11) => {
            shared::ensure_native_aim_runtime::<Type11AimProfile>(entity, metadata)
        }
        _ => shared::ensure_native_aim_runtime::<Type10AimProfile>(entity, metadata),
    }
}
pub fn tick_intro2_type10_aim(
    dispatch_mode: CommonMoverDispatchMode,
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    entity_id: u32,
    elapsed_micros: u32,
    metadata: Option<&EntityTypeRuntimeMetadata>,
) -> Result<Intro2Type10AimTickOutcome, Intro2Type10AimError> {
    match manager_profile(manager, entity_id) {
        Some(Type10Profile::Type5) => shared::tick_native_aim::<Type5AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        Some(Type10Profile::Type80) => shared::tick_native_aim::<Type80AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        Some(Type10Profile::Type126) => shared::tick_native_aim::<Type126AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        Some(Type10Profile::Type55) => shared::tick_native_aim::<Type55AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        Some(Type10Profile::Type81) => shared::tick_native_aim::<Type81AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        Some(Type10Profile::Type29) => shared::tick_native_aim::<Type29AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        Some(Type10Profile::Type11) => shared::tick_native_aim::<Type11AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
        _ => shared::tick_native_aim::<Type10AimProfile>(
            dispatch_mode,
            manager,
            world_fx,
            entity_id,
            elapsed_micros,
            metadata,
        ),
    }
}
pub fn drain_intro2_type10_shots(
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    source_entity_id: u32,
    environment: ParticleEnvironment<'_>,
    retail_tick: u32,
) -> Result<Intro2Type10ShotDrainOutcome, Intro2Type10ShotDrainError> {
    match manager_profile(manager, source_entity_id) {
        Some(Type10Profile::Type5) => shared::drain_native_shots::<Type5AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        Some(Type10Profile::Type80) => shared::drain_native_shots::<Type80AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        Some(Type10Profile::Type126) => shared::drain_native_shots::<Type126AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        Some(Type10Profile::Type55) => shared::drain_native_shots::<Type55AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        Some(Type10Profile::Type81) => shared::drain_native_shots::<Type81AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        Some(Type10Profile::Type29) => shared::drain_native_shots::<Type29AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        Some(Type10Profile::Type11) => shared::drain_native_shots::<Type11AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
        _ => shared::drain_native_shots::<Type10AimProfile>(
            manager,
            world_fx,
            source_entity_id,
            environment,
            retail_tick,
        ),
    }
}

#[cfg(test)]
mod tests;
