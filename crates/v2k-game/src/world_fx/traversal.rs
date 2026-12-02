//! Physical-slot cursor and short-lived world borrows for FUN_00440120.
//! Every admitted external impact consumes its parent. Its owned exit releases
//! terrain/model references before synchronous callbacks mutate the same world.

use super::combat_projectiles::{
    integrate_particle_words, CombatProjectileProgram, CombatSurfaceOutcome,
};
use super::virus_projectile::{apply_virus_projectile_gravity, uses_virus_projectile_callbacks};
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticleTraversalTiming {
    pub elapsed_micros: u32,
    pub retail_tick: u32,
}

#[derive(Clone, Copy)]
pub struct ParticleTraversalContext<'a> {
    pub environment: ParticleEnvironment<'a>,
    pub callbacks: ParticleCallbackContext<'a>,
    pub particle_emitter: ParticleEmitterContext,
}

/// Terrain-side effects delivered in physical-particle order. Ground programs
/// share the same mutable scheduler as static hits, but do not run a hit filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParticleTerrainEvent {
    StaticImpact(ParticleStaticImpact),
    GroundProgram(CombatGroundProgramRequest),
}

/// The borrowed world host distinguishes a scheduler submission from an F800
/// result whose immediate terrain write must precede the next physical slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleTerrainResponse {
    Unhandled,
    GroundProgramAccepted,
    StaticDamage(crate::static_damage::StaticDamageOutcome),
}

/// Whether the live world has taken custody of the ordered terrain writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleTerrainPublication {
    /// Keep the writes in the collision overlay for a borrowing caller to apply.
    Deferred,
    /// Later contexts now contain these writes; never overlay or replay them.
    Committed,
}

/// Context is borrowed for one physical slot, then released before an impact.
/// A host may mutate terrain, models and actor allocations synchronously; the
/// next slot observes its current context. It must not snapshot active slots.
pub trait ParticleTraversalHost {
    fn context(&self) -> ParticleTraversalContext<'_>;
    /// Called after releasing the slot's terrain borrow, before an external
    /// callback or the next slot. Committed writes remain in the outcome as
    /// history, but leave the overlay so a later callback can supersede them.
    /// A committing host runs each infection write's listeners here.
    fn publish_terrain_mutations(
        &mut self,
        _world_fx: &mut WorldFx,
        _mutations: &[ParticleTerrainMutation],
    ) -> ParticleTerrainPublication {
        ParticleTerrainPublication::Deferred
    }
    fn entity_impact(&mut self, world_fx: &mut WorldFx, impact: ParticleEntityImpact);
    /// Real B2 write and full owner snapshot at 425D0's callback boundary.
    /// Collision-only projections cannot authorize mutable entity state.
    fn begin_attached_update(
        &mut self,
        _world_fx: &mut WorldFx,
        _request: AttachedParticleOwnerRequest,
    ) -> AttachedParticleOwnerLookup {
        AttachedParticleOwnerLookup::Blocked(AttachedParticleUpdateBlock::MutableOwnerUnavailable)
    }
    fn attached_damage(
        &mut self,
        _world_fx: &mut WorldFx,
        _request: AttachedParticleDamageRequest,
    ) -> Result<i32, crate::attached_particle_damage::AttachedParticleDamageBlock> {
        Err(crate::attached_particle_damage::AttachedParticleDamageBlock::MutableOwnerUnavailable)
    }
    fn attached_cascade_owner(
        &mut self,
        _world_fx: &mut WorldFx,
        _request: AttachedParticleCascadeOwnerRequest,
    ) -> Result<AttachedParticleCascadeOwner, AttachedParticleUpdateBlock> {
        Err(AttachedParticleUpdateBlock::CachedOwnerAllocationUnavailable)
    }
    /// `FUN_00441850`'s `FUN_004566E0`, between its sound 90 and its debris.
    /// Returns false when the host cannot run it; the update then lists it.
    fn world_radial(&mut self, _world_fx: &mut WorldFx, _request: ParticleWorldRadial) -> bool {
        false
    }
    /// `FUN_00441850`'s `FUN_00456710` for a Virus or Antidote Bomb, between
    /// its sound 90 and its debris. Returns false when the host cannot run
    /// it; the update then lists it as held.
    fn infection_radial(
        &mut self,
        _world_fx: &mut WorldFx,
        _request: ParticleInfectionRadial,
    ) -> bool {
        false
    }
    /// `FUN_0043F660 -> FUN_00410D30`, synchronous before the next slot.
    fn flare_damage(
        &mut self,
        _world_fx: &mut WorldFx,
        _request: FlareDamageRequest,
    ) -> Result<i32, crate::attached_particle_damage::AttachedParticleDamageBlock> {
        Err(crate::attached_particle_damage::AttachedParticleDamageBlock::MutableOwnerUnavailable)
    }
    /// 442950's post-hit allocation lookup, retaining dying/ineligible actors
    /// until unlink. Its pose/capability projection authorizes an offset, not
    /// the later 425D0 B2 writer or checked-damage admission.
    /// Borrowed fixture hosts can explicitly supply their collision projection.
    fn attachment_owner(
        &self,
        id: u32,
    ) -> crate::entity_collision_state::RetailRuntimeValue<Option<ParticleAttachmentOwner>> {
        use crate::entity_collision_state::RetailRuntimeValue;
        let Some(collision) = self.context().callbacks.collision else {
            return RetailRuntimeValue::Unresolved;
        };
        RetailRuntimeValue::Known(
            collision
                .entities
                .iter()
                .find(|owner| owner.entity_id == id)
                .map(ParticleAttachmentOwner::from_collision_model),
        )
    }
    /// Mutable hosts apply the write directly and return None. A host borrowing
    /// terrain for the traversal returns the exact write for the shared overlay.
    fn static_impact(
        &mut self,
        world_fx: &mut WorldFx,
        impact: ParticleStaticImpact,
    ) -> Option<ParticleTerrainMutation>;
    /// Returns true when the host took custody of the 28720 submission.
    /// Observational/borrowed hosts leave it in the update's explicit
    /// unhandled list; it is never silently discarded or replayed.
    fn ground_program_request(
        &mut self,
        _world_fx: &mut WorldFx,
        _request: CombatGroundProgramRequest,
    ) -> bool {
        false
    }
}

