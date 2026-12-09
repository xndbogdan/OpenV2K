//! The attract demo's player: `FUN_00451AF0` in phase 4.
//!
//! `FUN_004438A0` builds the controller's body through `FUN_00438080` with
//! the phase-4 flag, whose request carries type 51's behavior list at
//! `+0x48` (class 7, the network peer craft's) instead of type 46's (class
//! 24, Player Control). The request's pose is the controller's (the record
//! at `DAT_004D0B30` after boot); `FUN_00443560` then moves the body to the
//! session record, whose position the attract row wrote. It is the world's
//! first body, before the gate helpers and the authored records.

use super::*;
use crate::intro2_flyer_aim::CraftEmitterArming;
use crate::intro2_flyers_live::{
    flyer_runtime_metadata, publish_attract_craft, Intro2FlyerSchedulerOwner, TYPE46_ENTITY_TYPE,
};

/// What `FUN_00451AF0` needs from the session for the phase-4 craft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttractCraftArrival {
    /// Session `+0x38`: the row's arrival, lifted by `FUN_00451C00`.
    pub position_raw: [i16; 3],
    /// Controller `+0x20C`, the Self Righting word.
    pub self_righting: u8,
    /// Type 46's Sub-E record as an earlier demo's `FUN_004503C0` left it.
    pub sub_e_record: Option<CraftEmitterArming>,
}

/// A phase-4 world: the craft, when its row has a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttractWorld {
    pub craft: Option<AttractCraftArrival>,
}

impl Entity {
    /// Phase 4's craft, living or a wreck: the one type-46 body a flyer
    /// owner runs.
    pub fn is_attract_craft(&self) -> bool {
        self.entity_type == TYPE46_ENTITY_TYPE && self.intro2_flyer_frame_owner.is_some()
    }
}

impl EntityManager {
    /// The world was built in phase 4 (`FUN_00456F10() == 4`).
    pub fn session_phase_4(&self) -> bool {
        self.session_phase_4
    }

    /// Phase 4's player: the craft, while it lives.
    pub fn attract_craft_id(&self) -> Option<u32> {
        if !self.session_phase_4 {
            return None;
        }
        self.entities
            .iter()
            .find(|entity| entity.active && entity.is_attract_craft())
            .map(|entity| entity.id)
    }

    /// `FUN_00448720`: the controller's body, phase 4's craft included.
    pub fn controller_body_position_raw(&self) -> Option<[i16; 3]> {
        if let Some(player) = self.player() {
            return Some(player.position_raw());
        }
        let id = self.attract_craft_id()?;
        self.entities
            .iter()
            .find(|entity| entity.id == id)
            .map(|entity| entity.position_raw())
    }

    /// `FUN_004438A0(controller, 1)` then `FUN_00443560`. Returns the body.
    pub(super) fn append_attract_craft(
        &mut self,
        arrival: AttractCraftArrival,
        resources: EntityConstructionResources<'_>,
        world_fx: &mut WorldFx,
    ) -> Result<u32, String> {
        let metadata = flyer_runtime_metadata(self, TYPE46_ENTITY_TYPE)
            .ok_or("missing type 46/51 metadata")?;
        let terrain = resources.terrain.ok_or("missing constructor terrain")?;
        let id = self.next_entity_id;
        let controller = crate::campaign_transition::RETAIL_CONTROLLER_DEFAULT_ARRIVAL;
        let mut entity = native_instance_body(
            id,
            RetailRuntimeValue::Unresolved,
            &metadata,
            terrain,
            NativeInstanceBodyRequest {
                entity_type: TYPE46_ENTITY_TYPE,
                position_raw: controller.position_raw,
                objective: false,
            },
        );
        // 451AF0 builds the craft before 42E570 loads the world: 104B0 finds
        // no terrain map (the lab reads a null slot at every demo's craft)
        // and writes fully-above without a sea comparison.
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(SURFACE_STATE_MASK, FULLY_ABOVE_SURFACE_STATE_BIT);
        // Not the port's player: Player Control and its keys are phase 5's.
        entity.kind = EntityKind::Unknown(TYPE46_ENTITY_TYPE);
        // 104B0's +44 for type 46.
        entity.collision.pair_callbacks.damage_modifier_address =
            RetailRuntimeValue::Known(Some(0x0044_84A0));
        entity.set_rotation_heading_pitch_roll_raw([controller.heading_raw as i16, 0, 0]);
        entity.apply_d720_euler_body_basis();
        entity.mass_raw = metadata.mass_raw;
        let allocation = observe_main_base_abort_actor(&entity, self.allocation_generation).lease;
        // The craft takes the player's ordinal (451710).
        entity.construction_stamp_at_0xb4 = self.begin_common_body_attempt();
        let owner: Intro2FlyerSchedulerOwner = publish_attract_craft(
            &mut entity,
            allocation,
            &metadata,
            arrival.self_righting,
            INITIAL_PLAYER_CARGO_CAPACITY as u8,
            world_fx,
        )
        .map_err(|reason| format!("attract craft: {reason:?}"))?;
        // FUN_00443560: the boot record's pose, velocity zero, at the row's
        // arrival, then FUN_00413F70's basis.
        entity.set_motion_raw(arrival.position_raw, [0; 3]);
        entity.set_rotation_heading_pitch_roll_raw([controller.heading_raw as i16, 0, 0]);
        entity.apply_d720_euler_body_basis();
        if let (Some(record), Some(runtime)) = (
            arrival.sub_e_record,
            entity.intro2_flyer_aim_runtime.as_mut(),
        ) {
            runtime.restore_craft_record(record);
        }
        assert_eq!(self.allocate_live_entity_id(), id);
        self.append_live_entity(entity);
        let _ = owner;
        Ok(id)
    }

