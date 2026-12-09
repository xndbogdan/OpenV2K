//! Native ordinary Type38/Type129/Type119 Aimless and Search shooters.
//!
//! The Section-12 rows carry A/B/C/D/E/H/K/L, an Always class5 Move About
//! Aimlessly choice and a class7 Search And Attack choice, with method10 Aim.
//! They run the shared ground host's mover, tasks and contacts.
//! Type129 is Type38's row apart from a silent emitter, no target-warning
//! sound, axis +04 and alternate class63; Type38's alternate is class1.
//! Type119 (world 46, model1161) is the same shape with its own data: an
//! Always class7 choice, four Sub-H legs whose completed steps play sound 90,
//! `+C0` 0x439 (D920's generic crush) and armour that only channel 3 hurts.
//! Type32 (world 32, model1098) is Type119's data with its own mass, health,
//! armour no hit reaches, a six-second surface breath and a third choice:
//! BeaconNearby (rule11, `16570`) Follow Beacons33.
//! Type2 (world 47, model1168) owns K without L: Always Defecate Virus4 and
//! Move About Aimlessly5, UnderAttack Search7, fourteen H legs, and a
//! method25 gun whose shots are Type69 tractor beams
//! ([`crate::native_type69`]).
//! Type107 (world 31, model24) and Type121 (worlds 26/31/40, model28) own L
//! without K or H: Always Search7, and BaddieNearby (rule7) or BaseNearby
//! (rule12) class29, whose D190 stops them and runs the gun-turret task
//! ([`turret`]) with their method18/method13 guns. Their alternate is
//! class49.
//! Every death is the shared class49 terminal (BAF0, then BAC0 or BC90).

pub mod aim;
pub(crate) mod cargo;
pub(crate) mod construction;
pub mod contact;
pub mod impact;
pub(crate) mod profile;
mod tasks;
pub(crate) mod turret;
pub(crate) use construction::{publish_authored_type38, Type38AuthoredConstructionRequest};
#[cfg(test)]
mod tests;
#[cfg(test)]
mod type107_tests;
#[cfg(test)]
mod type2_tests;

use crate::{
    common_mover::sub_d::{Type9SubDFrameOwner, Type9SubDRuntime},
    entity::{Entity, EntityManager},
    entity_behavior::{BehaviorContextRuntime, BehaviorSelection},
    entity_collision_state::{EntityTypeRuntimeMetadata, RetailRuntimeValue},
    generic_projectile_emitter::GenericEmitterRuntime,
    intro2_common_mover::{Intro2KlComponents, Intro2KlConstructionError},
    main_base_abort::MainBaseAbortActorLease,
    native_ground_actor as shared,
    resource_cache::ResourceCache,
    world_fx::WorldFx,
};
use v2k_formats::collision::{BehaviorChoice, CommonAxisDescriptor, ProjectileEmitterDescriptor};

pub(crate) const MODEL: usize = 1131;
pub(crate) const HEALTH: i32 = 15_000;
pub(crate) const TOPOLOGY: crate::entity_collision_state::CommonMoverComponentTopology =
    crate::intro2_common_mover::ABCDEHKL_TOPOLOGY;
