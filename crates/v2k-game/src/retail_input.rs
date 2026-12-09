//! Retail mouse and joystick terms for the craft input reader.
//!
//! `V2000.EXE` reads the mouse through a DirectInput device (`c_dfDIMouse`,
//! relative axes, FGDK device type 1) and every attached joystick through
//! WinMM `joyGetPosEx` (device type 2, polled every 20 ms). The FGDK binding
//! layer picks each device's table by its type from the craft binding set
//! `0x004C4120`, the only one the PC build selects (`FUN_004292A0` returns 0),
//! whose callbacks receive the player's controller (FUN_00443B20 copies it):
//!
//! - slot 1, the mouse: X, Y and wheel feed analog consumers through
//!   `0x004C2DE0`; button 1 (left) drives the Space bindings and button 2
//!   (right) the primary fire;
//! - slot 2, the joystick: X and Y feed analog consumers through
//!   `0x004C2E90`; button 1 fires and button 2 drives the Space bindings.
//!
//! The reader `FUN_004445E0` consumes those values. This module holds its
//! arithmetic; `docs/re/CONTROLS.md` records the evidence. No menu binding set
//! has a mouse or joystick slot, so these terms apply to the craft only.
//!
//! A value record with a period would re-deliver its axis value only when its
//! timer fires (`FUN_00471540` arms it, `FUN_00471710` is the timer,
//! `FUN_004715B0` stops it). The period is the record's descriptor's third
//! word. The PC's axis descriptors are the zeroed `004FE660..004FE6C0`
//! (mouse and joystick axes), which no code writes, so no PC axis is
//! throttled: every change is delivered at once, as here.

use v2k_formats::fixed_math::{retail_arcsine_q31, retail_integer_sqrt};
use v2k_render::{ControllerSample, PadSnapshot};

use crate::weapon_inventory::WeaponCycleDirection;

/// Q31 gain of every analog device axis for the 0..15 Sensitivity setting
/// (`+0x2C`): `(sensitivity << 27) + 0x7FFFFFF`. The game module's open
/// (`FUN_0044E1F0`) and the Sensitivity row (`FUN_0043B8C0`) store it at
/// `004CA5D0` and reapply it to every device (`FUN_00428EA0`).
pub fn analog_axis_gain(sensitivity: u8) -> i32 {
    (i32::from(sensitivity.min(15)) << 27) + 0x7FF_FFFF
}

/// A device axis after its adapter bias (the axis entry `FUN_00428EE0` installs
/// from `0x004CA448` with the gain): `FUN_004721F0` multiplies it by the
/// axis scale 2 (a 32-bit product) and then by the Sensitivity gain in Q31.
fn device_axis(biased: i32, sensitivity: u8) -> i32 {
    ((i64::from(biased.wrapping_mul(2)) * i64::from(analog_axis_gain(sensitivity)) * 2) >> 32)
        as i32
}

/// The slot-1 binding's scale for the mouse X and Y axes (`0x004C2DE0`):
/// `-400` at a Q31 gain of one half, so each axis row holds `-200` words per
/// device-scaled mickey of its running total.
const MOUSE_BINDING_SCALE: i32 = -400;

/// One mouse axis as retail keeps it. `FUN_004AC430` adds every DirectInput
/// sample's movement to a running total (`004FC628`, never reset) and calls
/// the device callback. While the craft's binding set is the active one the
/// callback scales the whole total (`FUN_004721F0`: device axis, then the
/// binding row) and stores the result in the controller's value record; in a
/// pause, the map or a menu it leaves the record alone. The reader takes the
/// change of that record since its previous call, as a 16-bit word. Scaling
/// the total, not each frame's movement, carries a fractional mickey from one
/// frame to the next, and movement made while the craft's set was inactive
/// arrives with the next sample after it. A controller's record and the
/// reader's last-seen value both start at zero (`FUN_00442ED0` zeroes the
/// controller, `FUN_00471540` its records), whatever the total is by then.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct MouseAxis {
    total: i32,
    value: i32,
    seen: i32,
}

impl MouseAxis {
    fn accumulate(&mut self, movement: i32) {
        self.total = self.total.wrapping_add(movement);
    }

