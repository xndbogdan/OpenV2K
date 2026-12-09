//! Descriptor-owned motion and surface tails for 38/49/55/56/80/81/82 in FUN_00440120.
//! Model sweeps precede these tails; a queued 28720 program runs in the next
//! static-program pass, while allocations and sounds happen in this callback.

use super::*;

/// FUN_00441B70 -> FUN_00428720's fixed 4C98F8 program (time 0, opcode 11,
/// argument 1). This is a ground-program submission, not a damage packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatGroundProgramRequest {
    pub position_raw: [i16; 3],
}

/// Actual descriptor selected by 410B0 before the 40A60 allocation attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatProjectileBirth {
    pub slot: usize,
    pub particle_class: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CombatProjectileProgram {
    DragonFireball,
    /// Aquatic Plasma Vortex (class 89): update 0x43EE30, surface 0x441C40.
    AquaticVortex,
    TurretBolt(TurretBoltPair),
    SubmergedTurretBolt(TurretBoltPair),
}

/// 4410B0, 441C90 and 43F030 preserve each authored bolt descriptor pair.
///Their callbacks are shared, but their color and damage packets are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TurretBoltPair {
    Class49,
    Class55,
    Class56,
}

impl TurretBoltPair {
    const fn airborne(self) -> u8 {
        match self {
            Self::Class49 => 49,
            Self::Class55 => 55,
            Self::Class56 => 56,
        }
    }

    pub(super) const fn submerged(self) -> u8 {
        match self {
            Self::Class49 => 80,
            Self::Class55 => 81,
            Self::Class56 => 82,
        }
    }
}

/// `FUN_004410B0`: the class and raw height shift 440A60 receives for a birth
/// above, or at/below, the flat sea; `None` where retail births nothing. Its
/// plasma pairs (17/18) and class35's above-sea velocity have no caller here.
pub(super) const fn retag_410b0(class: u8, submerged: bool) -> Option<(u8, i16)> {
    if !submerged {
        return match class {
            42..=46 => None,
            _ => Some((class, 0)),
        };
    }
    match class {
        3 | 38 | 39 | 57 => Some((TYPE13_PROJECTILE_UNDERWATER_PARTICLE_CLASS, -100)),
        49 => Some((TurretBoltPair::Class49.submerged(), 0)),
        55 => Some((TurretBoltPair::Class55.submerged(), 0)),
        56 => Some((TurretBoltPair::Class56.submerged(), 0)),
        32 | 34 | 35 | 40 => None,
        _ => Some((class, 0)),
    }
}

impl CombatProjectileProgram {
    pub(super) fn for_class(class: u8) -> Option<Self> {
        let descriptor = particle_descriptor(class)?;
        let (program, update, surface, cleanup) = match class {
            38 | 39 | 85 => (Self::DragonFireball, 0x0043_F350, 0x0044_1B70, 0),
            89 => (Self::AquaticVortex, 0x0043_EE30, 0x0044_1C40, 0),
            49 => (
                Self::TurretBolt(TurretBoltPair::Class49),
                0x0042_E8E0,
                0x0044_1C90,
                0,
            ),
            55 => (
                Self::TurretBolt(TurretBoltPair::Class55),
                0x0042_E8E0,
                0x0044_1C90,
                0,
            ),
            56 => (
                Self::TurretBolt(TurretBoltPair::Class56),
                0x0042_E8E0,
                0x0044_1C90,
                0,
            ),
            80 => (
                Self::SubmergedTurretBolt(TurretBoltPair::Class49),
                0x0043_F030,
                0x0044_1C90,
                0x0044_2140,
            ),
            81 => (
                Self::SubmergedTurretBolt(TurretBoltPair::Class55),
                0x0043_F030,
                0x0044_1C90,
                0x0044_2140,
            ),
            82 => (
                Self::SubmergedTurretBolt(TurretBoltPair::Class56),
                0x0043_F030,
                0x0044_1C90,
                0x0044_2140,
            ),
            _ => return None,
        };
        (descriptor.raw_byte(0x0e) == 3
            && descriptor.raw_u32(0x14) == update
            && descriptor.raw_u32(0x18) == surface
            && descriptor.raw_u32(0x2c) == cleanup)
            .then_some(program)
    }
}

