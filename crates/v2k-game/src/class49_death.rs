//! Native 10C10 -> class1/BAC0, class49/BD20 or class63/BC90. All three run
//! BAF0's static/dynamic radial; BAC0 and BD20 then call A860 and only BD20
//! constructs a ring, while BC90 keeps the tasks and drops the carrier's
//! Type61. Historical class49 custody names cover this shared prefix with an
//! explicit terminal policy.

use crate::{
    actor_task_owner::ActorTaskSlot,
    damage::DamagePacket,
    entity::{Entity, EntityManager},
    entity_behavior::{audited_behavior_program, BehaviorContextRuntime},
    entity_collision_state::{
        RetailRuntimeValue, DEFERRED_DESTROY_PENDING_STATE_BIT, DEFERRED_DESTROY_STATE_WRITE_MASK,
        DYING_STATE_BIT, REMOTE_OWNED_STATE_BIT,
    },
    intro2_gun_turret::Intro2GunTurretProfile,
    main_base_abort::{
        MainBaseAbortActorLease, MainBaseDeferredDestroyCustodyBlock, MainBaseDeferredDestroyEntry,
        MainBaseDeferredDestroyQueueFacts, MainBaseExternalDeferredDestroyOwner,
    },
    radial_damage::RadialDamageTemplate,
    resource_cache::ResourceCache,
    type60_exploding_ring::{
        HostType60Allocator, Type60Allocator, Type60ConstructionOutcome, Type60ConstructionRequest,
    },
    type60_exploding_ring_production::Type60ExplodingRingProductionOwner,
    world_fx::{ExplodeWithRingBurstRequest, ParticleBirthContext, WorldFx},
};
use std::sync::atomic::{AtomicU64, Ordering};

/// Source-backed terminal suffix after the shared BAF0/A860 prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeExplosionPolicy {
    /// BAC0 stages removal immediately after clearing tasks.
    Class1,
    /// BD20 attempts a Type60 ring before staging removal.
    Class49,
    /// BC90 never calls A860; it constructs a Type61 from the carrier's `+88`
    /// payload at its position, then stages removal.
    Class63,
}

impl NativeExplosionPolicy {
    pub const fn behavior_class(self) -> u32 {
        match self {
            Self::Class1 => 1,
            Self::Class49 => 49,
            Self::Class63 => 63,
        }
    }

    pub const fn style_address(self) -> u32 {
        match self {
            Self::Class1 => 0x004c_7150,
            Self::Class49 => 0x004c_71e0,
            Self::Class63 => 0x004c_7198,
        }
    }
}

/// These native bodies share BAF0. Their metadata, current style cleanup,
/// scatter branch and BAC0/BD20 suffix remain independent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeExplosionSourceProfile {
    GunTurret(Intro2GunTurretProfile),
    CleansingVehicle,
    PowerUp61,
    Intro2Type13,
    EntityWeapon(crate::native_entity_weapons::EntityWeaponKind),
    /// The fish owner's exploders: Type19 and Type20 (class1), Type117 and
    /// Type124 (class63).
    ExplodingFish(u32),
    /// Ordinary Type80/126 carriers on the Type10 owner, alternate class63.
    Type10Carrier(crate::intro2_type10::Type10Profile),
    /// Ordinary Type128 carriers on the Type16 owner, alternate class63.
    Type16Carrier(crate::intro2_type16::Type16Row),
    /// Ordinary emitter-only Type43 shooters, alternate class1.
    Type43,
    /// Ordinary ground shooters: Type38, Type119 and Type32 take class1, Type129 class63.
    Type38Family(crate::native_type38::Type38Row),
    /// Ordinary building-trashers: Type12 takes class1, Type127 class63.
    Type12Family(crate::native_type12::Type12Row),
    /// Type3 Rolling Boulder; its alternate is class1. Type27 splits instead.
    RollingBoulder,
    /// Type14's B/D/G flyer on the native flyer owner, alternate class1.
    /// Type14 or Type39, whose alternate class 1 explodes.
    ExplodingFlyer(u32),
    /// The Type71 gunner, whose alternate class 63 explodes and drops a Type61.
    Type71Gunner,
    /// Type83, whose class49 A860 runs the radar's 4055C0 after the radial.
    PortableRadar,
    /// A class0-constructor row whose alternate is class1: Type89, born into
    /// class38, and Type74, living in class59.
    Class0Host(u32),
}

impl NativeExplosionSourceProfile {
    pub const fn entity_type(self) -> u32 {
        match self {
            Self::GunTurret(profile) => profile.entity_type(),
            Self::CleansingVehicle => 49,
            Self::PowerUp61 => 61,
            Self::Intro2Type13 => 13,
            Self::EntityWeapon(kind) => kind.entity_type() as u32,
            Self::ExplodingFish(entity_type) => entity_type,
            Self::Type10Carrier(profile) => profile.entity_type(),
            Self::Type16Carrier(row) => row.entity_type(),
            Self::Type43 => crate::native_type43::ENTITY_TYPE,
            Self::Type38Family(row) => row.entity_type(),
            Self::Type12Family(row) => row.entity_type(),
            Self::RollingBoulder => 3,
            Self::ExplodingFlyer(entity_type) => entity_type,
            Self::Type71Gunner => 71,
            Self::PortableRadar => crate::portable_radar::ENTITY_TYPE,
            Self::Class0Host(entity_type) => entity_type,
        }
    }

