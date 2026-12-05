//! The extra-life respawn: `FUN_0044FFA0`'s arm that runs `FUN_00450980`
//! 150 ticks after the craft's death (`audits/lab_respawn.md` §1).
//!
//! With a spare craft the same, still-damaged world gets a new type-46
//! entity at the level-entry arrival (session `+0x38`'s pose); lives drop by
//! one. Nothing else is rebuilt: bodies killed stay gone, clocks and the
//! shared random stream run on. With none the game returns to the frontend.

use crate::{
    entity::{AuthoredPlayerArrival, EntityManager},
    entity_collision_state::EntityTypeRuntimeMetadata,
    power_up_contact::PlayerCampaignProgress,
    world_fx::WorldFx,
};
use v2k_formats::terrain::TerrainGrid;

/// Why a death does not respawn the craft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RespawnRefused {
    /// The lives byte is 0 (`FUN_0044FFA0` goes to `FUN_0044FEB0`).
    NoSpareCraft,
    /// The type-46 Sub-A storage or descriptor is missing.
    Propulsion(&'static str),
}

/// Replace the dead craft with a new one at `entry`.
///
/// The dead craft's weapons, fuel and mode live in the session and are the
/// caller's to keep; this owns the entity, the lives byte and world word
/// bit 4 (`FUN_0042EEE0(world, 1)`).
pub fn respawn_player_at_entry(
    manager: &mut EntityManager,
    progress: &mut PlayerCampaignProgress,
    metadata: Option<&EntityTypeRuntimeMetadata>,
    entry: AuthoredPlayerArrival,
    terrain: Option<&TerrainGrid>,
    world_fx: &mut WorldFx,
    retail_tick: u32,
) -> Result<(), RespawnRefused> {
    if !progress.spend_extra_life() {
        return Err(RespawnRefused::NoSpareCraft);
    }
    manager.remove_player_and_attached_entities();
    manager.place_or_spawn_player_at_campaign_arrival(
        metadata,
        entry.position_raw,
        entry.heading_raw,
        terrain,
        Some(retail_tick),
    );
    // Without a control slot there is no word to mark; the world still plays.
    let _ = progress.mark_current_world_visited();
    manager
        .construct_player_propulsion(world_fx)
        .map_err(RespawnRefused::Propulsion)
}