    fn deliver(&mut self, sensitivity: u8) {
        self.value = device_axis(self.total, sensitivity).wrapping_mul(MOUSE_BINDING_SCALE) >> 1;
    }

    /// The record's change since the previous read, as a word.
    fn change(&mut self) -> i16 {
        let change = self.value.wrapping_sub(self.seen) as i16;
        self.seen = self.value;
        change
    }
}

/// The mouse as the craft reader (`FUN_004445E0`) sees it: feed it every
/// motion event as it arrives, in any game state, tell it when the craft's
/// binding set receives them, and read once per reader call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseReader {
    x: MouseAxis,
    y: MouseAxis,
}

impl MouseReader {
    /// One DirectInput sample's movement in mickeys (positive right and
    /// towards the player), added to the running totals whatever the game is
    /// doing (`FUN_004AC430`).
    pub fn accumulate(&mut self, dx_mickeys: i32, dy_mickeys: i32) {
        self.x.accumulate(dx_mickeys);
        self.y.accumulate(dy_mickeys);
    }

    /// The callback of the craft's binding set (`FUN_00472180`): scale the
    /// totals with the Sensitivity in force now into the controller's value
    /// records. Call it for samples that arrive while the craft's set is the
    /// active one, after their movement is accumulated.
    pub fn deliver(&mut self, sensitivity: u8) {
        self.x.deliver(sensitivity);
        self.y.deliver(sensitivity);
    }

    /// A sample arriving while the craft's set is active: `accumulate`, then
    /// `deliver`.
    pub fn sample(&mut self, dx_mickeys: i32, dy_mickeys: i32, sensitivity: u8) {
        self.accumulate(dx_mickeys, dy_mickeys);
        self.deliver(sensitivity);
    }

    /// A new local controller (`FUN_00442ED0`): its value records and the
    /// reader's last-seen values start at zero while the totals carry on.
    pub fn new_controller(&mut self) {
        for axis in [&mut self.x, &mut self.y] {
            axis.value = 0;
            axis.seen = 0;
        }
    }

    /// The turn and pitch terms for one reader call. The reader adds
    /// `previous - current` of X to the turn channel and `current - previous`
    /// of Y to the pitch channel, on 16-bit words, so very fast motion wraps
    /// instead of saturating. Pulling the mouse back elevates the Hover gun
    /// and lifts the VTOL nose; pushing it forward does the opposite.
    pub fn read(&mut self) -> (i16, i16) {
        (self.x.change().wrapping_neg(), self.y.change())
    }
}

/// The reader's single weapon step for the wheel motion since its last call.
///
/// The wheel consumer stores the negated wheel total, and the reader steps
/// once when it changed: forward (`0x004441D0`) when the value rose, backward
/// (`0x00444260`) when it fell. Rotating the wheel towards the player
/// (negative DirectInput `lZ`, negative SDL wheel `y`) therefore selects the
/// next weapon. Several notches in one frame still step only once.
pub fn wheel_weapon_step(wheel_away_from_player: i32) -> Option<WeaponCycleDirection> {
    match wheel_away_from_player.signum() {
        -1 => Some(WeaponCycleDirection::Forward),
        1 => Some(WeaponCycleDirection::Backward),
        _ => None,
    }
}

/// WinMM axis value at rest; the type-2 adapter bias (`0x004CA448` row 2)
/// subtracts it from every axis.
pub const JOYSTICK_AXIS_CENTRE: u16 = 0x8000;

/// One WinMM joystick sample: the six `JOYINFOEX` positions (X, Y, Z, R, U, V
/// in `0..=0xFFFF`) and the button mask, bit `n - 1` for button `n`. Retail
/// requests the POV hat but never forwards it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoystickSample {
    pub axes: [u16; 6],
    pub buttons: u32,
}

impl JoystickSample {
    pub const AT_REST: Self = Self {
        axes: [JOYSTICK_AXIS_CENTRE; 6],
        buttons: 0,
    };

    /// Whether 1-based button `number` is held.
    pub fn button(self, number: u32) -> bool {
        (1..=32).contains(&number) && self.buttons & (1 << (number - 1)) != 0
    }

    /// Button 1 shares the primary-fire descriptor with Enter.
    pub fn fire(self) -> bool {
        self.button(1)
    }

