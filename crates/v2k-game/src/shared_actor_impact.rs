//! Shared native actor particle entry, independent of scene identity.

pub mod type47;
pub use crate::intro2_type53::impact::{Intro2Type53ImpactBlock, Intro2Type53ImpactOutcome};
pub use crate::intro2_type58::impact::{Intro2Type58ImpactBlock, Intro2Type58ImpactOutcome};
use crate::intro2_type8::NativeWorkerProfile;
pub use crate::native_type122::impact::{Type122ImpactBlock, Type122ImpactOutcome};
pub use crate::native_type123::impact::{NativeType123ImpactBlock, NativeType123ImpactOutcome};
pub use crate::native_type30::impact::{Type30ImpactBlock, Type30ImpactOutcome};
pub use crate::native_type40::impact::{Type40ImpactBlock, Type40ImpactOutcome};
pub use crate::native_type56::impact::{Type56ImpactBlock, Type56ImpactOutcome};
pub use crate::native_type86::impact::{NativeType86ImpactBlock, NativeType86ImpactOutcome};
use crate::native_type86::NativeFourChoiceProfile;
pub use crate::shared_fish::impact::{SharedFishImpactBlock, SharedFishImpactOutcome};

use crate::{
    entity::EntityManager,
    gameplay_notifications::GameplayNotifications,
    resource_cache::ResourceCache,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    world_fx::{ParticleEntityImpact, WorldFx},
};

pub struct SharedActorImpactFrame<'a> {
    pub resources: &'a ResourceCache,
    pub entities: &'a mut EntityManager,
    pub world_fx: &'a mut WorldFx,
    pub scheduler: &'a mut SpecializedActorTaskScheduler,
    pub notifications: &'a mut GameplayNotifications,
    pub retail_tick: u32,
}

#[derive(Debug)]
pub enum SharedActorImpactOutcome {
    /// 11320 requires the target's exact vtable+1C and current style+24.
    /// A target without a retained native hit owner cannot use generic damage.
    UnsupportedCuredTarget {
        entity_type: u32,
    },
    /// An 11180 hit on a body no owner here holds.
    UnsupportedStaticRouteTarget {
        entity_type: u32,
    },
    GunTurret(crate::intro2_gun_turret::impact::Intro2GunTurretImpactOutcome),
    NativeWeapon(crate::native_entity_weapons::impact::NativeWeaponImpactOutcome),
    Peasant(crate::ordinary_type9_impact::NativeType9ImpactOutcome),
    MainBase(crate::main_base_runtime::impact::MainBaseImpactOutcome),
    Worker(crate::intro2_type8::impact::Intro2Type8ImpactOutcome),
    Spider(crate::intro2_type17::impact::Intro2Type17ImpactOutcome),
    Insect(type47::NativeType47ImpactOutcome),
    Type53(Intro2Type53ImpactOutcome),
    Type58(Intro2Type58ImpactOutcome),
    Type122(Type122ImpactOutcome),
    Type18(crate::native_type18::impact::Type18ImpactOutcome),
    Type28(crate::native_type28::impact::Type28ImpactOutcome),
    Type76Family(crate::native_type76::impact::Type76ImpactOutcome),
    Type30(Type30ImpactOutcome),
    Type40(Type40ImpactOutcome),
    Type56(crate::native_type56::impact::Type56ImpactOutcome),
    Type57(crate::intro2_type57::Intro2Type57ImpactOutcome),
    Type31Family(crate::native_type31::impact::Type31ImpactOutcome),
    Type123(NativeType123ImpactOutcome),
    Type86(NativeType86ImpactOutcome),
    Fish(SharedFishImpactOutcome),
    Factory(crate::intro2_type66::impact::Intro2Type66ImpactOutcome),
    Type26(crate::intro2_type26_defecate_virus::Intro2Type26ImpactOutcome),
    Flyer(crate::intro2_flyer_impact::NativeFlyerImpactOutcome),
    Type16(crate::intro2_type16::impact::Intro2Type16ImpactOutcome),
    Type94(crate::intro2_type94::impact::Intro2Type94ImpactOutcome),
    Type13(crate::intro2_type13_live::impact::Intro2Type13ImpactOutcome),
    Type10(crate::intro2_type10::impact::Intro2Type10ImpactOutcome),
    Type43(crate::native_type43::impact::Type43ImpactOutcome),
    Type38Family(crate::native_type38::impact::Type38ImpactOutcome),
    Type12Family(crate::native_type12::impact::Type12ImpactOutcome),
    RollingBoulder(crate::rolling_boulder::impact::RollingBoulderImpactOutcome),
    PortableRadar(crate::portable_radar::impact::PortableRadarImpactOutcome),
    Class0(crate::class0_impact::Class0ImpactOutcome),
    /// The possessed body, whose owner is the possession.
    Possessed(crate::possession::live::PossessedHitOutcome),
}