    fn authenticates_metadata(
        self,
        metadata: &crate::entity_collision_state::EntityTypeRuntimeMetadata,
    ) -> bool {
        match self {
            Self::GunTurret(profile) => {
                profile.alternate_behavior_class() == self.policy().behavior_class()
                    && crate::intro2_gun_turret::authenticate_metadata(profile, metadata).is_ok()
            }
            Self::CleansingVehicle => {
                crate::cleansing_vehicle::authenticate_metadata(metadata).is_ok()
            }
            Self::PowerUp61 => {
                crate::main_base_type61_abort::exact_level_one_type61_metadata(metadata)
            }
            Self::Intro2Type13 => {
                crate::type13_initial_behavior::authenticate_type13_metadata(metadata).is_ok()
                    && crate::type13_initial_behavior::authenticate_type13_behavior_list(metadata)
                        .is_ok()
                    && metadata.mass_raw == 100
                    && metadata.capability_flags == 8
                    && metadata.model_slots == [291; 4]
            }
            Self::EntityWeapon(kind) => {
                crate::native_entity_weapons::authenticate_weapon_metadata(kind, metadata).is_ok()
            }
            Self::ExplodingFish(entity_type) => {
                crate::shared_fish::authenticate_metadata(metadata).is_ok()
                    && metadata.initializer.as_ref().is_some_and(|initializer| {
                        initializer.behavior_rule_ref == if entity_type == 20 { 3 } else { 1 }
                            && initializer.alternate_behavior_class_ref
                                == self.policy().behavior_class()
                    })
            }
            // The row's own authentication already pins alternate 63.
            Self::Type10Carrier(profile) => {
                crate::intro2_type10::authenticate_metadata(profile, metadata).is_ok()
            }
            Self::Type16Carrier(row) => {
                crate::intro2_type16::authenticate_metadata(row, metadata).is_ok()
            }
            // The row's own authentication already pins alternate 1.
            Self::Type43 => crate::native_type43::authenticate_metadata(metadata).is_ok(),
            // The row's own authentication pins its alternate class.
            Self::Type38Family(row) => {
                crate::native_type38::authenticate_metadata(row, metadata).is_ok()
            }
            Self::Type12Family(row) => {
                crate::native_type12::authenticate_metadata(row, metadata).is_ok()
            }
            Self::RollingBoulder => crate::rolling_boulder::authenticate_metadata(
                crate::rolling_boulder::RollingBoulderProfile::Small,
                metadata,
            )
            .is_ok(),
            // The gunner authentication pins Type71's alternate 63.
            Self::Type71Gunner => crate::intro2_type47_live::authenticate_gunner_metadata(
                crate::shared_type47::GunnerRow::Type71,
                metadata,
            )
            .is_ok(),
            // The flyer authentication pins alternate 1 for these types.
            Self::ExplodingFlyer(entity_type) => {
                crate::intro2_flyers_live::authenticate_native_flyer_metadata(entity_type, metadata)
                    .is_ok()
            }
            // The row's authentication pins alternate 49.
            Self::PortableRadar => crate::portable_radar::authenticate_metadata(metadata).is_ok(),
            // The row pins alternate 1.
            Self::Class0Host(entity_type) => {
                crate::main_base_type54_abort::class0_host_class1_metadata(entity_type, metadata)
            }
        }
    }

    fn null_death_cleanup(self, style: u32) -> bool {
        match self {
            Self::GunTurret(profile) if profile.is_flower() => {
                matches!(style, 0x004c_7468 | 0x004c_8230 | 0x004c_74f8)
            }
            Self::GunTurret(_) => matches!(style, 0x004c_8230 | 0x004c_74f8),
            Self::CleansingVehicle => matches!(style, 0x004c_74b0 | 0x004c_85d8 | 0x004c_8620),
            Self::PowerUp61 => style == 0x004c_96c0,
            // DB80's style+28 cleanup is null for both Search variants,
            // Aimless, their completions and the initializer fallback.
            Self::Intro2Type13 => matches!(
                style,
                0x004c_7a50 | 0x004c_7a98 | 0x004c_7ae0 | 0x004c_7930 | 0x004c_7978 | 0x004c_74f8
            ),
            Self::EntityWeapon(kind) => style == 0x004c_74f8 || kind.is_living_style(style),
            // Aimless, Wander and Defecate Virus: +2C null.
            Self::ExplodingFish(20) => matches!(style, 0x004c_7930 | 0x004c_79c0 | 0x004c_7e88),
            // Aimless, Wander and both Run Away variants: +2C null.
            Self::ExplodingFish(19 | 117) => {
                matches!(style, 0x004c_7930 | 0x004c_79c0 | 0x004c_7618 | 0x004c_7660)
            }
            // Aimless, Wander and both Flocking variants: all four +2C are null.
            Self::ExplodingFish(_) => {
                matches!(style, 0x004c_7930 | 0x004c_79c0 | 0x004c_7df8 | 0x004c_7e40)
            }
            // Search acquiring, pursuing, completion, both Guard styles and the
            // fallback: +2C null.
            Self::Type10Carrier(_) => matches!(
                style,
                0x004c_7a50 | 0x004c_7a98 | 0x004c_7ae0 | 0x004c_7bb8 | 0x004c_7c00 | 0x004c_74f8
            ),
            // Aimless, Defecate Virus, Search and people pursuit: +2C null. The
            // four carrying Capture variants own D040's release instead.
            Self::Type16Carrier(_) => matches!(
                style,
                0x004c_7930
                    | 0x004c_7978
                    | 0x004c_7e88
                    | 0x004c_7a50
                    | 0x004c_7a98
                    | 0x004c_7ae0
                    | 0x004c_7ff0
                    | 0x004c_8038
                    | 0x004c_74f8
            ),
            // Search acquiring, pursuing, completion and the fallback: +2C null.
            Self::Type43 => matches!(style, 0x004c_7a50 | 0x004c_7a98 | 0x004c_7ae0 | 0x004c_74f8),
            // Aimless, Move completion, Search and the fallback: +2C null.
            // Type2 adds Defecate Virus, whose +2C is null too.
            Self::Type38Family(row) => {
                matches!(
                    style,
                    0x004c_7930
                        | 0x004c_7978
                        | 0x004c_7a50
                        | 0x004c_7a98
                        | 0x004c_7ae0
                        | 0x004c_74f8
                ) || (row == crate::native_type38::Type38Row::Type2 && style == 0x004c_7e88)
                    // The mobile turrets' class29 4C8230: +2C null.
                    || (row.turrets() && style == 0x004c_8230)
                    // Type32's Follow Beacons33, both styles: +2C null.
                    || (row == crate::native_type38::Type38Row::Type32
                        && matches!(style, 0x004c_7b28 | 0x004c_7b70))
            }
            // Follow Beacons, Search, Capture's people pursuit, Trash
            // Buildings and the fallback: +2C null. Without a J the carrying
            // Capture variants are never reached.
            Self::Type12Family(_) => matches!(
                style,
                0x004c_7b28
                    | 0x004c_7b70
                    | 0x004c_7a50
                    | 0x004c_7a98
                    | 0x004c_7ae0
                    | 0x004c_7ff0
                    | 0x004c_8038
                    | 0x004c_76f0
                    | 0x004c_74f8
            ),
            // Both class20 styles have a null +2C.
            Self::RollingBoulder => matches!(style, 0x004c_78a0 | 0x004c_78e8),
            // Defecate Virus, Aimless, both Flocking styles and the fallback.
            Self::ExplodingFlyer(crate::intro2_flyers_live::TYPE14_ENTITY_TYPE) => matches!(
                style,
                0x004c_7e88 | 0x004c_7930 | 0x004c_7df8 | 0x004c_7e40 | 0x004c_74f8
            ),
            // Guard Location's two styles, Wander Near Location and the
            // fallback: +2C is null in each.
            Self::Type71Gunner => {
                matches!(style, 0x004c_7bb8 | 0x004c_7c00 | 0x004c_79c0 | 0x004c_74f8)
            }
            // Type39: Aimless, Move completion, Search and the fallback.
            Self::ExplodingFlyer(_) => matches!(
                style,
                0x004c_7930 | 0x004c_7978 | 0x004c_7a50 | 0x004c_7a98 | 0x004c_7ae0 | 0x004c_74f8
            ),
            // Class60's only style: +2C is null.
            Self::PortableRadar => style == crate::portable_radar::STYLE,
            // Class38's and class59's only styles: +2C is null.
            Self::Class0Host(entity_type) => matches!(
                (entity_type, style),
                (
                    crate::main_base_type54_abort::TYPE89_ENTITY_TYPE,
                    0x004c_7348
                ) | (
                    crate::main_base_type54_abort::TYPE74_ENTITY_TYPE,
                    0x004c_72b8
                )
            ),
        }
    }