    /// `FUN_00410C10` on phase 4's craft: the dying bit, health 0 and the
    /// type's death sound, then type 46's death hook `FUN_0040DB80`. Class 7's
    /// frames have no `+2C`, so the body's `+BC` installs its list's
    /// alternate, class 25 (Dying bounce), whose initializer `FUN_00447280`
    /// holds the controller outside network play, as for the player's craft:
    /// the hold's drop (`FUN_00447590`), the wreck burst (`FUN_004475F0`), CA
    /// or D9, the controller `+208` seed, slots 2 and 1 cleared, word 7 zeroed
    /// and the 3000 ms timed object in slot 0, which the craft's flyer owner
    /// runs. A remote or dying body is left alone.
    pub fn kill_attract_craft(
        &mut self,
        id: u32,
        frame: PlayerCheckedDamageFrame<'_>,
    ) -> Result<(), PlayerCheckedDamageBlock> {
        use super::player_hit::known;
        use crate::entity_collision_state::{
            ACTIVE_MODEL_SLOT_HIGH_STATE_BIT, DYING_STATE_BIT, REMOTE_OWNED_STATE_BIT,
        };
        use PlayerCheckedDamageBlock::{DeathStyle, Runtime};
        if self.attract_craft_id() != Some(id) {
            return Err(Runtime("attract craft"));
        }
        let index = self
            .entities
            .iter()
            .position(|entity| entity.id == id)
            .unwrap();
        let entity = &self.entities[index];
        let flags = known(
            entity.collision.state_flags_at_0x08.masked(
                REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT | ACTIVE_MODEL_SLOT_HIGH_STATE_BIT,
            ),
            "craft state",
        )?;
        if flags & (REMOTE_OWNED_STATE_BIT | DYING_STATE_BIT) != 0 {
            return Ok(());
        }
        if entity.capability_flags & 0x20 != 0 {
            return Err(Runtime("post-death objective continuation"));
        }
        if known(
            entity.collision.constructor_sound_attachment_id_at_0x8c,
            "constructor sound attachment",
        )?
        .is_some()
        {
            return Err(Runtime("logical sound attachment release"));
        }
        let death_sound = known(entity.collision.death_sound_id, "death sound")?;
        let RetailRuntimeValue::Known(Some(context)) = entity.current_behavior_context else {
            return Err(DeathStyle);
        };
        if !matches!(
            context.active_style().style_address(),
            0x004c_7a50 | 0x004c_7a98
        ) {
            return Err(DeathStyle);
        }
        let metadata =
            flyer_runtime_metadata(self, TYPE46_ENTITY_TYPE).ok_or(Runtime("craft metadata"))?;
        if metadata
            .initializer
            .as_ref()
            .map(|initializer| initializer.alternate_behavior_class_ref)
            != Some(25)
        {
            return Err(DeathStyle);
        }
        let program = crate::entity_behavior::audited_behavior_program(25).unwrap();
        let context = context
            .reselect_audited_type_default(program, 0, program.initial_style)
            .ok_or(DeathStyle)?;
        // 447590 pops the controller's hold, the craft's Sub-J rows: none.
        if !matches!(&entity.sub_j_attachment_runtime,
            RetailRuntimeValue::Known(Some(rows)) if rows.is_empty())
        {
            return Err(Runtime("the craft's hold"));
        }
        let model_slot = if flags & ACTIVE_MODEL_SLOT_HIGH_STATE_BIT != 0 {
            3
        } else {
            1
        };
        let extent = entity
            .model_in_slot(model_slot)
            .and_then(|model| frame.resources.global_model(model))
            .ok_or(Runtime("dying model"))?
            .radius
            >> 1;
        let sea = frame
            .resources
            .terrain()
            .and_then(|terrain| terrain.water_enabled().then(|| terrain.sea_level_raw()));
        let position = entity.position_raw();

        let entity = &mut self.entities[index];
        entity.collision.health_raw = RetailRuntimeValue::Known(0);
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(DYING_STATE_BIT, DYING_STATE_BIT);
        if let Some(sound) = death_sound {
            frame
                .world_fx
                .emit_networked_positional_sound_raw(sound, position);
        }
        entity.current_behavior_context = RetailRuntimeValue::Known(Some(context));
        entity
            .select_active_model_slot(model_slot)
            .expect("preflight resolved the dying model");
        frame.world_fx.emit_player_wreck_burst_raw(
            position,
            extent,
            sea,
            id,
            TYPE46_ENTITY_TYPE as u8,
            crate::world_fx::ParticleBirthContext::current_level(
                frame.resources,
                frame.retail_tick,
            ),
        );
        frame
            .notifications
            .queue_player_destroyed(frame.extra_lives, frame.retail_tick as i32);
        let delay = i32::from(frame.world_fx.next_shared_retail_random_u16() >> 13);
        let entity = &mut self.entities[index];
        for slot in [
            ActorTaskSlot::Tertiary,
            ActorTaskSlot::Secondary,
            ActorTaskSlot::Primary,
        ] {
            entity.actor_tasks.clear_slot(slot);
        }
        let mut death = crate::player_hull::PlayerDeathLifecycle::default();
        death.begin();
        entity
            .intro2_flyer_frame_owner
            .as_mut()
            .unwrap()
            .craft_wreck = Some(crate::intro2_flyers_live::CraftWreck {
            death,
            next_burst_retail_tick: (frame.retail_tick as i32).wrapping_add(delay),
        });
        Ok(())
    }