impl SharedActorImpactOutcome {
    /// Whether the owner completed the hit.
    pub fn applied(&self) -> bool {
        // Every owner's outcome names a completed hit `Applied`.
        macro_rules! applied {
            ($($variant:ident),*) => {
                match self {
                    $(Self::$variant(outcome) => format!("{outcome:?}").starts_with("Applied("),)*
                    Self::UnsupportedCuredTarget { .. } | Self::UnsupportedStaticRouteTarget { .. } => false,
                }
            };
        }
        applied!(
            Possessed,
            GunTurret,
            NativeWeapon,
            Peasant,
            MainBase,
            Worker,
            Spider,
            Insect,
            Type53,
            Type58,
            Type122,
            Type18,
            Type28,
            Type76Family,
            Type30,
            Type40,
            Type56,
            Type57,
            Type31Family,
            Type123,
            Type86,
            Fish,
            Factory,
            Type26,
            Flyer,
            Type16,
            Type94,
            Type13,
            Type10,
            Type43,
            Type38Family,
            Type12Family,
            RollingBoulder,
            PortableRadar,
            Class0
        )
    }
}

/// Playing's synchronous particle visit also owns terminal blast resources.
/// Other native families borrow the existing read-only actor impact frame;
/// class49 turrets need the actual player hull and mutable static world.
pub struct PlayingActorImpactFrame<'a> {
    pub resources: &'a mut ResourceCache,
    pub entities: &'a mut EntityManager,
    pub world_fx: &'a mut WorldFx,
    pub scheduler: &'a mut SpecializedActorTaskScheduler,
    pub notifications: &'a mut GameplayNotifications,
    pub static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
    pub player_hull: &'a mut crate::player_hull::PlayerHull,
    pub extra_lives: crate::entity_collision_state::RetailRuntimeValue<u8>,
    pub retail_tick: u32,
}

/// 442950's entity hit enters 11180, not 10EB0: after the +34 stamp a living
/// target (no 0x4000) plays its type's +80 cue before the type's hit hook,
/// 11030 takes eight times the packet's sum, and nothing follows 15040.
/// Every owner applies these three differences itself.
pub(crate) fn static_route_hit(impact: &ParticleEntityImpact) -> bool {
    crate::world_fx::particle_uses_static_route_entity_hit(impact.source_particle_class)
}

/// 11180's cue, between the stamp and the type's hit hook.
pub(crate) fn play_static_route_cue(
    manager: &EntityManager,
    world_fx: &mut WorldFx,
    id: u32,
) -> Result<(), &'static str> {
    use crate::entity_collision_state::{RetailRuntimeValue, DYING_STATE_BIT};
    let entity = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .ok_or("static-route target")?;
    let RetailRuntimeValue::Known(sound) = manager
        .type_runtime_metadata(entity.entity_type)
        .ok_or("metadata")?
        .accepted_hit_presentation_sound_id
    else {
        return Err("accepted-hit sound");
    };
    let RetailRuntimeValue::Known(dying) =
        entity.collision.state_flags_at_0x08.masked(DYING_STATE_BIT)
    else {
        return Err("state bits");
    };
    if let (0, Some(sound)) = (dying, sound) {
        world_fx.queue_fixed_positional_sound_raw(sound, entity.position_raw());
    }
    Ok(())
}

