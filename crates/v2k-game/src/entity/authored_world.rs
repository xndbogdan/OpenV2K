//! Ordinary authored-world publication (`104B0 -> 09A80 -> D720`).
//!
//! Components and initializers complete before the next authored allocation is
//! exposed to nearby selectors. Session RNG and Sub-D allocation history belong
//! to the caller's persistent process owner.

use super::*;
use crate::native_type86::NativeFourChoiceProfile;
use v2k_formats::levels::EntitySpawn;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthoredPlayerArrival {
    pub position_raw: [i16; 3],
    pub heading_raw: u16,
}

/// What `FUN_004104B0` reads when `FUN_00451AF0` builds a world's player:
/// `FUN_0042E570` swaps the map slot only afterwards, so the map is the
/// outgoing world's, with that world's wave flag (`DAT_004FECE4`), or none
/// after the frontend, which frees it. The position is the controller's pose
/// (`DAT_004D0B30` again after the frontend); `FUN_00443560` moves the body on
/// and `FUN_00451C00` classifies its surface again on the new map. What stays
/// from this map is the cell's terrain-type bit (`0x2000`).
#[derive(Debug, Clone, Copy)]
pub struct PlayerBuildMap<'a> {
    pub map: Option<(&'a TerrainGrid, bool)>,
    pub controller_position_raw: [i16; 3],
    /// `FUN_00451AF0` in a network game: after the body's three words it
    /// draws the arrival (X at `0x451B44`, Z at `0x451B4D`), and
    /// `FUN_00443560` moves the body there.
    pub network_entry: bool,
}

pub struct AuthoredWorldConstruction<'a> {
    pub level: &'a LevelDescriptor,
    /// Raw controller+C4, independently of the bounded campaign trophy slot.
    pub logical_world_index: i32,
    pub type_metadata: &'a [EntityTypeRuntimeMetadata],
    pub resources: EntityConstructionResources<'a>,
    pub player_arrival: Option<AuthoredPlayerArrival>,
    pub retail_tick: u32,
}

/// Player publication differs only at the controller-restore boundary before
/// authored actors. Keep both routes on the same native world constructor.
pub enum AuthoredWorldLoadRequest<'a> {
    Ordinary {
        world: AuthoredWorldConstruction<'a>,
        exit_marker_bits: u32,
        /// A phase-4 world (the attract demo) and its craft.
        attract: Option<super::AttractWorld>,
        /// The terrain owner a finished world's Hive death edits.
        completed: Option<CompletedWorldState<'a>>,
        network_client: bool,
        player_build: Option<PlayerBuildMap<'a>>,
    },
    NativeSave {
        world: AuthoredWorldConstruction<'a>,
        saved: NativeSaveWorldState<'a>,
        player_build: Option<PlayerBuildMap<'a>>,
    },
}

/// What `FUN_0042E440`'s Hive death of a finished world edits.
pub struct CompletedWorldState<'a> {
    pub terrain: &'a mut TerrainGrid,
    pub resources: &'a crate::resource_cache::ResourceCache,
    pub static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
}

/// Isolated mutable terrain is committed to the cache only after a successful
/// load. Every following actor reads this same working allocation.
pub struct NativeSaveWorldState<'a> {
    pub restore: &'a crate::save::NativeSaveRestore,
    pub terrain: &'a mut TerrainGrid,
    pub resources: &'a crate::resource_cache::ResourceCache,
    pub static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
}

impl<'a> From<AuthoredWorldConstruction<'a>> for AuthoredWorldLoadRequest<'a> {
    fn from(world: AuthoredWorldConstruction<'a>) -> Self {
        Self::Ordinary {
            world,
            exit_marker_bits: 0,
            attract: None,
            completed: None,
            network_client: false,
            player_build: None,
        }
    }
}

