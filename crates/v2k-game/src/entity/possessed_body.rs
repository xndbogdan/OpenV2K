//! A possessed body's Player Control (`FUN_00446640`) and the craft's lost
//! controller.
//!
//! The takeover (`FUN_004480E0`) gives the target Type46's behavior source,
//! whose Hovering style (`0x4CD940`) installs Player Control with movement
//! style 0. Its update reads the controls and runs the hover integrator
//! (`FUN_00444CF0`) over the target's own components. For the A/B/C/D[E][H][J]
//! bodies the port runs (`PLAYER_CONTROL_TYPES`), Sub-D
//! turns it by `turn * 0x34 / 64` (`FUN_00420360`), Sub-C holds it over the
//! ground (`FUN_0041F1C0`), Sub-B removes sideways speed (`FUN_0041EB50`) and
//! Sub-A drives it while the throttle is held (`FUN_0041E9E0`, direction from
//! the throttle's sign). A body with Sub-E (16, 18, 58, ...) then fires the
//! controller's slot 0 (`FUN_00444FA0`). It has no Sub-O or Sub-F, so the
//! mode controller does nothing. Any Sub-H steps (`FUN_0041D0A0`), then any
//! Sub-L (`FUN_0041BA00`) and Sub-K (`FUN_004243B0`) pose the model. The style's environment mask `0x10010` joins the
//! type's `+C0` flags for the common tail; its `+20` hook is null and its
//! `+1C` hook is `FUN_00447C90`. A type whose flags hold `0x400` (26, 28)
//! still crushes what it touches (`FUN_0040D920` -> `FUN_0040D9B0`).
//! Swimmers (Sub-F) and flyers (Sub-G) fly instead; see
//! `possessed_flight_visit`.

use super::*;
use crate::common_mover::environment::{
    apply_common_wind_drag_raw, CommonWindDrag, CommonWindDragFrame,
};
use crate::common_mover::sub_c::sub_c_uses_wave_surface;
use crate::common_mover::sub_d::Type9SubDRuntime;
use crate::common_mover::sub_f::{apply_sub_f_swimming_raw, SubFSwimmingBody, SubFSwimmingFrame};
use crate::common_mover::type9_attitude::{
    plan_type9_terrain_attitude_raw, Type9TerrainAttitudeInput,
};
use crate::common_mover::type9_tail::{apply_type9_ground_snap_raw, MASTER_GROUNDED_STATE_BIT};
use crate::common_mover::{apply_sub_b_lateral_raw, SubAPropulsionRuntime};
use crate::damage::velocity_delta_impact_raw;
use crate::entity_scheduler::{
    commit_common_scheduler_prefix, plan_common_scheduler_prefix, CommonSchedulerPrefixFlow,
};
use crate::gkl_common_mover::component_outputs::{advance_sub_k, advance_sub_l};
use crate::hover::{apply_horizontal_velocity_raw, q31_mul, steering_step_raw, HoverPhysicsConfig};
use crate::intro2_common_mover::Intro2KlComponents;
use crate::intro2_native_ballistic_aim::{NativeBallisticAimError, PossessedFire};
use crate::native_entity_weapons::launch::emitter_basis_q31;
use crate::player::{fly_manual_pitch_delta_raw, FuelWarningCadence};
use crate::resource_cache::ResourceCache;
use crate::static_contact::{
    apply_contact_response_raw, scan_deepest_static_contact, StaticContactQuery,
};
use crate::sub_g_runtime::{plan_type13_sub_g_frame, Type13SubGFrameRequest};
use crate::sub_h_external_frame::completion_sound_pitch_16_16;
use crate::weapon_inventory::{Ammunition, WeaponInventory};
use crate::world_fx::FUEL_EXHAUSTED_SOUND_ID;
use v2k_formats::collision::SubDSteeringDescriptor;

/// `FUN_00444CF0`'s Sub-D rate numerator.
const PLAYER_CONTROL_STEERING_NUMERATOR: i32 = 0x34;

/// Player Control's inputs for one possessed body's visit.
pub struct PossessedBodyFrame<'a> {
    /// The reader's turn channel (`+280`).
    pub turn_channel: i16,
    /// The reader's throttle channel (`+288`): a ground body takes its sign,
    /// a flyer's lift its size.
    pub throttle_q16: i32,
    /// The reader's pitch channel (`+282`) with its powered trim; a flyer's
    /// Sub-G takes it.
    pub pitch_channel: i16,
    /// The craft's tank (controller `+88`), which a flyer's flight burns.
    pub fuel_raw: &'a mut i32,
    pub fuel_warning: &'a mut FuelWarningCadence,
    /// What the flight's fuel asks the session to say.
    pub fuel_cue: &'a mut Option<PossessedFuelCue>,
    pub elapsed_micros: u32,
    pub terrain: &'a TerrainGrid,
    pub model_pool: &'a ResourceCache,
    /// Section-13 `+84`: the wave clock moves the sea.
    pub water_enabled: bool,
    pub retail_tick: u32,
    /// The reader's held-fire time this frame (`FUN_00444FA0`).
    pub fire_micros: u32,
    /// The controller's weapon list: an armed body fires with slot 0.
    pub weapons: &'a mut WeaponInventory,
    pub world_fx: &'a mut WorldFx,
}

/// `FUN_00445310`'s fuel messages for a possessed flyer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PossessedFuelCue {
    /// Message `0xE0` and its sound, under 10000.
    Low,
    /// Message `0x0B`: the tank was empty and the body hovers again.
    Empty,
}

/// What the controls reach on a possessed body, by the parts its visit
/// reads, for the port's controls list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PossessedControls {
    /// Sub-D turns it.
    pub turns: bool,
    pub movement: PossessedMovement,
    /// Sub-E: the fire key shoots its own weapon (`FUN_00444FA0`).
    pub fires: bool,
    /// It holds a captured body, which the drop key sets down
    /// (`FUN_00446D30`).
    pub carries: bool,
}

/// What the throttle and the pitch channel do to a possessed body.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PossessedMovement {
    /// Sub-C: the throttle's sign drives it forward or back.
    Drives,
    /// Sub-G: the throttle lifts it on the craft's fuel and the pitch
    /// channel tilts it (`FUN_00445310`).
    Flies,
    /// A swimmer (Sub-F) or a body with neither: neither channel moves it.
    #[default]
    Neither,
}

/// A value the possessed body's visit needs that the port does not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PossessedBodyBlock {
    BodyUnavailable,
    /// Only [`crate::possession::PLAYER_CONTROL_TYPES`] run here.
    UnsupportedType(u32),
    Components,
    BodyBasis,
    StateFlags,
    SubARuntime,
    /// The body's Sub-E or the controller's slot 0 is not one the port fires.
    Weapon,
    /// The body's hold is not a native captor's captured row, or its
    /// carried pose (`FUN_00418640`) stopped.
    Cargo,
    SubH,
    ActiveModel,
    StaticScan,
    /// The swim step (`FUN_004236D0`) stopped.
    Swim,
    /// The flight's Sub-G step (`FUN_0041A690`) stopped.
    Flight,
}

/// A static-model contact [`EntityManager::possessed_static_contact`]
/// responded to, for its hook and deliveries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PossessedStaticContact {
    pub contact: crate::static_contact::StaticModelContact,
    /// The type's contact sound (`+8A`) and where it plays.
    pub contact_sound: Option<(u16, [i16; 3])>,
    pub velocity_before_raw: [i16; 3],
    pub impact_raw: i32,
    /// `FUN_0040D920`'s `0x400` test: `FUN_0040D9B0` crushes the touched
    /// cell before the style hook.
    pub crush: bool,
}