/// 40120 narrows each signed product before adding it to a signed word.
/// Fractional displacement is discarded on every visit, including tiny
/// frames; a floating accumulator changes both collision and aim timing.
pub(super) fn integrate_particle_words(particle: &mut WorldParticle, elapsed_micros: u32) {
    let position = world_position_to_raw(particle.position);
    let velocity = particle
        .velocity
        .map(|v| world_velocity_component_to_raw(v) as i16);
    let scale = (elapsed_micros >> 5) as i32;
    particle.position = raw_position_to_world(std::array::from_fn(|axis| {
        position[axis].wrapping_add((i32::from(velocity[axis]) * scale >> 15) as i16)
    }));
}

/// `FUN_0043EFD0` on a record still fully underwater, in its i16 velocity
/// words: Y rises by `dt >> 10`; X and Z each lose `v * (dt >> 2) >> 15`, an
/// arithmetic shift that rounds toward minus infinity.
pub(super) fn apply_bubble_rise_and_drag(particle: &mut WorldParticle, elapsed_micros: u32) {
    let dt = elapsed_micros as i32;
    let drag = |v: i16| v.wrapping_sub(((i32::from(v) * (dt >> 2)) >> 15) as i16);
    let velocity = particle
        .velocity
        .map(|v| world_velocity_component_to_raw(v) as i16);
    let velocity = [
        drag(velocity[0]),
        velocity[1].wrapping_add((dt >> 10) as i16),
        drag(velocity[2]),
    ];
    particle.velocity = raw_velocity_to_world(velocity.map(i32::from));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CombatSurfaceOutcome {
    Continue,
    Consume,
    GroundProgram(CombatGroundProgramRequest),
}

fn flat_sea_raw(environment: ParticleEnvironment<'_>) -> Option<i16> {
    match environment {
        ParticleEnvironment::Dry => None,
        ParticleEnvironment::FlatWater { sea_level } => {
            Some(world_position_to_raw([0.0, sea_level, 0.0])[1])
        }
        // 410B0 and 41770 compare the authored sea word even when waves
        // are disabled. This is distinct from collision classification.
        ParticleEnvironment::Terrain(context) => Some(context.terrain.sea_level_raw()),
    }
}

impl WorldFx {
    /// A birth through `FUN_004410B0`: [`retag_410b0`], then 440A60.
    pub fn materialize_combat_projectile_410b0(
        &mut self,
        mut request: DescriptorParticleRequest,
        environment: ParticleEnvironment<'_>,
        retail_tick: u32,
    ) -> Option<CombatProjectileBirth> {
        let submerged = flat_sea_raw(environment).is_some_and(|sea| request.position_raw[1] <= sea);
        let (class, y_shift) = retag_410b0(request.source_class, submerged)?;
        request.source_class = class;
        request.position_raw[1] = request.position_raw[1].wrapping_add(y_shift);
        self.materialize_descriptor_particle_request(request, environment, retail_tick)
            .map(|slot| CombatProjectileBirth {
                slot,
                particle_class: request.source_class,
            })
    }

    pub(super) fn update_combat_projectile(
        &mut self,
        program: CombatProjectileProgram,
        slot: usize,
        particle: &mut WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
    ) {
        match program {
            CombatProjectileProgram::DragonFireball => {
                self.update_fire_trail(slot, particle, elapsed_micros, birth)
            }
            CombatProjectileProgram::AquaticVortex => {
                if particle.water_state != 0 {
                    // 43EF0B: F260 with its flag clear subtracts the whole
                    // per-pass gravity word (40162) from raw Y velocity.
                    let gravity = ((i64::from(elapsed_micros) * 0x30_0000) >> 31) as i16;
                    let vertical = (world_velocity_component_to_raw(particle.velocity[1]) as i16)
                        .wrapping_sub(gravity);
                    particle.velocity[1] = raw_velocity_to_world([0, i32::from(vertical), 0])[1];
                    return;
                }
                // Fully submerged: no gravity. One class-43 bubble per
                // 4CB500>>5 of the pass, walking back along the path, thrown
                // sideways: (vz/4, vy/2, -vx/4) with these exact roundings.
                let budget = 5_000_000_i32 - 64 * self.frame_pacing.count_scale_q16 as i32;
                let step_micros = budget >> 5;
                let motion_scale = budget >> 10;
                let velocity = particle
                    .velocity
                    .map(|v| world_velocity_component_to_raw(v) as i16);
                let step = velocity.map(|v| (motion_scale * i32::from(v) >> 15) as i16);
                let bubble_velocity = [
                    (-((-i32::from(velocity[2])) >> 2)) as i16,
                    velocity[1] >> 1,
                    (-(i32::from(velocity[0]) >> 2)) as i16,
                ];
                let mut position = world_position_to_raw(particle.position);
                let mut remaining = elapsed_micros as i32;
                loop {
                    for axis in 0..3 {
                        position[axis] = position[axis].wrapping_sub(step[axis]);
                    }
                    self.materialize_descriptor_particle_request(
                        DescriptorParticleRequest {
                            source_class: 43,
                            position_raw: position,
                            velocity_raw: bubble_velocity,
                            owner: Some(ParticleOwnerAtBirth {
                                entity_id: 0,
                                entity_type: 0,
                            }),
                            suppresses_impact_damage: particle.suppresses_impact_damage,
                        },
                        birth.environment,
                        birth.retail_tick,
                    );
                    remaining -= step_micros;
                    if remaining <= 0 {
                        break;
                    }
                }
            }
            CombatProjectileProgram::TurretBolt(_) => (), // 42E8E0
            CombatProjectileProgram::SubmergedTurretBolt(pair) => {
                // F030 first restores the airborne descriptor when the
                // sphere is no longer fully submerged, resetting age to 0.
                if particle.water_state != 0 {
                    // 43F11A restores 80→49; 43F0C2 restores 81→55;
                    // 43F067 restores 82→56.
                    self.relink_combat_projectile(slot, particle, pair.airborne());
                }
                if particle.age_ticks > 5.0 {
                    particle.pending_destruction = true;
                }
                // Flag80 is consumed only by the next 40120 precheck.
            }
        }
    }

    /// 43ED80 and 43F4B0 share this puff walk: one puff at the current
    /// position, then, only when the pass outlasts the 4CB500 quantum, one
    /// more per quantum walking back along the path (step velocity*(q>>5)>>15).
    fn emit_backfilled_puffs(
        &mut self,
        particle: &WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
        class_at: impl Fn([i16; 3]) -> u8,
    ) {
        let budget = 5_000_000_i32 - 64 * self.frame_pacing.count_scale_q16 as i32;
        let velocity = particle
            .velocity
            .map(|v| world_velocity_component_to_raw(v) as i16);
        let step = velocity.map(|v| ((i32::from(v) * (budget >> 5)) >> 15) as i16);
        let mut position = world_position_to_raw(particle.position);
        let mut remaining = elapsed_micros as i32;
        let puff = |fx: &mut Self, position: [i16; 3]| {
            fx.materialize_descriptor_particle_request(
                DescriptorParticleRequest {
                    source_class: class_at(position),
                    position_raw: position,
                    velocity_raw: [0; 3],
                    owner: Some(ParticleOwnerAtBirth {
                        entity_id: 0,
                        entity_type: 0,
                    }),
                    suppresses_impact_damage: particle.suppresses_impact_damage,
                },
                birth.environment,
                birth.retail_tick,
            );
        };
        puff(self, position);
        if remaining > budget {
            loop {
                for axis in 0..3 {
                    position[axis] = position[axis].wrapping_sub(step[axis]);
                }
                puff(self, position);
                remaining -= budget;
                if remaining <= 0 {
                    break;
                }
            }
        }
    }

    /// Subtract `gravity` (a signed word) from raw Y velocity.
    fn pull_down(particle: &mut WorldParticle, gravity: i16) {
        let vertical =
            (world_velocity_component_to_raw(particle.velocity[1]) as i16).wrapping_sub(gravity);
        particle.velocity[1] = raw_velocity_to_world([0, i32::from(vertical), 0])[1];
    }

    /// FUN_0043ED80 (classes 94/95): a smoke puff (4417E0: class 42 at or
    /// below the flat sea plane, else 31), then half of the pass's gravity word.
    pub(super) fn update_power_up_debris(
        &mut self,
        slot: usize,
        particle: &mut WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
    ) {
        let sea = flat_sea_raw(birth.environment);
        self.emit_backfilled_puffs(particle, elapsed_micros, birth, |position| {
            if sea.is_some_and(|sea| position[1] <= sea) {
                42
            } else {
                31
            }
        });
        Self::pull_down(
            particle,
            (((i64::from(elapsed_micros) * 0x30_0000) >> 31) as i16) >> 1,
        );
        self.particles.slots[slot] = Some(*particle);
    }

    /// FUN_0043F4B0 (class 37): a class-36 puff per visit, then F260 gravity,
    /// halved while the sphere is fully submerged.
    pub(super) fn update_death_scatter(
        &mut self,
        slot: usize,
        particle: &mut WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
    ) {
        self.emit_backfilled_puffs(particle, elapsed_micros, birth, |_| 36);
        let gravity = ((i64::from(elapsed_micros) * 0x30_0000) >> 31) as i16;
        Self::pull_down(
            particle,
            if particle.water_state == 0 {
                gravity >> 1
            } else {
                gravity
            },
        );
        self.particles.slots[slot] = Some(*particle);
    }

    /// FUN_0043F350 (classes 38, 39, 85, 93): one trail child (class 40 behind
    /// a class 38, class 41 behind the others) and a gravity step per 4CB500
    /// quantum of the pass, with three random position jitters, unless the
    /// sphere is fully submerged.
    pub(super) fn update_fire_trail(
        &mut self,
        slot: usize,
        particle: &mut WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
    ) {
        if particle.water_state == 0 {
            return;
        }
        // 40120 writes 4CB500 once per pass; F350 consumes its two
        // different shifts and executes its loop at least once.
        let budget = 5_000_000_i32 - 64 * self.frame_pacing.count_scale_q16 as i32;
        let step_micros = budget >> 5;
        let motion_scale = budget >> 10;
        let gravity = ((i64::from(step_micros) * 0x30_0000) >> 31) as i16;
        let mut remaining = elapsed_micros as i32;
        let mut trail_position = world_position_to_raw(particle.position);
        let mut velocity = particle
            .velocity
            .map(|v| world_velocity_component_to_raw(v) as i16);
        // 43F39D: the child is 0x28 + (parent class != 0x26).
        let child_class = if particle.source_class == 38 { 40 } else { 41 };
        loop {
            // 410B0 rejects class 40 (not 41) at/below flat sea; the attempt
            // still precedes gravity and all three random draws.
            self.emit_combat_410b0_child(
                child_class,
                trail_position,
                particle.suppresses_impact_damage,
                birth,
            );
            remaining -= step_micros;
            velocity[1] = velocity[1].wrapping_sub(gravity);
            particle.velocity = raw_velocity_to_world(velocity.map(i32::from));
            self.particles.slots[slot] = Some(*particle);
            for axis in 0..3 {
                let jitter = (retail_random_u16(&mut self.rng_state) >> 10) as i16 - 32;
                let motion = (i32::from(velocity[axis]) * motion_scale >> 15) as i16;
                trail_position[axis] = trail_position[axis]
                    .wrapping_add(jitter)
                    .wrapping_add(motion);
            }
            if remaining <= 0 {
                break;
            }
        }
    }

    /// `FUN_0043F180` (classes 45/46): class 42's rise (`0043EFD0`, which
    /// frees a record no longer fully submerged), then one class-43 bubble per
    /// 4CB500>>4 of the pass across the record's radius. A freed record still
    /// draws and emits. Returns whether the record lives on.
    pub(super) fn update_underwater_embers(
        &mut self,
        particle: &mut WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
    ) -> bool {
        let submerged = particle.water_state == 0;
        if submerged {
            apply_bubble_rise_and_drag(particle, elapsed_micros);
        }
        let velocity = particle
            .velocity
            .map(|v| world_velocity_component_to_raw(v) as i16);
        let radius = i32::from(
            particle_descriptor(particle.source_class)
                .map_or(0, |descriptor| descriptor.collision_radius_raw() as i16),
        );
        let budget = 5_000_000_i32 - 64 * self.frame_pacing.count_scale_q16 as i32;
        let center = world_position_to_raw(particle.position);
        let drift_x = (retail_random_u16(&mut self.rng_state) >> 7) as i16 - 0x100;
        let sink = (retail_random_u16(&mut self.rng_state) >> 7) as i16;
        let bubble_velocity = [drift_x, velocity[1].wrapping_sub(sink).wrapping_sub(500), 0];
        let mut position = center;
        let mut remaining = elapsed_micros as i32;
        loop {
            let across = (i32::from(retail_random_u16(&mut self.rng_state)) * radius) >> 15;
            // shortcut: retail re-reads a freed, already reused record's X
            // on a slow exit tick; the record's own X is used here.
            position[0] = center[0].wrapping_add(across as i16);
            self.emit_stream_child(43, position, bubble_velocity, particle, birth);
            remaining -= budget >> 4;
            if remaining <= 0 {
                break;
            }
        }
        submerged
    }

    /// `FUN_0043F2B0` (class 90): one class-40 smoke puff per 4CB500>>5 of
    /// the pass, each with three velocity draws.
    pub(super) fn update_smoke_stream(
        &mut self,
        particle: &WorldParticle,
        elapsed_micros: u32,
        birth: ParticleBirthContext<'_>,
    ) {
        let budget = 5_000_000_i32 - 64 * self.frame_pacing.count_scale_q16 as i32;
        let position = world_position_to_raw(particle.position);
        let mut remaining = elapsed_micros as i32;
        loop {
            remaining -= budget >> 5;
            let [x, y, z] = [-0x80, 0x100, -0x80]
                .map(|bias| (retail_random_u16(&mut self.rng_state) >> 8) as i16 + bias);
            self.emit_stream_child(40, position, [x, y, z], particle, birth);
            if remaining <= 0 {
                break;
            }
        }
    }

    fn emit_stream_child(
        &mut self,
        source_class: u8,
        position_raw: [i16; 3],
        velocity_raw: [i16; 3],
        parent: &WorldParticle,
        birth: ParticleBirthContext<'_>,
    ) {
        self.materialize_descriptor_particle_request(
            DescriptorParticleRequest {
                source_class,
                position_raw,
                velocity_raw,
                owner: Some(ParticleOwnerAtBirth {
                    entity_id: 0,
                    entity_type: 0,
                }),
                suppresses_impact_damage: parent.suppresses_impact_damage,
            },
            birth.environment,
            birth.retail_tick,
        );
    }

    fn relink_combat_projectile(&mut self, slot: usize, particle: &mut WorldParticle, class: u8) {
        // F030/41C90 share 42420's list operation but retain all velocity
        // words. 42420 itself has a different, zero-velocity contract.
        let velocity = particle.velocity;
        let replaced = self
            .particles
            .transition_class_in_place(slot, particle, class);
        assert!(
            replaced,
            "authenticated combat descriptor has a valid replacement"
        );
        particle.velocity = velocity;
        self.particles.slots[slot] = Some(*particle);
    }

    /// 442B40 calls the current descriptor cleanup before unlinking the
    /// physical record. Allocator recycling and bulk reset do not call it.
    pub(super) fn free_combat_particle(
        &mut self,
        slot: usize,
        birth: ParticleBirthContext<'_>,
    ) -> bool {
        if let Some(particle) = self.particles.slots[slot] {
            if matches!(
                CombatProjectileProgram::for_class(particle.source_class),
                Some(CombatProjectileProgram::SubmergedTurretBolt(_))
            ) {
                let velocity = particle
                    .velocity
                    .map(|v| world_velocity_component_to_raw(v) as i16);
                let squared = velocity.into_iter().fold(0_i32, |sum, v| {
                    sum.wrapping_add(i32::from(v) * i32::from(v))
                });
                let length = v2k_formats::fixed_math::retail_integer_sqrt(squared) as i16;
                let normalized = if length == 0 {
                    [0x1000_i16, 0, 0]
                } else {
                    velocity.map(|v| ((i32::from(v) << 12) / i32::from(length)) as i16)
                };
                let step = normalized.map(|v| (25 * i32::from(v) >> 12) as i16);
                let mut position = world_position_to_raw(particle.position);
                for _ in 0..9 {
                    for axis in 0..3 {
                        position[axis] = position[axis].wrapping_add(step[axis]);
                    }
                    self.emit_combat_410b0_child(
                        42,
                        position,
                        particle.suppresses_impact_damage,
                        birth,
                    );
                }
            }
        }
        self.particles.free(slot)
    }

    fn emit_combat_410b0_child(
        &mut self,
        class: u8,
        position: [i16; 3],
        suppressed: bool,
        birth: ParticleBirthContext<'_>,
    ) {
        let below_sea = flat_sea_raw(birth.environment).is_some_and(|sea| position[1] <= sea);
        // F350 passes 40 or 41 and 42140 passes 42; none is replaced.
        if retag_410b0(class, below_sea).is_some() {
            self.materialize_descriptor_particle_request(
                DescriptorParticleRequest {
                    source_class: class,
                    position_raw: position,
                    velocity_raw: [0; 3],
                    owner: Some(ParticleOwnerAtBirth {
                        entity_id: 0,
                        entity_type: 0,
                    }),
                    suppresses_impact_damage: suppressed,
                },
                birth.environment,
                birth.retail_tick,
            );
        }
    }

    pub(super) fn dispatch_combat_projectile_surface(
        &mut self,
        slot: usize,
        particle: &mut WorldParticle,
        context: TerrainCollisionContext<'_>,
        birth: ParticleBirthContext<'_>,
    ) -> CombatSurfaceOutcome {
        if particle.step_start_water_state == 2 && particle.water_state < 2 {
            if let Some(surface) = particle_water_level(context, particle, birth.retail_tick) {
                let material = nearest_material_code(context.terrain, particle.position);
                let selector = context.water_response_selectors[usize::from(material)];
                let result = self.apply_combat_projectile_surface(
                    slot,
                    particle,
                    selector,
                    world_position_to_raw([0.0, surface, 0.0])[1],
                    birth,
                );
                if result != CombatSurfaceOutcome::Continue {
                    return result;
                }
            }
        }
        let position = world_position_to_raw(particle.position);
        let cell_floor = i32::from(coarse_terrain_height_raw(
            context.terrain,
            position[0],
            position[2],
        ));
        let radius = i32::from(particle.collision_radius_raw as i16);
        let bottom = i32::from(position[1]) - radius;
        let touches = if i32::from(position[1]) + radius + 0x180 < cell_floor {
            true
        } else if cell_floor < bottom - 0x180 {
            false
        } else {
            bottom
                <= i32::from(bilinear_terrain_height_raw(
                    context.terrain,
                    position[0],
                    position[2],
                ))
        };
        if touches {
            let material = nearest_material_code(context.terrain, particle.position);
            return self.apply_combat_projectile_surface(
                slot,
                particle,
                context.ground_response_selectors[usize::from(material)],
                particle_ground_response_raw(context.terrain, particle),
                birth,
            );
        }
        CombatSurfaceOutcome::Continue
    }

    fn apply_combat_projectile_surface(
        &mut self,
        slot: usize,
        particle: &mut WorldParticle,
        selector: u8,
        surface_y_raw: i16,
        birth: ParticleBirthContext<'_>,
    ) -> CombatSurfaceOutcome {
        match CombatProjectileProgram::for_class(particle.source_class)
            .expect("combat surface descriptor")
        {
            CombatProjectileProgram::DragonFireball => match selector {
                7 => CombatSurfaceOutcome::Consume,
                6 => {
                    let mut position = world_position_to_raw(particle.position);
                    position[1] = surface_y_raw;
                    let below =
                        flat_sea_raw(birth.environment).is_some_and(|sea| surface_y_raw <= sea);
                    self.materialize_descriptor_particle_request(
                        DescriptorParticleRequest {
                            source_class: if below { 43 } else { 75 },
                            position_raw: position,
                            velocity_raw: [0, 200, 0],
                            owner: Some(ParticleOwnerAtBirth {
                                entity_id: 0,
                                entity_type: 0,
                            }),
                            suppresses_impact_damage: particle.suppresses_impact_damage,
                        },
                        birth.environment,
                        birth.retail_tick,
                    );
                    CombatSurfaceOutcome::Consume
                }
                _ => {
                    let mut position = world_position_to_raw(particle.position);
                    position[1] = surface_y_raw.wrapping_add(particle.collision_radius_raw as i16);
                    particle.position = raw_position_to_world(position);
                    let vertical = world_velocity_component_to_raw(particle.velocity[1]) as i16;
                    if vertical < 0 {
                        particle.velocity[1] =
                            raw_velocity_to_world([0, 1 - i32::from(vertical) / 4, 0])[1];
                    }
                    self.particles.slots[slot] = Some(*particle);
                    CombatSurfaceOutcome::GroundProgram(CombatGroundProgramRequest {
                        position_raw: position,
                    })
                }
            },
            CombatProjectileProgram::AquaticVortex => {
                // 441C40 ignores water entirely; any other selector bounces
                // the sphere back onto the surface and keeps flying.
                if selector != 6 {
                    let vertical = world_velocity_component_to_raw(particle.velocity[1]) as i16;
                    if vertical < 0 {
                        particle.velocity[1] =
                            raw_velocity_to_world([0, 1 - i32::from(vertical) / 2, 0])[1];
                    }
                    let mut position = world_position_to_raw(particle.position);
                    position[1] = surface_y_raw.wrapping_add(particle.collision_radius_raw as i16);
                    particle.position = raw_position_to_world(position);
                    self.particles.slots[slot] = Some(*particle);
                }
                CombatSurfaceOutcome::Continue
            }
            CombatProjectileProgram::TurretBolt(pair)
            | CombatProjectileProgram::SubmergedTurretBolt(pair) => {
                if selector == 6 {
                    if particle.source_class == pair.airborne() {
                        // 441D90 selects 80 for 49; 441D38 selects 81 for 55;
                        // 441CDD selects 82 for 56.
                        self.relink_combat_projectile(slot, particle, pair.submerged());
                    }
                    // 441DE1 is shared by every selector-6 path, including
                    // an already submerged descriptor with no relink.
                    particle.age_ticks = 0.0;
                    self.particles.slots[slot] = Some(*particle);
                    return CombatSurfaceOutcome::Continue;
                }
                const RESPONSE_CLASSES: [u8; 13] = [7, 8, 9, 10, 7, 11, 0, 0, 59, 10, 71, 70, 72];
                if let Some(&class) = RESPONSE_CLASSES.get(usize::from(selector)) {
                    let mut position = world_position_to_raw(particle.position);
                    position[1] = surface_y_raw;
                    let count =
                        self.frame_pacing.scaled_count_min_one(0x2000 >> 10).max(0) as usize;
                    for _ in 0..count {
                        self.direction_cursor =
                            (self.direction_cursor + 1) % RETAIL_DIRECTION_TABLE_RAW.len();
                        let direction = RETAIL_DIRECTION_TABLE_RAW[self.direction_cursor];
                        // A null class still advances the 40DC0 cursor. It
                        // cannot allocate a live descriptor/priority record.
                        if class != 0 {
                            self.materialize_descriptor_particle_request(
                                DescriptorParticleRequest {
                                    source_class: class,
                                    position_raw: position,
                                    velocity_raw: [
                                        direction[0] >> 1,
                                        (direction[1] >> 2).abs(),
                                        direction[2] >> 1,
                                    ],
                                    owner: Some(ParticleOwnerAtBirth {
                                        entity_id: 0,
                                        entity_type: 0,
                                    }),
                                    suppresses_impact_damage: particle.suppresses_impact_damage,
                                },
                                birth.environment,
                                birth.retail_tick,
                            );
                        }
                    }
                    let frequency_q16 =
                        0xE000 + u32::from(retail_random_u16(&mut self.rng_state) >> 2);
                    self.ready_sounds.push(PositionalSoundEvent {
                        volume_q16: 0x1_0000,
                        sound_id: 83,
                        position: particle.position,
                        frequency_q16,
                    });
                }
                CombatSurfaceOutcome::Consume
            }
        }
    }
}

#[cfg(test)]
mod tests;