/// `+C0` 0x39: E640, drag, D4A0 ground and no terrain/water lane. No 0x400:
/// D920 never runs the generic crush.
pub(crate) const DEFAULT_FLAGS: u32 = 0x39;
/// Type119's `+C0` adds 0x400: D920 runs the generic crush.
pub(crate) const TYPE119_DEFAULT_FLAGS: u32 = 0x439;
pub(crate) const TYPE119_CHOICES: [BehaviorChoice; 2] = [
    BehaviorChoice {
        weight_rule_id: 1,
        weight_multiplier: 1,
        behavior_class_id: 5,
    },
    BehaviorChoice {
        weight_rule_id: 1,
        weight_multiplier: 1,
        behavior_class_id: 7,
    },
];
pub(crate) const TYPE32_CHOICES: [BehaviorChoice; 3] = [
    TYPE119_CHOICES[0],
    TYPE119_CHOICES[1],
    BehaviorChoice {
        weight_rule_id: 11,
        weight_multiplier: 5,
        behavior_class_id: 33,
    },
];
pub(crate) const TYPE2_CHOICES: [BehaviorChoice; 3] = [
    BehaviorChoice {
        weight_rule_id: 1,
        weight_multiplier: 1,
        behavior_class_id: 4,
    },
    BehaviorChoice {
        weight_rule_id: 1,
        weight_multiplier: 1,
        behavior_class_id: 5,
    },
    BehaviorChoice {
        weight_rule_id: 2,
        weight_multiplier: 1,
        behavior_class_id: 7,
    },
];
/// Search7 always; class29 by BaddieNearby x10 or BaseNearby x32000.
pub(crate) const TYPE107_CHOICES: [BehaviorChoice; 3] = [
    BehaviorChoice {
        weight_rule_id: 1,
        weight_multiplier: 1,
        behavior_class_id: 7,
    },
    BehaviorChoice {
        weight_rule_id: 7,
        weight_multiplier: 10,
        behavior_class_id: 29,
    },
    BehaviorChoice {
        weight_rule_id: 12,
        weight_multiplier: 32_000,
        behavior_class_id: 29,
    },
];
pub(crate) const CHOICES: [BehaviorChoice; 2] = [
    BehaviorChoice {
        weight_rule_id: 1,
        weight_multiplier: 1,
        behavior_class_id: 5,
    },
    BehaviorChoice {
        weight_rule_id: 6,
        weight_multiplier: 5,
        behavior_class_id: 7,
    },
];
pub(crate) const EMITTER: ProjectileEmitterDescriptor = ProjectileEmitterDescriptor {
    projectile_method: 10,
    random_interval_us: 600_000,
    spread_raw: 256,
    aim_threshold_raw: 4000,
    speed_override_raw: 1500,
    target_axis_tolerance_raw: 5120,
    sound_id: 82,
    raw_word_at_0x12: 122,
    alternate_emitter_raw: 0,
    stochastic_gate_mode: 0,
    auxiliary_command: 0,
    variable_bindings: [0; 4],
};

/// Section-12 rows sharing this owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type38Row {
    /// Worlds 42/43, alternate class1.
    Type38,
    /// World 41 power-up carriers, alternate class63.
    Type129,
    /// World 46's model1161 walkers, alternate class1.
    Type119,
    /// World 32's model1098 walkers, alternate class1.
    Type32,
    /// World 47's model1168 tractor-beam walkers, alternate class1.
    Type2,
    /// World 31's model24 mobile turrets: method18, alternate class49.
    Type107,
    /// Worlds 26/31/40's model28 mobile turrets: method13, alternate class49.
    Type121,
}