impl EntityManager {
    /// The controls that reach possessed body `id`, read from the parts
    /// [`Self::possessed_body_player_control`] uses; `None` for a body or type
    /// the port does not run Player Control on.
    pub fn possessed_controls(&self, id: u32) -> Option<PossessedControls> {
        let entity = self
            .iter_all()
            .find(|entity| entity.id == id && entity.active)?;
        if !crate::possession::PLAYER_CONTROL_TYPES.contains(&entity.entity_type) {
            return None;
        }
        let metadata = self.type_runtime_metadata(entity.entity_type)?;
        let turns = matches!(
            metadata.sub_d_steering_descriptor,
            RetailRuntimeValue::Known(Some(_))
        );
        let movement = match (
            &metadata.sub_c_lift_descriptor,
            &metadata.sub_f_swimming_descriptor,
            &metadata.common_mover_gkl_payloads,
        ) {
            (RetailRuntimeValue::Known(Some(_)), ..) => PossessedMovement::Drives,
            (
                RetailRuntimeValue::Known(None),
                RetailRuntimeValue::Known(None),
                RetailRuntimeValue::Known(gkl),
            ) if gkl.sub_g.is_some() && turns => PossessedMovement::Flies,
            _ => PossessedMovement::Neither,
        };
        Some(PossessedControls {
            turns,
            movement,
            fires: matches!(
                metadata.projectile_emitter_descriptor,
                RetailRuntimeValue::Known(Some(_))
            ),
            carries: crate::native_actor_capture::holds_captured_child(self, id),
        })
    }

