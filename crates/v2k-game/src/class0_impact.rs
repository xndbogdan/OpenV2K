//! Native class0 hits: 10EB0/11180/11250/11320 -> 11030 -> 15040.
//!
//! Class0's style 4C7468 has null +20/+24/+28, so a hit never reselects;
//! so do Type50's class36 4C7390 and class38 4C7348, which Type89 and a
//! sea-lowering Change Sea Level body are hit in. Lethal checked
//! damage runs 10C10's class38 Change Sea Level for Type54, Type72, Type85
//! and Type50, exactly as the Main Base abort does, Type89's class1
//! explosion, Type118's class65 Geyser, Type36's class16 again and Type63's
//! class2 and Type64's class11 tumble. Flags,
//! weights, Type106 and gates have zero multipliers, so no shot is lethal to
//! them. Type110's class67 style is the one with a `+28` hook, `FUN_00421990`,
//! and its body the one with capability 8; its lethal hit takes class67 again.

use crate::{
    entity::{Class0ActorOwner, Entity, EntityManager},
    entity_collision_state::RetailRuntimeValue,
    impact_reaction::{
        apply_impact_reaction, ImpactReactionBody, IMPACT_REACTION_ENABLED_STATE_BIT,
        IMPACT_REACTION_NETWORKED_STATE_BIT, IMPACT_REACTION_SUPPRESSED_STATE_BIT,
    },
    live_actor_checked_damage::{
        apply_live_actor_checked_damage, LiveActorDamageEntry, LiveActorDamageError,
        LiveActorDamageFeedback, LiveActorDamageOutcome, LiveActorDamageRequest,
        LiveActorDeathResult,
    },
    main_base_type54_abort::{
        is_change_sea_level_type, MainBaseType54DeathAdvance, MainBaseType54DeathBlock,
        MainBaseType54DeathOutcome, MainBaseType54NetworkSession,
    },
    shared_actor_impact::PlayingActorImpactFrame,
    specialized_actor_task_production::SpecializedActorTaskScheduler,
    world_fx::ParticleEntityImpact,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class0DeathBlock {
    /// A lethal hit on a row whose alternate has no owner.
    UnsupportedAlternate {
        entity_type: u32,
    },
    Custody,
    ModelExtent,
    Type54(MainBaseType54DeathBlock),
    SeaLevelRegistration,
    Class1(Box<crate::class49_terminal::Class49TerminalBlock>),
    /// Type118's Geyser or Type36's flares, 10C10's direct alternates.
    Class0Alternate(crate::entity::Class0ActorError),
}

/// What 10C10 published: the class38 delta, or a no-op entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class0Death {
    SeaLevel {
        sea_delta_raw: i32,
    },
    NoTask,
    /// Type89's BAC0 finished: blast, radial, tasks cleared, removal staged.
    Class1,
    /// Type63's class2: sound 62, tasks cleared, removal staged.
    Class2,
    /// Type118's class65 Primary; the class0 owner keeps the body.
    Geyser {
        sea_delta_raw: i32,
    },
    /// Type36's alternate class16 Generate Flares or Type110's class67 Queen,
    /// reinstalled.
    Flares,
    /// Type64's class11 tumble; the class0 owner keeps the body.
    Class11,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class0ImpactBlock {
    Runtime(&'static str),
    Damage(LiveActorDamageError<Class0DeathBlock, Class0Death>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class0ImpactOutcome {
    Applied(LiveActorDamageOutcome<Class0Death>),
    Blocked {
        reason: Class0ImpactBlock,
        committed_prefix: bool,
    },
}

pub(crate) fn apply_playing_class0_particle_hit(
    mut frame: PlayingActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
) -> Class0ImpactOutcome {
    let mut committed = false;
    match run(&mut frame, impact, &mut committed) {
        Ok(result) => Class0ImpactOutcome::Applied(result),
        Err(reason) => {
            if committed {
                // Keep the committed hit parked rather than replaying it.
                frame
                    .scheduler
                    .park_native_contact_prefix(frame.entities, impact.target_entity_id);
            }
            Class0ImpactOutcome::Blocked {
                reason,
                committed_prefix: committed,
            }
        }
    }
}

fn state_bits(entity: &Entity, mask: u32) -> Result<u32, Class0ImpactBlock> {
    match entity.collision.state_flags_at_0x08.masked(mask) {
        RetailRuntimeValue::Known(bits) => Ok(bits),
        _ => Err(Class0ImpactBlock::Runtime("state bits")),
    }
}

fn run(
    frame: &mut PlayingActorImpactFrame<'_>,
    impact: ParticleEntityImpact,
    committed: &mut bool,
) -> Result<LiveActorDamageOutcome<Class0Death>, Class0ImpactBlock> {
    use Class0ImpactBlock as Block;
    let PlayingActorImpactFrame {
        resources,
        entities: manager,
        world_fx,
        scheduler,
        notifications,
        static_damage,
        player_hull,
        extra_lives,
        retail_tick,
    } = frame;
    let retail_tick = *retail_tick;
    let extra_lives = *extra_lives;
    let id = impact.target_entity_id;
    let delivery = impact
        .packet_delivery()
        .map_err(|()| Block::Runtime("particle provenance"))?;
    if !manager.native_class0_allocation_authenticates(id) {
        return Err(Block::Runtime("native allocation"));
    }
    // Type89's finished class1 body stays hittable until 14990's sweep; its
    // receipt replaces the retired class0 custody.
    let finished_class1 = crate::class49_death::finished_terminal_hit_authenticates(manager, id);
    // A class38 body belongs to its Change Sea Level task; 15040 stops at its
    // dying bit, so the hit never reaches that task.
    let sea_level = scheduler.holds_main_base_type54_sea_level(manager, id);
    if !finished_class1
        && (manager.native_class0_has_pending_prefix(id)
            || !(sea_level || scheduler.prepare_class0_actor_external_mutation(manager, id)))
    {
        return Err(Block::Runtime("completed actor custody"));
    }
    let hit_entry = impact.entity_hit_entry();
    if matches!(
        hit_entry,
        crate::damage::EntityHitEntry::Infected | crate::damage::EntityHitEntry::Cured
    ) {
        // 11250/11320 apply their model/cue prefixes before DA00/DA60.
        let applied = manager
            .apply_model_switch_particle_hit_prefix(id, hit_entry)
            .ok_or(Block::Runtime("model-switch prefix"))?;
        *committed = true;
        if let Some(sound) = applied.sound_id {
            world_fx.queue_fixed_positional_sound_raw(sound, applied.position_raw);
        }
    } else {
        manager
            .entity_mut(id)
            .unwrap()
            .collision
            .last_hit_presentation_tick_at_0x34 = RetailRuntimeValue::Known(retail_tick);
        *committed = true;
        if crate::shared_actor_impact::static_route_hit(&impact) {
            crate::shared_actor_impact::play_static_route_cue(manager, world_fx, id)
                .map_err(Block::Runtime)?;
        }
    }
    let entity = manager.entity_mut(id).unwrap();
    let entity_type = entity.entity_type;
    let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
        return Err(Block::Runtime("current style"));
    };
    let living_style =
        crate::entity_behavior::behavior_program(crate::entity::class0_living_class(entity_type))
            .map(|program| program.initial_style.frame_address);
    // Class1's BAC0 style 4C7150 has null hit callbacks too, as does a dead
    // Type118's class65 4C7540.
    let class1_style = finished_class1
        && context.active_style().style_address()
            == crate::class49_death::NativeExplosionPolicy::Class1.style_address();
    let geyser_style = entity_type == crate::main_base_type54_abort::TYPE118_ENTITY_TYPE
        && Some(context.active_style().style_address())
            == crate::entity_behavior::behavior_program(65)
                .map(|program| program.initial_style.frame_address);
    let sea_level_style = sea_level
        && context.active_style().style_address()
            == crate::main_base_type54_abort::LEVEL_ONE_TYPE54_DEATH_STYLE_ADDRESS;
    // A falling Autobot's class11 style has null hit slots too.
    let tumble_style = entity_type == crate::entity::AUTOBOT_ENTITY_TYPE
        && context.active_style().style_address()
            == crate::entity_behavior::TUMBLE_OUT_OF_SKY_BEHAVIOR_PROGRAM
                .initial_style
                .frame_address;
    if Some(context.active_style().style_address()) != living_style
        && !class1_style
        && !geyser_style
        && !tumble_style
        && !sea_level_style
    {
        return Err(Block::Runtime("unaudited style hit slot"));
    }
    let primary = !matches!(
        hit_entry,
        crate::damage::EntityHitEntry::Infected | crate::damage::EntityHitEntry::Cured
    );
    if primary && entity_type == crate::queen::ENTITY_TYPE {
        // DAC0 calls class67's style +28, FUN_00421990, with the particle's
        // position (particle +8) before 11030.
        let mut velocity = entity.velocity_raw();
        crate::queen::hit(
            &mut entity.queen,
            &mut velocity,
            crate::entity::world_position_raw(impact.position_world),
        );
        entity.set_velocity_raw(velocity);
    }
    // 11030 jolts only a detailed body (0x04000000) not held by 0x08000000.
    // A no-packet infect or cure skips 11030 and 15040.
    let Some(delivery) = delivery else {
        return Ok(crate::live_actor_checked_damage::LiveActorDamageOutcome::no_packet());
    };
    let mut flags = state_bits(entity, IMPACT_REACTION_ENABLED_STATE_BIT)?;
    if flags != 0 {
        flags |= state_bits(entity, IMPACT_REACTION_SUPPRESSED_STATE_BIT)?;
    }
    let mut body = ImpactReactionBody {
        state_flags_at_0x08: flags,
        mass_raw_at_0xb0: entity.mass_raw,
        linear_velocity_xyz_raw: entity.velocity_raw(),
        angular_heading_pitch_roll_raw: entity.rotation_heading_pitch_roll_raw(),
    };
    let reaction = apply_impact_reaction(
        &mut body,
        id,
        crate::shared_actor_impact::impact_strength(&impact, delivery.packet.impact_sum_raw()),
        impact.velocity_raw,
        || u32::from(world_fx.next_shared_retail_random_u16()),
    )
    .map_err(|_| Block::Runtime("zero impact mass"))?;
    entity.set_velocity_raw(body.linear_velocity_xyz_raw);
    entity.set_rotation_heading_pitch_roll_raw(body.angular_heading_pitch_roll_raw);
    if matches!(
        reaction,
        crate::impact_reaction::ImpactReactionOutcome::Applied(_)
    ) && state_bits(entity, IMPACT_REACTION_NETWORKED_STATE_BIT)? != 0
    {
        return Err(Block::Runtime("network impact"));
    }
    let checked = apply_live_actor_checked_damage(
        manager,
        world_fx,
        LiveActorDamageRequest {
            ratio_numerator: 0,
            ratio_denominator: 0,
            feedback: Some(LiveActorDamageFeedback {
                notifications,
                retail_tick,
            }),
            entity_id: id,
            delivery,
            entry: LiveActorDamageEntry::Checked,
        },
        |manager, world_fx, feedback| {
            class0_death(
                Class0DeathWorld {
                    manager,
                    world_fx,
                    resources,
                    scheduler,
                    static_damage,
                    player: Some((player_hull, extra_lives)),
                    retail_tick,
                },
                feedback,
                id,
            )
        },
    )
    .map_err(|error| {
        *committed |= error.committed_prefix;
        Block::Damage(error)
    })?;
    // 10EB0's accepted-hit suffix: no row has a +80 sound; Type110 alone has
    // capability 8, which emits class 5 from its model's +08 below it.
    if primary
        && !crate::shared_actor_impact::static_route_hit(&impact)
        && checked.filtered_damage_raw != 0
    {
        let entity = manager.entity_mut(id).unwrap();
        if entity.capability_flags & 8 != 0 {
            let flags = state_bits(entity, 0x2000 | 0x4000 | 0x8000_0000)?;
            let slot = crate::entity_collision_state::active_model_slot_from_state_flags(flags);
            let model = entity.model_slots[slot].ok_or(Block::Runtime("accepted-hit model"))?;
            let extent = resources
                .global_model(model)
                .ok_or(Block::Runtime("accepted-hit model extent"))?
                .radius;
            let mut position = entity.position_raw();
            position[2] = position[2].wrapping_sub(extent as i16);
            world_fx.emit_primary_hit_capability_follow_up_raw(
                crate::primary_hit::PrimaryHitCapabilityEmission {
                    target_handle: id,
                    target_allocation_identity: u64::from(id),
                    selected_model_slot: slot,
                    selected_global_model_id: model as u16,
                    position_raw: position,
                    particle_class: 5,
                    particle_scale_raw: 0x800,
                    owner_sign: flags >> 31,
                },
                crate::world_fx::ParticleBirthContext::current_level(resources, retail_tick),
            );
        }
    }
    Ok(checked)
}

/// What 10C10's alternates read and write. Type89's and Type74's class1 needs
/// the Playing craft.
pub(crate) struct Class0DeathWorld<'a> {
    pub manager: &'a mut EntityManager,
    pub world_fx: &'a mut crate::world_fx::WorldFx,
    pub resources: &'a mut crate::resource_cache::ResourceCache,
    pub scheduler: &'a mut SpecializedActorTaskScheduler,
    pub static_damage: &'a mut crate::static_damage::StaticDamageScheduler,
    pub player: Option<(
        &'a mut crate::player_hull::PlayerHull,
        RetailRuntimeValue<u8>,
    )>,
    pub retail_tick: u32,
}

/// A class0-host body's 10C10 death, whatever dealt the damage.
pub(crate) fn class0_death(
    world: Class0DeathWorld<'_>,
    feedback: Option<&mut LiveActorDamageFeedback<'_>>,
    id: u32,
) -> Result<LiveActorDeathResult<Class0Death>, Class0DeathBlock> {
    let Class0DeathWorld {
        manager,
        world_fx,
        resources,
        scheduler,
        static_damage,
        player,
        retail_tick,
    } = world;
    let entity_type = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .ok_or(Class0DeathBlock::Custody)?
        .entity_type;
    if matches!(
        entity_type,
        crate::main_base_type54_abort::TYPE89_ENTITY_TYPE
            | crate::main_base_type54_abort::TYPE74_ENTITY_TYPE
    ) {
        let (feedback, (player_hull, extra_lives)) =
            feedback.zip(player).ok_or(Class0DeathBlock::Custody)?;
        return crate::class49_terminal::run_class49_standard_death(
            crate::class49_terminal::Class49TerminalFrame {
                entities: manager,
                resources,
                world_fx,
                static_damage,
                notifications: feedback.notifications,
                retail_tick,
                world: crate::class49_terminal::Class49WorldContext::Playing {
                    scheduler,
                    player_hull,
                    extra_lives,
                    active_terminal_calls: Vec::new(),
                },
            },
            id,
        )
        .map(|result| LiveActorDeathResult {
            returned_nonzero: result.returned_nonzero,
            publication: result.returned_nonzero.then_some(Class0Death::Class1),
        })
        .map_err(|error| Class0DeathBlock::Class1(Box::new(error)));
    }
    if entity_type == crate::main_base_type54_abort::TYPE118_ENTITY_TYPE {
        return geyser_death(manager, scheduler, resources, id);
    }
    if matches!(
        entity_type,
        crate::main_base_type54_abort::TYPE36_ENTITY_TYPE
            | crate::main_base_type54_abort::TYPE110_ENTITY_TYPE
    ) {
        return flare_death(manager, scheduler, id);
    }
    if entity_type == crate::entity::AUTOBOT_ENTITY_TYPE {
        // The scheduler's owner holds the class11 owner it becomes.
        manager
            .apply_autobot_death(id, world_fx)
            .map_err(Class0DeathBlock::Class0Alternate)?;
        return Ok(LiveActorDeathResult {
            returned_nonzero: true,
            publication: Some(Class0Death::Class11),
        });
    }
    if entity_type == crate::main_base_type54_abort::TYPE63_ENTITY_TYPE {
        // The Defender Ball's alternate class2: tasks cleared, removal
        // staged; its owner retires.
        if !scheduler.take_class0_actor_external_mutation(manager, id) {
            return Err(Class0DeathBlock::Custody);
        }
        manager
            .apply_megablast_death(id, world_fx)
            .map_err(Class0DeathBlock::Class0Alternate)?;
        return Ok(LiveActorDeathResult {
            returned_nonzero: true,
            publication: Some(Class0Death::Class2),
        });
    }
    if !is_change_sea_level_type(entity_type) {
        return Err(Class0DeathBlock::UnsupportedAlternate { entity_type });
    }
    change_sea_level_death(manager, world_fx, scheduler, resources, id, retail_tick)
}

/// 10C10's class65 publication: the class0 owner retires and readopts the
/// dead body, which keeps its allocation for the Geyser.
fn geyser_death(
    manager: &mut EntityManager,
    scheduler: &mut SpecializedActorTaskScheduler,
    resources: &crate::resource_cache::ResourceCache,
    id: u32,
) -> Result<LiveActorDeathResult<Class0Death>, Class0DeathBlock> {
    let terrain = resources.terrain().ok_or(Class0DeathBlock::Custody)?;
    if !scheduler.take_class0_actor_external_mutation(manager, id) {
        return Err(Class0DeathBlock::Custody);
    }
    let death = manager.apply_class0_geyser_death(id, terrain);
    // Either the living graph or the new Geyser: both adopt.
    let owner = Class0ActorOwner::adopt(manager, id).map_err(|_| Class0DeathBlock::Custody)?;
    scheduler.register_class0_actor(owner);
    match death.map_err(Class0DeathBlock::Class0Alternate)? {
        crate::entity::Class0GeyserDeath::Published { sea_delta_raw } => Ok(LiveActorDeathResult {
            returned_nonzero: true,
            publication: Some(Class0Death::Geyser { sea_delta_raw }),
        }),
        crate::entity::Class0GeyserDeath::NoOp => Ok(LiveActorDeathResult {
            returned_nonzero: false,
            publication: None,
        }),
    }
}

/// 10C10's alternate class16 or class67: the class0 owner readopts the dying
/// body, which keeps generating flares or runs the dying Queen.
pub(crate) fn flare_death(
    manager: &mut EntityManager,
    scheduler: &mut SpecializedActorTaskScheduler,
    id: u32,
) -> Result<LiveActorDeathResult<Class0Death>, Class0DeathBlock> {
    if !scheduler.take_class0_actor_external_mutation(manager, id) {
        return Err(Class0DeathBlock::Custody);
    }
    let death = manager.apply_class0_flare_death(id);
    let owner = Class0ActorOwner::adopt(manager, id).map_err(|_| Class0DeathBlock::Custody)?;
    scheduler.register_class0_actor(owner);
    match death.map_err(Class0DeathBlock::Class0Alternate)? {
        crate::entity::Class0FlareDeath::Republished => Ok(LiveActorDeathResult {
            returned_nonzero: true,
            publication: Some(Class0Death::Flares),
        }),
        crate::entity::Class0FlareDeath::NoOp => Ok(LiveActorDeathResult {
            returned_nonzero: false,
            publication: None,
        }),
    }
}

/// 10C10's class38 publication, through the abort's own transaction. The
/// class0 owner retires first; a no-op or failed death gives it back.
fn change_sea_level_death(
    manager: &mut EntityManager,
    world_fx: &mut crate::world_fx::WorldFx,
    scheduler: &mut SpecializedActorTaskScheduler,
    resources: &crate::resource_cache::ResourceCache,
    id: u32,
    retail_tick: u32,
) -> Result<LiveActorDeathResult<Class0Death>, Class0DeathBlock> {
    let restore = |manager: &EntityManager, scheduler: &mut SpecializedActorTaskScheduler| {
        if let Ok(owner) = Class0ActorOwner::adopt(manager, id) {
            scheduler.register_class0_actor(owner);
        }
    };
    let lease = manager
        .main_base_abort_actor_observation(id)
        .ok_or(Class0DeathBlock::Custody)?
        .lease;
    // 40BDC0's burst reads the active model's extent.
    let extent = manager
        .iter_all()
        .find(|entity| entity.id == id)
        .and_then(|entity| entity.model_index)
        .and_then(|model| resources.global_model(model))
        .map(|model| model.radius)
        .ok_or(Class0DeathBlock::ModelExtent)?;
    let terrain = resources.terrain().ok_or(Class0DeathBlock::ModelExtent)?;
    if !scheduler.take_class0_actor_external_mutation(manager, id) {
        return Err(Class0DeathBlock::Custody);
    }
    let advance = match manager.apply_class38_death(
        lease,
        terrain,
        extent,
        MainBaseType54NetworkSession::SoloNetworkingDisabled,
        world_fx,
        crate::entity::Class38DeathWorld {
            resources,
            retail_tick,
        },
    ) {
        Ok(advance) => advance,
        Err(error) => {
            restore(manager, scheduler);
            return Err(Class0DeathBlock::Type54(error));
        }
    };
    let (MainBaseType54DeathAdvance::Advanced { outcome, .. }
    | MainBaseType54DeathAdvance::SuccessorUnavailableAfterCommit { outcome }) = advance;
    match outcome {
        MainBaseType54DeathOutcome::SeaLevelTaskPublished {
            sea_delta_raw,
            tick_receipt,
            ..
        } => {
            scheduler
                .register_main_base_type54_sea_level(tick_receipt)
                .map_err(|_| Class0DeathBlock::SeaLevelRegistration)?;
            Ok(LiveActorDeathResult {
                returned_nonzero: true,
                publication: Some(Class0Death::SeaLevel { sea_delta_raw }),
            })
        }
        MainBaseType54DeathOutcome::InitializerFallbackAfterTaskAllocationFailure { .. } => {
            Ok(LiveActorDeathResult {
                returned_nonzero: true,
                publication: Some(Class0Death::NoTask),
            })
        }
        MainBaseType54DeathOutcome::RemoteOwnedNoOp { .. }
        | MainBaseType54DeathOutcome::AlreadyDyingNoOp { .. } => {
            restore(manager, scheduler);
            Ok(LiveActorDeathResult {
                returned_nonzero: false,
                publication: None,
            })
        }
    }
}

#[cfg(test)]
mod tests;
