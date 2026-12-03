//! Persistent two-layer player-fan presentation.
//!
//! `FUN_00420920` owns two looping positional voices for the lifetime of the
//! controlled craft. The high layer has a deliberately louder logical-record
//! creation call, then both records are retuned every controller callback.
//! Their physical mixer voices exist only while the craft is audible: retail
//! destroys those buffers outside the positional radius and restarts them from
//! the beginning when they become audible again.

use std::collections::BTreeMap;

use v2k_render::{
    sound::{positional_sound_mix, PositionalSoundListener},
    LoopingVoiceParams, SoundManager, VoiceHandle,
};

use crate::player::{PlayerFanSoundFrame, PLAYER_FAN_LOWER_SOUND_ID, PLAYER_FAN_UPPER_SOUND_ID};

/// Starts empty, as retail's zeroed Sub-O fan state does (FUN_004208C0).
#[derive(Debug, Default)]
pub struct PlayerFanAudio {
    upper: FanLoopState,
    lower: FanLoopState,
    /// The loops of the peers' craft, by body.
    peers: BTreeMap<u32, PlayerFanAudio>,
}

#[derive(Debug, Default)]
struct FanLoopState {
    /// Physical SDL voice, equivalent to the retail logical record's +0x1C
    /// DirectSound buffer. It is absent while the emitter is out of range.
    physical: Option<VoiceHandle>,
    /// The retail logical sound record survives positional culling. This flag
    /// preserves its creation/update distinction independently of the buffer.
    logical_created: bool,
}

impl PlayerFanAudio {
    /// `44F3E0(8) -> 44CE70`: stop physical fan voices on modal entry while
    /// preserving the two C830 records and their creation/update distinction
    /// (`FUN_0044C810` releases only each record's buffer). The next active world callback re-admits each voice at its current gain.
    pub fn suspend_physical_voices(&mut self, mut sound_manager: Option<&mut SoundManager>) {
        for state in [&mut self.upper, &mut self.lower] {
            if let Some(handle) = state.physical.take() {
                if let Some(manager) = sound_manager.as_deref_mut() {
                    manager.stop(handle);
                }
            }
        }
        for peer in self.peers.values_mut() {
            peer.suspend_physical_voices(sound_manager.as_deref_mut());
        }
    }

    /// The bit-31 branch's `FUN_00420920` for each peer body with a fan; a
    /// body no longer listed loses its loops.
    pub fn update_peers(
        &mut self,
        sound_manager: &mut SoundManager,
        fans: &[(u32, [i16; 3], PlayerFanSoundFrame)],
        listener: PositionalSoundListener,
    ) {
        self.peers.retain(|id, peer| {
            let live = fans.iter().any(|fan| fan.0 == *id);
            if !live {
                peer.suspend_physical_voices(Some(&mut *sound_manager));
            }
            live
        });
        for &(id, position_raw, frame) in fans {
            self.peers
                .entry(id)
                .or_default()
                .update(sound_manager, frame, position_raw, listener);
        }
    }

    /// Submit the current callback's fan state at the craft's callback-entry
    /// position through `FUN_0044C970`'s integer mix. A record out of range
    /// or at zero gain stays alive, but its physical voice is stopped.
    pub fn update(
        &mut self,
        sound_manager: &mut SoundManager,
        frame: PlayerFanSoundFrame,
        emitter_position_raw: [i16; 3],
        listener: PositionalSoundListener,
    ) {
        let controls = self.controls(frame, emitter_position_raw, listener);
        for (state, sound_id, controls) in [
            (&mut self.upper, PLAYER_FAN_UPPER_SOUND_ID, controls[0]),
            (&mut self.lower, PLAYER_FAN_LOWER_SOUND_ID, controls[1]),
        ] {
            // FUN_00420920 has still created/updated the logical record when
            // the positional walker declines to create a buffer.
            state.logical_created = true;
            let Some(controls) = controls else {
                suspend_physical_loop(sound_manager, state);
                continue;
            };
            if state
                .physical
                .is_some_and(|voice| sound_manager.update_looping(voice, sound_id, controls))
            {
                continue;
            }
            state.physical = sound_manager.play_looping(sound_id, controls);
        }
    }

