use super::*;
use v2k_game::gameplay_hud::{GameplayHudRelayout, GameplayHudRelayoutError};
use v2k_game::gameplay_radar::{GameplayRadarLayout, GameplayRadarRelayoutError};

#[cfg(test)]
mod relayout_tests;

/// The last play frame's HUD and radar commands and explosion lights, which
/// the pause draws again (its radar rebuilt each pass) and a display change
/// lays out anew without producing them again.
#[derive(Default)]
pub(super) struct GameplayOverlayFrame {
    pub radar: Option<RadarHudFrame>,
    pub hud: Option<GameplayHudFrame>,
    pub explosion_lights: Vec<TerrainExplosionLight>,
    pub static_explosion_lights: Vec<TerrainExplosionLight>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct GameplayOverlayRelayout {
    pub hud: GameplayHudRelayout,
    pub radar_previous: GameplayRadarLayout,
    pub radar_next: GameplayRadarLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GameplayOverlayRelayoutError {
    Hud(GameplayHudRelayoutError),
    Radar(GameplayRadarRelayoutError),
}

/// Only the commands whose authored anchors change are cloned for preflight.
pub(super) struct PreparedGameplayOverlayRelayout {
    hud: Option<GameplayHudFrame>,
    radar: Option<RadarHudFrame>,
}

impl GameplayOverlayFrame {
    pub fn prepare_relayout(
        &self,
        request: GameplayOverlayRelayout,
    ) -> Result<PreparedGameplayOverlayRelayout, GameplayOverlayRelayoutError> {
        let mut hud = self.hud.clone();
        if let Some(frame) = &mut hud {
            frame
                .relayout(request.hud)
                .map_err(GameplayOverlayRelayoutError::Hud)?;
        }
        let mut radar = self.radar.clone();
        if let Some(frame) = &mut radar {
            frame
                .relayout(request.radar_previous, request.radar_next)
                .map_err(GameplayOverlayRelayoutError::Radar)?;
        }
        Ok(PreparedGameplayOverlayRelayout { hud, radar })
    }

    /// Publish after the atomic resource/layout replacement has succeeded.
    pub fn publish_relayout(&mut self, prepared: PreparedGameplayOverlayRelayout) {
        self.hud = prepared.hud;
        self.radar = prepared.radar;
    }
}