enum ParticleSlotExit {
    Done,
    /// A class-5/6 callback returned one after `FUN_00433720`: its listeners
    /// run (as the slot's writes publish) before `FUN_00440120` frees the
    /// carrier, so their births never find this address free.
    FreeAfterTerrainWrite,
    AttachedUpdate,
    Entity {
        impact: ParticleEntityImpact,
        sound90: bool,
    },
    Static(ParticleStaticImpact),
    GroundProgram(CombatGroundProgramRequest),
    /// F660 returns zero: the flare stays allocated after its delivery.
    FlareHit(FlareDamageRequest),
    /// F890 after its F610 burst, for a shell whose 41850 runs a radial.
    ShellTail(ShellTail),
}

#[derive(Debug, Clone, Copy)]
struct ShellTail {
    position: [f32; 3],
}

struct BorrowedEventHost<'a, EntityHandler, TerrainHandler> {
    request: ParticleUpdateRequest<'a>,
    collision_entities: Option<Cow<'a, [EntityCollisionModel]>>,
    on_entity_impact: EntityHandler,
    on_terrain_event: TerrainHandler,
}

impl<EntityHandler, TerrainHandler> ParticleTraversalHost
    for BorrowedEventHost<'_, EntityHandler, TerrainHandler>
where
    EntityHandler: FnMut(&mut WorldFx, ParticleEntityImpact) -> ParticleCollisionCacheRefresh,
    TerrainHandler: FnMut(&mut WorldFx, ParticleTerrainEvent) -> ParticleTerrainResponse,
{
    fn context(&self) -> ParticleTraversalContext<'_> {
        ParticleTraversalContext {
            environment: self.request.environment,
            callbacks: ParticleCallbackContext {
                owner_motions: self.request.callbacks.owner_motions,
                collision: self.request.callbacks.collision.map(|collision| {
                    ParticleCollisionContext {
                        entities: self
                            .collision_entities
                            .as_deref()
                            .expect("collision adapter owns its projection"),
                        model_pool: collision.model_pool,
                    }
                }),
            },
            particle_emitter: self.request.particle_emitter,
        }
    }

    fn entity_impact(&mut self, world_fx: &mut WorldFx, impact: ParticleEntityImpact) {
        let refresh = (self.on_entity_impact)(world_fx, impact);
        apply_particle_collision_cache_refresh(&mut self.collision_entities, refresh);
    }

    fn static_impact(
        &mut self,
        world_fx: &mut WorldFx,
        impact: ParticleStaticImpact,
    ) -> Option<ParticleTerrainMutation> {
        match (self.on_terrain_event)(world_fx, ParticleTerrainEvent::StaticImpact(impact)) {
            ParticleTerrainResponse::StaticDamage(
                crate::static_damage::StaticDamageOutcome::ImmediateBurn { cell, .. },
            ) => Some(ParticleTerrainMutation::ImmediateBurn { cell }),
            ParticleTerrainResponse::StaticDamage(
                crate::static_damage::StaticDamageOutcome::BurnedKind10Transition { .. },
            ) => unreachable!("the exact F800 packets cannot reach kind-10's immediate mutation"),
            _ => None,
        }
    }

    fn ground_program_request(
        &mut self,
        world_fx: &mut WorldFx,
        request: CombatGroundProgramRequest,
    ) -> bool {
        matches!(
            (self.on_terrain_event)(world_fx, ParticleTerrainEvent::GroundProgram(request)),
            ParticleTerrainResponse::GroundProgramAccepted
        )
    }
}

impl WorldFx {
    pub(super) fn update_with_borrowed_event_handlers(
        &mut self,
        request: ParticleUpdateRequest<'_>,
        on_entity_impact: impl FnMut(
            &mut WorldFx,
            ParticleEntityImpact,
        ) -> ParticleCollisionCacheRefresh,
        on_terrain_event: impl FnMut(&mut WorldFx, ParticleTerrainEvent) -> ParticleTerrainResponse,
    ) -> ParticleUpdateOutcome {
        let mut host = BorrowedEventHost {
            request,
            collision_entities: request
                .callbacks
                .collision
                .map(|collision| Cow::Borrowed(collision.entities)),
            on_entity_impact,
            on_terrain_event,
        };
        self.update_with_traversal_host(
            ParticleTraversalTiming {
                elapsed_micros: request.elapsed_micros,
                retail_tick: request.retail_tick,
            },
            &mut host,
        )
    }