    /// `FUN_00412DA0`'s prefix for the possessed body, which no owner of its
    /// own runs: the visit's time, with what the body had saved up, or `None`
    /// when retail leaves an off-screen body out of this tick.
    pub fn possessed_body_visit_micros(
        &mut self,
        id: u32,
        elapsed_micros: u32,
        world_fx: &mut WorldFx,
    ) -> Result<Option<u32>, PossessedBodyBlock> {
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id && entity.active)
            .ok_or(PossessedBodyBlock::BodyUnavailable)?;
        let RetailRuntimeValue::Known(prefix) =
            plan_common_scheduler_prefix(&entity.collision, elapsed_micros, &mut || {
                u32::from(world_fx.next_shared_retail_random_u16())
            })
        else {
            return Err(PossessedBodyBlock::StateFlags);
        };
        commit_common_scheduler_prefix(&mut entity.collision, prefix);
        Ok(match prefix.flow {
            CommonSchedulerPrefixFlow::Continue {
                callback_elapsed_us,
            } => Some(callback_elapsed_us),
            CommonSchedulerPrefixFlow::WaitingAtCallbackGate => None,
        })
    }

    /// `00411AD0 -> 00412CF0 -> 0040D920`, after the body's terrain and water
    /// contact, under the walk's entry gates, which the caller applies: the
    /// deepest static-model contact of the walk's entry model gets `FUN_00411760`'s response; the Hovering style has no `+20` task
    /// hook, and its `+1C` hook (`FUN_00447C90`) and the deliveries are left
    /// to the caller.
    pub fn possessed_static_contact(
        &mut self,
        id: u32,
        model_id: usize,
        resources: &ResourceCache,
        retail_tick: u32,
    ) -> Result<Option<PossessedStaticContact>, PossessedBodyBlock> {
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id && entity.active)
            .ok_or(PossessedBodyBlock::BodyUnavailable)?;
        let model = resources
            .global_model(model_id)
            .ok_or(PossessedBodyBlock::ActiveModel)?;
        let RetailRuntimeValue::Known(basis) = entity.physical_body_basis_q31() else {
            return Err(PossessedBodyBlock::BodyBasis);
        };
        let anim_vars = entity.presentation_anim_vars(retail_tick);
        let Some(contact) = scan_deepest_static_contact(StaticContactQuery {
            terrain: resources
                .level_terrain()
                .ok_or(PossessedBodyBlock::StaticScan)?,
            terrain_objects: resources
                .terrain_objects()
                .ok_or(PossessedBodyBlock::StaticScan)?,
            model_pool: resources,
            tick: retail_tick,
            active_model: model,
            active_model_basis: basis,
            active_anim_vars: &anim_vars,
            position_raw: entity.position_raw(),
        })
        .map_err(|_| PossessedBodyBlock::StaticScan)?
        else {
            return Ok(None);
        };
        // FUN_00412CF0 first plays the type's contact sound (+8A).
        let contact_sound = resources
            .global_entity_type(entity.entity_type as usize)
            .map(|record| u16::from_le_bytes([record.raw_header[0x8a], record.raw_header[0x8b]]))
            .ok_or(PossessedBodyBlock::Components)?;
        // FUN_0040D920's 0x400 test, a bit neither style's mask touches.
        let RetailRuntimeValue::Known(type_flags) = entity.collision.default_state_flags_at_0xc8
        else {
            return Err(PossessedBodyBlock::StateFlags);
        };
        let position_before_raw = entity.position_raw();
        let velocity_before_raw = entity.velocity_raw();
        let mut position_raw = entity.position_raw();
        let mut velocity_raw = velocity_before_raw;
        apply_contact_response_raw(&mut position_raw, &mut velocity_raw, contact);
        entity.set_motion_raw(position_raw, velocity_raw);
        Ok(Some(PossessedStaticContact {
            contact,
            contact_sound: (contact_sound != 0).then_some((contact_sound, position_before_raw)),
            velocity_before_raw,
            impact_raw: velocity_delta_impact_raw(
                velocity_before_raw,
                velocity_raw,
                entity.mass_raw,
            ),
            crush: type_flags & 0x400 != 0,
        }))
    }

    /// One possessed body's Player Control visit and its common tail. Its
    /// contacts run later, in `FUN_00411A80`'s walk
    /// ([`crate::possession::live::resolve_possessed_contact`]).
    pub fn possessed_body_player_control(
        &mut self,
        id: u32,
        frame: PossessedBodyFrame<'_>,
    ) -> Result<(), PossessedBodyBlock> {
        let elapsed = frame.elapsed_micros.min(RETAIL_FRAME_DELTA_MAX_US);
        let environment = self.common_environment_physics();
        let entity_type = self
            .entities
            .iter()
            .find(|entity| entity.id == id && entity.active)
            .ok_or(PossessedBodyBlock::BodyUnavailable)?
            .entity_type;
        if !crate::possession::PLAYER_CONTROL_TYPES.contains(&entity_type) {
            return Err(PossessedBodyBlock::UnsupportedType(entity_type));
        }
        let metadata = self
            .type_runtime_metadata(entity_type)
            .cloned()
            .ok_or(PossessedBodyBlock::Components)?;
        if matches!(
            metadata.sub_c_lift_descriptor,
            RetailRuntimeValue::Known(None)
        ) {
            return self.possessed_flight_visit(id, &metadata, frame);
        }
        let (
            RetailRuntimeValue::Known(Some(sub_a)),
            RetailRuntimeValue::Known(Some(sub_b)),
            RetailRuntimeValue::Known(Some(sub_c)),
            RetailRuntimeValue::Known(Some(sub_d)),
            RetailRuntimeValue::Known(sub_h),
        ) = (
            metadata.sub_a_propulsion_descriptor,
            metadata.sub_b_lateral_descriptor,
            metadata.sub_c_lift_descriptor,
            metadata.sub_d_steering_descriptor,
            metadata.sub_h_external_frame_descriptor.clone(),
        )
        else {
            return Err(PossessedBodyBlock::Components);
        };
        let config = HoverPhysicsConfig {
            drive_acceleration_raw: sub_a.acceleration_raw,
            overspeed_correction_raw: sub_a.overspeed_correction_raw,
            target_speed_base_raw: sub_a.target_speed_base_raw,
            lateral_dead_zone_raw: sub_b.projection_threshold_rate_raw,
            lateral_correction_raw: sub_b.correction_rate_raw,
            lift: HoverLiftConfig::from(sub_c),
            steering_divisor_raw: sub_d.steering_divisor_raw,
            steering_constructor_axis_flag: sub_d.couple_yaw_into_roll_raw != 0,
            steering_tail_raw: [0; 7],
            environment_flags_at_type_record_0xc0: 0,
        };
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .expect("found above");
        let RetailRuntimeValue::Known(type_flags) = entity.collision.default_state_flags_at_0xc8
        else {
            return Err(PossessedBodyBlock::StateFlags);
        };
        let effective_flags = (type_flags | HOVER_BEHAVIOR_ENVIRONMENT_OR_MASK)
            & !HOVER_BEHAVIOR_ENVIRONMENT_CLEAR_MASK;
        let RetailRuntimeValue::Known(previous) = entity.physical_body_basis_q31 else {
            return Err(PossessedBodyBlock::BodyBasis);
        };
        let RetailRuntimeValue::Known(Some(propulsion)) = entity.sub_a_propulsion_runtime else {
            return Err(PossessedBodyBlock::SubARuntime);
        };
        let RetailRuntimeValue::Known(propulsion_target_raw) = propulsion.target_speed_raw() else {
            return Err(PossessedBodyBlock::SubARuntime);
        };
        // A captor keeps its captured body (FUN_004480E0 runs no callback of
        // the old style); its mass reaches the lift (FUN_004185C0).
        let carries = match &entity.sub_j_attachment_runtime {
            RetailRuntimeValue::Known(None) => false,
            RetailRuntimeValue::Known(Some(runtime)) if runtime.is_empty() => false,
            RetailRuntimeValue::Known(Some(_)) if entity.native_capture_relation.is_some() => true,
            _ => return Err(PossessedBodyBlock::Cargo),
        };
        let RetailRuntimeValue::Known(state_flags) =
            entity.collision.state_flags_at_0x08.masked(u32::MAX)
        else {
            return Err(PossessedBodyBlock::StateFlags);
        };
        let RetailRuntimeValue::Known(attached_cargo_mass) =
            self.attached_mass_for_entity_state(id)
        else {
            return Err(PossessedBodyBlock::Cargo);
        };
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .expect("found above");
        let active_model_extent_raw = entity
            .model_index
            .and_then(|model| frame.model_pool.global_model(model))
            .map(|model| model.radius)
            .ok_or(PossessedBodyBlock::ActiveModel)?;

        // FUN_00444CF0's Sub-D: the rate and step it publishes, then the yaw.
        let [heading_before, pitch_before, roll_before] = entity.rotation_heading_pitch_roll_raw();
        let step = steering_step_raw(frame.turn_channel, elapsed, sub_d.steering_divisor_raw);
        let heading = heading_before.wrapping_sub(step);
        if let Some(runtime) = sub_d_runtime(entity) {
            runtime.yaw_rate_raw = i32::from(frame.turn_channel)
                * PLAYER_CONTROL_STEERING_NUMERATOR
                / sub_d.steering_divisor_raw;
            runtime.last_yaw_step_raw = step;
        }

        // The common FUN_0040E640 attitude, from the turned pose, as the
        // craft's Hovering style runs it.
        let turned = HoverBasis {
            lateral: previous.lateral,
            up: previous.up,
            forward: previous.forward,
        };
        let attitude = plan_type9_terrain_attitude_raw(Type9TerrainAttitudeInput {
            terrain: frame.terrain,
            position_raw: entity.position_raw(),
            pitch_raw: pitch_before,
            roll_raw: roll_before,
            lateral_basis_q31: turned.lateral,
            forward_basis_q31: turned.forward,
            state_flags,
            effective_flags,
            active_model_extent_raw,
            resolved_surface_mode_raw: i8::from(
                config.lift.use_wave_surface && attached_cargo_mass <= 0x96,
            ),
            water_enabled: frame.water_enabled,
            wave_tick_50hz: frame.retail_tick as i32,
            effective_elapsed_micros: elapsed,
        });

        // Sub-C, Sub-B, then Sub-A through the previous frame's matrix.
        let basis = HoverBasis {
            lateral: previous.lateral,
            up: previous.up,
            forward: previous.forward,
        };
        let mut position_raw = entity.position_raw();
        let mut velocity_raw = entity.velocity_raw();
        let [sample_x, sample_z] =
            hover_surface_sample_raw(position_raw, basis, config.lift.offset_sample);
        let terrain_y_raw = terrain_height_raw(frame.terrain, sample_x, sample_z);
        let sea = frame.terrain.water_enabled();
        let targets_wave = sea && sub_c_uses_wave_surface(config.lift, attached_cargo_mass);
        let sampled_surface_raw = if !targets_wave {
            terrain_y_raw
        } else if environment.waves_enabled {
            v2k_formats::terrain::wave_surface_raw(
                sample_x,
                sample_z,
                frame.retail_tick as i32,
                frame.terrain.sea_level_raw(),
                terrain_y_raw,
            )
        } else {
            terrain_y_raw.max(frame.terrain.sea_level_raw())
        };
        apply_hover_lift_raw(
            &mut position_raw,
            &mut velocity_raw,
            elapsed,
            terrain_y_raw,
            sampled_surface_raw,
            targets_wave,
            config.lift,
            basis,
        );
        let direction = frame.throttle_q16.signum();
        let mut propulsion = propulsion;
        if direction != 0 {
            // The integrator writes the throttle's sign into Sub-A's +4.
            propulsion = SubAPropulsionRuntime::from_retail_words(
                propulsion.target_speed_raw(),
                direction,
                propulsion.drive_scale_percent(),
            );
        }
        apply_horizontal_velocity_raw(
            config,
            propulsion_target_raw,
            propulsion.drive_scale_percent(),
            direction as f32,
            basis,
            &mut velocity_raw,
            elapsed,
        );
        entity.sub_a_propulsion_runtime = RetailRuntimeValue::Known(Some(propulsion));

        // FUN_00444FA0 after Sub-A: the turned yaw, the position the lift left.
        possessed_fire(
            entity,
            &metadata,
            frame.weapons,
            frame.world_fx,
            FireVisit {
                fire_micros: frame.fire_micros,
                elapsed_micros: elapsed,
                angles: [heading, pitch_before, roll_before],
                position_raw,
            },
        )?;

        // Player Control's Sub-H step after the integrator, for a body with H.
        if let Some(sub_h) = &sub_h {
            let RetailRuntimeValue::Known(Some(runtime)) = &mut entity.sub_h_external_frame_runtime
            else {
                return Err(PossessedBodyBlock::SubH);
            };
            let cues = runtime
                .update(sub_h, elapsed as i32)
                .map_err(|_| PossessedBodyBlock::SubH)?;
            // 41D120: one word per completed step with a sound.
            for cue in cues {
                let rate = completion_sound_pitch_16_16(u32::from(
                    frame.world_fx.next_shared_retail_random_u16(),
                ));
                frame.world_fx.queue_fixed_positional_sound_raw_at_rate(
                    cue.sound_id,
                    position_raw,
                    rate,
                );
            }
        }
        if let Some(kl) = kl_components(entity) {
            kl.possessed_visit(i32::from(step), position_raw, velocity_raw[1], previous);
        }

        let angles = [heading, attitude.pitch_raw, attitude.roll_raw];
        self.finish_possessed_visit(
            id,
            &frame,
            PossessedTail {
                position_raw,
                velocity_raw,
                angles,
                effective_flags,
                water_response: config.lift.use_wave_surface,
                attached_cargo_mass,
                carries,
            },
        )
    }

    /// The common tail: `FUN_00413F70`, `FUN_0040E100`'s gravity and drag
    /// under the effective flags, then `FUN_00412DA0`'s motion.
    fn finish_possessed_visit(
        &mut self,
        id: u32,
        frame: &PossessedBodyFrame<'_>,
        PossessedTail {
            mut position_raw,
            mut velocity_raw,
            mut angles,
            effective_flags,
            water_response,
            attached_cargo_mass,
            carries,
        }: PossessedTail,
    ) -> Result<(), PossessedBodyBlock> {
        let elapsed = frame.elapsed_micros.min(RETAIL_FRAME_DELTA_MAX_US);
        let environment = self.common_environment_physics();
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .ok_or(PossessedBodyBlock::BodyUnavailable)?;
        let rebuilt = Type9BodyBasis::from_angle_words(angles[0], angles[1], angles[2]);
        entity.physical_body_basis_q31 = RetailRuntimeValue::Known(rebuilt);
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(BODY_BASIS_REBUILT_STATE_BIT, BODY_BASIS_REBUILT_STATE_BIT);
        apply_common_gravity_and_underwater_raw(
            &mut velocity_raw,
            elapsed,
            CommonUnderwaterFrame {
                effective_environment_flags: effective_flags,
                water_response_enabled: water_response,
                position_y_raw: position_raw[1],
                solid_or_sea_y_raw: common_environment_surface_raw(
                    frame.terrain,
                    position_raw[0],
                    position_raw[2],
                ),
                self_mass_raw: entity.mass_raw,
                attached_cargo_mass,
            },
        );
        if effective_flags & ENVIRONMENT_WIND_DRAG_FLAG != 0 {
            if let Some(callback_mass_raw) = std::num::NonZeroU16::new(entity.mass_raw) {
                apply_common_wind_drag_raw(
                    &mut velocity_raw,
                    &mut angles,
                    CommonWindDrag::from_environment(environment),
                    CommonWindDragFrame {
                        terrain: frame.terrain,
                        position_raw,
                        basis: rebuilt,
                        callback_mass_raw,
                        elapsed_micros: elapsed,
                    },
                );
            }
        }
        entity.set_rotation_heading_pitch_roll_raw(angles);
        // FUN_0040DF70 (Type43): onto the ground under it, no vertical speed.
        if effective_flags & 0x02 != 0 {
            let mut grounded = 0;
            apply_type9_ground_snap_raw(
                &mut position_raw,
                &mut velocity_raw,
                &mut grounded,
                frame.terrain,
            );
            entity
                .collision
                .state_flags_at_0x08
                .overwrite(MASTER_GROUNDED_STATE_BIT, grounded);
        }
        entity.set_motion_raw(position_raw, velocity_raw);
        if carries {
            // 413135: Sub-J (FUN_00418640) after the type callback, from the
            // pre-integration origin and the rebuilt basis.
            crate::native_actor_capture::update_carried_pose(self, id)
                .map_err(|_| PossessedBodyBlock::Cargo)?;
        }
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .expect("found above");
        commit_known_common_master_motion(entity, elapsed);
        Ok(())
    }

    /// A body without Sub-C: a swimmer (Sub-F), a flyer (Sub-G) or Type43. Its first
    /// visit is the hover integrator, which finds no lift and asks for the
    /// TAB hook (`FUN_00447970`): the flight style replaces the Hovering one
    /// and Player Control returns. Every later visit is the flight integrator
    /// (`FUN_00445310`), where Sub-D turns heading and roll. A flyer's Sub-G
    /// lifts while the craft's tank holds fuel; with an empty tank it asks
    /// for the Hovering style again. A swimmer burns nothing and nothing
    /// drives it until Player Control steps Sub-K and Sub-F.
    fn possessed_flight_visit(
        &mut self,
        id: u32,
        metadata: &EntityTypeRuntimeMetadata,
        mut frame: PossessedBodyFrame<'_>,
    ) -> Result<(), PossessedBodyBlock> {
        let elapsed = frame.elapsed_micros.min(RETAIL_FRAME_DELTA_MAX_US);
        let (
            RetailRuntimeValue::Known(sub_b),
            RetailRuntimeValue::Known(sub_d),
            RetailRuntimeValue::Known(sub_f),
            RetailRuntimeValue::Known(gkl),
        ) = (
            metadata.sub_b_lateral_descriptor,
            metadata.sub_d_steering_descriptor,
            metadata.sub_f_swimming_descriptor,
            metadata.common_mover_gkl_payloads,
        )
        else {
            return Err(PossessedBodyBlock::Components);
        };
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id)
            .ok_or(PossessedBodyBlock::BodyUnavailable)?;
        let RetailRuntimeValue::Known(type_flags) = entity.collision.default_state_flags_at_0xc8
        else {
            return Err(PossessedBodyBlock::StateFlags);
        };
        let RetailRuntimeValue::Known(state_flags) =
            entity.collision.state_flags_at_0x08.masked(u32::MAX)
        else {
            return Err(PossessedBodyBlock::StateFlags);
        };
        let RetailRuntimeValue::Known(previous) = entity.physical_body_basis_q31 else {
            return Err(PossessedBodyBlock::BodyBasis);
        };
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(PossessedBodyBlock::Components);
        };
        let flying = context.active_style().style_address()
            == crate::terrain_contact::PLAYER_CONTROL_VTOL_STYLE_ADDRESS;
        // The flight style has no OR mask and clears the Hovering style's.
        let effective_flags = if flying {
            type_flags & !HOVER_BEHAVIOR_ENVIRONMENT_OR_MASK
        } else {
            (type_flags | HOVER_BEHAVIOR_ENVIRONMENT_OR_MASK)
                & !HOVER_BEHAVIOR_ENVIRONMENT_CLEAR_MASK
        };
        let active_model_extent_raw = entity
            .model_index
            .and_then(|model| frame.model_pool.global_model(model))
            .map(|model| model.radius)
            .ok_or(PossessedBodyBlock::ActiveModel)?;

        let [heading_before, mut pitch, mut roll] = entity.rotation_heading_pitch_roll_raw();
        // Type43 has no Sub-D and never turns.
        let step = sub_d.map_or(0, |sub_d| {
            steering_step_raw(frame.turn_channel, elapsed, sub_d.steering_divisor_raw)
        });
        let heading = heading_before.wrapping_sub(step);
        let position_raw = entity.position_raw();
        let mut velocity_raw = entity.velocity_raw();
        if let Some(sub_d) = sub_d {
            let runtime = sub_d_runtime(entity).ok_or(PossessedBodyBlock::Components)?;
            runtime.yaw_rate_raw = i32::from(frame.turn_channel)
                * PLAYER_CONTROL_STEERING_NUMERATOR
                / sub_d.steering_divisor_raw;
            runtime.last_yaw_step_raw = step;
        }
        // The flight integrator couples every yaw step into the roll.
        if flying {
            roll = roll.wrapping_sub(step);
        } else if let Some(sub_b) = sub_b {
            apply_sub_b_lateral_raw(sub_b, previous.lateral, &mut velocity_raw, elapsed);
        }

        // A flyer's lift, or the way back to the Hovering style that the dry
        // tank takes, and with any fuel a body with neither Sub-F nor Sub-G.
        let mut dry = false;
        if flying && sub_f.is_none() {
            if let Some(descriptor) = gkl.sub_g.filter(|_| *frame.fuel_raw > 0) {
                possessed_lift(
                    entity,
                    &mut frame,
                    FlightLift {
                        descriptor,
                        sub_d: sub_d.ok_or(PossessedBodyBlock::Components)?,
                        basis: previous,
                        elapsed_micros: elapsed,
                        active_model_extent_raw,
                        velocity_raw: &mut velocity_raw,
                        pitch_raw: &mut pitch,
                        roll_raw: &mut roll,
                    },
                )?;
            } else {
                dry = true;
                frame
                    .world_fx
                    .queue_fixed_positional_sound_raw(FUEL_EXHAUSTED_SOUND_ID, position_raw);
                *frame.fuel_cue = Some(PossessedFuelCue::Empty);
            }
        }
        if !flying {
            // The Hovering style's attitude, from the turned pose.
            let fire_angles = [heading, pitch, roll];
            let attitude = plan_type9_terrain_attitude_raw(Type9TerrainAttitudeInput {
                terrain: frame.terrain,
                position_raw,
                pitch_raw: pitch,
                roll_raw: roll,
                lateral_basis_q31: previous.lateral,
                forward_basis_q31: previous.forward,
                state_flags,
                effective_flags,
                active_model_extent_raw,
                resolved_surface_mode_raw: 0,
                water_enabled: frame.water_enabled,
                wave_tick_50hz: frame.retail_tick as i32,
                effective_elapsed_micros: elapsed,
            });
            [pitch, roll] = [attitude.pitch_raw, attitude.roll_raw];
            possessed_fire(
                entity,
                metadata,
                frame.weapons,
                frame.world_fx,
                FireVisit {
                    fire_micros: frame.fire_micros,
                    elapsed_micros: elapsed,
                    angles: fire_angles,
                    position_raw,
                },
            )?;
        } else {
            possessed_fire(
                entity,
                metadata,
                frame.weapons,
                frame.world_fx,
                FireVisit {
                    fire_micros: frame.fire_micros,
                    elapsed_micros: elapsed,
                    angles: [heading, pitch, roll],
                    position_raw,
                },
            )?;
        }

        let mut position_raw = position_raw;
        if !flying || dry {
            // The style hook; Player Control returns before K, L and F.
            entity.current_behavior_context = RetailRuntimeValue::Known(Some(
                if flying {
                    context.player_control_hovering()
                } else {
                    context.player_control_flying()
                }
                .ok_or(PossessedBodyBlock::Components)?,
            ));
        } else if let Some(sub_f) = sub_f {
            let fish = entity
                .shared_fish_runtime
                .as_mut()
                .ok_or(PossessedBodyBlock::Components)?;
            let step = i32::from(step);
            fish.sub_f.smoothed_turn_raw += (step - fish.sub_f.smoothed_turn_raw) >> 4;
            if let Some(words) = gkl.sub_k {
                fish.sub_k_smoothed_raw += (step - fish.sub_k_smoothed_raw) >> 2;
                let [a, b] = words.map(usize::from);
                let output = advance_sub_k(
                    [fish.variables[a] as i16, fish.variables[b] as i16],
                    fish.sub_k_smoothed_raw,
                    velocity_raw[1],
                );
                fish.variables[a] = output[0] as u16;
                fish.variables[b] = output[1] as u16;
            }
            let mut body = SubFSwimmingBody {
                state_flags,
                position_raw,
                velocity_raw,
                pitch_raw: pitch,
                roll_raw: roll,
                forward_q31: previous.forward,
            };
            apply_sub_f_swimming_raw(
                sub_f,
                &mut fish.sub_f,
                &mut body,
                SubFSwimmingFrame {
                    terrain: frame.terrain,
                    elapsed_micros: elapsed,
                    active_model_extent_raw,
                },
                &mut fish.variables,
            )
            .map_err(|_| PossessedBodyBlock::Swim)?;
            position_raw = body.position_raw;
            velocity_raw = body.velocity_raw;
            [pitch, roll] = [body.pitch_raw, body.roll_raw];
        } else {
            let FlightParts { sub_k, sub_l } =
                flight_parts(entity).ok_or(PossessedBodyBlock::Components)?;
            let step = i32::from(step);
            let sub_k = sub_k.filter(|_| gkl.sub_k.is_some());
            let sub_k = sub_k.map(|(smoothed, output)| {
                *smoothed += (step - *smoothed) >> 2;
                (*smoothed, output)
            });
            if let (Some((target, exact, output)), Some(descriptor)) = (sub_l, gkl.sub_l) {
                *exact = step;
                target[1] = position_raw[1];
                *output =
                    advance_sub_l(*output, *exact, position_raw, *target, previous, descriptor);
            }
            if let Some((smoothed, output)) = sub_k {
                *output = advance_sub_k(*output, smoothed, velocity_raw[1]);
            }
        }
        self.finish_possessed_visit(
            id,
            &frame,
            PossessedTail {
                position_raw,
                velocity_raw,
                angles: [heading, pitch, roll],
                effective_flags,
                water_response: false,
                attached_cargo_mass: 0,
                carries: false,
            },
        )
    }
}