    /// Button 2 shares both Space descriptors (throttle and the positive-thrust
    /// gate).
    pub fn thrust(self) -> bool {
        self.button(2)
    }
}

/// SDL's signed axis as the WinMM position: `-32768..=32767` becomes
/// `0..=0xFFFF`, so left and forward stay low.
fn winmm_position(value: i16) -> u16 {
    (i32::from(value) + 0x8000) as u16
}

impl JoystickSample {
    /// A standard pad in the layout Windows' legacy joystick API gives an
    /// XInput pad: left stick on X/Y, both triggers sharing Z, the right
    /// stick's Y on R and X on U, and buttons A, B, X, Y, left and right
    /// shoulder, Back, Start, left stick and right stick as 1 to 10. Retail
    /// binds only X, Y and buttons 1 and 2, so a pad steers and aims with the
    /// left stick, fires with the south button and thrusts with the east one.
    pub fn from_pad(pad: PadSnapshot) -> Self {
        let triggers = (0x8000 + i32::from(pad.left_trigger) - i32::from(pad.right_trigger))
            .clamp(0, 0xFFFF) as u16;
        let buttons = pad
            .buttons
            .iter()
            .enumerate()
            .filter(|(_, held)| **held)
            .fold(0, |mask, (index, _)| mask | 1 << index);
        Self {
            axes: [
                winmm_position(pad.left_x),
                winmm_position(pad.left_y),
                triggers,
                winmm_position(pad.right_y),
                winmm_position(pad.right_x),
                JOYSTICK_AXIS_CENTRE,
            ],
            buttons,
        }
    }

    /// Any controller sample. Other joysticks keep their own axis and button
    /// order, which is how WinMM numbers them too.
    pub fn from_controller(sample: ControllerSample) -> Self {
        match sample {
            ControllerSample::Pad(pad) => Self::from_pad(pad),
            ControllerSample::Joystick { axes, buttons } => Self {
                axes: axes.map(winmm_position),
                buttons,
            },
        }
    }
}

/// Reader dead zone around the joystick consumers (`0x0044463F..0x00444663`).
pub fn joystick_dead_zone(value: i32) -> i32 {
    if value < -2000 {
        value + 2000
    } else if value < 2000 {
        0
    } else {
        value - 2000
    }
}

/// Joystick X after the adapter bias, the Sensitivity gain, the slot-2
/// binding (Q31 one eighth) and the reader dead zone. Full deflection gives
/// about +/-3632 turn words at the default Sensitivity 10, and nothing at 0.
pub fn joystick_turn_raw(sample: JoystickSample, sensitivity: u8) -> i32 {
    let x = device_axis(
        i32::from(sample.axes[0]) - i32::from(JOYSTICK_AXIS_CENTRE),
        sensitivity,
    );
    joystick_dead_zone(x >> 3)
}

/// Joystick Y, negated by its binding: pushing forward is positive, which
/// depresses the Hover gun and drops the VTOL nose.
pub fn joystick_pitch_raw(sample: JoystickSample, sensitivity: u8) -> i32 {
    let y = device_axis(
        i32::from(sample.axes[1]) - i32::from(JOYSTICK_AXIS_CENTRE),
        sensitivity,
    );
    joystick_dead_zone(-y >> 3)
}

/// Settings word `+0x08`. Relative adds the keyboard and joystick terms to
/// the channels; Absolute steers towards the bearing they form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoystickMode {
    Absolute,
    Relative,
}

impl JoystickMode {
    pub fn from_setting(value: u8) -> Self {
        if value == 1 {
            Self::Relative
        } else {
            Self::Absolute
        }
    }
}

/// Inputs `FUN_004445E0` passes to `FUN_00444B90` in Absolute mode: the
/// quantized keyboard terms plus the joystick terms, and settings `+0x28`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbsoluteSteeringRequest {
    pub pitch_sum: i32,
    pub turn_sum: i32,
    /// "Full" Absolute Mode; only flying styles consult it.
    pub full: bool,
}

/// Movement-style classes `FUN_00444B90` dispatches through `0x00444CDC`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteeringStyle {
    /// Styles 0 and 4, such as Hover.
    Ground,
    /// Styles 1 and 3, such as VTOL.
    Flying,
    /// Style 2 ignores the request.
    Special,
}