/// 11030's strength: 11180 strikes with eight times the packet's sum.
pub(crate) fn impact_strength(impact: &ParticleEntityImpact, sum: i32) -> i32 {
    if static_route_hit(impact) {
        sum.wrapping_mul(8)
    } else {
        sum
    }
}

pub fn apply_playing_actor_particle_hit(
    frame: PlayingActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Option<SharedActorImpactOutcome> {
    let entity = frame
        .entities
        .iter_all()
        .find(|entity| entity.id == impact.target_entity_id)?;
    if entity.native_entity_weapon_runtime.is_some()
        || crate::native_type61::entity_authenticates(entity)
    {
        return Some(SharedActorImpactOutcome::NativeWeapon(
            crate::native_entity_weapons::impact::apply_native_weapon_particle_hit(frame, impact),
        ));
    }
    if let Some(custody) = frame
        .scheduler
        .possession
        .filter(|custody| custody.state.body == impact.target_entity_id)
    {
        return Some(SharedActorImpactOutcome::Possessed(
            crate::possession::live::possessed_particle_hit(frame, impact, custody),
        ));
    }
    // Type124's class63 terminal needs BAF0's mutable static world and the
    // lent player; the other fish keep the shared frame below.
    if crate::shared_fish::explodes(entity.entity_type) && entity.shared_fish_runtime.is_some() {
        return Some(SharedActorImpactOutcome::Fish(
            crate::shared_fish::impact::apply_playing_exploding_fish_particle_hit(frame, impact),
        ));
    }
    // Presence selects the owner before authentication, so a foreign receipt
    // cannot silently fall through to generic damage on the same public type.
    if entity.entity_type == crate::intro2_type13_live::TYPE13_ENTITY_TYPE
        && entity.native_type13_allocation.is_some()
    {
        return Some(SharedActorImpactOutcome::Type13(
            crate::intro2_type13_live::impact::apply_playing_type13_particle_hit(
                crate::intro2_type13_live::impact::Intro2Type13ImpactFrame {
                    entities: frame.entities,
                    resources: frame.resources,
                    world_fx: frame.world_fx,
                    scheduler: frame.scheduler,
                    static_damage: frame.static_damage,
                    notifications: frame.notifications,
                    retail_tick: frame.retail_tick,
                },
                crate::intro2_type13_live::impact::Type13PlayingDeathWorld {
                    player_hull: frame.player_hull,
                    extra_lives: frame.extra_lives,
                },
                impact,
            ),
        ));
    }
    // Type16-family rows: Type128's class63 blast needs the lent Playing world.
    if crate::intro2_type16::Type16Row::from_entity_type(entity.entity_type).is_some()
        && entity.intro2_type16_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::Type16(
            crate::intro2_type16::impact::apply_playing_type16_family_particle_hit(frame, impact),
        ));
    }
    // Ordinary Type10-family rows: a lethal hit publishes class11 Tumble; its
    // later C750 radial runs in the contact walk with the lent player.
    if crate::intro2_type10::Type10Profile::from_entity_type(entity.entity_type).is_some()
        && entity
            .intro2_type10_runtime
            .is_some_and(|runtime| runtime.ordinary_allocation.is_some())
    {
        return Some(SharedActorImpactOutcome::Type10(
            crate::intro2_type10::impact::apply_playing_type10_family_particle_hit(frame, impact),
        ));
    }
    // Type38/129's lethal class1/class63 blasts need the same Playing world.
    if crate::native_type38::Type38Row::from_entity_type(entity.entity_type).is_some()
        && entity.native_type38_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::Type38Family(
            crate::native_type38::impact::apply_playing_type38_family_particle_hit(frame, impact),
        ));
    }
    // Type12/127's lethal class1/class63 blasts need the same Playing world.
    if crate::native_type12::Type12Row::from_entity_type(entity.entity_type).is_some()
        && entity.native_type12_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::Type12Family(
            crate::native_type12::impact::apply_playing_type12_family_particle_hit(frame, impact),
        ));
    }
    // A flyer's lethal class1 blast (Type14, Type39) needs the same Playing
    // world, as does phase 4's craft's death (the player's hold and notices).
    if (crate::intro2_flyers_live::flyer_explodes(entity.entity_type) || entity.is_attract_craft())
        && entity.intro2_flyer_frame_owner.is_some()
    {
        return Some(SharedActorImpactOutcome::Flyer(
            crate::intro2_flyer_impact::apply_playing_native_flyer_particle_hit(frame, impact),
        ));
    }
    // Type43's lethal class1 blast needs Playing's static world and player.
    if entity.entity_type == crate::native_type43::ENTITY_TYPE
        && entity.native_type43_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::Type43(
            crate::native_type43::impact::apply_playing_type43_particle_hit(frame, impact),
        ));
    }
    // Type83's lethal class49 blast needs Playing's static world and player.
    if entity.entity_type == crate::portable_radar::ENTITY_TYPE
        && entity.portable_radar_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::PortableRadar(
            crate::portable_radar::impact::apply_playing_portable_radar_particle_hit(frame, impact),
        ));
    }
    if entity.intro2_gun_turret_runtime.is_some() {
        return Some(SharedActorImpactOutcome::GunTurret(
            crate::intro2_gun_turret::impact::apply_intro2_gun_turret_particle_hit(
                crate::intro2_gun_turret::impact::Intro2GunTurretImpactFrame {
                    entities: frame.entities,
                    resources: frame.resources,
                    static_damage: frame.static_damage,
                    notifications: frame.notifications,
                    world_fx: frame.world_fx,
                    scheduler: frame.scheduler,
                    retail_tick: frame.retail_tick,
                    world: crate::intro2_gun_turret::impact::GunTurretImpactWorld::Playing {
                        player_hull: frame.player_hull,
                        extra_lives: frame.extra_lives,
                    },
                },
                impact,
            ),
        ));
    }
    // A lethal Type3 runs BAF0's radial, which needs the actual player hull.
    if entity.rolling_boulder_runtime.is_some() {
        use crate::rolling_boulder::impact::{
            apply_rolling_boulder_particle_hit, RollingBoulderImpactFrame,
        };
        return Some(SharedActorImpactOutcome::RollingBoulder(
            apply_rolling_boulder_particle_hit(
                RollingBoulderImpactFrame {
                    entities: frame.entities,
                    resources: frame.resources,
                    static_damage: frame.static_damage,
                    notifications: frame.notifications,
                    world_fx: frame.world_fx,
                    scheduler: frame.scheduler,
                    retail_tick: frame.retail_tick,
                    player_hull: frame.player_hull,
                    extra_lives: frame.extra_lives,
                },
                impact,
            ),
        ));
    }
    // Type71's lethal class63 blast needs the same Playing world.
    if entity.entity_type == 71 && entity.native_type47_construction.is_some() {
        return Some(SharedActorImpactOutcome::Insect(
            apply_playing_type47_particle_hit(frame, impact),
        ));
    }
    // A class0 row's lethal class38 changes the level's sea.
    if frame.entities.native_class0_construction_present(entity.id) {
        return Some(SharedActorImpactOutcome::Class0(
            crate::class0_impact::apply_playing_class0_particle_hit(frame, impact),
        ));
    }
    apply_shared_actor_particle_hit(
        SharedActorImpactFrame {
            resources: frame.resources,
            entities: frame.entities,
            world_fx: frame.world_fx,
            scheduler: frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    )
}