    pub fn update_with_traversal_host(
        &mut self,
        timing: ParticleTraversalTiming,
        host: &mut impl ParticleTraversalHost,
    ) -> ParticleUpdateOutcome {
        let timing = ParticleTraversalTiming {
            elapsed_micros: timing.elapsed_micros.min(RETAIL_FRAME_DELTA_MAX_US),
            ..timing
        };
        let elapsed_ticks = self
            .last_retail_tick
            .map_or(0, |previous| timing.retail_tick.wrapping_sub(previous));
        self.last_retail_tick = Some(timing.retail_tick);
        // 440120 zeroes DAT_004DE844 before the walk; class 35 counts into it.
        self.reset_weather_falling_count();
        let mut outcome = ParticleUpdateOutcome::default();
        let mut committed_terrain_mutations = Vec::new();
        // Frees outside a traversal (the bulk reset, the draw) run no
        // callback and release at once.
        self.particles.defer_tails = true;
        // Do not snapshot active slots: callback allocations in a later slot
        // receive this same traversal, while earlier slots wait until next time.
        for slot in 0..MAX_WORLD_PARTICLES {
            let exit = self.advance_particle_slot(
                slot,
                timing,
                elapsed_ticks,
                host.context(),
                &mut outcome,
            );
            publish_terrain_mutations(self, host, &mut outcome, &mut committed_terrain_mutations);
            match exit {
                ParticleSlotExit::Done => (),
                ParticleSlotExit::FreeAfterTerrainWrite => {
                    self.particles.free(slot);
                }
                ParticleSlotExit::AttachedUpdate => {
                    self.update_attached_particle_slot(
                        slot,
                        timing,
                        elapsed_ticks,
                        host,
                        &mut outcome,
                    );
                }
                ParticleSlotExit::Entity { impact, sound90 } => {
                    host.entity_impact(self, impact);
                    if particle_uses_static_route_entity_hit(impact.source_particle_class) {
                        // 442950: the damage callback runs before F610, then
                        // the current physical record chooses the attachment.
                        // Callback allocations may have recycled this address.
                        if let Some(current) = self.particles.slots[slot] {
                            let context = host.context();
                            self.materialize_common_hit_burst(
                                current.position,
                                current.suppresses_impact_damage,
                                ParticleBirthContext {
                                    environment: context.environment,
                                    retail_tick: timing.retail_tick,
                                },
                            );
                        }
                        if let Some(current) = self.particles.slots[slot] {
                            if !current.suppresses_impact_damage {
                                if let crate::entity_collision_state::RetailRuntimeValue::Known(
                                    Some(target),
                                ) = host.attachment_owner(impact.target_entity_id)
                                {
                                    let emission = AttachedStaticEmission {
                                        target_handle: target.entity_id,
                                        position_world: current.position,
                                        offset_raw: attached_impact_offset_raw(
                                            world_position_to_raw(current.position),
                                            target.position_raw,
                                            target.capability_flags_at_0x64,
                                        ),
                                        particle_class: match current.source_class {
                                            52 => 83,
                                            68 => 84,
                                            _ => 86,
                                        },
                                    };
                                    self.emit_attached_static_particle_raw(emission);
                                }
                            }
                        }
                    }
                    if sound90 {
                        self.emit_fun_0043f6e0_hit_sound(impact.position_world);
                    }
                    // A synchronous allocation may have recycled this address.
                    // Retail frees the record now occupying the physical slot.
                    self.free_combat_particle(
                        slot,
                        ParticleBirthContext {
                            environment: host.context().environment,
                            retail_tick: timing.retail_tick,
                        },
                    );
                }
                ParticleSlotExit::Static(impact) => {
                    if let Some(write) = host.static_impact(self, impact) {
                        outcome.terrain_type_mutations.push(write);
                    }
                    self.free_combat_particle(
                        slot,
                        ParticleBirthContext {
                            environment: host.context().environment,
                            retail_tick: timing.retail_tick,
                        },
                    );
                }
                ParticleSlotExit::GroundProgram(request) => {
                    if !host.ground_program_request(self, request) {
                        outcome.unhandled_ground_programs.push(request);
                    }
                }
                ParticleSlotExit::FlareHit(request) => {
                    if let Err(reason) = host.flare_damage(self, request) {
                        outcome.flare_damage_blocks.push(FlareDamageBlocked {
                            physical_slot: slot,
                            request,
                            reason,
                        });
                    }
                }
                ParticleSlotExit::ShellTail(tail) => {
                    // F890 runs the +2C callback (41850) itself, then sound
                    // 62 at the record's position; FF10's free (442B40) then
                    // runs 41850 again below.
                    if let Some(particle) = self.particles.slots[slot] {
                        self.run_fun_00441850(particle, host, &mut outcome, timing);
                    }
                    let position = self.particles.slots[slot].map_or(tail.position, |p| p.position);
                    self.emit_fun_0044f450_hit_sound(62, position);
                    self.particles.free(slot);
                }
            }
            self.run_freed_tails(host, &mut outcome, timing);
            publish_terrain_mutations(self, host, &mut outcome, &mut committed_terrain_mutations);
        }
        self.particles.defer_tails = false;
        self.process_pending_with_birth_context(Some(ParticleBirthContext {
            environment: host.context().environment,
            retail_tick: timing.retail_tick,
        }));
        committed_terrain_mutations.append(&mut outcome.terrain_type_mutations);
        outcome.terrain_type_mutations = committed_terrain_mutations;
        outcome
    }

    /// `FUN_00442B40` for each shell or bomb freed in this slot: its `+2C`
    /// callback, `FUN_00441850`, with the record still linked, then the
    /// release.
    fn run_freed_tails(
        &mut self,
        host: &mut impl ParticleTraversalHost,
        outcome: &mut ParticleUpdateOutcome,
        timing: ParticleTraversalTiming,
    ) {
        while !self.particles.pending_tails.is_empty() {
            let slot = self.particles.pending_tails.remove(0);
            if let Some(particle) = self.particles.slots[slot] {
                self.run_fun_00441850(particle, host, outcome, timing);
            }
            // The callback may have recycled the address: 442B40 frees
            // whatever record holds it.
            self.particles.release(slot);
        }
    }

