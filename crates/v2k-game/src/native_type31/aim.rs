//! The method30 Sub-E of Types 31 and 105 and Type109's method16 one. No row
//! selects an Aim task, so only a possessed body fires them.

use super::{type31_row, Type31Row};
use crate::{
    entity::{Entity, EntityManager},
    entity_collision_state::EntityTypeRuntimeMetadata,
    generic_projectile_emitter::GenericEmitterRuntime,
    intro2_native_ballistic_aim::{
        self as ballistic, NativeBallisticProfile, NativeBallisticProfileId,
    },
    world_fx::{ParticleEnvironment, WorldFx},
};

pub type Type31AimRuntime = ballistic::NativeBallisticAimRuntime;
pub use ballistic::{
    NativeBallisticAimError as Type31AimError,
    NativeBallisticShotDrainError as Type31ShotDrainError,
    NativeBallisticShotDrainOutcome as Type31ShotDrainOutcome,
};

macro_rules! row_aim_profile {
    ($name:ident, $id:ident, $row:expr) => {
        struct $name;
        impl ballistic::sealed::Sealed for $name {}
        impl NativeBallisticProfile for $name {
            const ID: NativeBallisticProfileId = NativeBallisticProfileId::$id;
            fn allocation_authenticates(entity: &Entity) -> bool {
                type31_row(entity) == Some($row)
            }
            fn graph_authenticates(_: &Entity) -> bool {
                false
            }
            fn metadata_authenticates(metadata: &EntityTypeRuntimeMetadata) -> bool {
                super::authenticate_metadata($row, metadata).is_ok()
            }
            fn emitter(entity: &Entity) -> Option<&GenericEmitterRuntime> {
                entity
                    .native_type31_runtime
                    .as_ref()?
                    .sub_e_runtime
                    .as_ref()
            }
            fn emitter_mut(entity: &mut Entity) -> Option<&mut GenericEmitterRuntime> {
                entity
                    .native_type31_runtime
                    .as_mut()?
                    .sub_e_runtime
                    .as_mut()
            }
            fn queue(entity: &Entity) -> Option<&Type31AimRuntime> {
                entity.native_type31_aim_runtime.as_ref()
            }
            fn queue_slot_mut(entity: &mut Entity) -> &mut Option<Type31AimRuntime> {
                &mut entity.native_type31_aim_runtime
            }
        }
    };
}

row_aim_profile!(Type31AimProfile, Type31, Type31Row::Type31);
row_aim_profile!(Type105AimProfile, Type105, Type31Row::Type105);
row_aim_profile!(Type109AimProfile, Type109, Type31Row::Type109);

pub(crate) fn fire_possessed_type31_family(
    entity: &mut Entity,
    metadata: Option<&EntityTypeRuntimeMetadata>,
    fire: ballistic::PossessedFire,
) -> Result<(usize, Option<u16>), Type31AimError> {
    match type31_row(entity) {
        Some(Type31Row::Type105) => {
            ballistic::fire_possessed::<Type105AimProfile>(entity, metadata, fire)
        }
        Some(Type31Row::Type109) => {
            ballistic::fire_possessed::<Type109AimProfile>(entity, metadata, fire)
        }
        _ => ballistic::fire_possessed::<Type31AimProfile>(entity, metadata, fire),
    }
}

pub fn drain_type31_shots(
    manager: &mut EntityManager,
    world_fx: &mut WorldFx,
    id: u32,
    environment: ParticleEnvironment<'_>,
    retail_tick: u32,
) -> Result<Type31ShotDrainOutcome, Type31ShotDrainError> {
    let row = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .and_then(type31_row);
    match row {
        Some(Type31Row::Type105) => ballistic::drain_native_shots::<Type105AimProfile>(
            manager,
            world_fx,
            id,
            environment,
            retail_tick,
        ),
        Some(Type31Row::Type109) => ballistic::drain_native_shots::<Type109AimProfile>(
            manager,
            world_fx,
            id,
            environment,
            retail_tick,
        ),
        _ => ballistic::drain_native_shots::<Type31AimProfile>(
            manager,
            world_fx,
            id,
            environment,
            retail_tick,
        ),
    }
}
