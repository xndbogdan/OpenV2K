//! 1BEB0's populated zero 0x4C creature request -> 438080/104B0/D4A0.

use super::*;
use crate::{
    hive_birth::HiveBirthRequest,
    intro2_flyers_live::{
        authenticate_native_flyer_body, authenticate_native_flyer_metadata, publish_native_flyer,
        Intro2FlyerPublicationError, Intro2FlyerSchedulerOwner, NativeFlyerConstructionRequest,
    },
    native_ground_actor::NativeGroundActorBlock,
    native_type18::{Type18Error, Type18Owner},
    native_type28::{Type28Error, Type28Owner},
    native_type30::{Type30Block, Type30FamilyOwner, Type30Row},
    native_type31::{Type31Block, Type31FamilyOwner, Type31Row},
    native_type38::{Type38Block, Type38FamilyOwner, Type38Row},
    native_type76::{Type76Error, Type76FamilyOwner, Type76Row},
};

/// A Hive child's task owner, appended to the scheduler in the birth's pass.
#[derive(Debug, PartialEq, Eq)]
pub enum NativeHiveNewborn {
    Flyer(Intro2FlyerSchedulerOwner),
    Type57(crate::intro2_type57::Intro2Type57Owner),
    Type10Family(crate::intro2_type10::Intro2Type10Owner),
    Type13(crate::intro2_type13_live::Intro2Type13WorldOwner),
    Type26(crate::intro2_type26_defecate_virus::Intro2Type26WorldOwner),
    Type18(Type18Owner),
    Type28(Type28Owner),
    Type30Family(Type30FamilyOwner),
    Type31Family(Type31FamilyOwner),
    Type38Family(Type38FamilyOwner),
    Type76Family(Type76FamilyOwner),
    Worker(crate::intro2_type8::Intro2Type8Owner),
    Type94(crate::intro2_type94::Intro2Type94Owner),
    SharedFish(crate::shared_fish::SharedFishOwner),
}

impl NativeHiveNewborn {
    pub fn entity_id(&self) -> u32 {
        match self {
            Self::Flyer(owner) => owner.entity_id(),
            Self::Type57(owner) => owner.entity_id(),
            Self::Type10Family(owner) => owner.entity_id(),
            Self::Type13(owner) => owner.entity_id(),
            Self::Type26(owner) => owner.entity_id(),
            Self::Type18(owner) => owner.entity_id(),
            Self::Type28(owner) => owner.entity_id(),
            Self::Type30Family(owner) => owner.entity_id(),
            Self::Type31Family(owner) => owner.entity_id(),
            Self::Type38Family(owner) => owner.entity_id(),
            Self::Type76Family(owner) => owner.entity_id(),
            Self::Worker(owner) => owner.entity_id(),
            Self::Type94(owner) => owner.entity_id(),
            Self::SharedFish(owner) => owner.entity_id(),
        }
    }
}

/// The ground-host families whose shared constructor takes a zeroed record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HiveGroundFamily {
    Type18,
    Type26,
    Type28,
    Type30,
    Type31,
    Type38(Type38Row),
    Type76(Type76Row),
}

