//! The port's controls list, which H (or a pad's left stick click) shows and
//! hides in play, and the hint that names it when a game begins
//! (`extras.controls_hint`). The original has neither. Neither touches the
//! simulation: the list's presses never reach the game's input, the list only
//! reads, and nothing pauses.

use sdl2::keyboard::Keycode;
use v2k_game::entity::{PossessedControls, PossessedMovement};
use v2k_game::menu_text::{MenuFont, MenuFonts};
use v2k_game::pad_layout::{binding_sets, input, PadAction, PadContext};
use v2k_game::player::VehicleMode;
use v2k_render::{
    ControllerLayout, ControllerSample, PadButton, PadFamily, Renderer, UiAnchor, UiMapping,
    UiMappingRequest,
};

/// Whether a key press is the list's: H, unless Left Shift is down, when
/// Shift+H is the in-play set's cheat digit 6 (`0x004C25E0`) and goes to the
/// game instead.
pub(super) fn takes_key(key: Keycode, left_shift: bool) -> bool {
    key == Keycode::H && !left_shift
}

/// Whether a pad press is the list's: the left stick click, which no play
/// set of the console or Remastered layout binds. The PC original layout's
/// pad is retail's joystick, and gets none.
pub(super) fn takes_pad_button(button: PadButton, layout: ControllerLayout) -> bool {
    button == PadButton::LeftStick && layout != ControllerLayout::PcOriginal
}

use super::draw_menu_text;
use super::pad_notice::dark_box;

/// The start hint counts down from five, a second a step.
const HINT_MICROS: u64 = 5_000_000;

#[derive(Default)]
pub(super) struct ControlsOverlay {
    hint_enabled: bool,
    /// The start hint's time left; zero once it has gone.
    hint_micros: u64,
    open: bool,
}

impl ControlsOverlay {
    pub(super) fn new(hint_enabled: bool) -> Self {
        Self {
            hint_enabled,
            ..Self::default()
        }
    }

    /// A game begins: the hint shows, unless the list already does.
    pub(super) fn arm(&mut self) {
        if self.hint_enabled && !self.open {
            self.hint_micros = HINT_MICROS;
        }
    }

    /// The list shows or hides, and the hint goes. True when this is the
    /// first opening with the hint on: the player has found the list, so the
    /// hint retires for good.
    pub(super) fn toggle(&mut self) -> bool {
        self.open = !self.open;
        self.hint_micros = 0;
        let found = self.open && self.hint_enabled;
        self.hint_enabled &= !found;
        found
    }

    /// One frame of real time.
    pub(super) fn update(&mut self, elapsed_micros: u64) {
        self.hint_micros = self.hint_micros.saturating_sub(elapsed_micros);
    }

    fn hint(&self) -> Option<[String; 2]> {
        (self.hint_micros > 0).then(|| {
            [
                "H for controls".to_string(),
                format!("closing in {}", self.hint_micros.div_ceil(1_000_000)),
            ]
        })
    }

    /// Whether anything would draw; the caller skips building the list when
    /// not.
    pub(super) fn showing(&self) -> bool {
        self.open || self.hint_micros > 0
    }

    /// The list or the hint, at the right edge of the screen, centred
    /// top to bottom.
    pub(super) fn draw(
        &self,
        renderer: &mut dyn Renderer,
        fonts: Option<&MenuFonts>,
        situation: &Situation,
    ) {
        let Some(fonts) = fonts else { return };
        let rows = if self.open {
            let mut rows = vec![Row::Title("Controls")];
            rows.extend(lines(situation));
            rows.push(hide(situation.device));
            rows
        } else if let Some([first, second]) = self.hint() {
            vec![Row::Text(first), Row::Text(second)]
        } else {
            return;
        };
        draw_rows(renderer, fonts, &rows);
    }
}