/// What [`possessed_lift`] reads and turns.
struct FlightLift<'a> {
    descriptor: [u8; 104],
    sub_d: SubDSteeringDescriptor,
    basis: Type9BodyBasis,
    elapsed_micros: u32,
    active_model_extent_raw: u16,
    velocity_raw: &'a mut [i16; 3],
    pitch_raw: &'a mut i16,
    roll_raw: &'a mut i16,
}

/// `FUN_00445310` with fuel: the assist near the surface and the throttle's
/// lift burn the craft's tank (`FUN_00445A40`), join the Sub-G rate beside
/// the manual pitch step, and `FUN_0041A690` flies the body.
fn possessed_lift(
    entity: &mut Entity,
    frame: &mut PossessedBodyFrame<'_>,
    FlightLift {
        mut descriptor,
        sub_d,
        basis,
        elapsed_micros,
        active_model_extent_raw,
        velocity_raw,
        pitch_raw,
        roll_raw,
    }: FlightLift<'_>,
) -> Result<(), PossessedBodyBlock> {
    // Bound Sub-G only: every possessable flyer binds its wing word.
    if descriptor[0x24] == 0 {
        return Err(PossessedBodyBlock::Components);
    }
    // FUN_00401BB0's write to the flyers' shared +1C.
    if let Some(limit) = frame.world_fx.flyer_sub_g_target_limit(entity.entity_type) {
        descriptor[0x1c..0x20].copy_from_slice(&limit.to_le_bytes());
    }
    let RetailRuntimeValue::Known(Some(mut sub_g)) = entity.sub_g_06070_runtime else {
        return Err(PossessedBodyBlock::Components);
    };
    let position_raw = entity.position_raw();
    let sea = frame
        .terrain
        .water_enabled()
        .then(|| f32::from(frame.terrain.sea_level_raw()));
    let surface_raw = vtol_ride_surface_probes_raw(
        frame.terrain,
        position_raw,
        sea,
        frame.water_enabled,
        frame.retail_tick,
    )[0];
    let clearance_raw =
        i32::from(position_raw[1]) - i32::from(active_model_extent_raw >> 1) - surface_raw;
    let lift =
        crate::vtol::altitude_assist_raw(clearance_raw, i32::from(velocity_raw[1]), basis.up[1])
            + ((frame.throttle_q16.wrapping_mul(19)) >> 16);
    let burn = crate::vtol::fuel_burn_raw(lift, elapsed_micros);
    *frame.fuel_raw = frame.fuel_raw.saturating_sub(burn.max(0)).max(0);
    let rate_min_raw = i32::from_le_bytes(descriptor[0x10..0x14].try_into().expect("four bytes"));
    sub_g.apply_possessed_flight_words(
        rate_min_raw.wrapping_add(lift),
        fly_manual_pitch_delta_raw(
            elapsed_micros,
            frame.pitch_channel,
            sub_d.steering_divisor_raw,
        ),
    );
    let outcome = plan_type13_sub_g_frame(Type13SubGFrameRequest {
        descriptor: &descriptor,
        runtime: sub_g,
        reverse_write: None,
        position_raw,
        velocity_raw: *velocity_raw,
        pitch_raw: *pitch_raw,
        roll_raw: *roll_raw as u16,
        retained_body_basis: basis,
        active_model_extent_raw,
        self_mass_raw: entity.mass_raw,
        attached_cargo_mass: 0,
        capability_flags: entity.capability_flags,
        height_policy: crate::vtol::VtolHeightPolicy::RetailAttenuation,
        terrain: frame.terrain,
        waves_enabled: frame.water_enabled,
        retail_tick: frame.retail_tick,
        elapsed_micros,
    })
    .map_err(|_| PossessedBodyBlock::Flight)?;
    entity.sub_g_06070_runtime = RetailRuntimeValue::Known(Some(outcome.runtime));
    // The flyers' model reads Sub-G's wing word from their owner.
    if let (Some(flyer), RetailRuntimeValue::Known(outputs)) = (
        &mut entity.intro2_flyer_frame_owner,
        outcome.runtime.animation_outputs_raw(),
    ) {
        flyer.wing_var1 = i32::from(outputs[0]);
    }
    *velocity_raw = outcome.velocity_raw;
    *pitch_raw = outcome.pitch_raw;
    *roll_raw = outcome.roll_raw as i16;
    if let Some(sound) = outcome.sound {
        frame.world_fx.queue_networked_positional_sound_raw_at_rate(
            sound.sound_id,
            sound.position_raw,
            sound.rate_q16,
        );
    }
    if frame
        .fuel_warning
        .poll_powered(*frame.fuel_raw, frame.retail_tick as i32)
    {
        *frame.fuel_cue = Some(PossessedFuelCue::Low);
    }
    Ok(())
}