impl<'a> AuthoredWorldConstruction<'a> {
    /// Retain42EF60's current controller word for terrain helper publication.
    pub fn with_exit_marker_bits(self, exit_marker_bits: u32) -> AuthoredWorldLoadRequest<'a> {
        AuthoredWorldLoadRequest::Ordinary {
            world: self,
            exit_marker_bits,
            attract: None,
            completed: None,
            network_client: false,
            player_build: None,
        }
    }

    /// `FUN_00451AF0` in phase 4: the row's craft, built before any other
    /// body, or none (world 11).
    pub fn with_attract(
        self,
        exit_marker_bits: u32,
        attract: super::AttractWorld,
    ) -> AuthoredWorldLoadRequest<'a> {
        AuthoredWorldLoadRequest::Ordinary {
            world: self,
            exit_marker_bits,
            attract: Some(attract),
            completed: None,
            network_client: false,
            player_build: None,
        }
    }

    pub fn with_native_save(self, saved: NativeSaveWorldState<'a>) -> AuthoredWorldLoadRequest<'a> {
        AuthoredWorldLoadRequest::NativeSave {
            world: self,
            saved,
            player_build: None,
        }
    }
}

impl<'a> AuthoredWorldLoadRequest<'a> {
    /// `FUN_0042E570` reads the live world word on every load: a finished
    /// world's Hive death needs the terrain it edits.
    pub fn with_completed_world(mut self, state: CompletedWorldState<'a>) -> Self {
        if let Self::Ordinary { completed, .. } = &mut self {
            *completed = Some(state);
        }
        self
    }

    /// The map and pose the player's build reads. Without it the slot holds
    /// the constructed world's own map, at the arrival.
    pub fn with_player_build_map(mut self, map: PlayerBuildMap<'a>) -> Self {
        match &mut self {
            Self::Ordinary { player_build, .. } | Self::NativeSave { player_build, .. } => {
                *player_build = Some(map)
            }
        }
        self
    }

    /// `FUN_0042E570` on a network client skips the authored loop (the caller
    /// passes a level without records) and its `FUN_0042EFB0` cleanup.
    pub fn for_network_client(mut self) -> Self {
        if let Self::Ordinary { network_client, .. } = &mut self {
            *network_client = true;
        }
        self
    }
}