/// The shared gunner custody around the Playing hit, which lends class63
/// its static world and player.
fn apply_playing_type47_particle_hit(
    frame: PlayingActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> type47::NativeType47ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use type47::{NativeType47ImpactBlock, NativeType47ImpactOutcome};
    let PlayingActorImpactFrame {
        resources,
        entities,
        world_fx,
        scheduler,
        notifications,
        static_damage,
        player_hull,
        extra_lives,
        retail_tick,
    } = frame;
    let id = impact.target_entity_id;
    if !crate::shared_type47::type47_manager_allocation_authenticates(entities, id)
        || !scheduler.prepare_native_actor_mutation(entities, id)
    {
        return NativeType47ImpactOutcome::Blocked {
            reason: NativeType47ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = type47::apply_playing_native_type47_particle_hit(
        PlayingActorImpactFrame {
            resources,
            entities,
            world_fx,
            scheduler: &mut *scheduler,
            notifications,
            static_damage,
            player_hull,
            extra_lives,
            retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        NativeType47ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        scheduler.park_native_type47_external_prefix(id);
    }
    result
}

/// A retained native receipt selects the owner; its adapter validates manager
/// custody and every reached damage stage before publishing a replacement task.
pub fn apply_shared_actor_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Option<SharedActorImpactOutcome> {
    let entity = frame
        .entities
        .iter_all()
        .find(|entity| entity.id == impact.target_entity_id)?;
    if matches!(entity.entity_type, 14 | 15 | 39 | 41 | 87 | 108)
        && entity.intro2_flyer_frame_owner.is_some()
    {
        return Some(SharedActorImpactOutcome::Flyer(
            crate::intro2_flyer_impact::apply_native_flyer_particle_hit(frame, impact),
        ));
    }
    if crate::intro2_type16::Type16Row::from_entity_type(entity.entity_type).is_some()
        && entity.intro2_type16_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::Type16(
            crate::intro2_type16::impact::apply_intro2_type16_particle_hit(
                frame.entities,
                frame.resources,
                frame.world_fx,
                frame.scheduler,
                frame.notifications,
                impact,
                frame.retail_tick,
            ),
        ));
    }
    if entity.entity_type == 57 && entity.intro2_type57_runtime.is_some() {
        return Some(SharedActorImpactOutcome::Type57(
            crate::intro2_type57::apply_intro2_type57_particle_hit(
                frame.entities,
                frame.resources,
                frame.world_fx,
                frame.scheduler,
                frame.notifications,
                impact,
                frame.retail_tick,
            ),
        ));
    }
    if entity.entity_type == 94 && entity.intro2_type94_runtime.is_some() {
        return Some(SharedActorImpactOutcome::Type94(
            crate::intro2_type94::impact::apply_intro2_type94_particle_hit(
                frame.entities,
                frame.resources,
                frame.world_fx,
                frame.scheduler,
                frame.notifications,
                impact,
                frame.retail_tick,
            ),
        ));
    }
    if entity.entity_type == 26 && entity.intro2_type26_sub_d_runtime.is_some() {
        return Some(SharedActorImpactOutcome::Type26(
            crate::intro2_type26_defecate_virus::apply_intro2_type26_particle_hit(
                frame.entities,
                frame.resources,
                frame.world_fx,
                frame.scheduler,
                frame.notifications,
                impact,
                frame.retail_tick,
            ),
        ));
    }
    if crate::shared_fish::is_shared_fish_type(entity.entity_type)
        && entity.shared_fish_runtime.is_some()
    {
        return Some(SharedActorImpactOutcome::Fish(
            apply_shared_fish_particle_hit(frame, impact),
        ));
    }
    let family = match entity.entity_type {
        6 if entity.main_base_runtime.is_some() => 6,
        type_id
            if NativeWorkerProfile::from_entity_type(type_id).is_some()
                && entity.intro2_type8_runtime.is_some() =>
        {
            8
        }
        9 if entity.ordinary_type9_native_receipt.is_some()
            || entity.intro2_type9_runtime.is_some() =>
        {
            9
        }
        66 | 82 | 125 if entity.intro2_type66_runtime.is_some() => 66,
        17 if entity.intro2_type17_runtime.is_some() => 17,
        47 | 71 if entity.native_type47_construction.is_some() => 47,
        53 if entity.intro2_type53_runtime.is_some() => 53,
        58 if entity.intro2_type58_runtime.is_some() => 58,
        122 if entity.native_type122_runtime.is_some() => 122,
        18 if entity.native_type18_runtime.is_some() => 18,
        28 if entity.native_type28_runtime.is_some() => 28,
        76 | 77 if entity.native_type76_runtime.is_some() => 76,
        30 | 33 if entity.native_type30_runtime.is_some() => 30,
        40 if entity.native_type40_runtime.is_some() => 40,
        56 if entity.native_type56_runtime.is_some() => 56,
        31 | 105 | 73 | 109 if entity.native_type31_runtime.is_some() => 31,
        123 if entity.native_type123_runtime.is_some() => 123,
        type_id
            if NativeFourChoiceProfile::from_entity_type(type_id).is_some()
                && entity.native_type86_runtime.is_some() =>
        {
            86
        }
        // A target with no owner here must not reach main.rs's 10EB0
        // fallbacks with an 11180 hit.
        _ if static_route_hit(&impact) => {
            return Some(SharedActorImpactOutcome::UnsupportedStaticRouteTarget {
                entity_type: entity.entity_type,
            });
        }
        _ => {
            return crate::world_fx::particle_uses_fun_0043f7c0_entity_hit(
                impact.source_particle_class,
            )
            .then_some(SharedActorImpactOutcome::UnsupportedCuredTarget {
                entity_type: entity.entity_type,
            });
        }
    };
    if family == 47 {
        return Some(SharedActorImpactOutcome::Insect(
            apply_shared_type47_particle_hit(frame, impact),
        ));
    }
    if family == 17 {
        return Some(SharedActorImpactOutcome::Spider(
            apply_shared_type17_particle_hit(frame, impact),
        ));
    }
    if family == 30 {
        return Some(SharedActorImpactOutcome::Type30(
            apply_shared_type30_particle_hit(frame, impact),
        ));
    }
    if family == 40 {
        return Some(SharedActorImpactOutcome::Type40(
            apply_shared_type40_particle_hit(frame, impact),
        ));
    }
    if family == 56 {
        return Some(SharedActorImpactOutcome::Type56(
            apply_shared_type56_particle_hit(frame, impact),
        ));
    }
    if family == 31 {
        return Some(SharedActorImpactOutcome::Type31Family(
            apply_shared_type31_family_particle_hit(frame, impact),
        ));
    }
    if family == 53 {
        return Some(SharedActorImpactOutcome::Type53(
            apply_shared_type53_particle_hit(frame, impact),
        ));
    }
    if family == 58 {
        return Some(SharedActorImpactOutcome::Type58(
            apply_shared_type58_particle_hit(frame, impact),
        ));
    }
    if family == 122 {
        return Some(SharedActorImpactOutcome::Type122(
            apply_shared_type122_particle_hit(frame, impact),
        ));
    }
    if family == 18 {
        return Some(SharedActorImpactOutcome::Type18(
            apply_shared_type18_particle_hit(frame, impact),
        ));
    }
    if family == 28 {
        return Some(SharedActorImpactOutcome::Type28(
            apply_shared_type28_particle_hit(frame, impact),
        ));
    }
    if family == 76 {
        return Some(SharedActorImpactOutcome::Type76Family(
            apply_shared_type76_family_particle_hit(frame, impact),
        ));
    }
    if family == 123 {
        return Some(SharedActorImpactOutcome::Type123(
            crate::native_type123::impact::apply_native_type123_particle_hit(
                frame.entities,
                frame.world_fx,
                frame.scheduler,
                frame.notifications,
                impact,
                frame.retail_tick,
            ),
        ));
    }
    if family == 86 {
        return Some(SharedActorImpactOutcome::Type86(
            crate::native_type86::impact::apply_native_type86_particle_hit(
                frame.entities,
                frame.world_fx,
                frame.scheduler,
                frame.notifications,
                impact,
                frame.retail_tick,
            ),
        ));
    }
    let SharedActorImpactFrame {
        resources: _,
        entities,
        world_fx,
        scheduler,
        notifications,
        retail_tick,
    } = frame;
    match family {
        9 => Some(SharedActorImpactOutcome::Peasant(
            crate::ordinary_type9_impact::apply_native_type9_particle_hit(
                entities,
                world_fx,
                scheduler,
                notifications,
                impact,
                retail_tick,
            ),
        )),
        6 => Some(SharedActorImpactOutcome::MainBase(
            crate::main_base_runtime::impact::apply_main_base_particle_hit(
                entities,
                world_fx,
                scheduler,
                notifications,
                impact,
                retail_tick,
            ),
        )),
        8 => Some(SharedActorImpactOutcome::Worker(
            crate::intro2_type8::impact::apply_intro2_type8_particle_hit(
                entities,
                world_fx,
                scheduler,
                notifications,
                impact,
                retail_tick,
            ),
        )),
        66 => Some(SharedActorImpactOutcome::Factory(
            crate::intro2_type66::impact::apply_intro2_type66_particle_hit(
                entities,
                world_fx,
                scheduler,
                notifications,
                impact,
                retail_tick,
            ),
        )),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod type9_tests;

#[cfg(test)]
mod type53_tests;

#[cfg(test)]
mod type58_tests;
#[cfg(test)]
mod type7_tests;

pub(crate) fn apply_shared_type58_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Intro2Type58ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    let id = impact.target_entity_id;
    if !crate::intro2_type58::type58_manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Intro2Type58ImpactOutcome::Blocked {
            reason: Intro2Type58ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::intro2_type58::impact::apply_intro2_type58_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Intro2Type58ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type18_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> crate::native_type18::impact::Type18ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use crate::native_type18::impact::{Type18ImpactBlock, Type18ImpactOutcome};
    let id = impact.target_entity_id;
    if !crate::native_type18::manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Type18ImpactOutcome::Blocked {
            reason: Type18ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type18::impact::apply_type18_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type18ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type28_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> crate::native_type28::impact::Type28ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use crate::native_type28::impact::{Type28ImpactBlock, Type28ImpactOutcome};
    let id = impact.target_entity_id;
    if !crate::native_type28::manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Type28ImpactOutcome::Blocked {
            reason: Type28ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type28::impact::apply_type28_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type28ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type76_family_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> crate::native_type76::impact::Type76ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use crate::native_type76::impact::{Type76ImpactBlock, Type76ImpactOutcome};
    let id = impact.target_entity_id;
    if !crate::native_type76::manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Type76ImpactOutcome::Blocked {
            reason: Type76ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type76::impact::apply_type76_family_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type76ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type122_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Type122ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    let id = impact.target_entity_id;
    if !crate::native_type122::type122_manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Type122ImpactOutcome::Blocked {
            reason: Type122ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type122::impact::apply_type122_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type122ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type30_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Type30ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    let id = impact.target_entity_id;
    if !crate::native_type30::manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Type30ImpactOutcome::Blocked {
            reason: Type30ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type30::impact::apply_type30_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type30ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type40_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Type40ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    let id = impact.target_entity_id;
    if !crate::native_type40::manager_allocation_authenticates(frame.entities, id)
        || (!crate::native_type40::death::finished_terminal_authenticates(frame.entities, id)
            && !frame
                .scheduler
                .prepare_native_actor_mutation(frame.entities, id))
    {
        return Type40ImpactOutcome::Blocked {
            reason: Type40ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type40::impact::apply_type40_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type40ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type56_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Type56ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    let id = impact.target_entity_id;
    if !crate::native_type56::manager_allocation_authenticates(frame.entities, id)
        || (!crate::native_type56::death::finished_terminal_authenticates(frame.entities, id)
            && !frame
                .scheduler
                .prepare_native_actor_mutation(frame.entities, id))
    {
        return Type56ImpactOutcome::Blocked {
            reason: Type56ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type56::impact::apply_type56_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type56ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type31_family_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> crate::native_type31::impact::Type31ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use crate::native_type31::impact::{Type31ImpactBlock, Type31ImpactOutcome};
    let id = impact.target_entity_id;
    if !crate::native_type31::manager_allocation_authenticates(frame.entities, id)
        || (!crate::native_type31::death::finished_terminal_authenticates(frame.entities, id)
            && !frame
                .scheduler
                .prepare_native_actor_mutation(frame.entities, id))
    {
        return Type31ImpactOutcome::Blocked {
            reason: Type31ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::native_type31::impact::apply_type31_family_particle_hit(
        SharedActorImpactFrame {
            entities: frame.entities,
            resources: frame.resources,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Type31ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type53_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Intro2Type53ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    let id = impact.target_entity_id;
    if !frame.entities.iter_all().any(|entity| {
        entity.id == id && entity.entity_type == 53 && entity.intro2_type53_runtime.is_some()
    }) {
        return Intro2Type53ImpactOutcome::NotApplicable;
    }
    if !crate::intro2_type53::type53_manager_allocation_authenticates(frame.entities, id)
        || !frame
            .scheduler
            .prepare_native_actor_mutation(frame.entities, id)
    {
        return Intro2Type53ImpactOutcome::Blocked {
            reason: Intro2Type53ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::intro2_type53::impact::apply_intro2_type53_particle_hit(
        SharedActorImpactFrame {
            resources: frame.resources,
            entities: frame.entities,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Intro2Type53ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

pub(crate) fn apply_shared_type47_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> type47::NativeType47ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use type47::{NativeType47ImpactBlock, NativeType47ImpactOutcome};
    if !frame.entities.iter_all().any(|entity| {
        entity.id == impact.target_entity_id
            && crate::shared_type47::GunnerRow::from_entity_type(entity.entity_type).is_some()
            && entity.native_type47_construction.is_some()
    }) {
        return NativeType47ImpactOutcome::NotApplicable;
    }
    if !crate::shared_type47::type47_manager_allocation_authenticates(
        frame.entities,
        impact.target_entity_id,
    ) || !frame
        .scheduler
        .prepare_native_actor_mutation(frame.entities, impact.target_entity_id)
    {
        return NativeType47ImpactOutcome::Blocked {
            reason: NativeType47ImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = type47::apply_native_type47_particle_hit(
        SharedActorImpactFrame {
            resources: frame.resources,
            entities: frame.entities,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        NativeType47ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_type47_external_prefix(impact.target_entity_id);
    }
    result
}

/// Production task custody is identical in Playing and Intro2. The lower
/// adapter remains available to explicit source-style oracle fixtures.
pub(crate) fn apply_shared_fish_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> SharedFishImpactOutcome {
    let id = impact.target_entity_id;
    if !frame.entities.iter_all().any(|entity| {
        entity.id == id
            && crate::shared_fish::is_shared_fish_type(entity.entity_type)
            && entity.shared_fish_runtime.is_some()
    }) {
        return SharedFishImpactOutcome::NotApplicable;
    }
    if !crate::shared_fish::allocation_authenticates(frame.entities, id)
        || frame.scheduler.shared_fish_has_pending_prefix(id)
    {
        return SharedFishImpactOutcome::Blocked {
            reason: SharedFishImpactBlock::Runtime("completed native allocation/task custody"),
            committed_prefix: false,
        };
    }
    let result = crate::shared_fish::impact::apply_shared_fish_particle_hit(
        SharedActorImpactFrame {
            resources: frame.resources,
            entities: frame.entities,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        SharedFishImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_native_contact_prefix(frame.entities, id);
    }
    result
}

/// Production task custody is identical in Playing and Intro2. The lower
/// adapter remains available to explicit source-style oracle fixtures.
pub(crate) fn apply_shared_type17_particle_hit(
    frame: SharedActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> crate::intro2_type17::impact::Intro2Type17ImpactOutcome {
    use crate::intro2_radial::Intro2RadialTaskCustody;
    use crate::intro2_type17::impact::{Intro2Type17ImpactBlock, Intro2Type17ImpactOutcome};
    if !frame.entities.iter_all().any(|entity| {
        entity.id == impact.target_entity_id
            && entity.entity_type == 17
            && entity.intro2_type17_runtime.is_some()
    }) {
        return Intro2Type17ImpactOutcome::NotApplicable;
    }
    if !frame
        .scheduler
        .prepare_native_actor_mutation(frame.entities, impact.target_entity_id)
    {
        return Intro2Type17ImpactOutcome::Blocked {
            reason: Intro2Type17ImpactBlock::Runtime("completed actor custody"),
            committed_prefix: false,
        };
    }
    let result = crate::intro2_type17::impact::apply_intro2_type17_particle_hit(
        SharedActorImpactFrame {
            resources: frame.resources,
            entities: frame.entities,
            world_fx: frame.world_fx,
            scheduler: &mut *frame.scheduler,
            notifications: frame.notifications,
            retail_tick: frame.retail_tick,
        },
        impact,
    );
    if matches!(
        result,
        Intro2Type17ImpactOutcome::Blocked {
            committed_prefix: true,
            ..
        }
    ) {
        frame
            .scheduler
            .park_intro2_type17_external_prefix(impact.target_entity_id);
    }
    result
}