    /// `FUN_00441850`: sound 90, then the class's case. Class 4: the
    /// `FUN_004566E0` radial (template `0x004CD818` with the shell's source
    /// type and owner), then `FUN_00441A50` class 1 at 80000. Class 54: the
    /// radial (`0x004CD7F8`), then sixteen `FUN_004410B0` class-0x27 records.
    /// Classes 77 (Virus) and 78 (Antidote): `FUN_00456710` at radius 500,
    /// then `FUN_00441A50` class 5 or 6 at 40000. Every `FUN_00441A50` takes
    /// the null owner `DAT_004DCA00`; its record's source-type byte is the
    /// stack residue under it, the third byte of the particle's address plus
    /// 8 (`0x4D`) after the radial, the third byte of the saved class (0)
    /// after `FUN_00456710`.
    fn run_fun_00441850(
        &mut self,
        particle: WorldParticle,
        host: &mut impl ParticleTraversalHost,
        outcome: &mut ParticleUpdateOutcome,
        timing: ParticleTraversalTiming,
    ) {
        let position = particle.position;
        self.emit_fun_0044f450_hit_sound(90, position);
        match particle.source_class {
            FUN_0043F6E0_CLASS_4 | FUN_0043F6E0_CLASS_54 => {
                let base = if particle.source_class == FUN_0043F6E0_CLASS_4 {
                    FUN_00441850_CLASS_4_RADIAL
                } else {
                    FUN_00441850_CLASS_54_RADIAL
                };
                let radial = ParticleWorldRadial {
                    origin_raw: world_position_to_raw(position),
                    template: crate::radial_damage::RadialDamageTemplate {
                        trailing_raw: [
                            i32::from(particle.source_entity_type_at_birth.unwrap_or(0)),
                            particle.owner_id.unwrap_or(0) as i32,
                        ],
                        ..base
                    },
                };
                if !host.world_radial(self, radial) {
                    outcome.unrun_world_radials.push(radial);
                }
                let birth_context = ParticleBirthContext {
                    environment: host.context().environment,
                    retail_tick: timing.retail_tick,
                };
                if particle.source_class == FUN_0043F6E0_CLASS_4 {
                    self.emit_fun_00441a50(
                        position,
                        FUN_00441850_CLASS_4_DEBRIS_CLASS,
                        FUN_00441A50_CLASS_4_COUNT_BASE,
                        None,
                        Some(FUN_00441850_RADIAL_RESIDUE_SOURCE_TYPE),
                        particle.suppresses_impact_damage,
                        birth_context,
                    );
                } else {
                    self.emit_fun_00441850_class_54_410b0(
                        position,
                        particle.owner_id,
                        particle.source_entity_type_at_birth,
                        particle.suppresses_impact_damage,
                        birth_context,
                    );
                }
            }
            77 | 78 => {
                let infected = particle.source_class == 77;
                let request = ParticleInfectionRadial {
                    origin_raw: world_position_to_raw(position),
                    infected,
                };
                if !host.infection_radial(self, request) {
                    outcome.held_bomb_tails.push(HeldBombTail {
                        source_class: particle.source_class,
                        position,
                    });
                }
                let birth_context = ParticleBirthContext {
                    environment: host.context().environment,
                    retail_tick: timing.retail_tick,
                };
                self.emit_fun_00441a50(
                    position,
                    if infected { 5 } else { 6 },
                    FUN_00441A50_BOMB_COUNT_BASE,
                    None,
                    Some(0),
                    particle.suppresses_impact_damage,
                    birth_context,
                );
            }
            _ => {}
        }
    }