impl EntityManager {
    pub fn from_authored_world<'a>(
        request: impl Into<AuthoredWorldLoadRequest<'a>>,
        world_fx: &mut WorldFx,
    ) -> Result<Self, FreshNewGameEntityConstructionError> {
        let mut client = false;
        let (
            mut request,
            restored_player,
            completed_world,
            exit_marker_bits,
            attract,
            player_build,
        ) = match request.into() {
            AuthoredWorldLoadRequest::Ordinary {
                world,
                exit_marker_bits,
                attract,
                completed,
                network_client,
                player_build,
            } => {
                client = network_client;
                (
                    world,
                    None,
                    completed,
                    exit_marker_bits,
                    attract,
                    player_build,
                )
            }
            AuthoredWorldLoadRequest::NativeSave {
                world,
                saved,
                player_build,
            } => {
                let exit_marker_bits = saved
                    .restore
                    .campaign
                    .control_slot_bits(saved.restore.logical_level_id as usize)
                    .unwrap_or(0);
                (
                    world,
                    Some(NativeSavedPlayerConstruction {
                        player: saved.restore.player,
                        cargo_unlock_raw: saved.restore.cargo.unlock_raw,
                        pre_health_damage_buffer_raw: saved.restore.pre_health_damage_buffer_raw,
                    }),
                    Some(CompletedWorldState {
                        terrain: saved.terrain,
                        resources: saved.resources,
                        static_damage: saved.static_damage,
                    }),
                    exit_marker_bits,
                    None,
                    player_build,
                )
            }
        };
        if let Some(saved) = restored_player {
            request.player_arrival = Some(AuthoredPlayerArrival {
                position_raw: saved.player.position_raw,
                heading_raw: saved.player.heading_raw,
            });
        }
        Self::from_level_with_type_metadata_and_provenance(
            request.level,
            request.type_metadata,
            request.resources,
            LevelEntityConstructionProvenance::NativeOrdinary {
                player: request.player_arrival,
                logical_world_index: request.logical_world_index,
                restored_player,
                exit_marker_bits,
                attract,
            },
            Some((request.retail_tick, world_fx)),
            completed_world,
            client,
            player_build,
        )
    }

    pub(super) fn publish_native_authored_actor(
        &mut self,
        mut entity: Entity,
        metadata: Option<&EntityTypeRuntimeMetadata>,
        spawn: &EntitySpawn,
        resources: EntityConstructionResources<'_>,
        retail_tick: u32,
        waves_enabled: bool,
        level: Option<&LevelDescriptor>,
        sub_d: Option<crate::common_mover::sub_d::NativeSubDConstruction>,
        world_fx: &mut WorldFx,
    ) -> Result<(), String> {
        let metadata = metadata.ok_or("missing type metadata")?;
        let terrain = resources.terrain.ok_or("missing constructor terrain")?;
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        match entity.entity_type {
            3 | 27 => {
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Rolling Boulder constructor surface")?;
                // D4A0 bit40 lifts by the selected active model's header+08.
                let RetailRuntimeValue::Known(slot) = entity.collision.active_model_slot() else {
                    return Err("Rolling Boulder model slot".into());
                };
                let model_extent_raw = entity
                    .model_slots
                    .get(slot)
                    .copied()
                    .flatten()
                    .and_then(|model| resources.model_extent_raw.and_then(|lookup| lookup(model)));
                crate::rolling_boulder::publish_authored_rolling_boulder(
                    crate::rolling_boulder::RollingBoulderAuthoredConstruction {
                        entity: &mut entity,
                        metadata,
                        allocation,
                        spawn,
                        terrain,
                        model_extent_raw,
                        constructor_surface_bits,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Rolling Boulder: {error:?}"))?;
            }
            14 | 15 | 39 | 41 | 87 | 108 => {
                // The level start adopts the published owner (adopt_intro2_flyers).
                let sub_d = sub_d.ok_or("missing flyer Sub-D allocation")?;
                crate::intro2_flyers_live::publish_native_flyer(
                    crate::intro2_flyers_live::NativeFlyerConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        authored: Some((spawn.index, sub_d)),
                    },
                    world_fx,
                )
                .map_err(|error| format!("flyer: {error:?}"))?;
            }
            61 => {
                let surface = crate::entity_initializer::constructor_surface_bits_at_tick(
                    spawn.position_raw(),
                    terrain,
                    retail_tick,
                    waves_enabled,
                )
                .ok_or("Type61 constructor surface")?;
                crate::native_type61::publish_authored_power_up(
                    crate::native_type61::AuthoredPowerUpConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        terrain,
                        constructor_surface_bits: surface,
                    },
                    world_fx,
                )?;
            }
            92 | 96 | 97 | 99 | 100 | 102 | 103 | 104 | 112 | 113 | 115 => {
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("E/L gun turret constructor surface")?;
                crate::intro2_gun_turret::publish_authored_gun_turret(
                    crate::intro2_gun_turret::GunTurretAuthoredConstruction {
                        entity: &mut entity,
                        metadata,
                        allocation,
                        spawn,
                        terrain,
                        constructor_surface_bits,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("E/L gun turret: {error:?}"))?;
            }
            49 => {
                if spawn.has_animation
                    || spawn.animation.is_some()
                    || spawn.has_config
                    || spawn.config.is_some()
                {
                    return Err("unsupported Type49 authored override".into());
                }
                let sub_d = sub_d.ok_or("missing Type49 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type49 constructor surface")?;
                crate::cleansing_vehicle::publish_cleansing_vehicle(
                    crate::cleansing_vehicle::CleansingVehicleConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        preceding: &self.entities,
                        terrain,
                        authored_position_raw: spawn.position_raw(),
                        spawn_param_nonzero: spawn.param != 0,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type49: {error:?}"))?;
            }
            22 | 23 | 24 | 62 | 124 | 25 | 37 | 20 | 19 | 117 | 21 => {
                let sub_d = sub_d.ok_or("missing fish Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("fish constructor surface")?;
                crate::shared_fish::publish_authored_fish(
                    crate::shared_fish::FishAuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("fish: {error:?}"))?;
            }
            58 => {
                let sub_d = sub_d.ok_or("missing Type58 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type58 constructor surface")?;
                crate::intro2_type58::publish_authored_type58(
                    crate::intro2_type58::Type58AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type58: {error:?}"))?;
            }
            53 => {
                let sub_d = sub_d.ok_or("missing Type53 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type53 constructor surface")?;
                crate::intro2_type53::publish_authored_type53(
                    crate::intro2_type53::Type53AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type53: {error:?}"))?;
            }
            // Type33 shares the Type30 owner as its second row.
            30 | 33 => {
                let sub_d = sub_d.ok_or("missing Type30-family Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type30 constructor surface")?;
                crate::native_type30::publish_authored_type30(
                    crate::native_type30::Type30AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type30: {error:?}"))?;
            }
            40 => {
                let sub_d = sub_d.ok_or("missing Type40 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type40 constructor surface")?;
                crate::native_type40::publish_native_type40(
                    crate::native_type40::NativeType40ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type40: {error:?}"))?;
            }
            // Type73 and Type109 share the Type31 owner's authored entry.
            31 | 73 | 109 => {
                let sub_d = sub_d.ok_or("missing Type31-family Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type31 constructor surface")?;
                crate::native_type31::publish_native_type31(
                    crate::native_type31::NativeType31ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type31: {error:?}"))?;
            }
            122 => {
                let sub_d = sub_d.ok_or("missing Type122 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type122 constructor surface")?;
                crate::native_type122::publish_native_type122(
                    crate::native_type122::NativeType122ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type122: {error:?}"))?;
            }
            18 => {
                let sub_d = sub_d.ok_or("missing Type18 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type18 constructor surface")?;
                crate::native_type18::publish_native_type18(
                    crate::native_type18::NativeType18ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type18: {error:?}"))?;
            }
            28 => {
                let sub_d = sub_d.ok_or("missing Type28 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type28 constructor surface")?;
                crate::native_type28::publish_native_type28(
                    crate::native_type28::NativeType28ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type28: {error:?}"))?;
            }
            76 | 77 => {
                let sub_d = sub_d.ok_or("missing Type76-family Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type76-family constructor surface")?;
                crate::native_type76::publish_native_type76(
                    crate::native_type76::NativeType76ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type76-family: {error:?}"))?;
            }
            16 | 128 => {
                let sub_d = sub_d.ok_or("missing Type16 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type16 constructor surface")?;
                crate::intro2_type16::publish_authored_type16(
                    crate::intro2_type16::Type16AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        terrain,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type16: {error:?}"))?;
            }
            // Type5, the power-up carriers 80/126 and the guards 55/81 share
            // the Type10 owner.
            5 | 80 | 126 | 55 | 81 | 29 => {
                let sub_d = sub_d.ok_or("missing Type10-family Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type10-family constructor surface")?;
                crate::intro2_type10::publish_authored_type10_family(
                    crate::intro2_type10::Type10AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type{}: {error:?}", spawn.entity_type))?;
            }
            // Type12 and its Type127 carriers share one ground-host owner.
            12 | 127 => {
                let sub_d = sub_d.ok_or("missing Type12-family Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type12-family constructor surface")?;
                crate::native_type12::publish_native_type12(
                    crate::native_type12::NativeType12ConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type{}: {error:?}", spawn.entity_type))?;
            }
            // Type38, its Type129 carriers, Type119 and Type32 share one
            // ground-host owner.
            38 | 129 | 119 | 32 | 2 | 107 | 121 => {
                let sub_d = sub_d.ok_or("missing Type38-family Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type38-family constructor surface")?;
                crate::native_type38::publish_authored_type38(
                    crate::native_type38::Type38AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type{}: {error:?}", spawn.entity_type))?;
            }
            // Emitter-only Search And Attack, with or without a model (Type35's
            // meteor launchers): no Sub-D allocation precedes it.
            43 | 35 => {
                if sub_d.is_some() {
                    return Err(format!(
                        "unexpected Type{} Sub-D allocation",
                        spawn.entity_type
                    ));
                }
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type43/35 constructor surface")?;
                crate::native_type43::publish_authored_type43(
                    crate::native_type43::Type43AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        terrain,
                        constructor_surface_bits,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type{}: {error:?}", spawn.entity_type))?;
            }
            // Sub-K-only Portable Radar: no Sub-D allocation precedes it.
            83 => {
                if sub_d.is_some() {
                    return Err("unexpected Type83 Sub-D allocation".into());
                }
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type83 constructor surface")?;
                crate::portable_radar::publish_portable_radar(
                    crate::portable_radar::PortableRadarConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        terrain,
                        constructor_surface_bits,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type83: {error:?}"))?;
            }
            13 => {
                let sub_d = sub_d.ok_or("missing Type13 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type13 constructor surface")?;
                crate::intro2_type13_live::publish_authored_type13(
                    crate::intro2_type13_live::Type13AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type13: {error:?}"))?;
            }
            94 => {
                let sub_d = sub_d.ok_or("missing Type94 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type94 constructor surface")?;
                crate::intro2_type94::publish_authored_type94(
                    crate::intro2_type94::Type94AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        terrain,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type94: {error:?}"))?;
            }
            26 => {
                let sub_d = sub_d.ok_or("missing Type26 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type26 constructor surface")?;
                crate::intro2_type26_defecate_virus::publish_authored_type26(
                    crate::intro2_type26_defecate_virus::Type26AuthoredConstruction {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type26: {error:?}"))?;
            }
            47 | 71 => {
                let sub_d = sub_d.ok_or("missing Type47 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type47 constructor surface")?;
                crate::shared_type47::publish_authored_type47(
                    crate::shared_type47::Type47AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        resources,
                        constructor_surface_bits,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type47: {error:?}"))?;
            }
            17 => {
                let sub_d = sub_d.ok_or("missing Type17 Sub-D allocation")?;
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("Type17 constructor surface")?;
                crate::intro2_type17::publish_authored_type17(
                    crate::intro2_type17::Type17AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        resources,
                        constructor_surface_bits,
                        retail_tick,
                        sub_d,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Type17: {error:?}"))?;
            }
            36 | 50 | 52 | 54 | 68 | 72 | 74 | 85 | 89 | 106 | 110 | 118 => {
                if self.native_class0_construction_present(entity.id) {
                    return Err("class0 allocation already published".into());
                }
                let constructor_surface_bits =
                    crate::entity_initializer::constructor_surface_bits_at_tick(
                        spawn.position_raw(),
                        terrain,
                        retail_tick,
                        waves_enabled,
                    )
                    .ok_or("class0 constructor surface")?;
                let runtime = super::class0_actor::construct_class0_actor(
                    &mut entity,
                    super::class0_actor::Class0ActorConstruction {
                        allocation,
                        metadata,
                        spawn: super::class0_actor::Class0SpawnInput::Authored(spawn),
                        resources,
                        constructor_surface_bits,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("class0: {error:?}"))?;
                // 410090 installs 4C8A30 for every row; no type copy writes
                // its null +30 type-hit hook.
                entity.collision.pair_callbacks.type_hit_callback_address =
                    RetailRuntimeValue::Known(None);
                if super::class0_actor::living_class(entity.entity_type) == 38 {
                    // 40BDC0 reads the active model's header+08: model 0 for Type89.
                    let slot = match entity.collision.active_model_slot() {
                        RetailRuntimeValue::Known(slot) => usize::from(slot),
                        RetailRuntimeValue::Unresolved => {
                            return Err("class38 active model slot".into())
                        }
                    };
                    let extent = resources
                        .model_extent_raw
                        .and_then(|lookup| lookup(entity.model_slots[slot].unwrap_or(0)))
                        .ok_or("class38 model header08")?;
                    super::class0_actor::initialize_living_change_sea_level(
                        &mut entity,
                        extent,
                        terrain,
                        world_fx,
                        crate::world_fx::ParticleBirthContext {
                            environment: level.map_or(
                                crate::world_fx::ParticleEnvironment::Dry,
                                |level| {
                                    crate::world_fx::ParticleEnvironment::Terrain(
                                        crate::world_fx::TerrainCollisionContext::for_level(
                                            terrain,
                                            resources.terrain_objects,
                                            level,
                                        ),
                                    )
                                },
                            ),
                            retail_tick,
                        },
                    )
                    .map_err(|error| format!("class38: {error:?}"))?;
                }
                self.append_live_entity(entity);
                self.native_class0_actors
                    .insert(allocation.entity_id, runtime);
                return Ok(());
            }
            entity_type if NativeWorkerProfile::from_entity_type(entity_type).is_some() => {
                let sub_d = sub_d.ok_or("missing worker Sub-D allocation")?;
                let surface = crate::entity_initializer::constructor_surface_bits_at_tick(
                    spawn.position_raw(),
                    terrain,
                    retail_tick,
                    waves_enabled,
                )
                .ok_or("worker constructor surface")?;
                crate::intro2_type8::publish_authored_type8(
                    crate::intro2_type8::Type8AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        terrain,
                        sub_d,
                        constructor_surface_bits: surface,
                    },
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("worker: {error:?}"))?;
            }
            entity_type if NativeFourChoiceProfile::from_entity_type(entity_type).is_some() => {
                let sub_d = sub_d.ok_or("missing person Sub-D allocation")?;
                let surface = crate::entity_initializer::constructor_surface_bits_at_tick(
                    spawn.position_raw(),
                    terrain,
                    retail_tick,
                    waves_enabled,
                )
                .ok_or("person constructor surface")?;
                let receipt = crate::native_type86::publish_authored_type86(
                    crate::native_type86::Type86AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        record: super::NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        terrain,
                        sub_d,
                        constructor_surface_bits: surface,
                    },
                    world_fx,
                )
                .map_err(|error| format!("person {entity_type}: {error:?}"))?;
                // BA40's resource-text event is admitted only in gameplay
                // phase 5. Ordinary native Section-13 construction qualifies;
                // retain the receipt in the shared canonical-owner vec for
                // the load drain below, exactly like fresh Type9 births.
                if let Some(receipt) = receipt {
                    self.pending_fresh_level1_type9_resource_text_receipts
                        .push(receipt);
                }
            }
            123 => {
                let sub_d = sub_d.ok_or("missing Type123 Sub-D allocation")?;
                let surface = crate::entity_initializer::constructor_surface_bits_without_wave(
                    spawn.position_raw(),
                    terrain,
                )
                .ok_or("Type123 constructor requires current wave surface")?;
                let receipt = crate::native_type123::publish_authored_type123(
                    crate::native_type123::Type123AuthoredConstructionRequest {
                        entity: &mut entity,
                        allocation,
                        metadata,
                        spawn,
                        preceding: &self.entities,
                        terrain,
                        sub_d,
                        constructor_surface_bits: surface,
                    },
                    world_fx,
                )
                .map_err(|error| format!("Type123: {error:?}"))?;
                // BA40's resource-text event is admitted only in gameplay
                // phase 5. Ordinary native Section-13 construction qualifies;
                // retain the receipt in the shared canonical-owner vec for
                // the load drain below, exactly like fresh Type9 births.
                if let Some(receipt) = receipt {
                    self.pending_fresh_level1_type9_resource_text_receipts
                        .push(receipt);
                }
            }
            9 => {
                let sub_d = sub_d.ok_or("missing Type9 Sub-D allocation")?;
                let surface = crate::entity_initializer::constructor_surface_bits_without_wave(
                    spawn.position_raw(),
                    terrain,
                )
                .ok_or("Type9 constructor requires current wave surface")?;
                let ready = crate::ordinary_type9_construction::construct_ordinary_type9(
                    crate::ordinary_type9_construction::OrdinaryType9ConstructionRequest {
                        entity,
                        metadata,
                        record: NativeCreationRecord::authored(spawn),
                        preceding: &self.entities,
                        terrain,
                        allocation,
                        sub_d_frame_owner: sub_d.frame_owner,
                        sub_d_runtime: sub_d.runtime,
                        constructor_surface_bits: surface,
                    },
                    world_fx,
                )
                .map_err(|error| format!("Type9: {error:?}"))?;
                self.append_and_finalize_fresh_level1_type9(ready);
                return Ok(());
            }
            66 | 82 | 125 => {
                crate::intro2_type66::publish_working_factory(
                    &mut entity,
                    allocation,
                    metadata,
                    spawn,
                    terrain,
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("working factory: {error:?}"))?;
                // 410090 installs 4C8A30 for every row; no type copy writes
                // its null +30 type-hit hook (Type66 holds it from its
                // constructor identity already).
                entity.collision.pair_callbacks.type_hit_callback_address =
                    RetailRuntimeValue::Known(None);
            }
            6 => {
                crate::main_base_runtime::publish_main_base(
                    &mut entity,
                    allocation,
                    metadata,
                    spawn,
                    terrain,
                    &mut || u32::from(world_fx.next_shared_retail_random_u16()),
                )
                .map_err(|error| format!("Main Base: {error:?}"))?;
            }
            _ => unreachable!("shared authored family dispatch"),
        }
        fill_constructor_surface_bits(
            &mut entity,
            spawn.position_raw(),
            terrain,
            retail_tick,
            waves_enabled,
        );
        self.append_live_entity(entity);
        Ok(())
    }
}