/// A flyer's Sub-K (smoothed turn, model words) and Sub-L (target, exact
/// drive, model words), where its native owner keeps them.
pub(crate) struct FlightParts<'a> {
    pub sub_k: Option<(&'a mut i32, &'a mut [i16; 2])>,
    pub sub_l: Option<(&'a mut [i16; 3], &'a mut i32, &'a mut [i16; 2])>,
}

pub(crate) fn flight_parts(entity: &mut Entity) -> Option<FlightParts<'_>> {
    macro_rules! degkl {
        ($runtime:expr) => {{
            let runtime = $runtime;
            FlightParts {
                sub_k: Some((
                    &mut runtime.sub_k_smoothed_raw,
                    &mut runtime.sub_k_output_raw,
                )),
                sub_l: Some((
                    &mut runtime.sub_l_target_raw,
                    &mut runtime.sub_l_exact_raw,
                    &mut runtime.sub_l_output_raw,
                )),
            }
        }};
    }
    match entity.entity_type {
        5 | 10 | 11 | 29 | 55 | 80 | 81 | 126 => {
            entity.intro2_type10_runtime.as_mut().map(|r| degkl!(r))
        }
        57 => entity.intro2_type57_runtime.as_mut().map(|r| degkl!(r)),
        13 => entity
            .intro2_type13_common_mover_runtime
            .as_mut()
            .map(|r| degkl!(r)),
        _ => entity
            .intro2_flyer_frame_owner
            .as_mut()
            .map(|flyer| FlightParts {
                sub_k: Some((&mut flyer.sub_k_smoothed_raw, &mut flyer.sub_k_output_raw)),
                sub_l: None,
            }),
    }
}