    /// `FUN_00447AF0`, the Dying bounce's ground and water hooks on phase 4's
    /// wreck: the controller lookup passes and the pad feedback is a PC
    /// no-op; a due `+208` clock (strictly below the tick) bursts
    /// (`FUN_004475F0`, half the active model's radius) and reseeds; then
    /// VY = 1000.
    pub(crate) fn bounce_attract_craft_wreck(
        &mut self,
        id: u32,
        resources: &crate::resource_cache::ResourceCache,
        world_fx: &mut WorldFx,
        retail_tick: u32,
    ) -> Result<(), &'static str> {
        let entity = self
            .entities
            .iter_mut()
            .find(|entity| entity.id == id && entity.is_attract_craft())
            .ok_or("attract craft")?;
        let position = entity.position_raw();
        let extent = entity
            .model_index
            .and_then(|model| resources.global_model(model))
            .ok_or("wreck model")?
            .radius
            >> 1;
        let wreck = entity
            .intro2_flyer_frame_owner
            .as_mut()
            .and_then(|owner| owner.craft_wreck.as_mut())
            .ok_or("craft wreck")?;
        let tick = retail_tick as i32;
        if wreck.next_burst_retail_tick < tick {
            let sea = resources
                .terrain()
                .and_then(|terrain| terrain.water_enabled().then(|| terrain.sea_level_raw()));
            world_fx.emit_player_wreck_burst_raw(
                position,
                extent,
                sea,
                id,
                TYPE46_ENTITY_TYPE as u8,
                crate::world_fx::ParticleBirthContext::current_level(resources, retail_tick),
            );
            wreck.next_burst_retail_tick =
                tick.wrapping_add(i32::from(world_fx.next_shared_retail_random_u16() >> 11));
        }
        let mut velocity = entity.velocity_raw();
        velocity[1] = 1000;
        entity.set_velocity_raw(velocity);
        Ok(())
    }

    /// `FUN_004503C0`'s per-visit writes to the craft's Sub-E runtime and
    /// type 46's shared Sub-E record.
    pub fn arm_attract_craft(&mut self, id: u32, arming: CraftEmitterArming) -> bool {
        let Some(runtime) = self
            .entity_mut(id)
            .and_then(|entity| entity.intro2_flyer_aim_runtime.as_mut())
        else {
            return false;
        };
        runtime.arm_craft(arming);
        true
    }
}

#[cfg(test)]
mod tests;