    /// The upper and lower records' mixed controls, `None` when inaudible.
    /// The upper record's creation carries the full envelope, later updates
    /// the divided one.
    fn controls(
        &self,
        frame: PlayerFanSoundFrame,
        emitter_position_raw: [i16; 3],
        listener: PositionalSoundListener,
    ) -> [Option<LoopingVoiceParams>; 2] {
        let upper_gain_q16 = if self.upper.logical_created {
            frame.upper_update_gain_q16
        } else {
            frame.upper_start_gain_q16
        };
        [
            (upper_gain_q16, frame.upper_rate_q16),
            (frame.lower_gain_q16, frame.lower_rate_q16),
        ]
        .map(|(gain_q16, rate_q16)| {
            positional_sound_mix(listener, emitter_position_raw, gain_q16.max(0) as u32).map(
                |mix| LoopingVoiceParams {
                    rate: q16(rate_q16),
                    gain: q16(mix.volume_q16 as i32),
                    pan: mix.pan as f32 / 10_000.0,
                },
            )
        })
    }

    /// Forget handles after an explicit world/audio teardown. The sound
    /// manager's generational handles also reject stale slots, but clearing the
    /// owner records the intended player-spawn lifetime directly. Callers must
    /// stop the sound manager first; all current teardown paths do so. Retail
    /// FUN_004208F0 releases the same two loop records when the craft goes.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

fn suspend_physical_loop(sound_manager: &mut SoundManager, state: &mut FanLoopState) {
    if let Some(handle) = state.physical.take() {
        sound_manager.stop(handle);
    }
}

fn q16(value: i32) -> f32 {
    value as f32 / 65_536.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: PlayerFanSoundFrame = PlayerFanSoundFrame {
        upper_rate_q16: 0x2_4000,
        upper_start_gain_q16: 0x1_0000,
        upper_update_gain_q16: 0x1_0000 / 6,
        lower_rate_q16: 0x8000,
        lower_gain_q16: 0xA000,
    };

    fn listener() -> PositionalSoundListener {
        PositionalSoundListener {
            position_raw: [0; 3],
            world_to_view_q31: [[i32::MIN, 0, 0], [0, i32::MIN, 0], [0, 0, i32::MIN]],
        }
    }

    #[test]
    fn creation_uses_the_full_envelope_and_later_updates_the_divided_one() {
        let mut audio = PlayerFanAudio::default();
        let [upper, lower] = audio
            .controls(FRAME, [0; 3], listener())
            .map(Option::unwrap);
        assert_eq!((upper.rate, upper.gain), (2.25, 1.0));
        assert_eq!((lower.rate, lower.gain), (0.5, 0.625));
        audio.upper.logical_created = true;
        audio.lower.logical_created = true;
        // Modal suspension keeps the logical records' creation state.
        audio.suspend_physical_voices(None);
        let [upper, _] = audio
            .controls(FRAME, [0; 3], listener())
            .map(Option::unwrap);
        assert_eq!(upper.gain, q16(0x1_0000 / 6));
    }

    #[test]
    fn the_integer_mix_cuts_at_the_radius_and_zero_gain() {
        let audio = PlayerFanAudio::default();
        // 0x44C970: the last audible unit is 8191, panned fully past 4096.
        let [upper, _] = audio.controls(FRAME, [8191, 0, 0], listener());
        assert_eq!(upper.unwrap().gain, q16(8));
        assert_eq!(upper.unwrap().pan.abs(), 1.0);
        assert_eq!(
            audio.controls(FRAME, [8192, 0, 0], listener()),
            [None, None]
        );
        let silent = PlayerFanSoundFrame {
            upper_start_gain_q16: 0,
            lower_gain_q16: 0,
            ..FRAME
        };
        assert_eq!(audio.controls(silent, [0; 3], listener()), [None, None]);
    }
}