impl HiveGroundFamily {
    fn from_entity_type(entity_type: u32) -> Option<Self> {
        match entity_type {
            18 => Some(Self::Type18),
            26 => Some(Self::Type26),
            28 => Some(Self::Type28),
            30 => Some(Self::Type30),
            31 => Some(Self::Type31),
            _ => Type38Row::from_entity_type(entity_type)
                .map(Self::Type38)
                .or_else(|| Type76Row::from_entity_type(entity_type).map(Self::Type76)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HiveGroundFamilyError {
    Type18(Type18Error),
    Type26(crate::intro2_type26_defecate_virus::Intro2Type26DefecateVirusPublicationError),
    Type28(Type28Error),
    Type30(Type30Block),
    Type31(Type31Block),
    Type38(Type38Block),
    Type76(Type76Error),
}

#[derive(Clone, Copy)]
pub(crate) struct NativeHiveChildConstructionContext<'a> {
    pub resources: EntityConstructionResources<'a>,
    pub retail_tick: u32,
    /// Actual controller+A4; independent of water rendering visibility.
    pub waves_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HiveNativeBirthBlock {
    UnsupportedEntityType {
        entity_type: u32,
    },
    Runtime(&'static str),
    Metadata(Intro2FlyerPublicationError),
    /// Defensive failure after 104B0 entry. The body ordinal/SubD allocation
    /// and any reached family words remain consumed; never replay this prefix
    /// or reinterpret it as a proven retail allocator-error return.
    Publication {
        reason: Intro2FlyerPublicationError,
        committed_constructor_prefix: bool,
    },
    /// A ground family's metadata refused before 104B0 entry.
    GroundMetadata(HiveGroundFamilyError),
    /// A ground family's construction or task adoption failed after 104B0
    /// entry: a committed prefix, as `Publication`.
    GroundConstruction(HiveGroundFamilyError),
    GroundAdoption(NativeGroundActorBlock),
    /// Type57's metadata or body refused before 104B0 entry.
    Type57Metadata(crate::intro2_type57::Intro2Type57Error),
    /// Type57's construction failed after 104B0 entry: a committed prefix.
    Type57Construction(crate::intro2_type57::Intro2Type57Error),
    Type57Adoption(crate::intro2_type57::Intro2Type57Block),
    /// A Type10-family metadata or body refused before 104B0 entry.
    Type10FamilyMetadata(crate::intro2_type10::Intro2Type10Error),
    /// A Type10-family construction failed after 104B0 entry: a committed prefix.
    Type10FamilyConstruction(crate::intro2_type10::Intro2Type10Error),
    Type10FamilyAdoption(crate::intro2_type10::Intro2Type10Block),
    /// Type13's metadata or body refused before 104B0 entry.
    Type13Metadata(crate::intro2_type13_live::Intro2Type13PublicationError),
    /// Type13's construction failed after 104B0 entry: a committed prefix.
    Type13Construction(crate::intro2_type13_live::Intro2Type13PublicationError),
    Type13Adoption(crate::intro2_type13_live::Intro2Type13SchedulerAdoptionError),
    /// Type26's task adoption failed after 104B0 entry: a committed prefix.
    Type26Adoption(crate::intro2_type26_defecate_virus::Intro2Type26WorldBlock),
    /// A worker's metadata refused before 104B0 entry.
    WorkerMetadata(crate::intro2_type8::Intro2Type8Block),
    /// A worker's construction or birth receipt failed after 104B0 entry: a
    /// committed prefix.
    WorkerConstruction(crate::intro2_type8::Intro2Type8Block),
    /// Type94's metadata refused before 104B0 entry.
    Type94Metadata(crate::intro2_type94::Intro2Type94Error),
    /// Type94's construction failed after 104B0 entry: a committed prefix.
    Type94Construction(crate::intro2_type94::Intro2Type94Error),
    Type94Adoption(crate::intro2_type94::Intro2Type94Block),
    /// A swimmer's metadata refused before 104B0 entry.
    SwimmerMetadata(crate::shared_fish::SharedFishError),
    /// A swimmer's construction failed after 104B0 entry: a committed prefix.
    SwimmerConstruction(crate::shared_fish::SharedFishError),
    SwimmerAdoption(crate::shared_fish::SharedFishBlock),
}

impl HiveNativeBirthBlock {
    /// The body ordinal, Sub-D and any family words stay consumed.
    pub(crate) const fn committed_constructor_prefix(&self) -> bool {
        matches!(
            self,
            Self::Publication {
                committed_constructor_prefix: true,
                ..
            } | Self::GroundConstruction(_)
                | Self::GroundAdoption(_)
                | Self::Type57Construction(_)
                | Self::Type57Adoption(_)
                | Self::Type10FamilyConstruction(_)
                | Self::Type10FamilyAdoption(_)
                | Self::Type13Construction(_)
                | Self::Type13Adoption(_)
                | Self::Type26Adoption(_)
                | Self::WorkerConstruction(_)
                | Self::Type94Construction(_)
                | Self::Type94Adoption(_)
                | Self::SwimmerConstruction(_)
                | Self::SwimmerAdoption(_)
        )
    }
}

impl EntityManager {
    pub(crate) fn append_native_hive_child(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<NativeHiveNewborn, HiveNativeBirthBlock> {
        if let Some(family) = HiveGroundFamily::from_entity_type(request.entity_type) {
            return self.append_native_hive_ground_actor(family, request, context, world_fx);
        }
        if request.entity_type == 57 {
            return self
                .append_native_hive_type57(request, context, world_fx)
                .map(NativeHiveNewborn::Type57);
        }
        if request.entity_type == 94 {
            return self
                .append_native_hive_type94(request, context, world_fx)
                .map(NativeHiveNewborn::Type94);
        }
        if crate::shared_fish::is_shared_fish_type(request.entity_type) {
            return self
                .append_native_hive_swimmer(request, context, world_fx)
                .map(NativeHiveNewborn::SharedFish);
        }
        if crate::intro2_type8::NativeWorkerProfile::from_entity_type(request.entity_type).is_some()
        {
            return self
                .append_native_hive_worker(request, context, world_fx)
                .map(NativeHiveNewborn::Worker);
        }
        if request.entity_type == crate::intro2_type13_live::TYPE13_ENTITY_TYPE {
            return self
                .append_native_hive_type13(request, context, world_fx)
                .map(NativeHiveNewborn::Type13);
        }
        if crate::intro2_type10::Type10Profile::from_entity_type(request.entity_type).is_some() {
            return self
                .append_native_hive_type10_family(request, context, world_fx)
                .map(NativeHiveNewborn::Type10Family);
        }
        if crate::intro2_flyers_live::native_flyer_model_id(request.entity_type).is_none() {
            return Err(HiveNativeBirthBlock::UnsupportedEntityType {
                entity_type: request.entity_type,
            });
        }
        self.append_native_hive_flyer(request, context, world_fx)
            .map(NativeHiveNewborn::Flyer)
    }

    /// The zeroed record through a ground family's shared constructor:
    /// 104B0's body ordinal, then 09A80's process-wide Sub-D, then the family's
    /// RNG, D4A0 anchor and initial selection over the current live list, as
    /// an authored birth with no index.
    fn append_native_hive_ground_actor(
        &mut self,
        family: HiveGroundFamily,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<NativeHiveNewborn, HiveNativeBirthBlock> {
        let metadata = self
            .type_metadata
            .get(request.entity_type as usize)
            .ok_or(HiveNativeBirthBlock::Runtime(
                "native ground-family metadata",
            ))?
            .clone();
        match family {
            HiveGroundFamily::Type18 => crate::native_type18::authenticate_metadata(&metadata)
                .map_err(HiveGroundFamilyError::Type18),
            HiveGroundFamily::Type26 => {
                crate::intro2_type26_defecate_virus::authenticate_metadata(&metadata)
                    .map(drop)
                    .map_err(HiveGroundFamilyError::Type26)
            }
            HiveGroundFamily::Type28 => crate::native_type28::authenticate_metadata(&metadata)
                .map_err(HiveGroundFamilyError::Type28),
            HiveGroundFamily::Type30 => {
                crate::native_type30::authenticate_row_metadata(Type30Row::Type30, &metadata)
                    .map_err(HiveGroundFamilyError::Type30)
            }
            HiveGroundFamily::Type31 => {
                crate::native_type31::authenticate_metadata(Type31Row::Type31, &metadata)
                    .map_err(HiveGroundFamilyError::Type31)
            }
            HiveGroundFamily::Type38(row) => {
                crate::native_type38::authenticate_metadata(row, &metadata)
                    .map_err(HiveGroundFamilyError::Type38)
            }
            HiveGroundFamily::Type76(row) => {
                crate::native_type76::authenticate_metadata(row, &metadata)
                    .map_err(HiveGroundFamilyError::Type76)
            }
        }
        .map_err(HiveNativeBirthBlock::GroundMetadata)?;
        let RetailRuntimeValue::Known(Some(descriptor)) = metadata.sub_d_steering_descriptor else {
            return Err(HiveNativeBirthBlock::Runtime("native ground-family Sub-D"));
        };
        if !matches!(
            self.next_common_body_ordinal(),
            RetailRuntimeValue::Known(_)
        ) {
            return Err(HiveNativeBirthBlock::Runtime("native body stamp lineage"));
        }
        let terrain = context
            .resources
            .terrain
            .filter(|terrain| {
                terrain.cells.len()
                    == v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
            })
            .ok_or(HiveNativeBirthBlock::Runtime(
                "native ground-family complete terrain",
            ))?;
        let constructor_surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            request.position_raw,
            terrain,
            context.retail_tick,
            context.waves_enabled,
        )
        .ok_or(HiveNativeBirthBlock::Runtime(
            "native ground-family constructor surface",
        ))?;
        let id = self.next_entity_id;
        if id == 0 || self.entities.iter().any(|entity| entity.id == id) {
            return Err(HiveNativeBirthBlock::Runtime(
                "native ground-family allocation handle",
            ));
        }
        let body = NativeInstanceBodyRequest {
            entity_type: request.entity_type,
            position_raw: request.position_raw,
            objective: request.objective,
        };
        let stamp = self.begin_common_body_attempt();
        let sub_d = world_fx.construct_entity_sub_d(descriptor);
        let mut entity = native_instance_body(id, stamp, &metadata, terrain, body);
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        let record = NativeCreationRecord::zeroed(body);
        let resources = context.resources;
        let next_random = &mut || u32::from(world_fx.next_shared_retail_random_u16());
        match family {
            HiveGroundFamily::Type18 => crate::native_type18::publish_native_type18(
                crate::native_type18::NativeType18ConstructionRequest {
                    entity: &mut entity,
                    allocation,
                    metadata: &metadata,
                    record,
                    preceding: &self.entities,
                    resources,
                    constructor_surface_bits,
                    sub_d,
                },
                next_random,
            )
            .map(drop)
            .map_err(HiveGroundFamilyError::Type18),
            HiveGroundFamily::Type26 => {
                crate::intro2_type26_defecate_virus::publish_authored_type26(
                    crate::intro2_type26_defecate_virus::Type26AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata: &metadata,
                        record,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    next_random,
                )
                .map(drop)
                .map_err(HiveGroundFamilyError::Type26)
            }
            HiveGroundFamily::Type28 => crate::native_type28::publish_native_type28(
                crate::native_type28::NativeType28ConstructionRequest {
                    entity: &mut entity,
                    allocation,
                    metadata: &metadata,
                    record,
                    preceding: &self.entities,
                    resources,
                    constructor_surface_bits,
                    retail_tick: context.retail_tick,
                    sub_d,
                },
                next_random,
            )
            .map(drop)
            .map_err(HiveGroundFamilyError::Type28),
            HiveGroundFamily::Type30 => crate::native_type30::publish_authored_type30(
                crate::native_type30::Type30AuthoredConstructionRequest {
                    entity: &mut entity,
                    allocation,
                    metadata: &metadata,
                    record,
                    preceding: &self.entities,
                    resources,
                    constructor_surface_bits,
                    sub_d,
                },
                next_random,
            )
            .map(drop)
            .map_err(HiveGroundFamilyError::Type30),
            HiveGroundFamily::Type31 => crate::native_type31::publish_native_type31(
                crate::native_type31::NativeType31ConstructionRequest {
                    entity: &mut entity,
                    allocation,
                    metadata: &metadata,
                    record,
                    preceding: &self.entities,
                    resources,
                    constructor_surface_bits,
                    retail_tick: context.retail_tick,
                    sub_d,
                },
                next_random,
            )
            .map(drop)
            .map_err(HiveGroundFamilyError::Type31),
            HiveGroundFamily::Type38(_) => crate::native_type38::publish_authored_type38(
                crate::native_type38::Type38AuthoredConstructionRequest {
                    entity: &mut entity,
                    allocation,
                    metadata: &metadata,
                    record,
                    preceding: &self.entities,
                    resources,
                    constructor_surface_bits,
                    sub_d,
                },
                next_random,
            )
            .map(drop)
            .map_err(HiveGroundFamilyError::Type38),
            HiveGroundFamily::Type76(_) => crate::native_type76::publish_native_type76(
                crate::native_type76::NativeType76ConstructionRequest {
                    entity: &mut entity,
                    allocation,
                    metadata: &metadata,
                    record,
                    resources,
                    constructor_surface_bits,
                    retail_tick: context.retail_tick,
                    sub_d,
                },
                next_random,
            )
            .map(drop)
            .map_err(HiveGroundFamilyError::Type76),
        }
        .map_err(HiveNativeBirthBlock::GroundConstruction)?;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        match family {
            HiveGroundFamily::Type18 => Type18Owner::adopt(self, id)
                .map(NativeHiveNewborn::Type18)
                .map_err(HiveNativeBirthBlock::GroundAdoption),
            HiveGroundFamily::Type26 => {
                crate::intro2_type26_defecate_virus::Intro2Type26WorldOwner::adopt(self, id)
                    .map(NativeHiveNewborn::Type26)
                    .map_err(HiveNativeBirthBlock::Type26Adoption)
            }
            HiveGroundFamily::Type28 => Type28Owner::adopt(self, id)
                .map(NativeHiveNewborn::Type28)
                .map_err(HiveNativeBirthBlock::GroundAdoption),
            HiveGroundFamily::Type30 => Type30FamilyOwner::adopt(self, id)
                .map(NativeHiveNewborn::Type30Family)
                .map_err(HiveNativeBirthBlock::GroundAdoption),
            HiveGroundFamily::Type31 => Type31FamilyOwner::adopt(self, id)
                .map(NativeHiveNewborn::Type31Family)
                .map_err(HiveNativeBirthBlock::GroundAdoption),
            HiveGroundFamily::Type38(_) => Type38FamilyOwner::adopt(self, id)
                .map(NativeHiveNewborn::Type38Family)
                .map_err(HiveNativeBirthBlock::GroundAdoption),
            HiveGroundFamily::Type76(_) => Type76FamilyOwner::adopt(self, id)
                .map(NativeHiveNewborn::Type76Family)
                .map_err(HiveNativeBirthBlock::GroundAdoption),
        }
    }

    /// The zeroed record through the B/D/F constructor: 104B0's body ordinal,
    /// 09A80's process Sub-D, Sub-F's words, then AC60 over the live list.
    fn append_native_hive_swimmer(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::shared_fish::SharedFishOwner, HiveNativeBirthBlock> {
        let metadata = self
            .type_metadata
            .get(request.entity_type as usize)
            .ok_or(HiveNativeBirthBlock::Runtime("native swimmer metadata"))?
            .clone();
        crate::shared_fish::authenticate_metadata(&metadata)
            .map_err(HiveNativeBirthBlock::SwimmerMetadata)?;
        let RetailRuntimeValue::Known(Some(descriptor)) = metadata.sub_d_steering_descriptor else {
            return Err(HiveNativeBirthBlock::Runtime("native swimmer Sub-D"));
        };
        if !matches!(
            self.next_common_body_ordinal(),
            RetailRuntimeValue::Known(_)
        ) {
            return Err(HiveNativeBirthBlock::Runtime("native body stamp lineage"));
        }
        let terrain = context
            .resources
            .terrain
            .filter(|terrain| {
                terrain.cells.len()
                    == v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
            })
            .ok_or(HiveNativeBirthBlock::Runtime(
                "native swimmer complete terrain",
            ))?;
        let constructor_surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            request.position_raw,
            terrain,
            context.retail_tick,
            context.waves_enabled,
        )
        .ok_or(HiveNativeBirthBlock::Runtime(
            "native swimmer constructor surface",
        ))?;
        let id = self.next_entity_id;
        if id == 0 || self.entities.iter().any(|entity| entity.id == id) {
            return Err(HiveNativeBirthBlock::Runtime(
                "native swimmer allocation handle",
            ));
        }
        let body = NativeInstanceBodyRequest {
            entity_type: request.entity_type,
            position_raw: request.position_raw,
            objective: request.objective,
        };
        let stamp = self.begin_common_body_attempt();
        let sub_d = world_fx.construct_entity_sub_d(descriptor);
        let mut entity = native_instance_body(id, stamp, &metadata, terrain, body);
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        crate::shared_fish::publish_authored_fish(
            crate::shared_fish::FishAuthoredConstruction {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
                record: NativeCreationRecord::zeroed(body),
                preceding: &self.entities,
                resources: context.resources,
                constructor_surface_bits,
                sub_d,
            },
            &mut || u32::from(world_fx.next_shared_retail_random_u16()),
        )
        .map_err(HiveNativeBirthBlock::SwimmerConstruction)?;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        crate::shared_fish::SharedFishOwner::adopt(self, id)
            .map_err(HiveNativeBirthBlock::SwimmerAdoption)
    }

    /// A worker's zeroed record through its shared constructor: 104B0's body
    /// ordinal, 09A80's Sub-D, then 20450's word, D4A0's anchor and 25680's
    /// selection over the current live list, as an authored birth with no
    /// index.
    fn append_native_hive_worker(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::intro2_type8::Intro2Type8Owner, HiveNativeBirthBlock> {
        let record = NativeCreationRecord::zeroed(NativeInstanceBodyRequest {
            entity_type: request.entity_type,
            position_raw: request.position_raw,
            objective: request.objective,
        });
        self.append_native_worker(record, [0; 3], context, world_fx)
    }

    /// A worker from a creation record: `FUN_004104B0` copies the record's
    /// position, velocity and angle words before the shared constructor.
    pub(crate) fn append_native_worker(
        &mut self,
        record: NativeCreationRecord,
        velocity_raw: [i16; 3],
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::intro2_type8::Intro2Type8Owner, HiveNativeBirthBlock> {
        let request = record;
        let metadata = self
            .type_metadata
            .get(request.entity_type as usize)
            .ok_or(HiveNativeBirthBlock::Runtime("native worker metadata"))?
            .clone();
        crate::intro2_type8::validate_worker_metadata(request.entity_type, &metadata)
            .map_err(HiveNativeBirthBlock::WorkerMetadata)?;
        let RetailRuntimeValue::Known(Some(descriptor)) = metadata.sub_d_steering_descriptor else {
            return Err(HiveNativeBirthBlock::Runtime("native worker Sub-D"));
        };
        if !matches!(
            self.next_common_body_ordinal(),
            RetailRuntimeValue::Known(_)
        ) {
            return Err(HiveNativeBirthBlock::Runtime("native body stamp lineage"));
        }
        let terrain = context
            .resources
            .terrain
            .filter(|terrain| {
                terrain.cells.len()
                    == v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
            })
            .ok_or(HiveNativeBirthBlock::Runtime(
                "native worker complete terrain",
            ))?;
        let constructor_surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            request.position_raw,
            terrain,
            context.retail_tick,
            context.waves_enabled,
        )
        .ok_or(HiveNativeBirthBlock::Runtime(
            "native worker constructor surface",
        ))?;
        let id = self.next_entity_id;
        if id == 0 || self.entities.iter().any(|entity| entity.id == id) {
            return Err(HiveNativeBirthBlock::Runtime(
                "native worker allocation handle",
            ));
        }
        let body = NativeInstanceBodyRequest {
            entity_type: request.entity_type,
            position_raw: request.position_raw,
            objective: request.param != 0,
        };
        let stamp = self.begin_common_body_attempt();
        let sub_d = world_fx.construct_entity_sub_d(descriptor);
        let mut entity = native_instance_body(id, stamp, &metadata, terrain, body);
        entity.set_rotation_heading_pitch_roll_raw(record.rotation.map(|word| word as i16));
        entity.set_velocity_raw(velocity_raw);
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        crate::intro2_type8::publish_authored_type8(
            crate::intro2_type8::Type8AuthoredConstructionRequest {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
                record,
                preceding: &self.entities,
                terrain,
                sub_d,
                constructor_surface_bits,
            },
            &mut || u32::from(world_fx.next_shared_retail_random_u16()),
        )
        .map_err(HiveNativeBirthBlock::WorkerConstruction)?;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        self.entity_mut(id)
            .and_then(crate::intro2_type8::Intro2Type8Owner::take_birth)
            .ok_or(HiveNativeBirthBlock::WorkerConstruction(
                crate::intro2_type8::Intro2Type8Block::Runtime("worker birth receipt"),
            ))
    }

    /// Type94's zeroed record through its ordinary constructor, over the
    /// current live list.
    fn append_native_hive_type94(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::intro2_type94::Intro2Type94Owner, HiveNativeBirthBlock> {
        let metadata = self
            .type_metadata
            .get(request.entity_type as usize)
            .ok_or(HiveNativeBirthBlock::Runtime("native Type94 metadata"))?
            .clone();
        crate::intro2_type94::authenticate_metadata(&metadata)
            .map_err(HiveNativeBirthBlock::Type94Metadata)?;
        let RetailRuntimeValue::Known(Some(descriptor)) = metadata.sub_d_steering_descriptor else {
            return Err(HiveNativeBirthBlock::Runtime("native Type94 Sub-D"));
        };
        if !matches!(
            self.next_common_body_ordinal(),
            RetailRuntimeValue::Known(_)
        ) {
            return Err(HiveNativeBirthBlock::Runtime("native body stamp lineage"));
        }
        let terrain = context
            .resources
            .terrain
            .filter(|terrain| {
                terrain.cells.len()
                    == v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
            })
            .ok_or(HiveNativeBirthBlock::Runtime(
                "native Type94 complete terrain",
            ))?;
        let constructor_surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            request.position_raw,
            terrain,
            context.retail_tick,
            context.waves_enabled,
        )
        .ok_or(HiveNativeBirthBlock::Runtime(
            "native Type94 constructor surface",
        ))?;
        let id = self.next_entity_id;
        if id == 0 || self.entities.iter().any(|entity| entity.id == id) {
            return Err(HiveNativeBirthBlock::Runtime(
                "native Type94 allocation handle",
            ));
        }
        let body = NativeInstanceBodyRequest {
            entity_type: request.entity_type,
            position_raw: request.position_raw,
            objective: request.objective,
        };
        let stamp = self.begin_common_body_attempt();
        let sub_d = world_fx.construct_entity_sub_d(descriptor);
        let mut entity = native_instance_body(id, stamp, &metadata, terrain, body);
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        crate::intro2_type94::publish_authored_type94(
            crate::intro2_type94::Type94AuthoredConstruction {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
                record: NativeCreationRecord::zeroed(body),
                preceding: &self.entities,
                terrain,
                constructor_surface_bits,
                sub_d,
            },
            &mut || u32::from(world_fx.next_shared_retail_random_u16()),
        )
        .map_err(HiveNativeBirthBlock::Type94Construction)?;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        crate::intro2_type94::Intro2Type94Owner::adopt(self, id)
            .map_err(HiveNativeBirthBlock::Type94Adoption)
    }

    fn append_native_hive_flyer(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<Intro2FlyerSchedulerOwner, HiveNativeBirthBlock> {
        let metadata = self
            .type_metadata
            .get(request.entity_type as usize)
            .ok_or(HiveNativeBirthBlock::Runtime("native flyer metadata"))?
            .clone();
        authenticate_native_flyer_metadata(request.entity_type, &metadata)
            .map_err(HiveNativeBirthBlock::Metadata)?;
        if !matches!(
            self.next_common_body_ordinal(),
            RetailRuntimeValue::Known(_)
        ) {
            return Err(HiveNativeBirthBlock::Runtime("native body stamp lineage"));
        }
        let terrain = context
            .resources
            .terrain
            .ok_or(HiveNativeBirthBlock::Runtime("native flyer terrain"))?;
        if terrain.cells.len() != v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
        {
            return Err(HiveNativeBirthBlock::Runtime(
                "native flyer complete terrain",
            ));
        }
        let constructor_surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            request.position_raw,
            terrain,
            context.retail_tick,
            context.waves_enabled,
        )
        .ok_or(HiveNativeBirthBlock::Runtime(
            "native flyer constructor surface",
        ))?;
        let id = self.next_entity_id;
        if id == 0 || self.entities.iter().any(|entity| entity.id == id) {
            return Err(HiveNativeBirthBlock::Runtime(
                "native flyer allocation handle",
            ));
        }
        // Stage the intrinsic body without publishing it or advancing the
        // process owner. This validates every feature dependency before 104B0.
        // B4 remains unresolved until the actual entry below: the ordinal is
        // distinct from 456C20's encoded logical-world/body stamp.
        let mut entity = native_instance_body(
            id,
            RetailRuntimeValue::Unresolved,
            &metadata,
            terrain,
            NativeInstanceBodyRequest {
                entity_type: request.entity_type,
                position_raw: request.position_raw,
                objective: request.objective,
            },
        );
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(SURFACE_STATE_MASK, constructor_surface_bits);
        let radius = match entity.collision.active_model_slot() {
            RetailRuntimeValue::Known(slot) => entity
                .model_in_slot(slot)
                .and_then(|id| {
                    context
                        .resources
                        .model_extent_raw
                        .and_then(|lookup| lookup(id))
                })
                .map(|radius| radius as i16),
            RetailRuntimeValue::Unresolved => None,
        };
        let RetailRuntimeValue::Known(position) =
            crate::entity_initializer::constructor_position_raw(
                &metadata,
                request.position_raw,
                Some(terrain),
                radius,
            )
        else {
            return Err(HiveNativeBirthBlock::Runtime("native flyer D4A0 placement"));
        };
        entity.set_position_raw(position);
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        authenticate_native_flyer_body(&entity, allocation, &metadata, None)
            .map_err(HiveNativeBirthBlock::Metadata)?;

        // No unowned feature remains. A source construction failure after this
        // entry would retain these process words; the native allocator adapter
        // does not fabricate a retail Mem_Alloc error branch.
        entity.construction_stamp_at_0xb4 = self.begin_common_body_attempt();
        let owner = publish_native_flyer(
            NativeFlyerConstructionRequest {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
                authored: None,
            },
            world_fx,
        )
        .map_err(|reason| HiveNativeBirthBlock::Publication {
            reason,
            committed_constructor_prefix: true,
        })?;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        // +60, FIFO/count, ejection and scheduler same-walk registration are
        // the 1BEB0 caller's successive phases, not constructor side effects.
        Ok(owner)
    }

    /// The intrinsic body of a Sub-G family's child, staged as the flyers'
    /// without publishing it or advancing the process owner: the constructor
    /// surface, then D4A0's placement. B4 stays unresolved until 104B0's entry.
    fn stage_native_hive_body(
        &self,
        request: HiveBirthRequest,
        context: &NativeHiveChildConstructionContext<'_>,
    ) -> Result<
        (
            Entity,
            crate::main_base_abort::MainBaseAbortActorLease,
            EntityTypeRuntimeMetadata,
        ),
        HiveNativeBirthBlock,
    > {
        let metadata = self
            .type_metadata
            .get(request.entity_type as usize)
            .ok_or(HiveNativeBirthBlock::Runtime("native Hive child metadata"))?
            .clone();
        if !matches!(
            self.next_common_body_ordinal(),
            RetailRuntimeValue::Known(_)
        ) {
            return Err(HiveNativeBirthBlock::Runtime("native body stamp lineage"));
        }
        let terrain = context
            .resources
            .terrain
            .filter(|terrain| {
                terrain.cells.len()
                    == v2k_formats::terrain::GRID_SIZE * v2k_formats::terrain::GRID_SIZE
            })
            .ok_or(HiveNativeBirthBlock::Runtime(
                "native Hive child complete terrain",
            ))?;
        let constructor_surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            request.position_raw,
            terrain,
            context.retail_tick,
            context.waves_enabled,
        )
        .ok_or(HiveNativeBirthBlock::Runtime(
            "native Hive child constructor surface",
        ))?;
        let id = self.next_entity_id;
        if id == 0 || self.entities.iter().any(|entity| entity.id == id) {
            return Err(HiveNativeBirthBlock::Runtime(
                "native Hive child allocation handle",
            ));
        }
        let mut entity = native_instance_body(
            id,
            RetailRuntimeValue::Unresolved,
            &metadata,
            terrain,
            NativeInstanceBodyRequest {
                entity_type: request.entity_type,
                position_raw: request.position_raw,
                objective: request.objective,
            },
        );
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(SURFACE_STATE_MASK, constructor_surface_bits);
        let radius = match entity.collision.active_model_slot() {
            RetailRuntimeValue::Known(slot) => entity
                .model_in_slot(slot)
                .and_then(|id| {
                    context
                        .resources
                        .model_extent_raw
                        .and_then(|lookup| lookup(id))
                })
                .map(|radius| radius as i16),
            RetailRuntimeValue::Unresolved => None,
        };
        let RetailRuntimeValue::Known(position) =
            crate::entity_initializer::constructor_position_raw(
                &metadata,
                request.position_raw,
                Some(terrain),
                radius,
            )
        else {
            return Err(HiveNativeBirthBlock::Runtime(
                "native Hive child D4A0 placement",
            ));
        };
        entity.set_position_raw(position);
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        Ok((entity, allocation, metadata))
    }

    /// The zeroed record through Type57's own constructor.
    fn append_native_hive_type57(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::intro2_type57::Intro2Type57Owner, HiveNativeBirthBlock> {
        let (mut entity, allocation, metadata) = self.stage_native_hive_body(request, &context)?;
        crate::intro2_type57::authenticate_native_type57_body(&entity, allocation, &metadata)
            .map_err(HiveNativeBirthBlock::Type57Metadata)?;
        entity.construction_stamp_at_0xb4 = self.begin_common_body_attempt();
        crate::intro2_type57::publish_native_type57(
            crate::intro2_type57::NativeType57ConstructionRequest {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
            },
            world_fx,
        )
        .map_err(HiveNativeBirthBlock::Type57Construction)?;
        let id = entity.id;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        crate::intro2_type57::Intro2Type57Owner::adopt(self, id)
            .map_err(HiveNativeBirthBlock::Type57Adoption)
    }

    /// The zeroed record through the Type10 family's shared 09A80.
    fn append_native_hive_type10_family(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::intro2_type10::Intro2Type10Owner, HiveNativeBirthBlock> {
        let (mut entity, allocation, metadata) = self.stage_native_hive_body(request, &context)?;
        crate::intro2_type10::authenticate_native_type10_family_body(
            &entity, allocation, &metadata,
        )
        .map_err(HiveNativeBirthBlock::Type10FamilyMetadata)?;
        entity.construction_stamp_at_0xb4 = self.begin_common_body_attempt();
        crate::intro2_type10::publish_native_type10_family(
            crate::intro2_type10::NativeType10FamilyConstructionRequest {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
                preceding: &self.entities,
            },
            world_fx,
        )
        .map_err(HiveNativeBirthBlock::Type10FamilyConstruction)?;
        let id = entity.id;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        crate::intro2_type10::Intro2Type10Owner::adopt(self, id)
            .map_err(HiveNativeBirthBlock::Type10FamilyAdoption)
    }

    /// The zeroed record through Type13's 09A80.
    fn append_native_hive_type13(
        &mut self,
        request: HiveBirthRequest,
        context: NativeHiveChildConstructionContext<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<crate::intro2_type13_live::Intro2Type13WorldOwner, HiveNativeBirthBlock> {
        let (mut entity, allocation, metadata) = self.stage_native_hive_body(request, &context)?;
        crate::intro2_type13_live::authenticate_native_type13_body(&entity, allocation, &metadata)
            .map_err(HiveNativeBirthBlock::Type13Metadata)?;
        entity.construction_stamp_at_0xb4 = self.begin_common_body_attempt();
        crate::intro2_type13_live::publish_native_type13(
            crate::intro2_type13_live::NativeType13ConstructionRequest {
                entity: &mut entity,
                allocation,
                metadata: &metadata,
            },
            world_fx,
        )
        .map_err(HiveNativeBirthBlock::Type13Construction)?;
        let id = entity.id;
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        crate::intro2_type13_live::Intro2Type13WorldOwner::adopt_entity(self, id)
            .map_err(HiveNativeBirthBlock::Type13Adoption)
    }
}

#[cfg(test)]
mod tests;