/// What a possessed visit's integrator and Player Control leave for the tail.
struct PossessedTail {
    position_raw: [i16; 3],
    velocity_raw: [i16; 3],
    angles: [i16; 3],
    effective_flags: u32,
    water_response: bool,
    attached_cargo_mass: u32,
    carries: bool,
}

struct FireVisit {
    fire_micros: u32,
    elapsed_micros: u32,
    angles: [i16; 3],
    position_raw: [i16; 3],
}

/// `FUN_00444FA0` for a body with Sub-E. The possessable types bind no barrel
/// or gun joints, so the shot runs along the body's forward axis and nothing
/// elevates (`FUN_00444CF0`).
fn possessed_fire(
    entity: &mut Entity,
    metadata: &EntityTypeRuntimeMetadata,
    weapons: &mut WeaponInventory,
    world_fx: &mut WorldFx,
    FireVisit {
        fire_micros,
        elapsed_micros,
        angles,
        position_raw,
    }: FireVisit,
) -> Result<(), PossessedBodyBlock> {
    match metadata.projectile_emitter_descriptor {
        RetailRuntimeValue::Known(None) => return Ok(()),
        RetailRuntimeValue::Known(Some(_)) => {}
        RetailRuntimeValue::Unresolved => return Err(PossessedBodyBlock::Weapon),
    }
    let slot = weapons.slot(0).ok_or(PossessedBodyBlock::Weapon)?;
    // A finite slot 0 would advance through a null pointer.
    if slot.ammunition() != Ammunition::Infinite {
        return Err(PossessedBodyBlock::Weapon);
    }
    let fire = PossessedFire {
        fire_micros,
        elapsed_micros,
        interval_micros: slot.cadence_micros() as u32,
        budget: 0x378,
        direction_raw: emitter_basis_q31(angles)
            .forward
            .map(|axis| q31_mul(axis, i32::MAX)),
    };
    let emitter = match entity.entity_type {
        31 | 105 | 109 => crate::native_type31::aim::fire_possessed_type31_family,
        40 => crate::native_type40::aim::fire_possessed_type40,
        47 | 71 => fire_possessed_gunner,
        16 | 128 => crate::intro2_type16::aim::fire_possessed_type16,
        18 => crate::native_type18::aim::fire_possessed_type18,
        19 | 21 | 117 => crate::shared_fish::aim::fire_possessed_fish,
        58 => crate::intro2_type58::aim::fire_possessed_type58,
        76 | 77 => crate::native_type76::aim::fire_possessed_type76_family,
        94 => crate::intro2_type94::aim::fire_possessed_type94,
        122 => crate::native_type122::aim::fire_possessed_type122,
        2 | 32 | 38 | 119 | 129 => crate::native_type38::aim::fire_possessed_type38_family,
        12 | 127 => crate::native_type12::aim::fire_possessed_type12_family,
        30 | 33 => crate::native_type30::aim::fire_possessed_type30_family,
        5 | 10 | 11 | 29 | 55 | 80 | 81 | 126 => {
            crate::intro2_type10::aim::fire_possessed_type10_family
        }
        13 => crate::intro2_type13_aim::fire_possessed_type13,
        15 | 39 | 87 | 108 => crate::intro2_flyer_aim::fire_possessed_flyer,
        57 => crate::intro2_type57::aim::fire_possessed_type57,
        43 => crate::native_type43::aim::fire_possessed_type43,
        56 => crate::native_type56::aim::fire_possessed_type56,
        _ => return Err(PossessedBodyBlock::Weapon),
    };
    let (shots, sound) =
        emitter(entity, Some(metadata), fire).map_err(|_| PossessedBodyBlock::Weapon)?;
    weapons.store_infinite_budget(0, shots);
    if shots != 0 {
        entity.shot_appended_4147a0(world_fx);
    }
    if let Some(sound) = sound {
        world_fx.queue_networked_positional_sound_raw(sound, position_raw);
    }
    Ok(())
}