/// Channel words `FUN_00444B90` produces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AbsoluteSteering {
    /// Subtracted from the turn channel.
    pub turn_subtrahend: i16,
    /// The pitch channel after the call. Only the Full flying path writes
    /// it; otherwise the channel stays at the reader's zero.
    pub pitch: i16,
}

/// `FUN_00444B90`: steer towards the bearing of `(turn_sum, pitch_sum)`.
///
/// The bearing is `asin(pitch / magnitude)`, mirrored for leftward input.
/// It is a heading word, so zero faces world +X and `0x4000` world +Z: right
/// and ahead in the first world's opening view, whichever way the craft
/// faces now. The turn word is the heading error scaled by twice the
/// magnitude, so the craft swings onto the bearing and holds it.
///
/// Retail saturates the ratio as `(pitch ^ magnitude) | 0x7FFFFFFF`, which is
/// -1 rather than the most negative ratio when the input points straight
/// back. Such input therefore aims at bearing 0, or `-0x8000` with any
/// leftward component, instead of `-0x4000`.
///
/// With Full set, a flying craft whose bearing lies more than a quarter turn
/// off its heading turns more gently (not at all when the bearing is dead
/// astern) and negates the magnitude. Full flying also writes the pitch word:
/// nose down by the magnitude towards a bearing ahead, nose up for one
/// astern, relative to `body_pitch_raw`.
pub fn absolute_steering(
    request: AbsoluteSteeringRequest,
    heading_raw: i16,
    body_pitch_raw: i16,
    style: SteeringStyle,
) -> AbsoluteSteering {
    let pitch_sum = request.pitch_sum;
    let turn_sum = request.turn_sum;
    let squared = pitch_sum
        .wrapping_mul(pitch_sum)
        .wrapping_add(turn_sum.wrapping_mul(turn_sum));
    let mut magnitude = retail_integer_sqrt(squared) as i32;

    let ratio = if pitch_sum.wrapping_abs() >= magnitude {
        (pitch_sum ^ magnitude) | 0x7FFF_FFFF
    } else {
        ((i64::from(pitch_sum) << 31) / i64::from(magnitude)) as i32
    };
    let mut bearing = retail_arcsine_q31(ratio);
    if turn_sum < 0 {
        bearing = (-0x8000_i32).wrapping_sub(bearing);
    }
    let offset = (bearing as i16).wrapping_sub(heading_raw);

    let mut output = AbsoluteSteering::default();
    match style {
        SteeringStyle::Special => {}
        SteeringStyle::Ground => {
            output.turn_subtrahend =
                (i32::from(offset).wrapping_mul(magnitude.wrapping_mul(2)) >> 15) as i16;
        }
        SteeringStyle::Flying => {
            let behind = request.full && !(-0x4000..=0x4000).contains(&offset);
            let turn = if behind {
                let limit: i32 = if offset > 0 { 0x7FFF } else { -0x7FFF };
                let away = limit.wrapping_sub(i32::from(offset)) as i16;
                let turn = i32::from(away).wrapping_mul(magnitude.wrapping_mul(2)) >> 15;
                magnitude = magnitude.wrapping_neg();
                turn
            } else {
                i32::from(offset).wrapping_mul(magnitude.wrapping_mul(2)) >> 15
            } as i16;
            output.turn_subtrahend = turn;
            if request.full {
                let lean = 0x2000 - i32::from(turn).abs();
                let target = magnitude
                    .wrapping_mul(2)
                    .wrapping_sub(i32::from(body_pitch_raw));
                let pitch = (target.wrapping_mul(lean) >> 15) as i16;
                output.pitch = pitch.wrapping_add((i32::from(body_pitch_raw) / 4) as i16);
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One reader call after the given movement, from a fresh mouse.
    fn one_read(dx: i32, dy: i32, sensitivity: u8) -> (i16, i16) {
        let mut mouse = MouseReader::default();
        mouse.sample(dx, dy, sensitivity);
        mouse.read()
    }

    #[test]
    fn mouse_terms_follow_the_reader_signs_and_wrap_as_words() {
        // Sensitivity 10 (gain 0x57FFFFFF, about 1.375) floors each value.
        assert_eq!(one_read(1, 0, 10).0, 200);
        assert_eq!(one_read(-3, 0, 10).0, -1000);
        assert_eq!(one_read(0, 1, 10).1, -200);
        assert_eq!(one_read(0, -2, 10).1, 600);
        // Sensitivity 0 ("Off", gain 0x07FFFFFF) loses a single mickey.
        assert_eq!(one_read(1, 0, 0).0, 0);
        assert_eq!(one_read(-3, 0, 15).0, -1200);
        // 164 mickeys in one reader call exceed a signed word: retail wraps.
        assert_eq!(one_read(164, 0, 10).0, 45_000_i32 as i16);
    }

    #[test]
    fn mouse_scales_the_running_total_so_fractions_carry_between_frames() {
        // Sensitivity 10 turns 1, 2, 3 mickeys into 1, 2, 4: one mickey a
        // frame for three frames is 1 + 1 + 2 device mickeys in retail, where
        // scaling each frame's movement alone gives 1 + 1 + 1.
        let mut mouse = MouseReader::default();
        let mut turns = Vec::new();
        for _ in 0..3 {
            mouse.sample(1, 0, 10);
            turns.push(mouse.read().0);
        }
        assert_eq!(turns, [200, 200, 400]);
        assert_eq!(turns.iter().map(|t| i32::from(*t)).sum::<i32>(), 800);
        assert_eq!(one_read(1, 0, 10).0 * 3, 600);

        // Several samples inside one frame add up to the same read, and a
        // sample in a frame that does not read still counts in the next.
        let mut mouse = MouseReader::default();
        for _ in 0..3 {
            mouse.sample(1, 0, 10);
        }
        assert_eq!(mouse.read().0, 800);
        assert_eq!(mouse.read().0, 0);
    }

    // The sensitivity-10 figures below are the retail lab's: packets written
    // to `FUN_004AC430` in Level 1, the reader's turn word read back
    // (`.tmp` runs of 2026-12-06; the word for 1 mickey is 0x00C8).
    #[test]
    fn movement_made_while_the_craft_set_is_inactive_arrives_with_the_next_sample() {
        let mut mouse = MouseReader::default();
        mouse.sample(1, 0, 10);
        assert_eq!(mouse.read().0, 0x00C8);
        // A pause or the map: the total runs, the value record stays.
        mouse.accumulate(10, 0);
        assert_eq!(mouse.read(), (0, 0));
        // The first sample afterwards scales the whole total, 12: 16 device
        // mickeys against the 1 already read, 15 * 200 (lab 0x0BB8).
        mouse.sample(1, 0, 10);
        assert_eq!(mouse.read().0, 0x0BB8);
    }

    #[test]
    fn a_new_controller_starts_from_zero_whatever_the_total_is() {
        let mut mouse = MouseReader::default();
        // Movement before the controller exists, and a sample that was read.
        mouse.sample(100, 0, 10);
        mouse.read();
        mouse.new_controller();
        // Nothing is read until a sample arrives...
        assert_eq!(mouse.read(), (0, 0));
        mouse.accumulate(0, 0);
        assert_eq!(mouse.read(), (0, 0));
        // ...and the first one applies the whole scaled total, 101 mickeys
        // as 138 device mickeys (lab 0x6BD0), not the sample's own 1.
        mouse.sample(1, 0, 10);
        assert_eq!(mouse.read().0, 0x6BD0);
        // A controller made before any movement reads the sample itself.
        let mut fresh = MouseReader::default();
        fresh.new_controller();
        fresh.sample(5, 0, 10);
        assert_eq!(fresh.read().0, 0x04B0);
    }

    #[test]
    fn wheel_towards_the_player_selects_the_next_weapon_once() {
        assert_eq!(wheel_weapon_step(-3), Some(WeaponCycleDirection::Forward));
        assert_eq!(wheel_weapon_step(1), Some(WeaponCycleDirection::Backward));
        assert_eq!(wheel_weapon_step(0), None);
    }

    #[test]
    fn joystick_axes_pass_the_adapter_binding_and_dead_zone() {
        let at = |x: u16, y: u16| JoystickSample {
            axes: [x, y, 0x8000, 0x8000, 0x8000, 0x8000],
            buttons: 0,
        };
        assert_eq!(joystick_turn_raw(JoystickSample::AT_REST, 10), 0);
        assert_eq!(joystick_pitch_raw(JoystickSample::AT_REST, 10), 0);
        // Full right/left at Sensitivity 10: 5631 / -5632, less 2000.
        assert_eq!(joystick_turn_raw(at(0xFFFF, 0x8000), 10), 3631);
        assert_eq!(joystick_turn_raw(at(0, 0x8000), 10), -3632);
        // Forward (WinMM Y towards zero) is positive pitch.
        assert_eq!(joystick_pitch_raw(at(0x8000, 0), 10), 3632);
        assert_eq!(joystick_pitch_raw(at(0x8000, 0xFFFF), 10), -3632);
        // Sensitivity scales the stick: 7 is about the old unit gain, and
        // "Off" never leaves the dead zone.
        assert_eq!(joystick_turn_raw(at(0xFFFF, 0x8000), 15), 6191);
        assert_eq!(joystick_turn_raw(at(0, 0x8000), 7), -2096);
        assert_eq!(joystick_turn_raw(at(0xFFFF, 0x8000), 0), 0);
        assert_eq!(analog_axis_gain(10), 0x57FF_FFFF);
        assert_eq!(analog_axis_gain(15), 0x7FFF_FFFF);
        // Exactly +/-2000 after scaling lands inside the dead zone.
        assert_eq!(joystick_dead_zone(2000), 0);
        assert_eq!(joystick_dead_zone(-2000), 0);
        assert_eq!(joystick_dead_zone(-2001), -1);
        assert_eq!(joystick_dead_zone(2001), 1);
        // Arithmetic shifts floor negative values.
        assert_eq!((0x8000 - 0x8001_i32) >> 3, -1);
    }

    #[test]
    fn pads_report_the_windows_legacy_numbering() {
        let mut pad = PadSnapshot {
            left_x: i16::MAX,
            left_y: i16::MIN,
            left_trigger: i16::MAX,
            ..PadSnapshot::default()
        };
        pad.buttons[0] = true;
        pad.buttons[1] = true;
        let sample = JoystickSample::from_pad(pad);
        assert_eq!(sample.axes[0], 0xFFFF);
        // SDL's stick-up is WinMM's forward, which the binding makes positive.
        assert_eq!(sample.axes[1], 0);
        assert_eq!(joystick_pitch_raw(sample, 10), 3632);
        assert_eq!(sample.axes[2], 0xFFFF);
        assert!(sample.fire());
        assert!(sample.thrust());
        assert!(!sample.button(3));

        let idle = JoystickSample::from_pad(PadSnapshot::default());
        assert_eq!(idle, JoystickSample::AT_REST);
        assert_eq!(joystick_turn_raw(idle, 10), 0);

        let mut shoulders = PadSnapshot::default();
        shoulders.buttons[4] = true;
        shoulders.buttons[9] = true;
        let shoulders = JoystickSample::from_pad(shoulders);
        assert!(shoulders.button(5) && shoulders.button(10));
        assert!(!shoulders.fire() && !shoulders.thrust());
    }

    #[test]
    fn other_joysticks_keep_their_own_numbering() {
        let sample = JoystickSample::from_controller(ControllerSample::Joystick {
            axes: [i16::MIN, 0, 0, 0, 0, i16::MAX],
            buttons: 0b10,
        });
        assert_eq!(sample.axes, [0, 0x8000, 0x8000, 0x8000, 0x8000, 0xFFFF]);
        assert!(!sample.fire());
        assert!(sample.thrust());
        assert_eq!(joystick_turn_raw(sample, 10), -3632);
    }

    #[test]
    fn joystick_mode_follows_the_settings_word() {
        assert_eq!(JoystickMode::from_setting(1), JoystickMode::Relative);
        assert_eq!(JoystickMode::from_setting(0), JoystickMode::Absolute);
    }

    #[test]
    fn absolute_ground_steering_turns_towards_the_bearing() {
        let request = AbsoluteSteeringRequest {
            pitch_sum: 0,
            turn_sum: 2303,
            full: false,
        };
        // Facing forward (0x4000) with input to the right (bearing 0): the
        // offset is -0x4000, so the turn channel gains the magnitude.
        let steering = absolute_steering(request, 0x4000, 0, SteeringStyle::Ground);
        assert_eq!(steering.turn_subtrahend, -2303);
        assert_eq!(steering.pitch, 0);
        // Already facing the bearing: no turn.
        let aligned = absolute_steering(request, 0, 0, SteeringStyle::Ground);
        assert_eq!(aligned.turn_subtrahend, 0);
        // Leftward input mirrors the bearing to the other half-turn.
        let left = absolute_steering(
            AbsoluteSteeringRequest {
                turn_sum: -2303,
                ..request
            },
            -0x8000,
            0,
            SteeringStyle::Ground,
        );
        assert_eq!(left.turn_subtrahend, 0);
        // Style 2 ignores the request.
        assert_eq!(
            absolute_steering(request, 0x4000, 0, SteeringStyle::Special),
            AbsoluteSteering::default()
        );
    }

    #[test]
    fn absolute_straight_back_keeps_the_retail_saturation_quirk() {
        let back = AbsoluteSteeringRequest {
            pitch_sum: -2303,
            turn_sum: 0,
            full: false,
        };
        // The saturated ratio is -1, so the bearing is 0 rather than -0x4000:
        // a craft facing backwards turns towards +X.
        let facing_back = absolute_steering(back, -0x4000, 0, SteeringStyle::Ground);
        assert_eq!(facing_back.turn_subtrahend, 2303);
        assert_eq!(
            absolute_steering(back, 0, 0, SteeringStyle::Ground).turn_subtrahend,
            0
        );
        // A small leftward component mirrors that bearing to -0x8000.
        let back_left = AbsoluteSteeringRequest {
            turn_sum: -10,
            ..back
        };
        assert_eq!(
            absolute_steering(back_left, -0x8000, 0, SteeringStyle::Ground).turn_subtrahend,
            0
        );
        // Off the saturated band the ratio divides normally: about -0x4000.
        let mostly_back = AbsoluteSteeringRequest {
            turn_sum: 300,
            ..back
        };
        let aimed = absolute_steering(mostly_back, -0x4000, 0, SteeringStyle::Ground);
        assert!(aimed.turn_subtrahend.abs() < 400, "{aimed:?}");
    }

    #[test]
    fn absolute_flying_full_reverses_for_targets_behind() {
        // Pure forward input: bearing asin(saturated) = table[1023] = 15923.
        let request = AbsoluteSteeringRequest {
            pitch_sum: 2303,
            turn_sum: 0,
            full: true,
        };
        // Facing backward (-0x4000): the bearing is astern, so the turn eases
        // off towards dead astern and the negated magnitude lifts the nose.
        let behind = absolute_steering(request, -0x4000, 0, SteeringStyle::Flying);
        let offset = (15_923_i16).wrapping_sub(-0x4000);
        let away = (0x7FFF - i32::from(offset)) as i16;
        let turn = ((i32::from(away) * (2 * 2303)) >> 15) as i16;
        assert_eq!(behind.turn_subtrahend, turn);
        let lean = 0x2000 - i32::from(turn).abs();
        assert_eq!(behind.pitch, (((-2 * 2303) * lean) >> 15) as i16);
        // Half mode never takes the reverse branch and leaves pitch at zero.
        let half = absolute_steering(
            AbsoluteSteeringRequest {
                full: false,
                ..request
            },
            -0x4000,
            0,
            SteeringStyle::Flying,
        );
        assert_eq!(half.pitch, 0);
        assert_eq!(
            half.turn_subtrahend,
            ((i32::from(offset) * (2 * 2303)) >> 15) as i16
        );
    }

    #[test]
    fn absolute_flying_full_adds_a_quarter_of_body_pitch() {
        let request = AbsoluteSteeringRequest {
            pitch_sum: 0,
            turn_sum: 1000,
            full: true,
        };
        let steering = absolute_steering(request, 0, -7, SteeringStyle::Flying);
        assert_eq!(steering.turn_subtrahend, 0);
        // (2 * 1000 + 7) * 0x2000 >> 15, plus trunc(-7 / 4) = -1.
        assert_eq!(steering.pitch, (((2 * 1000 + 7) * 0x2000) >> 15) as i16 - 1);
    }
}