    pub const fn policy(self) -> NativeExplosionPolicy {
        match self {
            Self::GunTurret(Intro2GunTurretProfile::Type115)
            | Self::Intro2Type13
            | Self::Type43
            | Self::Type38Family(crate::native_type38::Type38Row::Type38)
            | Self::Type38Family(crate::native_type38::Type38Row::Type119)
            | Self::Type38Family(crate::native_type38::Type38Row::Type32)
            | Self::Type38Family(crate::native_type38::Type38Row::Type2)
            | Self::Type12Family(crate::native_type12::Type12Row::Type12)
            | Self::RollingBoulder
            | Self::ExplodingFlyer(_)
            | Self::Class0Host(_)
            | Self::ExplodingFish(19 | 20)
            | Self::EntityWeapon(crate::native_entity_weapons::EntityWeaponKind::Rocket)
            | Self::EntityWeapon(crate::native_entity_weapons::EntityWeaponKind::Meteor)
            | Self::EntityWeapon(crate::native_entity_weapons::EntityWeaponKind::GuidedMissile) => {
                NativeExplosionPolicy::Class1
            }
            Self::ExplodingFish(_)
            | Self::Type10Carrier(_)
            | Self::Type16Carrier(_)
            | Self::Type71Gunner
            | Self::Type38Family(crate::native_type38::Type38Row::Type129)
            | Self::Type12Family(crate::native_type12::Type12Row::Type127) => {
                NativeExplosionPolicy::Class63
            }
            _ => NativeExplosionPolicy::Class49,
        }
    }
}

pub(crate) fn source_profile(entity: &Entity) -> Option<NativeExplosionSourceProfile> {
    if crate::native_entity_weapons::entity_authenticates(entity) {
        Some(NativeExplosionSourceProfile::EntityWeapon(
            entity.native_entity_weapon_runtime?.kind,
        ))
    } else if crate::cleansing_vehicle::entity_authenticates(entity) {
        Some(NativeExplosionSourceProfile::CleansingVehicle)
    } else if crate::native_type61::entity_authenticates(entity) {
        Some(NativeExplosionSourceProfile::PowerUp61)
    } else if crate::intro2_gun_turret::intro2_gun_turret_allocation_authenticates(entity) {
        let profile = entity.intro2_gun_turret_runtime?.profile;
        Some(NativeExplosionSourceProfile::GunTurret(profile))
    } else if intro2_type13_explosion_source_authenticates(entity) {
        Some(NativeExplosionSourceProfile::Intro2Type13)
    } else if crate::shared_fish::explodes(entity.entity_type)
        && entity.shared_fish_runtime.is_some()
    {
        Some(NativeExplosionSourceProfile::ExplodingFish(
            entity.entity_type,
        ))
    } else if let Some(profile) = crate::intro2_type10::type10_auto_pilot_profile(entity) {
        Some(NativeExplosionSourceProfile::Type10Carrier(profile))
    } else if crate::native_type43::allocation_authenticates(entity) {
        Some(NativeExplosionSourceProfile::Type43)
    } else if let Some(row) = crate::native_type38::type38_row(entity) {
        Some(NativeExplosionSourceProfile::Type38Family(row))
    } else if let Some(row) = crate::native_type12::type12_row(entity) {
        Some(NativeExplosionSourceProfile::Type12Family(row))
    } else if entity.entity_type == 3
        && crate::rolling_boulder::rolling_boulder_allocation_authenticates(entity)
    {
        Some(NativeExplosionSourceProfile::RollingBoulder)
    } else if entity.native_type47_construction.is_some_and(|receipt| {
        receipt.row() == crate::shared_type47::GunnerRow::Type71
            && receipt.entity_authenticates(entity)
    }) {
        Some(NativeExplosionSourceProfile::Type71Gunner)
    } else if crate::intro2_flyers_live::flyer_explodes(entity.entity_type)
        && crate::intro2_flyers_live::flyer_identity_authenticates(entity)
    {
        Some(NativeExplosionSourceProfile::ExplodingFlyer(
            entity.entity_type,
        ))
    } else if crate::portable_radar::allocation_authenticates(entity) {
        Some(NativeExplosionSourceProfile::PortableRadar)
    } else if matches!(
        entity.entity_type,
        crate::main_base_type54_abort::TYPE89_ENTITY_TYPE
            | crate::main_base_type54_abort::TYPE74_ENTITY_TYPE
    ) {
        // The manager's class0 receipt authenticates the allocation.
        Some(NativeExplosionSourceProfile::Class0Host(entity.entity_type))
    } else {
        crate::intro2_type16::type16_auto_pilot_row(entity)
            .map(NativeExplosionSourceProfile::Type16Carrier)
    }
}