/// What the player controls this frame, and with what.
pub(super) struct Situation {
    pub(super) device: Device,
    pub(super) controlled: Controlled,
    pub(super) network: bool,
    /// The craft has a Megablast to deploy.
    pub(super) special_weapon: bool,
    pub(super) targetter: bool,
    /// The controlled body's hold has two rows or more for E to turn.
    pub(super) turnable_hold: bool,
    /// A craft left behind when a possessed body vanished still waits at the
    /// controller's `+6C`: TAB goes back to it (`FUN_004442B0`).
    pub(super) old_craft: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Device {
    /// The keyboard and mouse.
    Keys,
    /// The PC's joystick path: a plain joystick, or a pad (its prints) under
    /// the PC original layout.
    Joystick(Option<PadFamily>),
    Pad(ControllerLayout, PadFamily),
}

impl Device {
    /// The device of the player's last press, as `keyboard_last` keeps it.
    pub(super) fn of(
        keyboard_last: bool,
        controller: Option<ControllerSample>,
        layout: ControllerLayout,
        family: PadFamily,
    ) -> Self {
        match controller {
            None => Self::Keys,
            _ if keyboard_last => Self::Keys,
            Some(ControllerSample::Joystick { .. }) => Self::Joystick(None),
            Some(ControllerSample::Pad(_)) if layout == ControllerLayout::PcOriginal => {
                Self::Joystick(Some(family))
            }
            Some(ControllerSample::Pad(_)) => Self::Pad(layout, family),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Controlled {
    Craft(VehicleMode),
    /// A possessed body.
    Body(PossessedControls),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    Title(&'static str),
    /// A line of its own: the hint, or the keyboard's heading.
    Text(String),
    Control(&'static str, String),
}

/// What a line of the list does, whatever its name in this situation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Thrust,
    Reverse,
    Steer,
    Pitch,
    Fire,
    Special,
    Weapons,
    BeamIn,
    Drop,
    TurnHold,
    Mode,
    Targetter,
    Map,
    Pause,
    Abort,
    Camera,
}

/// The controls that act in this situation, by name.
fn controls(situation: &Situation) -> Vec<(Control, &'static str)> {
    use Control::*;
    let mut list = Vec::new();
    match situation.controlled {
        Controlled::Craft(VehicleMode::Hover) => list.extend([
            (Thrust, "Thrust"),
            (Reverse, "Reverse"),
            (Steer, "Steer"),
            (Pitch, "Aim gun"),
            (Fire, "Fire"),
        ]),
        Controlled::Craft(VehicleMode::Vtol) => list.extend([
            (Thrust, "Climb"),
            (Reverse, "Descend"),
            (Steer, "Bank"),
            (Pitch, "Pitch"),
            (Fire, "Fire"),
        ]),
        Controlled::Body(body) => {
            match body.movement {
                PossessedMovement::Drives => list.extend([(Thrust, "Forward"), (Reverse, "Back")]),
                PossessedMovement::Flies => list.extend([(Thrust, "Climb"), (Reverse, "Descend")]),
                PossessedMovement::Neither => {}
            }
            if body.turns {
                list.push((Steer, "Turn"));
            }
            if body.movement == PossessedMovement::Flies {
                list.push((Pitch, "Pitch"));
            }
            if body.fires {
                list.push((Fire, "Fire"));
            }
        }
    }
    match situation.controlled {
        Controlled::Craft(_) => {
            if situation.special_weapon {
                list.push((Special, "Megablast"));
            }
            list.extend([(Weapons, "Weapon"), (BeamIn, "Beam in"), (Drop, "Beam out")]);
        }
        Controlled::Body(body) if body.carries => list.push((Drop, "Drop")),
        Controlled::Body(_) => {}
    }
    if situation.turnable_hold {
        list.push((TurnHold, "Next cargo"));
    }
    list.push((
        Mode,
        match situation.controlled {
            Controlled::Body(_) => "Release",
            Controlled::Craft(_) if situation.old_craft => "Old craft",
            Controlled::Craft(VehicleMode::Hover) => "VTOL mode",
            Controlled::Craft(VehicleMode::Vtol) => "Hover mode",
        },
    ));
    if situation.targetter {
        list.push((Targetter, "Targetter"));
    }
    // FUN_00456610: a network game has no map.
    if !situation.network {
        list.push((Map, "Map"));
    }
    // A network game's Escape opens its menu over the running world.
    list.push((Pause, if situation.network { "Menu" } else { "Pause" }));
    list.push((Abort, "Abort"));
    list.push((Camera, "Camera"));
    list
}

/// The list's lines for the device in use; a control the device does not
/// reach is left out, except that a joystick's player finds the keyboard's
/// below it.
fn lines(situation: &Situation) -> Vec<Row> {
    let controls = controls(situation);
    let named = |binding: fn(Control, &Situation) -> Option<String>| {
        controls
            .iter()
            .filter_map(|&(control, name)| {
                binding(control, situation).map(|text| Row::Control(name, text))
            })
            .collect::<Vec<_>>()
    };
    match situation.device {
        Device::Keys => named(keys),
        Device::Pad(..) => named(pad),
        Device::Joystick(_) => {
            let mut rows = named(joystick);
            let keyboard: Vec<_> = controls
                .iter()
                .filter(|&&(control, _)| joystick(control, situation).is_none())
                .filter_map(|&(control, name)| {
                    keys(control, situation).map(|text| Row::Control(name, text))
                })
                .collect();
            if !keyboard.is_empty() {
                rows.push(Row::Text("Keyboard".to_string()));
                rows.extend(keyboard);
            }
            rows
        }
    }
}

/// The PC's keyboard and mouse (the craft set `0x004C2B38`, the in-play set
/// `0x004C26D0`, the mouse table `0x004C2DE0`).
fn keys(control: Control, _: &Situation) -> Option<String> {
    use Control::*;
    Some(
        match control {
            Thrust => "Space, left mouse",
            Reverse => "Right Shift",
            Steer => "Left, Right, mouse",
            Pitch => "Up, Down, S, X, mouse",
            Fire => "Enter, A, /, right mouse",
            Special => "A + /",
            Weapons => "B, V, mouse wheel",
            BeamIn => "C",
            Drop => "D",
            TurnHold => "E",
            Mode => "Tab",
            Targetter => "T",
            Map => "M",
            Pause => "Esc, P",
            Abort => "Shift + Esc",
            Camera => return None,
        }
        .to_string(),
    )
}

/// The PC's joystick table (`0x004C2E90`): the stick steers and aims, button
/// 1 fires, button 2 thrusts; a pad's are its bottom and right face buttons.
fn joystick(control: Control, situation: &Situation) -> Option<String> {
    let Device::Joystick(family) = situation.device else {
        return None;
    };
    let [stick, fire, thrust] = match family {
        None => ["Stick", "Button 1", "Button 2"],
        Some(family) => [
            "Left stick",
            pad_name(input::CROSS, family),
            pad_name(input::CIRCLE, family),
        ],
    };
    match control {
        Control::Steer | Control::Pitch => Some(stick),
        Control::Fire => Some(fire),
        Control::Thrust => Some(thrust),
        _ => None,
    }
    .map(str::to_string)
}

/// The layout's play sets, as the pad's bindings evaluate them.
fn pad(control: Control, situation: &Situation) -> Option<String> {
    use Control::*;
    let Device::Pad(layout, family) = situation.device else {
        return None;
    };
    let actions: &[PadAction] = match control {
        Thrust => &[PadAction::Throttle],
        Reverse => &[PadAction::Reverse],
        Steer => &[PadAction::TurnLeft, PadAction::TurnRight],
        Pitch => &[PadAction::PitchUp, PadAction::PitchDown],
        Fire => &[PadAction::Fire],
        Special => &[PadAction::SpecialWeapon],
        Weapons => &[PadAction::PreviousWeapon, PadAction::NextWeapon],
        BeamIn => &[PadAction::Collect],
        Drop => &[PadAction::Drop],
        Mode => &[PadAction::ToggleMode],
        Map => &[PadAction::OpenMap],
        Pause => &[PadAction::Pause],
        // The pad's abort has no network route.
        Abort if situation.network => return None,
        Abort => &[PadAction::Abort],
        // FUN_0040ED10's parameters 3 and 4.
        Camera => return Some("Right stick".to_string()),
        TurnHold | Targetter => return None,
    };
    let directions = matches!(control, Steer | Pitch);
    let mut names: Vec<String> = Vec::new();
    for record in binding_sets(layout, PadContext::Play)
        .iter()
        .flat_map(|set| set.iter())
        .filter(|record| actions.contains(&record.action))
    {
        let name = record
            .down
            .iter()
            .map(|&input| match input {
                input::UP..=input::LEFT if directions => "D-pad",
                input => pad_name(input, family),
            })
            .collect::<Vec<_>>()
            .join(" + ");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return None;
    }
    // Both pad layouts give the reader the left stick.
    if directions {
        names.insert(0, "Left stick".to_string());
    }
    Some(names.join(", "))
}

/// The list's own row: the pad's left stick click when the pad is in use,
/// else H.
fn hide(device: Device) -> Row {
    let key = match device {
        Device::Pad(_, family) => pad_name(input::L3, family),
        Device::Keys | Device::Joystick(_) => "H",
    };
    Row::Control("Hide this list", key.to_string())
}

/// A pad input by the prints of the pad last pressed. A PlayStation pad's
/// Start and Select keep the console game's names.
fn pad_name(input: u8, family: PadFamily) -> &'static str {
    use input::*;
    let [xbox, playstation] = match input {
        SELECT => ["View", "Select"],
        L3 => ["LS", "L3"],
        R3 => ["RS", "R3"],
        START => ["Menu", "Start"],
        UP => ["D-pad Up"; 2],
        RIGHT => ["D-pad Right"; 2],
        DOWN => ["D-pad Down"; 2],
        LEFT => ["D-pad Left"; 2],
        L2 => ["LT", "L2"],
        R2 => ["RT", "R2"],
        L1 => ["LB", "L1"],
        R1 => ["RB", "R1"],
        TRIANGLE => ["Y", "Triangle"],
        CIRCLE => ["B", "Circle"],
        CROSS => ["A", "Cross"],
        SQUARE => ["X", "Square"],
        _ => ["Left stick"; 2],
    };
    match family {
        PadFamily::Xbox => xbox,
        PadFamily::PlayStation => playstation,
    }
}

/// The canvas width the text of `rows` takes, and its name column's. Titles
/// and names draw in the selected font, the rest in the normal one.
fn layout(fonts: &MenuFonts, rows: &[Row]) -> (f32, f32) {
    let font = &fonts.normal;
    let gap = font.line_step;
    let names = rows
        .iter()
        .filter_map(|row| match row {
            Row::Control(name, _) => Some(fonts.selected.measure(name)),
            _ => None,
        })
        .fold(0.0, f32::max);
    let width = rows
        .iter()
        .map(|row| match row {
            Row::Title(text) => fonts.selected.measure(text),
            Row::Text(text) => font.measure(text),
            Row::Control(_, binding) => names + gap + font.measure(binding),
        })
        .fold(0.0, f32::max);
    (width, names)
}

fn draw_rows(renderer: &mut dyn Renderer, fonts: &MenuFonts, rows: &[Row]) {
    let font: &MenuFont = &fonts.normal;
    let (width, names) = layout(fonts, rows);
    let pad = (font.line_step * 0.4).round();
    let step = font.line_step;
    let [box_width, box_height] = [width + 2.0 * pad, rows.len() as f32 * step + pad];
    let (viewport_width, viewport_height) = renderer.viewport_size();
    // The gameplay HUD's size; the canvas's right edge on the screen's.
    let scale = UiMapping::new(UiMappingRequest {
        viewport: [viewport_width, viewport_height],
        authored_canvas: [fonts.virtual_w as u32, fonts.virtual_h as u32],
        policy: renderer
            .ui_submission_policy()
            .for_gameplay_hud(UiAnchor::BottomRight),
    })
    .scale;
    let mapping = UiMapping {
        scale,
        offset_x: (viewport_width as f32 - fonts.virtual_w * scale).round() as i32,
        offset_y: ((viewport_height as f32 - fonts.virtual_h * scale) * 0.5).round() as i32,
    };
    let left = (fonts.virtual_w - pad - box_width).round();
    let top = ((fonts.virtual_h - box_height) * 0.5).round();
    dark_box(renderer, mapping, [left, top], [box_width, box_height]);
    let x = left + pad;
    for (index, row) in rows.iter().enumerate() {
        let baseline = top + (index + 1) as f32 * step;
        let mut text = |font: &MenuFont, text: &str, x: f32| {
            draw_menu_text(
                renderer,
                font,
                text,
                [x, baseline],
                false,
                usize::MAX,
                mapping,
            )
        };
        match row {
            Row::Title(title) => text(&fonts.selected, title, x),
            Row::Text(line) => text(font, line, x),
            Row::Control(name, binding) => {
                text(&fonts.selected, name, x);
                text(font, binding, x + names + step);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2k_game::session::GameSession;

    fn situation(device: Device, controlled: Controlled) -> Situation {
        Situation {
            device,
            controlled,
            network: false,
            special_weapon: false,
            targetter: false,
            turnable_hold: false,
            old_craft: false,
        }
    }

    fn shown(situation: &Situation) -> Vec<(&'static str, String)> {
        lines(situation)
            .into_iter()
            .map(|row| match row {
                Row::Control(name, binding) => (name, binding),
                Row::Text(text) => ("", text),
                Row::Title(title) => (title, String::new()),
            })
            .collect()
    }

    fn names(situation: &Situation) -> Vec<&'static str> {
        shown(situation).into_iter().map(|(name, _)| name).collect()
    }

    const HOVER: Controlled = Controlled::Craft(VehicleMode::Hover);
    const XBOX_REMASTERED: Device = Device::Pad(ControllerLayout::Remastered, PadFamily::Xbox);

    fn body(movement: PossessedMovement, turns: bool, fires: bool, carries: bool) -> Controlled {
        Controlled::Body(PossessedControls {
            turns,
            movement,
            fires,
            carries,
        })
    }

    #[test]
    fn the_craft_lists_its_keys_by_mode() {
        let hover = shown(&situation(Device::Keys, HOVER));
        assert_eq!(
            hover,
            [
                ("Thrust", "Space, left mouse"),
                ("Reverse", "Right Shift"),
                ("Steer", "Left, Right, mouse"),
                ("Aim gun", "Up, Down, S, X, mouse"),
                ("Fire", "Enter, A, /, right mouse"),
                ("Weapon", "B, V, mouse wheel"),
                ("Beam in", "C"),
                ("Beam out", "D"),
                ("VTOL mode", "Tab"),
                ("Map", "M"),
                ("Pause", "Esc, P"),
                ("Abort", "Shift + Esc"),
            ]
            .map(|(name, binding)| (name, binding.to_string()))
        );
        let vtol = names(&situation(
            Device::Keys,
            Controlled::Craft(VehicleMode::Vtol),
        ));
        assert_eq!(
            &vtol[..4],
            ["Climb", "Descend", "Bank", "Pitch"],
            "the same keys, by what they do in the air"
        );
        assert!(vtol.contains(&"Hover mode"));
        // A craft waiting after a vanished body: TAB goes back to it.
        let mut waiting = situation(Device::Keys, HOVER);
        waiting.old_craft = true;
        assert!(shown(&waiting).contains(&("Old craft", "Tab".to_string())));
        assert!(!names(&waiting).contains(&"VTOL mode"));
    }

    #[test]
    fn what_the_craft_has_and_a_network_game_change_the_list() {
        let mut armed = situation(Device::Keys, HOVER);
        armed.special_weapon = true;
        armed.targetter = true;
        armed.turnable_hold = true;
        let shown = shown(&armed);
        for (name, binding) in [
            ("Megablast", "A + /"),
            ("Targetter", "T"),
            ("Next cargo", "E"),
        ] {
            assert!(shown.contains(&(name, binding.to_string())), "{name}");
        }

        let mut network = situation(Device::Keys, HOVER);
        network.network = true;
        let names = names(&network);
        assert!(!names.contains(&"Map"));
        assert!(!names.contains(&"Pause"));
        assert!(names.contains(&"Menu"));
        // The keyboard's Shift+Escape aborts a network game too.
        assert!(names.contains(&"Abort"));
    }

    #[test]
    fn a_possessed_body_lists_only_what_reaches_it() {
        let driver = names(&situation(
            Device::Keys,
            body(PossessedMovement::Drives, true, false, false),
        ));
        assert_eq!(
            driver,
            ["Forward", "Back", "Turn", "Release", "Map", "Pause", "Abort"]
        );
        let flyer = names(&situation(
            Device::Keys,
            body(PossessedMovement::Flies, true, true, true),
        ));
        assert_eq!(
            &flyer[..7],
            ["Climb", "Descend", "Turn", "Pitch", "Fire", "Drop", "Release"]
        );
        // A swimmer swims itself; Type43 does not even turn.
        let swimmer = names(&situation(
            Device::Keys,
            body(PossessedMovement::Neither, false, false, false),
        ));
        assert_eq!(swimmer, ["Release", "Map", "Pause", "Abort"]);
    }

    #[test]
    fn a_pad_lists_its_layouts_buttons_by_its_prints() {
        let xbox = shown(&situation(XBOX_REMASTERED, HOVER));
        let binding = |shown: &[(&str, String)], name: &str| {
            shown
                .iter()
                .find(|(shown, _)| *shown == name)
                .map(|(_, binding)| binding.clone())
        };
        assert_eq!(binding(&xbox, "Thrust").as_deref(), Some("LT"));
        assert_eq!(binding(&xbox, "Fire").as_deref(), Some("RT"));
        assert_eq!(
            binding(&xbox, "Steer").as_deref(),
            Some("Left stick, D-pad")
        );
        assert_eq!(binding(&xbox, "Weapon").as_deref(), Some("LB, RB"));
        assert_eq!(binding(&xbox, "VTOL mode").as_deref(), Some("A"));
        assert_eq!(binding(&xbox, "Map").as_deref(), Some("View"));
        assert_eq!(binding(&xbox, "Camera").as_deref(), Some("Right stick"));
        // The Remastered layout has no abort, and no pad turns a hold.
        assert_eq!(binding(&xbox, "Abort"), None);

        let mut console = situation(
            Device::Pad(ControllerLayout::ConsoleOriginal, PadFamily::PlayStation),
            HOVER,
        );
        console.special_weapon = true;
        console.turnable_hold = true;
        let console = shown(&console);
        assert_eq!(binding(&console, "Thrust").as_deref(), Some("Square"));
        assert_eq!(
            binding(&console, "Megablast").as_deref(),
            Some("Cross + L1 + L2")
        );
        assert_eq!(
            binding(&console, "Abort").as_deref(),
            Some("Start + Select")
        );
        assert_eq!(binding(&console, "Next cargo"), None);

        let possessed = names(&situation(
            XBOX_REMASTERED,
            body(PossessedMovement::Drives, true, true, false),
        ));
        assert_eq!(
            possessed,
            ["Forward", "Back", "Turn", "Fire", "Release", "Map", "Pause", "Camera"]
        );
    }

    #[test]
    fn a_joystick_flies_and_the_keyboard_does_the_rest() {
        let plain = shown(&situation(Device::Joystick(None), HOVER));
        assert_eq!(
            plain[..5],
            [
                ("Thrust", "Button 2"),
                ("Steer", "Stick"),
                ("Aim gun", "Stick"),
                ("Fire", "Button 1"),
                ("", "Keyboard"),
            ]
            .map(|(name, binding)| (name, binding.to_string()))
        );
        assert!(plain.contains(&("Reverse", "Right Shift".to_string())));
        let pad = shown(&situation(Device::Joystick(Some(PadFamily::Xbox)), HOVER));
        assert_eq!(pad[0], ("Thrust", "B".to_string()));
        assert_eq!(pad[3], ("Fire", "A".to_string()));
    }

    #[test]
    fn the_device_is_the_last_one_pressed() {
        let pad = Some(ControllerSample::Pad(Default::default()));
        let stick = Some(ControllerSample::Joystick {
            axes: [0; 6],
            buttons: 0,
        });
        let of = |keyboard_last, controller, layout| {
            Device::of(keyboard_last, controller, layout, PadFamily::PlayStation)
        };
        assert_eq!(of(false, None, ControllerLayout::Remastered), Device::Keys);
        assert_eq!(of(true, pad, ControllerLayout::Remastered), Device::Keys);
        assert_eq!(
            of(false, pad, ControllerLayout::ConsoleOriginal),
            Device::Pad(ControllerLayout::ConsoleOriginal, PadFamily::PlayStation)
        );
        assert_eq!(
            of(false, pad, ControllerLayout::PcOriginal),
            Device::Joystick(Some(PadFamily::PlayStation))
        );
        assert_eq!(
            of(false, stick, ControllerLayout::Remastered),
            Device::Joystick(None)
        );
    }

    #[test]
    fn h_is_the_lists_unless_shift_makes_it_the_cheat_digit() {
        use std::collections::HashSet;
        use v2k_game::cheats::{newly_active_in_play_keys, InPlayCheatKey};
        // Each press goes to the list or to the game's held keys, as the
        // poll routes it, never both.
        let press = |order: &[Keycode]| {
            let (mut held, mut toggles, mut digits) = (HashSet::new(), 0, Vec::new());
            for &key in order {
                if takes_key(key, held.contains(&Keycode::LShift)) {
                    toggles += 1;
                    continue;
                }
                let before = held.clone();
                held.insert(key);
                digits.extend(newly_active_in_play_keys(&before, &held));
            }
            (toggles, digits)
        };
        assert_eq!(press(&[Keycode::H]), (1, vec![]));
        assert_eq!(
            press(&[Keycode::LShift, Keycode::H]),
            (0, vec![InPlayCheatKey::Digit(6)])
        );
        // The list took H, so a Shift after it types nothing.
        assert_eq!(press(&[Keycode::H, Keycode::LShift]), (1, vec![]));
        assert!(takes_key(Keycode::H, false) && !takes_key(Keycode::F1, false));
    }

    #[test]
    fn the_left_stick_click_opens_it_where_play_leaves_it_free() {
        for layout in [
            ControllerLayout::Remastered,
            ControllerLayout::ConsoleOriginal,
        ] {
            assert!(takes_pad_button(PadButton::LeftStick, layout));
            assert!(!takes_pad_button(PadButton::RightStick, layout));
            for set in binding_sets(layout, PadContext::Play) {
                for record in *set {
                    let mut inputs = record.down.iter().chain(record.up);
                    assert!(!inputs.any(|&input| input == input::L3), "{record:?}");
                }
            }
        }
        assert!(!takes_pad_button(
            PadButton::LeftStick,
            ControllerLayout::PcOriginal
        ));
        let hide = |device| match hide(device) {
            Row::Control("Hide this list", key) => key,
            row => panic!("{row:?}"),
        };
        assert_eq!(hide(Device::Keys), "H");
        assert_eq!(hide(Device::Joystick(Some(PadFamily::Xbox))), "H");
        assert_eq!(hide(XBOX_REMASTERED), "LS");
        assert_eq!(
            hide(Device::Pad(
                ControllerLayout::ConsoleOriginal,
                PadFamily::PlayStation
            )),
            "L3"
        );
    }

    #[test]
    fn the_first_opening_retires_the_hint() {
        let mut overlay = ControlsOverlay::new(true);
        overlay.arm();
        assert!(overlay.toggle(), "the first opening with the hint on");
        assert!(!overlay.toggle(), "closing");
        assert!(!overlay.toggle(), "a second opening");
        overlay.toggle();
        overlay.arm();
        assert!(!overlay.showing(), "later games show no hint");
        let mut off = ControlsOverlay::new(false);
        assert!(!off.toggle(), "already off: nothing to save");
    }

    #[test]
    fn the_hint_counts_down_five_seconds_and_h_ends_it() {
        let mut overlay = ControlsOverlay::new(true);
        assert_eq!(overlay.hint(), None);
        overlay.arm();
        let count = |overlay: &ControlsOverlay| overlay.hint().map(|[_, count]| count);
        assert_eq!(count(&overlay).as_deref(), Some("closing in 5"));
        overlay.update(999_999);
        assert_eq!(count(&overlay).as_deref(), Some("closing in 5"));
        overlay.update(1);
        assert_eq!(count(&overlay).as_deref(), Some("closing in 4"));
        overlay.update(3_000_000);
        assert_eq!(count(&overlay).as_deref(), Some("closing in 1"));
        assert_eq!(
            overlay.hint().map(|[first, _]| first).as_deref(),
            Some("H for controls")
        );
        overlay.update(999_999);
        assert!(overlay.showing());
        overlay.update(1);
        assert_eq!(overlay.hint(), None);
        assert!(!overlay.showing());

        // H opens the list and the hint goes; the next game finds it open.
        overlay.arm();
        overlay.toggle();
        assert!(overlay.open);
        assert_eq!(overlay.hint(), None);
        overlay.arm();
        assert_eq!(overlay.hint(), None);
        overlay.toggle();
        assert!(!overlay.showing());

        // Off in the launcher: no hint, H still works.
        let mut off = ControlsOverlay::new(false);
        off.arm();
        assert!(!off.showing());
        off.toggle();
        assert!(off.open);
    }

    /// Every line any situation shows, in the game's own font, and the
    /// widest list within the canvas.
    #[v2k_test_support::retail_test]
    fn every_line_is_written_in_the_menu_font_and_fits() {
        let session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail preload");
        let level = session.load_ovl_by_id(2, 1).expect("menu OVL");
        let fonts = MenuFonts::from_level(&level).unwrap();
        let movements = [
            PossessedMovement::Drives,
            PossessedMovement::Flies,
            PossessedMovement::Neither,
        ];
        let mut controlled = vec![HOVER, Controlled::Craft(VehicleMode::Vtol)];
        controlled.extend(movements.map(|movement| body(movement, true, true, true)));
        let mut devices = vec![Device::Keys, Device::Joystick(None)];
        for family in [PadFamily::Xbox, PadFamily::PlayStation] {
            devices.push(Device::Joystick(Some(family)));
            for layout in [
                ControllerLayout::ConsoleOriginal,
                ControllerLayout::Remastered,
            ] {
                devices.push(Device::Pad(layout, family));
            }
        }
        let mut widest = 0.0f32;
        let mut tallest = 0;
        for &device in &devices {
            for &controlled in &controlled {
                for (network, old_craft) in [(false, false), (true, false), (false, true)] {
                    let situation = Situation {
                        device,
                        controlled,
                        network,
                        special_weapon: true,
                        targetter: true,
                        turnable_hold: true,
                        old_craft,
                    };
                    let mut rows = vec![Row::Title("Controls")];
                    rows.extend(lines(&situation));
                    rows.push(hide(device));
                    for row in &rows {
                        let (Row::Title(text) | Row::Control(text, _)) = row else {
                            continue;
                        };
                        for c in text.chars() {
                            assert!(fonts.selected.has_glyph(c), "{c:?} in {text:?}");
                        }
                    }
                    for row in &rows {
                        let (Row::Text(text) | Row::Control(_, text)) = row else {
                            continue;
                        };
                        for c in text.chars() {
                            assert!(fonts.normal.has_glyph(c), "{c:?} in {text:?}");
                        }
                    }
                    widest = widest.max(layout(&fonts, &rows).0);
                    tallest = tallest.max(rows.len());
                }
            }
        }
        let pad = (fonts.normal.line_step * 0.4).round();
        eprintln!(
            "widest {widest} of {}, {tallest} rows of {} at {}",
            fonts.virtual_w, fonts.virtual_h, fonts.normal.line_step
        );
        assert!(widest + 3.0 * pad <= fonts.virtual_w * 0.6, "{widest}");
        assert!(
            tallest as f32 * fonts.normal.line_step + pad <= fonts.virtual_h,
            "{tallest}"
        );
        let mut overlay = ControlsOverlay::new(true);
        overlay.arm();
        for line in overlay.hint().unwrap() {
            for c in line.chars() {
                assert!(fonts.normal.has_glyph(c), "{c:?}");
            }
        }
    }
}