impl Type38Row {
    pub const fn from_entity_type(entity_type: u32) -> Option<Self> {
        match entity_type {
            38 => Some(Self::Type38),
            129 => Some(Self::Type129),
            119 => Some(Self::Type119),
            32 => Some(Self::Type32),
            2 => Some(Self::Type2),
            107 => Some(Self::Type107),
            121 => Some(Self::Type121),
            _ => None,
        }
    }
    pub const fn entity_type(self) -> u32 {
        match self {
            Self::Type38 => 38,
            Self::Type129 => 129,
            Self::Type119 => 119,
            Self::Type32 => 32,
            Self::Type2 => 2,
            Self::Type107 => 107,
            Self::Type121 => 121,
        }
    }
    /// The mobile turrets' class29 runs the gun-turret task.
    pub const fn turrets(self) -> bool {
        matches!(self, Self::Type107 | Self::Type121)
    }
    pub const fn model(self) -> usize {
        match self {
            Self::Type38 | Self::Type129 => MODEL,
            Self::Type119 => 1161,
            Self::Type32 => 1098,
            Self::Type2 => 1168,
            Self::Type107 => 24,
            Self::Type121 => 28,
        }
    }
    pub const fn health(self) -> i32 {
        match self {
            Self::Type38 | Self::Type129 => HEALTH,
            Self::Type119 => 20_000,
            Self::Type32 => 10_000,
            Self::Type2 => 4000,
            Self::Type107 => 6000,
            Self::Type121 => 30_000,
        }
    }
    /// 104B0's capability word: the turrets' 0x1004, everyone else's 8.
    /// D190 swaps a turret's 0x1004 for 8 when it enters class29 infected.
    pub const fn capability(self) -> u32 {
        if self.turrets() {
            0x1004
        } else {
            8
        }
    }
    pub const fn default_flags(self) -> u32 {
        match self {
            Self::Type38 | Self::Type129 | Self::Type2 => DEFAULT_FLAGS,
            Self::Type119 | Self::Type32 => TYPE119_DEFAULT_FLAGS,
            // 0x8000 over Type38's 0x39.
            Self::Type107 | Self::Type121 => 0x8039,
        }
    }
    pub const fn choices(self) -> &'static [BehaviorChoice] {
        match self {
            Self::Type38 | Self::Type129 => &CHOICES,
            Self::Type119 => &TYPE119_CHOICES,
            Self::Type32 => &TYPE32_CHOICES,
            Self::Type2 => &TYPE2_CHOICES,
            Self::Type107 | Self::Type121 => &TYPE107_CHOICES,
        }
    }
    /// 09A80 allocates one 0x3C-byte Sub-H record per authored leg.
    pub const fn sub_h_records(self) -> usize {
        match self {
            Self::Type38 | Self::Type129 => 8,
            Self::Type119 | Self::Type32 => 4,
            Self::Type2 => 14,
            Self::Type107 | Self::Type121 => 0,
        }
    }
    /// Type2's 09A80 allocates K without L.
    pub const fn topology(self) -> crate::entity_collision_state::CommonMoverComponentTopology {
        match self {
            Self::Type2 => crate::intro2_common_mover::ABCDEHK_TOPOLOGY,
            Self::Type107 | Self::Type121 => crate::intro2_common_mover::ABCDEL_TOPOLOGY,
            _ => TOPOLOGY,
        }
    }
    /// 24E30 copies this sound into Sub-E; Type129's emitter is silent.
    pub const fn emitter(self) -> ProjectileEmitterDescriptor {
        match self {
            Self::Type38 => EMITTER,
            Self::Type129 => ProjectileEmitterDescriptor {
                sound_id: 0,
                ..EMITTER
            },
            Self::Type119 | Self::Type32 => ProjectileEmitterDescriptor {
                random_interval_us: 800_000,
                aim_threshold_raw: 8000,
                target_axis_tolerance_raw: 3840,
                raw_word_at_0x12: 48,
                ..EMITTER
            },
            // Method25 births a Type69 beam at the table's speed 1.
            Self::Type2 => ProjectileEmitterDescriptor {
                projectile_method: 25,
                random_interval_us: 400_000,
                spread_raw: 256,
                aim_threshold_raw: 30_000,
                speed_override_raw: 0,
                target_axis_tolerance_raw: 3072,
                sound_id: 8,
                raw_word_at_0x12: 0,
                ..EMITTER
            },
            // E +17 appends method15 after each shot; +19/+1A bind bank
            // words 3/4 as the joints 24EE0 flags.
            Self::Type107 => ProjectileEmitterDescriptor {
                projectile_method: 18,
                random_interval_us: 500_000,
                spread_raw: 4000,
                aim_threshold_raw: 4000,
                speed_override_raw: 2000,
                target_axis_tolerance_raw: 2560,
                sound_id: 88,
                raw_word_at_0x12: 16,
                alternate_emitter_raw: 0,
                stochastic_gate_mode: 0,
                auxiliary_command: 1,
                variable_bindings: [2, 3, 4, 0],
            },
            Self::Type121 => ProjectileEmitterDescriptor {
                projectile_method: 13,
                sound_id: 77,
                raw_word_at_0x12: 8,
                ..Self::Type107.emitter()
            },
        }
    }
    /// 09A80 binds E +19/+1A (runtime +00/+04) to bank words.
    pub const fn joint_bindings(self) -> [Option<u64>; 2] {
        if self.turrets() {
            [Some(3), Some(4)]
        } else {
            [None; 2]
        }
    }
    pub const fn target_warning_sound(self) -> Option<u16> {
        match self {
            Self::Type38 => Some(87),
            Self::Type129
            | Self::Type119
            | Self::Type32
            | Self::Type2
            | Self::Type107
            | Self::Type121 => None,
        }
    }
    pub const fn axis(self) -> CommonAxisDescriptor {
        if self.turrets() {
            return CommonAxisDescriptor {
                strict_axis_limit_raw: 5120,
                raw_word_at_0x04: 26,
            };
        }
        CommonAxisDescriptor {
            strict_axis_limit_raw: 3840,
            raw_word_at_0x04: match self {
                Self::Type38 => 3109,
                Self::Type129 => 3073,
                Self::Type119 | Self::Type32 => 3077,
                Self::Type2 | Self::Type107 | Self::Type121 => 1,
            },
        }
    }
    pub const fn alternate_behavior_class(self) -> u32 {
        match self {
            Self::Type38 | Self::Type119 | Self::Type32 | Self::Type2 => 1,
            Self::Type129 => 63,
            Self::Type107 | Self::Type121 => 49,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type38Runtime {
    pub(crate) row: Type38Row,
    pub(crate) allocation: MainBaseAbortActorLease,
    /// None for a zeroed (Hive) birth record.
    pub(crate) spawn_index: Option<usize>,
    pub(crate) anchor_raw: [i16; 3],
    pub(crate) sub_d_runtime: Type9SubDRuntime,
    pub(crate) sub_d_owner: Type9SubDFrameOwner,
    pub(crate) sub_e_runtime: GenericEmitterRuntime,
    pub(crate) kl_components: Intro2KlComponents,
}

impl Type38Runtime {
    pub const fn row(&self) -> Type38Row {
        self.row
    }
    pub const fn allocation(&self) -> MainBaseAbortActorLease {
        self.allocation
    }
    pub fn publish_model_variables(&self, vars: &mut v2k_formats::models::AnimVars) {
        self.kl_components.publish_model_variables(vars);
    }
}

pub type Type38Owner = shared::NativeGroundActorOwner<profile::Type38Profile>;
pub type Type129Owner = shared::NativeGroundActorOwner<profile::Type129Profile>;
pub type Type119Owner = shared::NativeGroundActorOwner<profile::Type119Profile>;
pub type Type32Owner = shared::NativeGroundActorOwner<profile::Type32Profile>;
pub type Type2Owner = shared::NativeGroundActorOwner<profile::Type2Profile>;
pub type Type107Owner = shared::NativeGroundActorOwner<profile::Type107Profile>;
pub type Type121Owner = shared::NativeGroundActorOwner<profile::Type121Profile>;
pub type Type38Outcome = shared::NativeGroundActorOutcome;

/// One scheduler entry for every row; each keeps its own framework profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type38FamilyOwner {
    Type38(Type38Owner),
    Type129(Type129Owner),
    Type119(Type119Owner),
    Type32(Type32Owner),
    Type2(Type2Owner),
    Type107(Type107Owner),
    Type121(Type121Owner),
}

macro_rules! each_owner {
    ($self:expr, $owner:ident => $body:expr) => {
        match $self {
            Type38FamilyOwner::Type38($owner) => $body,
            Type38FamilyOwner::Type129($owner) => $body,
            Type38FamilyOwner::Type119($owner) => $body,
            Type38FamilyOwner::Type32($owner) => $body,
            Type38FamilyOwner::Type2($owner) => $body,
            Type38FamilyOwner::Type107($owner) => $body,
            Type38FamilyOwner::Type121($owner) => $body,
        }
    };
}

impl Type38FamilyOwner {
    pub fn adopt(manager: &EntityManager, id: u32) -> Result<Self, shared::NativeGroundActorBlock> {
        match manager
            .iter_all()
            .find(|entity| entity.id == id)
            .and_then(type38_row)
        {
            Some(Type38Row::Type38) => Type38Owner::adopt(manager, id).map(Self::Type38),
            Some(Type38Row::Type129) => Type129Owner::adopt(manager, id).map(Self::Type129),
            Some(Type38Row::Type119) => Type119Owner::adopt(manager, id).map(Self::Type119),
            Some(Type38Row::Type32) => Type32Owner::adopt(manager, id).map(Self::Type32),
            Some(Type38Row::Type2) => Type2Owner::adopt(manager, id).map(Self::Type2),
            Some(Type38Row::Type107) => Type107Owner::adopt(manager, id).map(Self::Type107),
            Some(Type38Row::Type121) => Type121Owner::adopt(manager, id).map(Self::Type121),
            None => Err(shared::NativeGroundActorBlock::Allocation),
        }
    }
    pub const fn entity_id(self) -> u32 {
        each_owner!(self, owner => owner.entity_id())
    }
    pub(crate) const fn actor_lease(self) -> MainBaseAbortActorLease {
        each_owner!(self, owner => owner.actor_lease())
    }
    pub(crate) const fn has_pending_prefix(self) -> bool {
        each_owner!(self, owner => owner.has_pending_prefix())
    }
    pub(crate) fn park_external_prefix(&mut self) {
        each_owner!(self, owner => owner.park_external_prefix())
    }
    pub(crate) const fn fork_for_main_base_abort_transaction(self) -> Self {
        self
    }
    pub(crate) fn completed_mutation_boundary(self, manager: &EntityManager) -> bool {
        each_owner!(self, owner => owner.completed_mutation_boundary(manager))
    }
}

pub struct Type38FamilyTick {
    pub outcome: Type38Outcome,
    pub retained_owner: Option<Type38FamilyOwner>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Type38Publication {
    pub selection: BehaviorSelection,
    pub selector_word: u32,
    pub player_nearby: bool,
    pub initializer_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type38Block {
    Identity,
    Metadata,
    ComponentStorage,
    Kl(Intro2KlConstructionError),
    Prefix,
    AlreadyPublished,
    Runtime(&'static str),
    Ground(shared::NativeGroundActorBlock),
}

pub struct Type38Frame<'a> {
    pub resources: &'a mut ResourceCache,
    pub world_fx: &'a mut WorldFx,
    pub elapsed_micros: u32,
    pub retail_tick: u32,
    /// The turrets' 425160 hands 4147A0's infected firing hint to the lent
    /// notifications.
    pub notification_phase: crate::gameplay_notifications::GameplayNotificationPhase,
    /// E370's 162B0 runs the class49 terminal inside the tick.
    pub terminal: shared::NativeGroundTerminalWorld<'a>,
}

pub fn tick_type38_family(
    manager: &mut EntityManager,
    owner: Type38FamilyOwner,
    frame: Type38Frame<'_>,
) -> Type38FamilyTick {
    let shared_frame = shared::NativeGroundActorFrame {
        resources: shared::NativeGroundResources::Mutable(frame.resources),
        world_fx: frame.world_fx,
        elapsed_micros: frame.elapsed_micros,
        retail_tick: frame.retail_tick,
        capture: match owner {
            Type38FamilyOwner::Type107(_) | Type38FamilyOwner::Type121(_) => {
                shared::NativeCaptureDispatch::Turret {
                    notification_phase: frame.notification_phase,
                }
            }
            _ => shared::NativeCaptureDispatch::NoCapture,
        },
        terminal: Some(frame.terminal),
    };
    // No row has a class12 publication: a terminal death, from a hit or
    // E370's lifecycle, leaves no replacement owner.
    macro_rules! tick {
        ($owner:expr, $variant:ident) => {{
            let tick = shared::tick_native_ground_actor(manager, $owner, shared_frame);
            debug_assert!(tick.replacement_terminal.is_none());
            Type38FamilyTick {
                outcome: tick.outcome,
                retained_owner: tick.retained_owner.map(Type38FamilyOwner::$variant),
            }
        }};
    }
    match owner {
        Type38FamilyOwner::Type38(owner) => tick!(owner, Type38),
        Type38FamilyOwner::Type129(owner) => tick!(owner, Type129),
        Type38FamilyOwner::Type119(owner) => tick!(owner, Type119),
        Type38FamilyOwner::Type32(owner) => tick!(owner, Type32),
        Type38FamilyOwner::Type2(owner) => tick!(owner, Type2),
        Type38FamilyOwner::Type107(owner) => tick!(owner, Type107),
        Type38FamilyOwner::Type121(owner) => tick!(owner, Type121),
    }
}

pub(crate) fn allocation_authenticates(entity: &Entity) -> bool {
    entity
        .native_type38_runtime
        .as_ref()
        .is_some_and(|runtime| {
            entity.active
                && entity.entity_type == runtime.row.entity_type()
                && entity.id == runtime.allocation.entity_id
                && entity.authored_spawn_index == runtime.spawn_index
                && entity.model_slots == [Some(runtime.row.model()); 4]
                && (entity.capability_flags == runtime.row.capability()
                    || (runtime.row.turrets() && entity.capability_flags == 8))
        })
}

pub(crate) fn manager_allocation_authenticates(manager: &EntityManager, id: u32) -> bool {
    let Some(entity) = manager.iter_all().find(|entity| entity.id == id) else {
        return false;
    };
    allocation_authenticates(entity)
        && manager
            .main_base_abort_actor_observation(id)
            .is_some_and(|observation| {
                observation.lease == entity.native_type38_runtime.as_ref().unwrap().allocation
            })
}

/// The authenticated row of a Type38-family allocation.
pub(crate) fn type38_row(entity: &Entity) -> Option<Type38Row> {
    allocation_authenticates(entity)
        .then(|| {
            entity
                .native_type38_runtime
                .as_ref()
                .map(|runtime| runtime.row)
        })
        .flatten()
}

/// Model1131's eight legs (Type38/Type129).
const MODEL1131_SUB_H: [([u16; 3], [u8; 4]); 8] = [
    ([4, 34, 42], [1, 2, 3, 3]),
    ([5, 35, 43], [0, 2, 3, 3]),
    ([10, 36, 44], [0, 1, 3, 3]),
    ([11, 37, 45], [0, 1, 2, 2]),
    ([16, 38, 46], [5, 6, 7, 7]),
    ([17, 39, 47], [4, 6, 7, 7]),
    ([22, 40, 48], [4, 5, 7, 7]),
    ([23, 41, 49], [4, 5, 6, 6]),
];
/// Model1161's four legs (Type119), stepping in diagonal pairs.
const MODEL1161_SUB_H: [([u16; 3], [u8; 4]); 4] = [
    ([24, 26, 28], [1, 1, 2, 2]),
    ([25, 27, 29], [0, 0, 3, 3]),
    ([28, 32, 34], [0, 0, 3, 3]),
    ([29, 33, 35], [1, 1, 2, 2]),
];

/// Model1168's fourteen legs (Type2).
const MODEL1168_SUB_H: [([u16; 3], [u8; 4]); 14] = [
    ([2, 54, 60], [1, 2, 3, 4]),
    ([3, 55, 61], [0, 2, 3, 5]),
    ([52, 56, 62], [0, 1, 4, 5]),
    ([53, 57, 63], [0, 1, 4, 5]),
    ([0, 58, 64], [2, 5, 6, 7]),
    ([1, 59, 65], [1, 2, 3, 4]),
    ([44, 46, 54], [7, 8, 9, 9]),
    ([45, 47, 55], [6, 8, 9, 9]),
    ([20, 48, 56], [6, 7, 9, 9]),
    ([21, 49, 57], [6, 7, 8, 8]),
    ([42, 50, 58], [12, 12, 13, 13]),
    ([43, 51, 59], [10, 12, 13, 13]),
    ([30, 52, 60], [10, 11, 13, 13]),
    ([31, 53, 61], [10, 11, 12, 12]),
];

/// The Section-12 words each row authors beyond its shared shape.
struct RowRecord {
    model_variable_count: u32,
    surface_selectors: [u8; 2],
    mass_raw: u16,
    damage: crate::damage::DamageProfile,
    surface_lifetime_ms: u32,
    payloads: crate::entity_collision_state::CommonMoverGklPayloads,
    sub_a: v2k_formats::collision::SubAPropulsionDescriptor,
    sub_b: v2k_formats::collision::SubBLateralDescriptor,
    sub_c: v2k_formats::collision::SubCLiftDescriptor,
    sub_d: v2k_formats::collision::SubDSteeringDescriptor,
    death_sound: Option<u16>,
    hit_sound: Option<u16>,
    sub_h_completion_sound: Option<u16>,
    sub_h_phase_rate_raw: i32,
    sub_h: &'static [([u16; 3], [u8; 4])],
}

fn row_record(row: Type38Row) -> RowRecord {
    use crate::common_mover::sub_d::{NATIVE_TYPE119_SUB_D, NATIVE_TYPE38_SUB_D};
    use crate::damage::DamageProfile;
    use crate::entity_collision_state::CommonMoverGklPayloads;
    use v2k_formats::collision::{
        SubAPropulsionDescriptor, SubBLateralDescriptor, SubCLiftDescriptor,
    };
    let sub_c = SubCLiftDescriptor {
        base_clearance_raw: 150,
        lift_range_raw: 75,
        strength_raw: 0x300000,
        near_boost_range_raw: 100,
        damping_range_raw: 200,
        surface_mode_raw: 0,
        offset_sample_raw: 0,
        reserved_at_0x0e: [0; 2],
    };
    match row {
        Type38Row::Type107 | Type38Row::Type121 => RowRecord {
            model_variable_count: 4,
            surface_selectors: [0, 0],
            mass_raw: 100,
            damage: if row == Type38Row::Type107 {
                DamageProfile {
                    thresholds_raw: [0, 6000, 200, 0, 200, 0, 0],
                    multipliers_q8: [0, 256, 256, 512, 128, 0, 64],
                }
            } else {
                DamageProfile {
                    thresholds_raw: [0, 8000, 2000, 500, 200, 0, 0],
                    multipliers_q8: [0, 256, 256, 512, 128, 0, 64],
                }
            },
            surface_lifetime_ms: 0,
            payloads: CommonMoverGklPayloads {
                sub_g: None,
                sub_k: None,
                sub_l: Some([1, 2, 64, 31, 64, 31]),
            },
            sub_a: SubAPropulsionDescriptor {
                acceleration_raw: 1500,
                overspeed_correction_raw: -3000,
                target_speed_base_raw: 500,
            },
            sub_b: SubBLateralDescriptor {
                projection_threshold_rate_raw: 100_000,
                correction_rate_raw: 100_000,
            },
            // Mode1: the waved sea counts as ground.
            sub_c: SubCLiftDescriptor {
                base_clearance_raw: 100,
                surface_mode_raw: 1,
                ..sub_c
            },
            sub_d: crate::common_mover::sub_d::NATIVE_TYPE107_SUB_D,
            death_sound: None,
            hit_sound: None,
            sub_h_completion_sound: None,
            sub_h_phase_rate_raw: 0,
            sub_h: &[],
        },
        Type38Row::Type2 => RowRecord {
            model_variable_count: 2,
            surface_selectors: [0, 0],
            mass_raw: 100,
            damage: DamageProfile {
                thresholds_raw: [0, 8000, 6000, 5000, 200, 0, 0],
                multipliers_q8: [0, 256, 256, 128, 128, 512, 0],
            },
            surface_lifetime_ms: 0,
            payloads: CommonMoverGklPayloads {
                sub_g: None,
                sub_k: Some([1, 2]),
                sub_l: None,
            },
            sub_a: SubAPropulsionDescriptor {
                acceleration_raw: 1500,
                overspeed_correction_raw: -3000,
                target_speed_base_raw: 200,
            },
            sub_b: SubBLateralDescriptor {
                projection_threshold_rate_raw: 10_000,
                correction_rate_raw: 10_000,
            },
            sub_c: SubCLiftDescriptor {
                base_clearance_raw: 75,
                ..sub_c
            },
            sub_d: NATIVE_TYPE38_SUB_D,
            death_sound: None,
            hit_sound: None,
            sub_h_completion_sound: None,
            sub_h_phase_rate_raw: 0x2000_0000,
            sub_h: &MODEL1168_SUB_H,
        },
        Type38Row::Type38 | Type38Row::Type129 => RowRecord {
            model_variable_count: 4,
            surface_selectors: [1, 0],
            mass_raw: 100,
            damage: DamageProfile {
                thresholds_raw: [0, 10_000, 5000, 10_000, 200, 500, 0],
                multipliers_q8: [0, 128, 128, 128, 128, 512, 0],
            },
            surface_lifetime_ms: 500,
            payloads: CommonMoverGklPayloads {
                sub_g: None,
                sub_k: Some([4, 3]),
                sub_l: Some([1, 2, 64, 31, 160, 15]),
            },
            sub_a: SubAPropulsionDescriptor {
                acceleration_raw: 1500,
                overspeed_correction_raw: -3000,
                target_speed_base_raw: 300,
            },
            sub_b: SubBLateralDescriptor {
                projection_threshold_rate_raw: 100_000,
                correction_rate_raw: 100_000,
            },
            sub_c,
            sub_d: NATIVE_TYPE38_SUB_D,
            death_sound: Some(75),
            hit_sound: Some(82),
            sub_h_completion_sound: None,
            sub_h_phase_rate_raw: 0x2000_0000,
            sub_h: &MODEL1131_SUB_H,
        },
        Type38Row::Type32 => RowRecord {
            mass_raw: 600,
            // Every channel's multiplier is zero: no hit reaches its health.
            damage: DamageProfile {
                thresholds_raw: [0, 10_000, 10_000, 10_000, 200, 0, 0],
                multipliers_q8: [0; 7],
            },
            surface_lifetime_ms: 6000,
            ..row_record(Type38Row::Type119)
        },
        Type38Row::Type119 => RowRecord {
            model_variable_count: 4,
            surface_selectors: [1, 0],
            mass_raw: 500,
            // Only channel 3 reaches its health.
            damage: DamageProfile {
                thresholds_raw: [0, 10_000, 5000, 25_000, 200, 0, 0],
                multipliers_q8: [0, 0, 0, 256, 0, 0, 0],
            },
            surface_lifetime_ms: 2000,
            payloads: CommonMoverGklPayloads {
                sub_g: None,
                sub_k: Some([3, 4]),
                sub_l: Some([2, 1, 64, 31, 160, 15]),
            },
            sub_a: SubAPropulsionDescriptor {
                acceleration_raw: 1500,
                overspeed_correction_raw: -3000,
                target_speed_base_raw: 350,
            },
            sub_b: SubBLateralDescriptor {
                projection_threshold_rate_raw: 10_000,
                correction_rate_raw: 10_000,
            },
            sub_c: SubCLiftDescriptor {
                base_clearance_raw: 75,
                lift_range_raw: 50,
                ..sub_c
            },
            sub_d: NATIVE_TYPE119_SUB_D,
            death_sound: None,
            hit_sound: None,
            sub_h_completion_sound: Some(90),
            sub_h_phase_rate_raw: 0x1000_0000,
            sub_h: &MODEL1161_SUB_H,
        },
    }
}

/// Authenticate a canonical Section-12 row and its H/K/L bindings.
pub(crate) fn authenticate_metadata(
    row: Type38Row,
    metadata: &EntityTypeRuntimeMetadata,
) -> Result<(), Type38Block> {
    use crate::entity_collision_state::CommonWorldEffectProfile;
    use RetailRuntimeValue::Known;
    let Some(initializer) = &metadata.initializer else {
        return Err(Type38Block::Metadata);
    };
    let record = row_record(row);
    // The turrets' 09A80 allocates no H.
    let h_matches = match &metadata.sub_h_external_frame_descriptor {
        Known(None) => record.sub_h.is_empty(),
        Known(Some(h)) => {
            !record.sub_h.is_empty()
                && h.completion_sound_id == record.sub_h_completion_sound
                && h.records.len() == record.sub_h.len()
                && h.records
                    .iter()
                    .zip(record.sub_h)
                    .all(|(authored, (refs, dependencies))| {
                        authored.phase_rate_raw == record.sub_h_phase_rate_raw
                            && authored.resolver_flags_raw == 0x2000_0000
                            && authored.axis_mode_raw == 0
                            && authored.vertex_refs == *refs
                            && authored.dependencies == *dependencies
                    })
        }
        _ => false,
    };
    if metadata.model_slots != [row.model() as u16; 4]
        || metadata.model_variable_count_raw != Known(record.model_variable_count)
        || metadata.mass_raw != record.mass_raw
        || metadata.capability_flags != row.capability()
        || metadata.initial_health_raw != Some(row.health())
        || metadata.damage_profile != Some(record.damage)
        || metadata.common_world_effects
            != Known(CommonWorldEffectProfile {
                surface_selectors: record.surface_selectors,
                surface_lifetime_ms: record.surface_lifetime_ms,
                low_health_effect_words: [0; 3],
            })
        || metadata.common_mover_topology != Known(row.topology())
        || metadata.common_mover_gkl_payloads != Known(record.payloads)
        || Intro2KlComponents::from_native_constructor(metadata).is_err()
        || metadata.sub_a_propulsion_descriptor != Known(Some(record.sub_a))
        || metadata.sub_b_lateral_descriptor != Known(Some(record.sub_b))
        || metadata.sub_c_lift_descriptor != Known(Some(record.sub_c))
        || metadata.sub_d_steering_descriptor != Known(Some(record.sub_d))
        || metadata.projectile_emitter_descriptor != Known(Some(row.emitter()))
        || metadata.sub_f_swimming_descriptor != Known(None)
        || metadata.sub_j_attachment_descriptor != Known(None)
        || metadata.actor_animation_descriptor != Known(None)
        || metadata.status_component_descriptor != Known(None)
        || metadata.sub_n_payload.is_some()
        || metadata.terrain_contact_task_lifetime_ms != Known(0)
        || metadata.constructor_sound_attachment_id != Known(None)
        || metadata.death_sound_id != Known(record.death_sound)
        || metadata.accepted_hit_presentation_sound_id != Known(record.hit_sound)
        || metadata.target_warning_sound_id != Known(row.target_warning_sound())
        || initializer.initializer_state_flags_raw != row.default_flags()
        || initializer.common_axis_descriptor != row.axis()
        || initializer.behavior_choices.as_ref() != row.choices()
        || initializer.behavior_rule_ref != 1
        || initializer.alternate_behavior_class_ref != row.alternate_behavior_class()
        || !h_matches
    {
        return Err(Type38Block::Metadata);
    }
    Ok(())
}