    fn advance_particle_slot(
        &mut self,
        slot: usize,
        timing: ParticleTraversalTiming,
        elapsed_ticks: u32,
        request: ParticleTraversalContext<'_>,
        outcome: &mut ParticleUpdateOutcome,
    ) -> ParticleSlotExit {
        let elapsed_micros = timing.elapsed_micros;
        let retail_tick = timing.retail_tick;
        let terrain_context = request.environment.terrain_context();
        let sea_level = request.environment.sea_level();
        let collision_model_pool = request
            .callbacks
            .collision
            .map(|collision| collision.model_pool);
        let collision_entities = request
            .callbacks
            .collision
            .map(|collision| collision.entities);
        let dt_secs = elapsed_micros as f32 / 1_000_000.0;
        let dt_micros = elapsed_micros as i32;
        let birth_context = ParticleBirthContext {
            environment: request.environment,
            retail_tick,
        };
        let Some(mut particle) = self.particles.slots[slot] else {
            return ParticleSlotExit::Done;
        };
        let next_age = particle.age_ticks + elapsed_ticks as f32;
        // `FUN_00440120` removes a record before integration only when
        // `new_age > lifetime`; equality still receives this update and
        // renders once. A zero-lifetime record is never materialized.
        if particle.pending_destruction
            || particle.lifetime_ticks == 0
            || next_age.max(0.0).floor() > f32::from(particle.lifetime_ticks)
        {
            self.free_combat_particle(slot, birth_context);
            return ParticleSlotExit::Done;
        }
        particle.age_ticks = next_age;
        particle.step_start_position = particle.position;
        let radius = f32::from(particle.collision_radius_raw) / 256.0;
        if !particle.water_state_initialized {
            initialize_particle_water_state(&mut particle, request.environment, retail_tick);
        }
        // FUN_00440120 consumes the classification stored by allocation or
        // the preceding traversal. It does not recompute the old state at
        // `retail_tick - elapsed_ticks`, which matters for moving waves and
        // for children allocated earlier in this same physical scan.
        particle.step_start_water_state = particle.water_state;
        let combat_program = CombatProjectileProgram::for_class(particle.source_class);
        let virus_projectile = uses_virus_projectile_callbacks(particle.source_class);
        let shell = super::shell_surface::uses_shell_surface_callback(particle.source_class);
        let attached_update = particle_uses_attached_follow_update(particle.source_class);
        let weather_fall = weather::uses_weather_fall_update_callback(particle.source_class);
        if attached_update {
            // 40D5C's nonzero descriptor model word sets particle+1D bit40;
            // 40120 at 4401E4 skips generic integration. The stored +E/+10/+12
            // words are attachment offsets, not a velocity on this branch.
            debug_assert_ne!(
                particle_descriptor(particle.source_class)
                    .unwrap()
                    .raw_u16(0x04),
                0
            );
        } else if combat_program.is_some()
            || virus_projectile
            || shell
            || weather_fall
            || uses_wind_trail_update_callback(particle.source_class)
            || uses_power_up_debris_update_callback(particle.source_class)
            || uses_death_scatter_update_callback(particle.source_class)
            || uses_fire_trail_update_callback(particle.source_class)
        {
            integrate_particle_words(&mut particle, elapsed_micros);
        } else {
            particle.position[0] =
                v2k_core::world::wrap(particle.position[0] + particle.velocity[0] * dt_secs);
            particle.position[1] += particle.velocity[1] * dt_secs;
            particle.position[2] =
                v2k_core::world::wrap(particle.position[2] + particle.velocity[2] * dt_secs);
        }
        particle.water_state = classify_particle_water(
            terrain_context,
            sea_level,
            particle.position,
            radius,
            retail_tick,
            particle.on_screen,
        );
        // The generic integrator runs before the class callback. Above
        // sea, class 0x10 then applies full gravity with no damping.
        // Class 0x12 has no equivalent callback and keeps constant
        // velocity. The short particle lifetime cannot approach the
        // original i16 velocity-wrap boundary, so this smooth conversion
        // is equivalent for the meteor burst.
        let mut keep = true;
        let mut inline_trail = None;
        if let Some(program) = combat_program {
            self.particles.slots[slot] = Some(particle);
            self.update_combat_projectile(
                program,
                slot,
                &mut particle,
                elapsed_micros,
                birth_context,
            );
        } else if virus_projectile || shell {
            apply_virus_projectile_gravity(&mut particle, elapsed_micros);
        } else if weather_fall {
            self.update_weather_fall(
                &mut particle,
                terrain_context.map(|context| context.terrain),
                elapsed_micros,
            );
        } else if matches!(
            particle.source_class,
            PRIMARY_BULLET_PARTICLE_CLASS | RAPID_PRIMARY_PARTICLE_CLASS
        ) {
            let fully_underwater = particle.water_state == 0;
            if fully_underwater {
                let drag_factor =
                    (1.0 - PRIMARY_BULLET_UNDERWATER_DRAG_PER_SECOND * dt_secs).max(0.0);
                for component in &mut particle.velocity {
                    *component *= drag_factor;
                }
            }
            if particle.velocity.iter().all(|component| {
                component.abs() < PRIMARY_BULLET_MIN_SPEED_COMPONENT_WORLD_PER_SECOND
            }) {
                // Retail frees the record inside FUN_0043EF30, after which
                // the outer mode-3 branch nominally continues with that
                // now-free class-0 record. Treat the free as terminal here:
                // emulating a stale intrusive-list record would be unsafe,
                // and no capture supports a visible post-free collision.
                keep = false;
            }
            if keep {
                let gravity = if fully_underwater {
                    METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2 * 0.5
                } else {
                    METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2
                };
                particle.velocity[1] -= gravity * dt_secs;
            }
        } else if uses_random_drift_update_callback(particle.source_class) {
            // `FUN_0043F450` advances the process-global MSVC RNG three
            // times per callback and perturbs raw Y, X, then Z velocity.
            // These increments are deliberately frame callbacks rather
            // than dt-scaled acceleration in the retail executable.
            let y_raw = i32::from(retail_random_u16(&mut self.rng_state) % 10) - 5;
            let x_raw = i32::from(retail_random_u16(&mut self.rng_state) & 7) - 4;
            let z_raw = i32::from(retail_random_u16(&mut self.rng_state) & 3) - 2;
            let delta = raw_velocity_to_world([x_raw, y_raw, z_raw]);
            for (component, increment) in particle.velocity.iter_mut().zip(delta) {
                *component += increment;
            }
        } else if matches!(
            particle.source_class,
            PRIMARY_UNDERWATER_IMPACT_CLASS
                | STATIC_FLAME_UNDERWATER_CLASS
                | PLAYER_SUBMERGED_DOWNWASH_PARTICLE_CLASS
        ) {
            let fully_underwater = particle.water_state == 0;
            if !fully_underwater {
                // Class 42's `FUN_0043EFD0` frees the bubble as soon as it
                // intersects or rises above the water surface.
                keep = false;
            }
            if keep {
                let rise_raw = dt_micros >> 10;
                particle.velocity[1] += raw_velocity_to_world([0, rise_raw, 0])[1];
                let horizontal_drag = 1.0 - (dt_micros >> 2) as f32 / 32768.0;
                particle.velocity[0] *= horizontal_drag;
                particle.velocity[2] *= horizontal_drag;
            }
        } else if uses_downwash_debris_update_callback(particle.source_class) {
            // FUN_004423C0 applies ordinary gravity, then keeps colored
            // downwash debris on the sampled terrain with an exact
            // one-eighth vertical bounce. FUN_00440120 passes
            // `(water_state == 0)` as callback arg2 and FUN_004423C0
            // returns immediately when that value is nonzero, so this
            // policy runs only while the record is not fully submerged.
            // It remains distinct from the descriptor-wide F260 gravity
            // family.
            if particle.water_state != 0 {
                particle.velocity[1] -= METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2 * dt_secs;
                if let Some(context) = terrain_context {
                    let position_raw = world_position_to_raw(particle.position);
                    let surface_raw = bilinear_terrain_height_raw(
                        context.terrain,
                        position_raw[0],
                        position_raw[2],
                    );
                    if position_raw[1] < surface_raw {
                        particle.position[1] = f32::from(surface_raw) / 256.0;
                        let vertical_raw = world_velocity_component_to_raw(particle.velocity[1]);
                        particle.velocity[1] =
                            raw_velocity_to_world([0, -(vertical_raw / 8), 0])[1];
                    }
                }
            }
        } else if uses_power_up_debris_update_callback(particle.source_class) {
            self.particles.slots[slot] = Some(particle);
            self.update_power_up_debris(slot, &mut particle, elapsed_micros, birth_context);
        } else if uses_fire_trail_update_callback(particle.source_class) {
            // Class 93 shares F350 with the fireballs but keeps the ballistic
            // E4F0 surface tail, so it is not a combat program.
            self.particles.slots[slot] = Some(particle);
            self.update_fire_trail(slot, &mut particle, elapsed_micros, birth_context);
        } else if uses_death_scatter_update_callback(particle.source_class) {
            self.particles.slots[slot] = Some(particle);
            self.update_death_scatter(slot, &mut particle, elapsed_micros, birth_context);
        } else if uses_gravity_update_callback(particle.source_class) {
            // FUN_0043F260 applies ordinary gravity above water and half
            // gravity while the particle sphere is fully submerged. Its
            // descriptor slot is independent of collision mode: class 5,
            // for example, uses this update with its distinct mode-3
            // FUN_0043E180 collision callback rather than mode-1/E230.
            let gravity = if particle.water_state == 0 {
                METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2 * 0.5
            } else {
                METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2
            };
            particle.velocity[1] -= gravity * dt_secs;
        } else if attached_update {
            // Mode0 has no contact tail. End the geometry borrow before B2
            // mutation, follow, inline allocator calls and damage admission.
            self.particles.slots[slot] = Some(particle);
            return ParticleSlotExit::AttachedUpdate;
        } else if uses_ballistic_trail_update_callback(particle.source_class) {
            // FUN_0043ECD0 is shared by class 16's meteor scatter,
            // class 30's common-explosion scatter, and class 58. Every
            // descriptor using it attempts one trail after ordinary
            // integration even for a zero-delta traversal. The callback
            // compares the post-integration centre to the authored flat
            // sea plane: class 31 above it, class 42 at or below it.
            let trail_class =
                if sea_level.is_some_and(|sea_level| particle.position[1] <= sea_level) {
                    BALLISTIC_UNDERWATER_TRAIL_CLASS
                } else {
                    METEOR_TRAIL_CLASS
                };
            inline_trail = Some((particle.position, trail_class));
            // It ends in 0x43F260(p, submerged, n): half gravity when fully below.
            let gravity = if particle.water_state == 0 {
                METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2 * 0.5
            } else {
                METEOR_SCATTER_GRAVITY_WORLD_PER_SEC2
            };
            particle.velocity[1] -= gravity * dt_secs;
        } else if uses_wind_trail_update_callback(particle.source_class) {
            // FUN_0043F290 -> FUN_0044F0C0 (mass 5) after the word
            // integration: the world's wind, or its plain drag.
            match (self.particle_wind, terrain_context) {
                (Some(wind), Some(context)) => {
                    let mut velocity = particle
                        .velocity
                        .map(|component| world_velocity_component_to_raw(component) as i16);
                    crate::common_mover::environment::apply_particle_wind_drag_raw(
                        &mut velocity,
                        world_position_to_raw(particle.position),
                        wind,
                        context.terrain,
                        WIND_TRAIL_MASS_RAW,
                        elapsed_micros,
                    );
                    particle.velocity = raw_velocity_to_world(velocity.map(i32::from));
                }
                _ => {
                    if !self.wind_trail_stop_reported {
                        self.wind_trail_stop_reported = true;
                        eprintln!("Particle class {} wind 0x0044F0C0 stopped at unresolved data: no published wind or terrain; its velocity is held", particle.source_class);
                    }
                }
            }
        }

        // Class 32's FUN_00442920 looks up the source handle stored in the
        // particle, then copies the entity's current velocity. Integration
        // above deliberately consumed the preceding velocity first.
        if particle.source_class == PRIMARY_MUZZLE_PARTICLE_CLASS {
            if let Some(owner_id) = particle.owner_id {
                if let Some(owner) = request
                    .callbacks
                    .owner_motions
                    .iter()
                    .find(|owner| owner.owner_id == owner_id)
                {
                    particle.velocity = owner.velocity;
                }
            }
        }

        if !keep {
            self.particles.free(slot);
            return ParticleSlotExit::Done;
        }

        // Finish the parent write before invoking the allocator. This is
        // both borrow-safe and faithful: a recycled slot must never be
        // overwritten afterward by a stale local copy.
        self.particles.slots[slot] = Some(particle);

        if let Some((position, source_class)) = inline_trail.take() {
            // ECD0 attempts its selected trail from inside the update callback,
            // before FUN_00440120 enters the descriptor's collision-mode
            // dispatch. This order matters when the fixed pool is near
            // saturation and when both children land in later physical
            // slots during the same traversal.
            let mut trail = ballistic_trail_spawn(source_class);
            trail.suppresses_impact_damage = particle.suppresses_impact_damage;
            self.materialize_particle_spawn_with_birth_context(
                position,
                trail,
                Some(birth_context),
            );
        }

        if particle_uses_flare_entity_hit(particle.source_class) {
            // Mode 4 runs F980 alone: no terrain or static-model stage.
            let (Some(entities), Some(model_pool)) = (collision_entities, collision_model_pool)
            else {
                return ParticleSlotExit::Done;
            };
            let Some(target_handle) = retail_swept_model_hit(
                particle.step_start_position,
                particle.position,
                particle.collision_radius_raw,
                particle.owner_id,
                particle.age_ticks,
                entities,
                model_pool,
            ) else {
                return ParticleSlotExit::Done;
            };
            self.materialize_primary_impact_effect(
                PrimaryImpactEffect::HitBurst(particle.position),
                particle.suppresses_impact_damage,
                birth_context,
            );
            if particle.suppresses_impact_damage {
                return ParticleSlotExit::Done;
            }
            return ParticleSlotExit::FlareHit(FlareDamageRequest {
                target_handle,
                source_entity_type_raw: particle.source_entity_type_at_birth.map_or(0, u32::from),
                owner_handle: particle.owner_id,
                ratio_numerator: (elapsed_micros >> 2) as u16,
            });
        }

        if virus_projectile
            && self.dispatch_virus_projectile_contacts(
                slot,
                &mut particle,
                request,
                retail_tick,
                &outcome.terrain_type_mutations,
            )
        {
            return ParticleSlotExit::Done;
        }

        if is_supported_primary_projectile(particle.source_class) {
            if let (Some(entities), Some(model_pool)) = (collision_entities, collision_model_pool) {
                let primary = ParticleCollisionContext {
                    entities,
                    model_pool,
                };
                let dispatch = detect_primary_collision(
                    slot,
                    &mut particle,
                    primary,
                    terrain_context,
                    retail_tick,
                    &outcome.terrain_type_mutations,
                );
                self.particles.slots[slot] = Some(particle);
                for effect in dispatch.effects {
                    self.materialize_primary_impact_effect(
                        effect,
                        particle.suppresses_impact_damage,
                        birth_context,
                    );
                }
                for impact in dispatch.impacts {
                    if let PrimaryImpact::StaticTile(mut static_impact) = impact {
                        // F800 re-reads suppression after F610. Only the
                        // unsuppressed branch resolves the then-current
                        // Section-10 cell before entering FUN_00427950.
                        if static_impact.damage.is_some() {
                            static_impact.current = resolve_particle_static_damage_snapshot(
                                terrain_context,
                                collision_model_pool,
                                static_impact.cell,
                                &outcome.terrain_type_mutations,
                            );
                        }
                        outcome
                            .primary_impacts
                            .push(PrimaryImpact::StaticTile(static_impact));
                        return ParticleSlotExit::Static(static_impact);
                    } else {
                        outcome.primary_impacts.push(impact);
                    }
                }
                if let Some(entity_impact) = dispatch.entity_impact {
                    outcome.entity_impacts.push(entity_impact);
                    debug_assert!(!dispatch.keep_particle);
                    return ParticleSlotExit::Entity {
                        impact: entity_impact,
                        sound90: false,
                    };
                }
                if !dispatch.keep_particle {
                    // The callback may synchronously recycle this address.
                    // FUN_00440120 frees whatever record occupies the
                    // physical slot after the callback returns.
                    self.particles.free(slot);
                    return ParticleSlotExit::Done;
                }
            }
        } else if is_f6e0_primary_projectile(particle.source_class) {
            if let Some(model_pool) = collision_model_pool {
                if let Some(entities) = collision_entities {
                    let primary = ParticleCollisionContext {
                        entities,
                        model_pool,
                    };
                    if let Some(entity_impact) = detect_f6e0_entity_hit(slot, &particle, primary) {
                        self.particles.slots[slot] = Some(particle);
                        self.materialize_primary_impact_effect(
                            PrimaryImpactEffect::HitBurst(entity_impact.position_world),
                            particle.suppresses_impact_damage,
                            birth_context,
                        );
                        outcome.entity_impacts.push(entity_impact);
                        return ParticleSlotExit::Entity {
                            impact: entity_impact,
                            sound90: true,
                        };
                    }
                }
                // FUN_0043FF10 writes the refined probe, then FUN_0043F890
                // runs F610. Classes 4, 54, 77 and 78 then run FUN_00441850
                // and the F890 tail's sound 62 in the exit, where the host
                // can run the radial; the free runs FUN_00441850 again.
                if let Some(context) = terrain_context {
                    if let Some(terrain_objects) = context.terrain_objects {
                        if let Some(static_hit) = retail_swept_static_tile_hit(
                            particle.step_start_position,
                            particle.position,
                            particle.collision_radius_raw,
                            context.terrain,
                            terrain_objects,
                            retail_tick,
                            model_pool,
                            &outcome.terrain_type_mutations,
                        ) {
                            particle.position = static_hit.position_world;
                            let position = static_hit.position_world;
                            let source_class = particle.source_class;
                            let suppressed = particle.suppresses_impact_damage;
                            self.particles.slots[slot] = Some(particle);
                            self.materialize_primary_impact_effect(
                                PrimaryImpactEffect::HitBurst(position),
                                suppressed,
                                birth_context,
                            );
                            if matches!(
                                source_class,
                                FUN_0043F6E0_CLASS_4 | FUN_0043F6E0_CLASS_54 | 77 | 78
                            ) {
                                return ParticleSlotExit::ShellTail(ShellTail { position });
                            }
                            self.particles.free(slot);
                            return ParticleSlotExit::Done;
                        }
                    }
                }
            }
        } else if is_f780_primary_projectile(particle.source_class)
            || particle_uses_fun_0043f7c0_entity_hit(particle.source_class)
        {
            // F780/F7C0 omit F610. Suppression skips 11250/11320 but still
            // consumes the parent. Mode3 then tries FF10 with F920/F950
            // before the E180/E1A0 surface tail.
            if let Some(model_pool) = collision_model_pool {
                if let Some(entities) = collision_entities {
                    let primary = ParticleCollisionContext {
                        entities,
                        model_pool,
                    };
                    if let Some(entity_impact) =
                        detect_model_switch_particle_entity_hit(slot, &particle, primary)
                    {
                        self.particles.slots[slot] = Some(particle);
                        if entity_impact.damage.is_some() {
                            outcome.entity_impacts.push(entity_impact);
                            return ParticleSlotExit::Entity {
                                impact: entity_impact,
                                sound90: false,
                            };
                        }
                        self.particles.free(slot);
                        return ParticleSlotExit::Done;
                    }
                }
                if let Some(context) = terrain_context {
                    if let Some(terrain_objects) = context.terrain_objects {
                        if let Some(static_hit) = retail_swept_static_tile_hit(
                            particle.step_start_position,
                            particle.position,
                            particle.collision_radius_raw,
                            context.terrain,
                            terrain_objects,
                            retail_tick,
                            model_pool,
                            &outcome.terrain_type_mutations,
                        ) {
                            particle.position = static_hit.position_world;
                            let cell = static_hit.cell;
                            let suppressed = particle.suppresses_impact_damage;
                            self.particles.slots[slot] = Some(particle);
                            if !suppressed {
                                queue_static_model_switch_infection(
                                    cell,
                                    if particle_uses_fun_0043f7c0_entity_hit(particle.source_class)
                                    {
                                        TerrainContactMode::Cleanse
                                    } else {
                                        TerrainContactMode::Infect
                                    },
                                    context.terrain,
                                    &mut outcome.terrain_type_mutations,
                                );
                            }
                            return ParticleSlotExit::FreeAfterTerrainWrite;
                        }
                    }
                }
            }
        }

        if shell {
            if let Some(context) = terrain_context {
                if self.dispatch_shell_surface(slot, context, retail_tick) {
                    self.particles.free(slot);
                }
            }
            return ParticleSlotExit::Done;
        }

        if let Some(program) = ProjectileModelSweepProgram::for_class(particle.source_class) {
            if let (Some(entities), Some(model_pool)) = (collision_entities, collision_model_pool) {
                let collision = ParticleCollisionContext {
                    entities,
                    model_pool,
                };
                if let Some(impact) = detect_damage_projectile_sweep(
                    program,
                    slot,
                    &mut particle,
                    ProjectileSweepFrame {
                        collision,
                        terrain_context,
                        retail_tick,
                        terrain_type_mutations: &outcome.terrain_type_mutations,
                    },
                ) {
                    self.particles.slots[slot] = Some(particle);
                    match impact {
                        BallisticSweepImpact::Entity(entity_impact) => {
                            if !particle_uses_static_route_entity_hit(particle.source_class) {
                                self.materialize_common_hit_burst(
                                    entity_impact.position_world,
                                    particle.suppresses_impact_damage,
                                    birth_context,
                                );
                            }
                            outcome.entity_impacts.push(entity_impact);
                            return ParticleSlotExit::Entity {
                                impact: entity_impact,
                                sound90: false,
                            };
                        }
                        BallisticSweepImpact::StaticTile(mut static_impact) => {
                            self.materialize_common_hit_burst(
                                static_impact.position_world,
                                particle.suppresses_impact_damage,
                                birth_context,
                            );
                            if static_impact.damage.is_some() {
                                static_impact.current = resolve_particle_static_damage_snapshot(
                                    terrain_context,
                                    collision_model_pool,
                                    static_impact.cell,
                                    &outcome.terrain_type_mutations,
                                );
                            }
                            outcome.ballistic_static_impacts.push(static_impact);
                            return ParticleSlotExit::Static(static_impact);
                        }
                        BallisticSweepImpact::ConsumedStaticNoOp { .. } => {
                            // `FUN_0042E8E0`: the parent is already stored
                            // above; free it with no burst, damage, or program.
                            self.particles.free(slot);
                            return ParticleSlotExit::Done;
                        }
                    }
                }
            }
        }

        if uses_class_87_sweep_callbacks(particle.source_class) {
            if let (Some(entities), Some(model_pool)) = (collision_entities, collision_model_pool) {
                let collision = ParticleCollisionContext {
                    entities,
                    model_pool,
                };
                if let Some(impact) = detect_class_87_sweep(
                    slot,
                    &mut particle,
                    collision,
                    terrain_context,
                    retail_tick,
                    &outcome.terrain_type_mutations,
                ) {
                    self.particles.slots[slot] = Some(particle);
                    match impact {
                        Class87SweepImpact::Entity(entity_impact) => {
                            self.materialize_common_hit_burst(
                                entity_impact.position_world,
                                particle.suppresses_impact_damage,
                                birth_context,
                            );
                            outcome.entity_impacts.push(entity_impact);
                            return ParticleSlotExit::Entity {
                                impact: entity_impact,
                                sound90: false,
                            };
                        }
                        Class87SweepImpact::StaticTile(static_impact) => {
                            outcome.class_87_static_impacts.push(static_impact);
                        }
                    }
                    self.particles.free(slot);
                    return ParticleSlotExit::Done;
                }
            }
        }

        if CombatProjectileProgram::for_class(particle.source_class).is_some() {
            if let Some(context) = terrain_context {
                let result = self.dispatch_combat_projectile_surface(
                    slot,
                    &mut particle,
                    context,
                    birth_context,
                );
                self.particles.slots[slot] = Some(particle);
                match result {
                    CombatSurfaceOutcome::Continue => (),
                    CombatSurfaceOutcome::Consume => {
                        self.free_combat_particle(slot, birth_context);
                        return ParticleSlotExit::Done;
                    }
                    CombatSurfaceOutcome::GroundProgram(request) => {
                        return ParticleSlotExit::GroundProgram(request)
                    }
                }
            }
        }

        if uses_ballistic_surface_callback(particle.source_class) {
            if let Some(context) = terrain_context {
                if !self.dispatch_ballistic_surface_collision(
                    slot,
                    &mut particle,
                    context,
                    birth_context,
                ) {
                    self.particles.free(slot);
                    return ParticleSlotExit::Done;
                }
                self.particles.slots[slot] = Some(particle);
            }
        }

        if uses_projectile_surface_callback(particle.source_class)
            || uses_direct_replacement_surface_callback(particle.source_class)
        {
            if let Some(context) = terrain_context {
                if !self.dispatch_projectile_surface_collision(
                    slot,
                    &mut particle,
                    context,
                    birth_context,
                    request.particle_emitter,
                ) {
                    self.particles.free(slot);
                    return ParticleSlotExit::Done;
                }
                self.particles.slots[slot] = Some(particle);
            }
        }

        if let Some(terrain_contact_mode) = terrain_contact_mode_for_particle(particle.source_class)
        {
            if let Some(context) = terrain_context {
                if !Self::dispatch_terrain_contact_surface_collision(
                    &mut particle,
                    terrain_contact_mode,
                    context,
                    retail_tick,
                    &mut outcome.terrain_type_mutations,
                ) {
                    self.particles.slots[slot] = Some(particle);
                    return ParticleSlotExit::FreeAfterTerrainWrite;
                }
                self.particles.slots[slot] = Some(particle);
            }
        }

        if uses_player_surface_probe_callback(particle.source_class) {
            if let Some(context) = terrain_context {
                if !self.dispatch_player_surface_probe_collision(&particle, context, birth_context)
                {
                    self.particles.free(slot);
                    return ParticleSlotExit::Done;
                }
            }
        }

        // Mode 1 with the return-1 contact (0x426F80, the static flame): the
        // first water entry or ground touch frees the record.
        if frees_at_first_mode_one_contact(particle.source_class)
            && ((particle.step_start_water_state == 2 && particle.water_state < 2)
                || terrain_context.is_some_and(|context| {
                    super::virus_projectile::mode_three_touches_ground(context.terrain, &particle)
                }))
        {
            self.particles.free(slot);
            return ParticleSlotExit::Done;
        }

        if uses_mode_one_surface_callback(particle.source_class)
            || uses_death_scatter_surface_callback(particle.source_class)
        {
            if let Some(context) = terrain_context {
                if !self.dispatch_mode_one_surface_collision(
                    slot,
                    &mut particle,
                    context,
                    birth_context,
                ) {
                    // E230 selector 6 returns one after its allocation
                    // attempt, and FUN_00440120 then frees this address.
                    // If same-priority recycling replaced the address, that
                    // replacement is deliberately what retail frees.
                    self.particles.free(slot);
                    return ParticleSlotExit::Done;
                }
                self.particles.slots[slot] = Some(particle);
            }
        }
        ParticleSlotExit::Done
    }
}

fn publish_terrain_mutations(
    world_fx: &mut WorldFx,
    host: &mut impl ParticleTraversalHost,
    outcome: &mut ParticleUpdateOutcome,
    committed: &mut Vec<ParticleTerrainMutation>,
) {
    if !outcome.terrain_type_mutations.is_empty()
        && host.publish_terrain_mutations(world_fx, &outcome.terrain_type_mutations)
            == ParticleTerrainPublication::Committed
    {
        committed.append(&mut outcome.terrain_type_mutations);
    }
}