/// Types 47 and 71 queue into the gunners' own FIFO.
fn fire_possessed_gunner(
    entity: &mut Entity,
    _: Option<&EntityTypeRuntimeMetadata>,
    fire: PossessedFire,
) -> Result<(usize, Option<u16>), NativeBallisticAimError> {
    let id = entity.id;
    entity
        .ordinary_type47_aim_and_fire_runtime
        .as_mut()
        .ok_or(NativeBallisticAimError::RuntimeUnavailable)?
        .fire_possessed(id, fire)
        .map_err(|_| NativeBallisticAimError::RuntimeContractMismatch)
}

/// The body's own Sub-D runtime, where its native owner keeps it.
fn sub_d_runtime(entity: &mut Entity) -> Option<&mut Type9SubDRuntime> {
    match entity.entity_type {
        5 | 10 | 11 | 29 | 55 | 80 | 81 | 126 => entity
            .intro2_type10_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        56 => entity
            .native_type56_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        57 => entity
            .intro2_type57_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        13 => entity
            .intro2_type13_common_mover_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        14 | 15 | 39 | 41 | 87 | 108 => entity
            .intro2_flyer_frame_owner
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        16 | 128 => entity
            .intro2_type16_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        17 => entity.type17_sub_d_runtime.as_mut(),
        18 => entity
            .native_type18_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        26 => entity.intro2_type26_sub_d_runtime.as_mut(),
        28 => entity
            .native_type28_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        58 => entity
            .intro2_type58_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        76 | 77 => entity
            .native_type76_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        12 | 127 => entity
            .native_type12_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        30 | 33 => entity
            .native_type30_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        2 | 32 | 38 | 119 | 129 => entity
            .native_type38_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        94 => entity
            .intro2_type94_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        122 => entity
            .native_type122_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        19 | 20 | 21 | 25 | 37 | 117 => entity
            .shared_fish_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        47 | 71 => entity.intro2_type47_sub_d_runtime.as_mut(),
        53 => entity
            .intro2_type53_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        40 => entity
            .native_type40_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        31 | 73 | 105 | 109 => entity
            .native_type31_runtime
            .as_mut()
            .map(|runtime| &mut runtime.sub_d_runtime),
        _ => None,
    }
}

/// The body's Sub-K/Sub-L, for the types that own them.
pub(crate) fn kl_components(entity: &mut Entity) -> Option<&mut Intro2KlComponents> {
    match entity.entity_type {
        12 | 127 => entity
            .native_type12_runtime
            .as_mut()
            .map(|runtime| &mut runtime.kl_components),
        30 | 33 => entity
            .native_type30_runtime
            .as_mut()
            .map(|runtime| &mut runtime.kl_components),
        2 | 32 | 38 | 119 | 129 => entity
            .native_type38_runtime
            .as_mut()
            .map(|runtime| &mut runtime.kl_components),
        _ => None,
    }
}

/// Why a MindBall could not be born or flown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MindBallBlock {
    Metadata,
    Terrain,
    Selection,
    Allocation,
}

impl EntityManager {
    /// `FUN_00409950`'s birth (`FUN_00438080`, type 98, no velocity or
    /// angles) at the released body's position, then `FUN_0040AC60`'s
    /// install: the behavior's selector word (`FUN_00425680`) and, for a
    /// type with Sub-A, `FUN_00406070`'s target word. The ball is never drawn
    /// as its type's model: `FUN_00409950` swaps its draw for `FUN_004097A0`.
    pub fn construct_mind_ball(
        &mut self,
        position_raw: [i16; 3],
        resources: &ResourceCache,
        fx: &mut WorldFx,
        retail_tick: u32,
    ) -> Result<u32, MindBallBlock> {
        let entity_type = crate::possession::MIND_BALL_TYPE;
        let metadata = resources
            .global_entity_type(entity_type as usize)
            .map(EntityTypeRuntimeMetadata::from_section12)
            .ok_or(MindBallBlock::Metadata)?;
        if self.type_metadata.get(entity_type as usize) != Some(&metadata) {
            return Err(MindBallBlock::Metadata);
        }
        let terrain = resources.level_terrain().ok_or(MindBallBlock::Terrain)?;
        let surface_bits = crate::entity_initializer::constructor_surface_bits_at_tick(
            position_raw,
            terrain,
            retail_tick,
            self.common_environment_physics().waves_enabled,
        )
        .ok_or(MindBallBlock::Terrain)?;
        let id = self.next_entity_id.max(1);
        if self.entities.iter().any(|actor| actor.id == id) {
            return Err(MindBallBlock::Allocation);
        }
        let choices = metadata
            .initializer
            .as_ref()
            .map(|spec| spec.behavior_choices.clone())
            .ok_or(MindBallBlock::Metadata)?;
        let selected = crate::entity_behavior::select_initial_behavior(
            &choices,
            |rule| i32::from(rule == crate::entity_behavior::BehaviorWeightRule::Always),
            || u32::from(fx.next_shared_retail_random_u16()),
        )
        .ok()
        .flatten()
        .ok_or(MindBallBlock::Selection)?;
        let stamp = self.begin_common_body_attempt();
        let mut entity =
            Entity::unresolved_port_entity(id, EntityKind::from_type(entity_type), entity_type);
        entity.construction_stamp_at_0xb4 = stamp;
        entity.set_motion_raw(position_raw, [0; 3]);
        entity.set_rotation_heading_pitch_roll_raw([0; 3]);
        entity.physical_body_basis_q31 =
            RetailRuntimeValue::Known(Type9BodyBasis::from_angle_words(0, 0, 0));
        entity.mass_raw = metadata.mass_raw;
        entity.capability_flags = metadata.capability_flags;
        let resolution =
            crate::entity_initializer::resolve_entity_initializer_with_selected_behavior(
                EntityInitializerRequest {
                    metadata: Some(&metadata),
                    spawn_param: 0,
                    authored_position_raw: position_raw,
                    terrain: Some(terrain),
                    resource_domain: ResourceDomainRelation::Current,
                },
                Some(selected),
            );
        let mut state_flags = resolution.state_flags;
        state_flags.overwrite(
            crate::entity_collision_state::SURFACE_STATE_MASK,
            surface_bits,
        );
        entity.collision =
            EntityCollisionRuntimeState::from_constructor(Some(&metadata), 0, state_flags);
        entity.initial_behavior = RetailRuntimeValue::Known(Some(selected));
        entity.sub_a_propulsion_runtime = RetailRuntimeValue::Known(None);
        if let RetailRuntimeValue::Known(Some(sub_a)) = metadata.sub_a_propulsion_descriptor {
            entity.sub_a_propulsion_runtime =
                RetailRuntimeValue::Known(Some(SubAPropulsionRuntime::from_20450_constructor(
                    sub_a,
                    fx.next_shared_retail_random_u16(),
                )));
        }
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        Ok(id)
    }