/// The native Intro2 body retains its D/E/G/K/L constructor storage across
/// BAC0. A generic Type13 spawn has no published G runtime and cannot borrow
/// this terminal profile. The entry caller separately owns its completed graph.
pub(crate) fn intro2_type13_explosion_source_authenticates(entity: &Entity) -> bool {
    crate::intro2_type13_live::authenticate_intro2_type13(entity).is_ok()
        && entity.intro2_type13_common_mover_runtime.is_some()
        && matches!(
            entity.sub_g_06070_runtime,
            RetailRuntimeValue::Known(Some(_))
        )
}

pub(crate) fn allocation_authenticates(manager: &EntityManager, id: u32) -> bool {
    let Some(entity) = manager.iter_all().find(|entity| entity.id == id) else {
        return false;
    };
    match source_profile(entity) {
        Some(NativeExplosionSourceProfile::CleansingVehicle) => {
            crate::cleansing_vehicle::allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::GunTurret(_)) => {
            crate::intro2_gun_turret::intro2_gun_turret_manager_allocation_authenticates(
                manager, id,
            )
        }
        Some(NativeExplosionSourceProfile::PowerUp61) => {
            crate::native_type61::allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Intro2Type13) => {
            crate::intro2_type13_live::type13_manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::EntityWeapon(_)) => manager
            .main_base_abort_actor_observation(id)
            .is_some_and(|observation| {
                observation.lease == entity.native_entity_weapon_runtime.unwrap().allocation
            }),
        Some(NativeExplosionSourceProfile::ExplodingFish(_)) => {
            crate::shared_fish::allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Type10Carrier(_)) => {
            crate::intro2_type10::type10_manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Type16Carrier(_)) => {
            crate::intro2_type16::type16_manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Type43) => {
            crate::native_type43::manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Type38Family(_)) => {
            crate::native_type38::manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Type12Family(_)) => {
            crate::native_type12::manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::RollingBoulder) => {
            crate::rolling_boulder::rolling_boulder_manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Type71Gunner) => {
            crate::shared_type47::type47_manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::ExplodingFlyer(_)) => {
            crate::intro2_flyers_live::flyer_manager_identity_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::PortableRadar) => {
            crate::portable_radar::manager_allocation_authenticates(manager, id)
        }
        Some(NativeExplosionSourceProfile::Class0Host(_)) => {
            manager.native_class0_allocation_authenticates(id)
        }
        None => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class49DeathBlock {
    Allocation,
    Graph,
    Metadata,
    Runtime(&'static str),
    TerminalReceipt,
    DeferredDestroyCustody(MainBaseDeferredDestroyCustodyBlock),
    DeferredDestroyOwner(MainBaseExternalDeferredDestroyOwner),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class49TerminalReceipt {
    pub entity_id: u32,
    pub position_raw: [i16; 3],
    pub radial_damage: RadialDamageTemplate,
    profile: NativeExplosionSourceProfile,
    /// BC90's synchronous Type61 birth compares against this tick's surface.
    retail_tick: u32,
    allocation: MainBaseAbortActorLease,
    context: BehaviorContextRuntime,
    continuation_id: u64,
    deferred_destroy_entry: MainBaseDeferredDestroyEntry,
    /// DB80's second class63 install: the first BC90's 10B70 staged removal.
    restaged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalPhase {
    Issued,
    Claimed,
    Finishing,
    Finished,
}

/// Allocation-owned custody, separate from the slots that A860 later clears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class49DeathRuntime {
    receipt: Class49TerminalReceipt,
    phase: TerminalPhase,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Class49TerminalCompletion {
    pub ring: Option<Type60ConstructionOutcome>,
    pub ring_owner: Option<Type60ExplodingRingProductionOwner>,
    /// BC90's appended Type61 allocation.
    pub power_up: Option<u32>,
}

static NEXT_TERMINAL_ID: AtomicU64 = AtomicU64::new(1);

/// Retains first-death/radial reentry suppression through Finished and until
/// allocation removal. Particle re-hits use the narrower completed proof below.
pub(crate) fn terminal_is_pending(entity: &Entity) -> bool {
    entity.class49_death_runtime.is_some()
}

/// BD20 finishes before the physical particle walker advances. Its10B70
/// request leaves 8000 intact, and 43FA3D does not exclude deferred removal,
/// so another particle can reach the same class49 allocation before the sweep.
/// Only the completed receipt can replace the source's live task custody here;
/// an issued, claimed or partially finished continuation remains parked.
pub(crate) fn finished_terminal_hit_authenticates(manager: &EntityManager, id: u32) -> bool {
    let Some(entity) = manager.iter_all().find(|entity| entity.id == id) else {
        return false;
    };
    let Some(runtime) = entity.class49_death_runtime else {
        return false;
    };
    runtime.phase == TerminalPhase::Finished
        && receipt_current(manager, &runtime.receipt)
        && runtime.receipt.context.active_style().style_address()
            == runtime.receipt.profile.policy().style_address()
        // BC90 never calls A860: a carrier keeps its tasks until the sweep.
        && (runtime.receipt.profile.policy() == NativeExplosionPolicy::Class63
            || ActorTaskSlot::IN_RETAIL_TICK_ORDER
                .into_iter()
                .all(|slot| entity.actor_tasks.task_in_slot(slot).is_none()))
        && entity
            .collision
            .state_flags_at_0x08
            .masked(DYING_STATE_BIT | DEFERRED_DESTROY_STATE_WRITE_MASK)
            == RetailRuntimeValue::Known(DYING_STATE_BIT | DEFERRED_DESTROY_PENDING_STATE_BIT)
}

fn state_bits(entity: &Entity, mask: u32) -> Result<u32, Class49DeathBlock> {
    match entity.collision.state_flags_at_0x08.masked(mask) {
        RetailRuntimeValue::Known(value) => Ok(value),
        _ => Err(Class49DeathBlock::Runtime("state bits")),
    }
}

/// 416F90 resolves +60 only for a body whose capability word +64 has bit
/// 0x40, falling back to the source for a null/dangling handle; any other
/// body owns its own death (its scatter then spares it under owner grace).
fn logical_owner(manager: &EntityManager, entity: &Entity) -> Result<(u32, u8), Class49DeathBlock> {
    if entity.capability_flags & 0x40 == 0 {
        return Ok((entity.id, entity.entity_type as u8));
    }
    let owner = match entity.collision.recent_relation_id_at_0x60 {
        RetailRuntimeValue::Unresolved => {
            return Err(Class49DeathBlock::Runtime("logical owner relation"));
        }
        RetailRuntimeValue::Known(None) => entity,
        RetailRuntimeValue::Known(Some(id)) => {
            let mut candidates = manager.iter_all().filter(|candidate| candidate.id == id);
            match (candidates.next(), candidates.next()) {
                (Some(owner), None) => owner,
                (None, None) => entity,
                _ => return Err(Class49DeathBlock::Runtime("ambiguous logical owner")),
            }
        }
    };
    Ok((owner.id, owner.entity_type as u8))
}

/// Which DB80 step reaches the class49/63 install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    /// 10C10, then DB80 with a null style+2C: one install.
    Direct,
    /// 10C10's prefix alone, for a class63 carrier whose carrying style owns
    /// D040; the caller runs D040, then each install.
    CarryingPrefix,
    /// AC60's dying 25660 -> C6B0 after that prefix: D040's C690, then
    /// DB80's reread +BC. The second follows the first's finished 10B70.
    Reinstall,
    /// A possessed body's death: its 10C10 already wrote, and the craft's
    /// release installs the alternate under no style cleanup (the Player
    /// Control style's +2C is null).
    Possessed,
}

/// Everything the commits need, closed before the first write.
/// `FUN_0040BAF0`'s scatter branch. Its block words 0, 1, `+34` and `+18`
/// are built from type `+E4`, `+EC`, `+108` and `+E8`: Sub-F, Sub-H, Sub-N
/// and Sub-G (type `+D0` is Sub-A). Any of them gives ten class37
/// particles; else capability `0x40` gives sixteen of classes 94 and 95;
/// else type 49 thirty of class6, types 112..115 ten class37, and every
/// other type ten class16.
fn baf0_scatter(
    entity_type: u32,
    record: &v2k_formats::collision::CollisionEntry,
    capability_flags: u32,
) -> (i32, [u8; 2]) {
    if record
        .active_subs
        .iter()
        .any(|sub| matches!(sub.as_str(), "F" | "H" | "N" | "G"))
    {
        (10, [37, 37])
    } else if capability_flags & 0x40 != 0 {
        (16, [94, 95])
    } else if entity_type == 49 {
        (30, [6, 6])
    } else if (112..=115).contains(&entity_type) {
        (10, [37, 37])
    } else {
        (10, [16, 16])
    }
}

struct Prepared {
    profile: NativeExplosionSourceProfile,
    deferred_destroy_entry: MainBaseDeferredDestroyEntry,
    restaged: bool,
    selected: BehaviorContextRuntime,
    flags: u32,
    extent: u16,
    owner_id: u32,
    owner_type: u8,
    death_sound: Option<u16>,
    allocation: MainBaseAbortActorLease,
    radial_damage: RadialDamageTemplate,
    scatter: (i32, [u8; 2]),
}

/// The first BC90's 10B70 already staged this allocation in the actor queue,
/// and nothing else owns its removal.
fn own_terminal_pending(manager: &EntityManager, id: u32, entity: &Entity) -> bool {
    matches!(
        manager.preflight_main_base_deferred_destroy_entry(id, entity.collision.state_flags_at_0x08),
        Err(MainBaseDeferredDestroyCustodyBlock::StateQueueMismatch(facts))
            if facts == MainBaseDeferredDestroyQueueFacts {
                state_pending: true,
                power_up_queued: false,
                main_base_conversion_queued: false,
                factory_scientist_queued: false,
                actor_terminal_queued: true,
            }
    )
}

/// A class63 carrier whose current style is a carrying Capture variant: its
/// style+2C is D040, so DB80 releases the child around the class63 installs.
pub(crate) fn carrying_class63_source(entity: &Entity) -> bool {
    matches!(
        source_profile(entity),
        Some(NativeExplosionSourceProfile::Type16Carrier(_))
    ) && matches!(entity.current_behavior_context,
        RetailRuntimeValue::Known(Some(context))
            if context.active_style().death_callback_policy()
                == crate::entity_behavior::DeathCallbackPolicy::CapturePeopleCleanup)
}

fn prepare(
    manager: &EntityManager,
    id: u32,
    resources: &ResourceCache,
    entry: Entry,
) -> Result<Option<Prepared>, Class49DeathBlock> {
    use Class49DeathBlock as Block;
    let entity = manager
        .iter_all()
        .find(|e| e.id == id)
        .ok_or(Block::Allocation)?;
    if !allocation_authenticates(manager, id) {
        return Err(Block::Allocation);
    }
    let state = state_bits(entity, REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT)?;
    let mut restaged = false;
    if entry == Entry::Reinstall {
        if state != DYING_STATE_BIT {
            return Err(Block::Runtime("class63 reinstall outside 10C10"));
        }
        match entity.class49_death_runtime {
            None => {}
            Some(runtime)
                if runtime.phase == TerminalPhase::Finished
                    && receipt_current(manager, &runtime.receipt) =>
            {
                restaged = true;
            }
            Some(_) => return Err(Block::TerminalReceipt),
        }
    } else if entry == Entry::Possessed {
        if state != DYING_STATE_BIT || terminal_is_pending(entity) {
            return Err(Block::Runtime("possessed death outside 10C10"));
        }
    } else if terminal_is_pending(entity) || state != 0 {
        return Ok(None);
    }
    let profile = source_profile(entity).ok_or(Block::Metadata)?;
    if matches!(entry, Entry::CarryingPrefix | Entry::Reinstall)
        && !matches!(profile, NativeExplosionSourceProfile::Type16Carrier(_))
    {
        return Err(Block::Runtime("carrying class63 profile"));
    }
    let deferred_destroy_entry = if restaged {
        if !own_terminal_pending(manager, id, entity) {
            return Err(Block::Runtime("restaged deferred destroy"));
        }
        MainBaseDeferredDestroyEntry::Unstaged
    } else {
        manager
            .preflight_main_base_deferred_destroy_entry(id, entity.collision.state_flags_at_0x08)
            .map_err(Block::DeferredDestroyCustody)?
    };
    if let MainBaseDeferredDestroyEntry::AlreadyPending(owner) = deferred_destroy_entry {
        if profile != NativeExplosionSourceProfile::PowerUp61
            || owner != MainBaseExternalDeferredDestroyOwner::Type61DeferredQueue
        {
            return Err(Block::DeferredDestroyOwner(owner));
        }
    }
    let metadata = manager
        .type_runtime_metadata(profile.entity_type())
        .ok_or(Block::Metadata)?;
    if !profile.authenticates_metadata(metadata) {
        return Err(Block::Metadata);
    }
    let scatter = baf0_scatter(
        profile.entity_type(),
        resources
            .global_entity_type(profile.entity_type() as usize)
            .ok_or(Block::Metadata)?,
        metadata.capability_flags,
    );
    // 10C10 stopped +8C before a reinstall or a possessed body's release.
    let sound_attachment = if matches!(entry, Entry::Reinstall | Entry::Possessed) {
        RetailRuntimeValue::Known(None)
    } else {
        metadata.constructor_sound_attachment_id
    };
    if entity.collision.constructor_sound_attachment_id_at_0x8c != sound_attachment {
        return Err(Block::Runtime("constructor sound attachment"));
    }
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Block::Graph);
    };
    match entry {
        Entry::Direct if !profile.null_death_cleanup(context.active_style().style_address()) => {
            return Err(Block::Runtime("unaudited death style"));
        }
        Entry::CarryingPrefix if !carrying_class63_source(entity) => {
            return Err(Block::Runtime("carrying class63 style"));
        }
        _ => {}
    }
    // A released possessed body holds Player Control's tasks, not its own.
    if profile == NativeExplosionSourceProfile::Intro2Type13 && !matches!(entry, Entry::Possessed) {
        crate::intro2_type13_live::Intro2Type13SchedulerOwner::adopt_published(entity)
            .map_err(|_| Block::Graph)?;
        if ActorTaskSlot::IN_RETAIL_TICK_ORDER
            .into_iter()
            .filter_map(|slot| entity.actor_tasks.task_in_slot(slot))
            .any(|task| {
                entity
                    .actor_tasks
                    .wrapper_flags(task)
                    .is_none_or(|flags| !flags.alive || flags.in_callback)
            })
        {
            return Err(Block::Graph);
        }
        let record = resources.global_entity_type(13).ok_or(Block::Metadata)?;
        if *metadata
            != crate::entity_collision_state::EntityTypeRuntimeMetadata::from_section12(record)
        {
            return Err(Block::Metadata);
        }
    }
    if profile.policy() == NativeExplosionPolicy::Class63 {
        // BC90 reads +88 and constructs after BAF0's radial; close every
        // constructor input now so no data failure can follow the burst.
        let terrain = resources
            .level_terrain()
            .ok_or(Block::Runtime("power-up terrain"))?;
        if entity.auto_pilot_payload_packed.is_none() {
            return Err(Block::Runtime("carrier +88 payload"));
        }
        if !manager.auto_pilot_power_up_constructor_ready(entity.position_raw(), terrain) {
            return Err(Block::Runtime("power-up constructor"));
        }
    }
    if profile == NativeExplosionSourceProfile::PortableRadar {
        // A860 will run 4055C0 on this completed Primary; a deployed radar
        // needs the persistent raster, so close that input before the burst.
        crate::portable_radar::PortableRadarOwner::adopt(manager, id).map_err(|_| Block::Graph)?;
        if entity
            .portable_radar_runtime
            .is_some_and(|runtime| runtime.sub_k1 == u16::MAX)
            && resources.level_terrain_radar().is_none()
        {
            return Err(Block::Runtime("radar coverage"));
        }
    }
    if profile == NativeExplosionSourceProfile::RollingBoulder {
        // The current style's own task graph, as the scheduler retains it.
        crate::rolling_boulder::RollingBoulderOwner::adopt(manager, id)
            .map_err(|_| Block::Graph)?;
        let record = resources.global_entity_type(3).ok_or(Block::Metadata)?;
        if *metadata
            != crate::entity_collision_state::EntityTypeRuntimeMetadata::from_section12(record)
        {
            return Err(Block::Metadata);
        }
    }
    let program =
        audited_behavior_program(profile.policy().behavior_class()).ok_or(Block::Metadata)?;
    let selected = context
        .reselect_audited_type_default(program, 0, program.initial_style)
        .ok_or(Block::Graph)?;
    let flags = state_bits(entity, 0x8000_6000)?;
    let slot =
        crate::entity_collision_state::active_model_slot_from_state_flags(flags | DYING_STATE_BIT);
    // Type89's slots hold model 0, whose header+08 BAF0 reads all the same.
    let model = match (entity.model_slots[slot], profile) {
        (
            None,
            NativeExplosionSourceProfile::Class0Host(
                crate::main_base_type54_abort::TYPE89_ENTITY_TYPE,
            ),
        ) => Some(0),
        (model, _) => model,
    };
    let extent = model
        .and_then(|model| resources.global_model(model))
        .ok_or(Block::Metadata)?
        .radius;
    let (owner_id, owner_type) = logical_owner(manager, entity)?;
    let type_record = resources
        .global_entity_type(profile.entity_type() as usize)
        .ok_or(Block::Metadata)?;
    let death_sound = type_record.death_sound_id();
    let header = &type_record.raw_header;
    let word = |at: usize| i16::from_le_bytes(header[at..at + 2].try_into().unwrap());
    let dword = |at: usize| i32::from_le_bytes(header[at..at + 4].try_into().unwrap());
    Ok(Some(Prepared {
        profile,
        deferred_destroy_entry,
        restaged,
        selected,
        flags,
        extent,
        owner_id,
        owner_type,
        death_sound,
        scatter,
        allocation: manager
            .main_base_abort_actor_observation(id)
            .ok_or(Block::Allocation)?
            .lease,
        radial_damage: RadialDamageTemplate {
            inner_radius_raw: word(0x50),
            outer_radius_raw: word(0x52),
            impulse_raw: dword(0x54),
            packet: DamagePacket {
                channels: [dword(0x58), dword(0x5c)],
                amounts_raw: [dword(0x60), dword(0x64)],
            },
            trailing_raw: [i32::from(owner_type), owner_id as i32],
        },
    }))
}

/// 10C10's own writes: health, dying, header+90 and the +8C stop.
fn commit_prefix(manager: &mut EntityManager, id: u32, prepared: &Prepared, fx: &mut WorldFx) {
    let entity = manager.entity_mut(id).unwrap();
    entity.collision.health_raw = RetailRuntimeValue::Known(0);
    entity
        .collision
        .state_flags_at_0x08
        .overwrite(DYING_STATE_BIT, DYING_STATE_BIT);
    // 10C10 requests header+90 at fixed gain/rate after setting dying and
    // before DB80 enters BD20. This is distinct from 440950's later sound62
    // and consumes no process RNG. Submit now, before BAF0's immediate cues.
    if let Some(sound) = prepared.death_sound {
        fx.emit_networked_positional_sound_raw(sound, entity.position_raw());
    }
    // 10C10 then stops +8C before DB80 enters the selected alternate. In
    // particular the native Type61 class23 source owns looping sound44.
    entity.collision.constructor_sound_attachment_id_at_0x8c = RetailRuntimeValue::Known(None);
}

/// C6B0's install of the alternate and its initializer's BAF0 burst.
fn install(
    manager: &mut EntityManager,
    id: u32,
    prepared: Prepared,
    resources: &ResourceCache,
    fx: &mut WorldFx,
    retail_tick: u32,
) -> Class49TerminalReceipt {
    let entity = manager.entity_mut(id).unwrap();
    let receipt = Class49TerminalReceipt {
        entity_id: id,
        profile: prepared.profile,
        retail_tick,
        position_raw: entity.position_raw(),
        allocation: prepared.allocation,
        context: prepared.selected,
        continuation_id: NEXT_TERMINAL_ID.fetch_add(1, Ordering::Relaxed),
        deferred_destroy_entry: prepared.deferred_destroy_entry,
        restaged: prepared.restaged,
        radial_damage: prepared.radial_damage,
    };
    entity.current_behavior_context = RetailRuntimeValue::Known(Some(prepared.selected));
    entity.class49_death_runtime = Some(Class49DeathRuntime {
        receipt,
        phase: TerminalPhase::Issued,
    });
    let (scatter_count, scatter_classes) = prepared.scatter;
    // 440950's solo network step is a no-op; its independent surface/sound
    // suffix follows the type's BAF0 scatter branch.
    fx.emit_explode_with_ring_burst_raw(
        ExplodeWithRingBurstRequest {
            position_raw: receipt.position_raw,
            source_extent_raw: prepared.extent,
            sea_level_raw: resources
                .level_terrain()
                .map(|terrain| terrain.sea_level_raw()),
            logical_owner_entity_id: prepared.owner_id,
            logical_owner_entity_type: prepared.owner_type,
            scatter_count,
            scatter_classes,
            suppresses_impact_damage: prepared.flags & 0x8000_0000 != 0,
        },
        ParticleBirthContext::current_level(resources, retail_tick),
    );
    receipt
}

/// Authenticate the native source before committing health/dying/context.
/// Class1/49 is the direct alternate: there is no weighted-selector RNG word.
/// The returned receipt's caller must claim it, execute static then dynamic
/// radial damage synchronously, and finish only after that scan completes.
pub fn begin_class49_standard_death(
    manager: &mut EntityManager,
    id: u32,
    resources: &ResourceCache,
    fx: &mut WorldFx,
    retail_tick: u32,
) -> Result<Option<Class49TerminalReceipt>, Class49DeathBlock> {
    let Some(prepared) = prepare(manager, id, resources, Entry::Direct)? else {
        return Ok(None);
    };
    commit_prefix(manager, id, &prepared, fx);
    let receipt = install(manager, id, prepared, resources, fx, retail_tick);
    campaign_loss_epilogue(manager, id);
    Ok(Some(receipt))
}

/// A possessed body's alternate install, after its own 10C10 writes.
pub(crate) fn begin_possessed_class49_death(
    manager: &mut EntityManager,
    id: u32,
    resources: &ResourceCache,
    fx: &mut WorldFx,
    retail_tick: u32,
) -> Result<Class49TerminalReceipt, Class49DeathBlock> {
    let prepared = prepare(manager, id, resources, Entry::Possessed)?
        .ok_or(Class49DeathBlock::Runtime("possessed death"))?;
    let receipt = install(manager, id, prepared, resources, fx, retail_tick);
    campaign_loss_epilogue(manager, id);
    Ok(receipt)
}

fn campaign_loss_epilogue(manager: &mut EntityManager, id: u32) {
    // 10C10's epilogue (0x410CDE): a dying body with capability bit 0x20
    // reaches FUN_00456DB0, which only raises the campaign loss flag.
    if manager
        .iter_all()
        .find(|entity| entity.id == id)
        .is_some_and(|entity| entity.capability_flags & 0x20 != 0)
    {
        manager.request_campaign_loss();
    }
}

/// 10C10's prefix for a class63 carrier holding a carrying style. Every
/// install input is closed first; the caller then runs D040 and each install.
pub(crate) fn begin_carrying_class63_death(
    manager: &mut EntityManager,
    id: u32,
    resources: &ResourceCache,
    fx: &mut WorldFx,
) -> Result<bool, Class49DeathBlock> {
    let Some(prepared) = prepare(manager, id, resources, Entry::CarryingPrefix)? else {
        return Ok(false);
    };
    commit_prefix(manager, id, &prepared, fx);
    Ok(true)
}

/// AC60's dying 25660 on that carrier: C6B0 installs class63 again and BC90
/// bursts again, whether a previous BC90 finished or not.
pub(crate) fn reinstall_class63_alternate(
    manager: &mut EntityManager,
    id: u32,
    resources: &ResourceCache,
    fx: &mut WorldFx,
    retail_tick: u32,
) -> Result<Class49TerminalReceipt, Class49DeathBlock> {
    let prepared = prepare(manager, id, resources, Entry::Reinstall)?
        .ok_or(Class49DeathBlock::Runtime("class63 reinstall"))?;
    Ok(install(manager, id, prepared, resources, fx, retail_tick))
}

fn receipt_current(manager: &EntityManager, receipt: &Class49TerminalReceipt) -> bool {
    manager
        .main_base_abort_actor_observation(receipt.entity_id)
        .is_some_and(|observation| observation.lease == receipt.allocation)
        && manager
            .iter_all()
            .find(|e| e.id == receipt.entity_id)
            .is_some_and(|entity| {
                source_profile(entity) == Some(receipt.profile)
                    && entity.current_behavior_context
                        == RetailRuntimeValue::Known(Some(receipt.context))
                    && entity
                        .class49_death_runtime
                        .is_some_and(|runtime| runtime.receipt == *receipt)
            })
}

pub fn claim_class49_terminal(
    manager: &mut EntityManager,
    receipt: &Class49TerminalReceipt,
) -> bool {
    if !receipt_current(manager, receipt) {
        return false;
    }
    let entity = manager.entity_mut(receipt.entity_id).unwrap();
    if entity.position_raw() != receipt.position_raw {
        return false;
    }
    let runtime = entity.class49_death_runtime.as_mut().unwrap();
    if runtime.phase != TerminalPhase::Issued {
        return false;
    }
    runtime.phase = TerminalPhase::Claimed;
    true
}

pub(crate) fn active_terminal_receipt(
    manager: &EntityManager,
    receipt: &Class49TerminalReceipt,
) -> bool {
    receipt_current(manager, receipt)
        && manager
            .iter_all()
            .find(|e| e.id == receipt.entity_id)
            .is_some_and(|e| {
                e.class49_death_runtime
                    .is_some_and(|runtime| runtime.phase == TerminalPhase::Claimed)
            })
}

pub fn finish_class49_terminal(
    manager: &mut EntityManager,
    receipt: Class49TerminalReceipt,
    resources: &mut ResourceCache,
    fx: &mut WorldFx,
) -> Result<Class49TerminalCompletion, Class49DeathBlock> {
    finish_with_allocator(manager, receipt, resources, fx, &mut HostType60Allocator)
}

fn finish_with_allocator(
    manager: &mut EntityManager,
    receipt: Class49TerminalReceipt,
    resources: &mut ResourceCache,
    fx: &mut WorldFx,
    allocator: &mut impl Type60Allocator,
) -> Result<Class49TerminalCompletion, Class49DeathBlock> {
    use Class49DeathBlock as Block;
    if !receipt_current(manager, &receipt) {
        return Err(Block::TerminalReceipt);
    }
    let entity = manager.entity_mut(receipt.entity_id).unwrap();
    if entity.class49_death_runtime.unwrap().phase != TerminalPhase::Claimed {
        return Err(Block::TerminalReceipt);
    }
    entity.class49_death_runtime.as_mut().unwrap().phase = TerminalPhase::Finishing;
    // BAC0 and BD20 clear all slots only after BAF0's radial pass. Only
    // BD20 rereads cached source +08/+96 and attempts the ring allocation.
    let policy = receipt.profile.policy();
    if receipt.profile == NativeExplosionSourceProfile::PortableRadar {
        // A860's Primary destructor removes a deployed footprint after the
        // radial pass and before the Type60 ring; a failure keeps the tasks.
        crate::portable_radar::clear_all_tasks(entity, resources, &mut || {
            fx.next_shared_retail_random_u16()
        })
        .map_err(|_| Block::Runtime("radar coverage"))?;
    } else if policy != NativeExplosionPolicy::Class63 {
        for slot in ActorTaskSlot::IN_RETAIL_TICK_ORDER {
            entity.actor_tasks.clear_slot(slot);
        }
    }
    let position = entity.position_raw();
    let power_up = if policy == NativeExplosionPolicy::Class63 {
        // BC90 rereads +96..+9A and +88 after BAF0, ignores the remote bit,
        // and lets 4575A0 dispose the constructor's result either way.
        let birth = crate::native_type61::AutoPilotPowerUpBirth {
            carrier: receipt.allocation,
            carrier_type: receipt.profile.entity_type(),
            position_raw: position,
            payload_packed: entity
                .auto_pilot_payload_packed
                .ok_or(Block::Runtime("carrier +88 payload"))?,
        };
        let terrain = resources
            .level_terrain()
            .ok_or(Block::Runtime("power-up terrain"))?;
        Some(
            manager
                .append_auto_pilot_power_up(birth, terrain, receipt.retail_tick, fx)
                .map_err(Block::Runtime)?,
        )
    } else {
        None
    };
    let entity = manager.entity_mut(receipt.entity_id).unwrap();
    let ring = if policy != NativeExplosionPolicy::Class49
        || state_bits(entity, REMOTE_OWNED_STATE_BIT)? != 0
    {
        None
    } else {
        let terrain = resources
            .level_terrain()
            .ok_or(Block::Runtime("ring terrain"))?;
        Some(manager.construct_type60_exploding_ring_with_allocator(
            Type60ConstructionRequest::class49_at(position),
            terrain,
            fx,
            allocator,
        ))
    };
    let ring_owner = ring
        .and_then(Type60ConstructionOutcome::primary_task_lease)
        .map(Type60ExplodingRingProductionOwner::adopt);
    let entity = manager.entity_mut(receipt.entity_id).unwrap();
    let state = entity.collision.state_flags_at_0x08;
    if receipt.restaged {
        let entity = manager
            .iter_all()
            .find(|e| e.id == receipt.entity_id)
            .unwrap();
        if !own_terminal_pending(manager, receipt.entity_id, entity) {
            return Err(Block::Runtime("deferred destroy owner changed"));
        }
    } else if manager
        .preflight_main_base_deferred_destroy_entry(receipt.entity_id, state)
        .map_err(Block::DeferredDestroyCustody)?
        != receipt.deferred_destroy_entry
    {
        return Err(Block::Runtime("deferred destroy owner changed"));
    }
    let entity = manager.entity_mut(receipt.entity_id).unwrap();
    entity.class49_death_runtime.as_mut().unwrap().phase = TerminalPhase::Finished;
    // 10B70 is idempotent across the retail shared pending bit/count. A
    // same-frame Type61 pickup keeps its earlier deferred-splice owner, and a
    // second class63 BC90 finds its own first staging.
    if !receipt.restaged {
        manager
            .commit_main_base_deferred_destroy(receipt.entity_id, receipt.deferred_destroy_entry);
    }
    Ok(Class49TerminalCompletion {
        ring,
        ring_owner,
        power_up,
    })
}

#[cfg(test)]
mod tests;
