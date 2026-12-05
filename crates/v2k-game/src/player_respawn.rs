//! The extra-life respawn: `FUN_0044FFA0`'s arm that runs `FUN_00450980`
//! 150 ticks after the craft's death (`audits/lab_respawn.md` §1).
//!
//! With a spare craft the same, still-damaged world gets a new type-46
//! entity at the level-entry arrival (session `+0x38`'s pose); lives drop by
//! one. Bodies killed stay gone, clocks and the shared random stream run
//! on. With none the game returns to the frontend.
//!
//! `FUN_00451AF0` builds the body (`FUN_004438A0`) at the controller's
//! stored pose: `FUN_00443440` copies the craft's pose into controller
//! `+0x74` after every tick, the wreck's included, so it is where the wreck
//! last was (the lab's Level 1 craft killed at pass 1119 respawns at 1269
//! from its pass-1268 pose). `FUN_00448E50` has reset the session to the
//! world's entry record, so `FUN_00443560` then gives the body the pose the
//! world was entered with, before its lift: position, velocity and attitude
//! (Level 1: (19712, -500, 14848) at rest; world 18 reached by Skip to World:
//! (19708, -604, 13935) moving at (2, 10, -129)). `FUN_00451C00` classifies
//! the surface there and lifts the body clear of the ground. What the
//! constructor took from the stored cell stays: its terrain type's
//! infected-model bit.
//!
//! `FUN_00451C00` runs whole, as at a world's load: the hold comes back
//! from the controller's last packing (`FUN_00443260` packs only while a
//! body exists, and the death has dropped the hold), a world-style-6 world
//! builds and attaches a fresh ballast (Type 68) when the attached mass is
//! under 200, and the owned-object list is empty (`FUN_00450980` clears
//! session `+0x184`). The lab's world-22 respawn draws the ballast's one
//! construction word.

use crate::{
    entity::{
        CampaignCargoControllerState, CampaignCargoRestoreContext, CampaignCargoRestoreError,
        Entity, EntityManager,
    },
    entity_collision_state::EntityTypeRuntimeMetadata,
    power_up_contact::PlayerCampaignProgress,
    world_fx::WorldFx,
};
use v2k_formats::terrain::TerrainGrid;

/// Why a death does not respawn the craft.
#[derive(Debug)]
pub enum RespawnRefused {
    /// The lives byte is 0 (`FUN_0044FFA0` goes to `FUN_0044FEB0`).
    NoSpareCraft,
    /// The type-46 body's Sub-G, Sub-A or behavior storage is missing.
    Propulsion(&'static str),
    /// No network entry arrival could be drawn.
    NoArrival,
    /// `FUN_00451C00` stopped.
    Arrival(CampaignCargoRestoreError),
}

/// A craft pose as the controller and the session keep it (`+0x74`
/// position, `+0x7A` velocity, `+0x80` heading, pitch and roll words).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftPose {
    pub position_raw: [i16; 3],
    pub velocity_raw: [i16; 3],
    pub rotation_raw: [i16; 3],
}

impl CraftPose {
    pub fn of(body: &Entity) -> Self {
        Self {
            position_raw: body.position_raw(),
            velocity_raw: body.velocity_raw(),
            rotation_raw: body.rotation_heading_pitch_roll_raw(),
        }
    }
}

/// Replace the dead craft with a new one at `entry`, built at `stored`.
///
/// The dead craft's weapons, fuel and mode live in the session and are the
/// caller's to keep; this owns the entity, the lives byte and world word
/// bit 4 (`FUN_0042EEE0(world, 1)`). `cargo` is the controller's last
/// packing.
pub fn respawn_player_at_entry(
    manager: &mut EntityManager,
    progress: &mut PlayerCampaignProgress,
    metadata: Option<&EntityTypeRuntimeMetadata>,
    stored: CraftPose,
    entry: CraftPose,
    cargo: CampaignCargoControllerState,
    context: CampaignCargoRestoreContext<'_>,
) -> Result<(), RespawnRefused> {
    if !progress.spend_extra_life() {
        return Err(RespawnRefused::NoSpareCraft);
    }
    rebuild_player_at_stored_pose(
        manager,
        metadata,
        stored,
        context.resources.terrain,
        context.world_fx,
        context.retail_tick,
    )?;
    place_rebuilt_player_at_entry(manager, entry, cargo, context)?;
    // Without a control slot there is no word to mark; the world still plays.
    let _ = progress.mark_current_world_visited();
    Ok(())
}

/// `FUN_004438A0`: the new body at the controller's stored pose, with its
/// construction words. A network re-entry draws its arrival after these.
pub fn rebuild_player_at_stored_pose(
    manager: &mut EntityManager,
    metadata: Option<&EntityTypeRuntimeMetadata>,
    stored: CraftPose,
    terrain: Option<&TerrainGrid>,
    world_fx: &mut WorldFx,
    retail_tick: u32,
) -> Result<(), RespawnRefused> {
    manager.remove_player_and_attached_entities();
    manager.place_or_spawn_player_at_campaign_arrival(
        metadata,
        stored.position_raw,
        stored.rotation_raw[0] as u16,
        terrain,
        Some(retail_tick),
    );
    // The record carries the stored velocity and attitude too, and
    // FUN_004104B0 copies them before the constructor.
    let player = manager.player_mut().expect("placed");
    player.set_motion_raw(stored.position_raw, stored.velocity_raw);
    player.set_rotation_heading_pitch_roll_raw(stored.rotation_raw);
    player.apply_d720_euler_body_basis();
    // The world start's three words (lab pass 1269: 0041B903, 00420475,
    // 004256CF).
    manager
        .construct_world_start_player(world_fx)
        .map_err(RespawnRefused::Propulsion)
}

/// `FUN_00443560` then `FUN_00451C00`: the entry pose, then the whole
/// arrival step (surface bits, lift, hold, ballast), with the owned-object
/// list `FUN_00450980` emptied.
pub fn place_rebuilt_player_at_entry(
    manager: &mut EntityManager,
    entry: CraftPose,
    cargo: CampaignCargoControllerState,
    context: CampaignCargoRestoreContext<'_>,
) -> Result<(), RespawnRefused> {
    let player = manager.player_mut().ok_or(RespawnRefused::Arrival(
        CampaignCargoRestoreError::MissingPlayer,
    ))?;
    player.set_motion_raw(entry.position_raw, entry.velocity_raw);
    player.set_rotation_heading_pitch_roll_raw(entry.rotation_raw);
    player.apply_d720_euler_body_basis();
    manager
        .restore_campaign_cargo_controller_state(cargo.with_auxiliary_owned_types([]), context)
        .map_err(RespawnRefused::Arrival)
}