    /// `FUN_00409460` on the ball `id`, then `FUN_00410C10`'s removal when
    /// the flight ends.
    pub fn fly_mind_ball(
        &mut self,
        id: u32,
        flight: &mut crate::possession::MindBallFlight,
        elapsed_us: i32,
        terrain: &TerrainGrid,
    ) -> crate::possession::MindBallStep {
        let live = |manager: &Self, id: u32| {
            manager
                .entities
                .iter()
                .find(|entity| entity.id == id && entity.active)
                .map(|entity| entity.position_raw())
        };
        let target = live(self, flight.target);
        let craft = live(self, flight.craft);
        let Some(ball) = self.entity_mut(id) else {
            return crate::possession::MindBallStep::Die;
        };
        let mut position_raw = ball.position_raw();
        let step = flight.advance(&mut position_raw, target, craft, elapsed_us, |x, z| {
            terrain.bilinear_height_raw(x, z)
        });
        let velocity_raw = ball.velocity_raw();
        ball.set_motion_raw(position_raw, velocity_raw);
        if step == crate::possession::MindBallStep::Die {
            // FUN_00410C10: the ball's death leaves it to the deferred sweep.
            ball.collision
                .state_flags_at_0x08
                .apply_deferred_destroy_pending_write();
            self.queue_actor_deferred_destroy(id);
        }
        step
    }
}

/// Why a possessed Type17 could not take its own behavior back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PossessionReleaseBlock {
    BodyUnavailable,
    Metadata,
    LastHitTick,
    Context,
    Plan(crate::type17_impact_reselection::Type17ImpactReselectionError),
    FollowBeacons(crate::type17_follow_beacons_live::Type17FollowBeaconsLiveError),
}

impl EntityManager {
    /// The Player Control context `FUN_004480E0` installs on the body, or
    /// `None` when its context is not known.
    pub fn player_control_context(&self, id: u32) -> Option<BehaviorContextRuntime> {
        match self
            .iter_all()
            .find(|entity| entity.id == id)?
            .current_behavior_context
        {
            RetailRuntimeValue::Known(Some(context)) => context.possessed_by_player_control(),
            _ => None,
        }
    }

    /// The install of `context` (from [`Self::player_control_context`]) and
    /// the Hovering style's initializer (`FUN_004464F0`) on the target:
    /// Tertiary, then Secondary cleared, then Player Control in Primary,
    /// which the possession state holds.
    pub fn possess_body_tasks(&mut self, id: u32, context: BehaviorContextRuntime) -> bool {
        let Some(entity) = self.entity_mut(id) else {
            return false;
        };
        entity.current_behavior_context = RetailRuntimeValue::Known(Some(context));
        // FUN_00446530 turns a Sub-G's terrain attitude off, for good.
        if let RetailRuntimeValue::Known(Some(sub_g)) = &mut entity.sub_g_06070_runtime {
            sub_g.turn_terrain_attitude_off();
        }
        for slot in [
            crate::actor_task_owner::ActorTaskSlot::Tertiary,
            crate::actor_task_owner::ActorTaskSlot::Secondary,
            crate::actor_task_owner::ActorTaskSlot::Primary,
        ] {
            entity.actor_tasks.clear_slot(slot);
        }
        true
    }

    /// `FUN_00446D70`'s `FUN_0040AC60` on a released Type17: its own
    /// behavior source again, chosen afresh among its choices with the one
    /// selector word, and the chosen class's initializer.
    pub fn release_possessed_type17(
        &mut self,
        id: u32,
        current_tick: u32,
        fx: &mut WorldFx,
    ) -> Result<crate::type17_impact_reselection::Type17ImpactInstallDecision, PossessionReleaseBlock>
    {
        use crate::type17_impact_reselection::{
            plan_type17_weighted_selection, Type17ImpactEntityRef, Type17ImpactInstallDecision,
            Type17WeightedSelectionRequest, TYPE17_IMPACT_MODEL_ID,
        };
        let metadata = self
            .type_runtime_metadata(17)
            .cloned()
            .ok_or(PossessionReleaseBlock::Metadata)?;
        let candidates: Vec<Type17ImpactEntityRef> = self
            .iter()
            .map(|entity| Type17ImpactEntityRef {
                id: entity.id,
                entity_type: entity.entity_type,
                position_raw: entity.position_raw(),
                state_flags_raw: entity.collision.state_flags_at_0x08,
                capability_flags: RetailRuntimeValue::Known(entity.capability_flags),
                attached_entity_handle: RetailRuntimeValue::Known(None),
            })
            .collect();
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id && entity.active)
            .ok_or(PossessionReleaseBlock::BodyUnavailable)?;
        let RetailRuntimeValue::Known(last_hit_tick) =
            entity.collision.last_hit_presentation_tick_at_0x34
        else {
            return Err(PossessionReleaseBlock::LastHitTick);
        };
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(PossessionReleaseBlock::Context);
        };
        let owner = Type17ImpactEntityRef {
            id: entity.id,
            entity_type: entity.entity_type,
            position_raw: entity.position_raw(),
            state_flags_raw: entity.collision.state_flags_at_0x08,
            capability_flags: RetailRuntimeValue::Known(entity.capability_flags),
            attached_entity_handle: entity.collision.recent_relation_id_at_0x60,
        };
        let weighted = plan_type17_weighted_selection(
            Type17WeightedSelectionRequest {
                active_model_id: TYPE17_IMPACT_MODEL_ID,
                current_tick,
                last_hit_tick,
                metadata: &metadata,
                owner,
                candidates_in_intrusive_order: &candidates,
            },
            || u32::from(fx.next_shared_retail_random_u16()),
        )
        .map_err(PossessionReleaseBlock::Plan)?;
        let program = weighted.selection.program;
        let context = context
            .reselect_named_type_default(
                program,
                program.initial_style_table_index_raw,
                program.initial_style,
            )
            .ok_or(PossessionReleaseBlock::Context)?;
        match weighted.install {
            Type17ImpactInstallDecision::FollowBeaconsAcquiring => {
                crate::type17_follow_beacons_live::publish_type17_follow_beacons_acquiring(
                    entity, context, &metadata, fx,
                )
                .map_err(PossessionReleaseBlock::FollowBeacons)?;
            }
            Type17ImpactInstallDecision::SharedAcquiring => {
                crate::type17_impact_live::publish_type17_shared_acquiring(
                    entity, program, context, &metadata, fx,
                );
            }
        }
        Ok(weighted.install)
    }
}
