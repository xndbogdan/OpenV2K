//! Pad button names in the one prompt the PC draws that names keys, while the
//! player's last press was on a pad (`fixes.pad_prompts`).

use v2k_render::{ControllerLayout, GameEvent, PadFamily};

/// Global string 25, under the progress map. Another language's line stays.
const KEY_PROMPT: &str = "Press S to Save, Space to Continue";

pub(super) struct PadPrompts {
    enabled: bool,
    pad_last: bool,
    family: PadFamily,
}

impl PadPrompts {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            pad_last: false,
            family: PadFamily::Xbox,
        }
    }

    pub(super) fn update(&mut self, events: &[GameEvent]) {
        for event in events {
            match event {
                GameEvent::KeyDown(_) | GameEvent::MouseButtonDown(_) => self.pad_last = false,
                GameEvent::PadButton { pressed: true, .. } => self.pad_last = true,
                GameEvent::PadInUse { family } => self.family = *family,
                _ => {}
            }
        }
    }

    /// The last pad pressed: its button prints.
    pub(super) const fn family(&self) -> PadFamily {
        self.family
    }

    /// Put the pad's names into `text`. Both pad layouts save with the top
    /// face button and continue with the bottom one; under the PC original a
    /// pad does nothing there, so its text stays.
    pub(super) fn reword(&self, text: &mut String, layout: ControllerLayout) {
        if !self.enabled
            || !self.pad_last
            || layout == ControllerLayout::PcOriginal
            || text != KEY_PROMPT
        {
            return;
        }
        *text = match self.family {
            PadFamily::PlayStation => "Press Triangle to Save, Cross to Continue",
            PadFamily::Xbox => "Press Y to Save, A to Continue",
        }
        .to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2k_game::{menu_text::MenuFonts, session::GameSession};
    use v2k_render::PadButton;

    fn shown(prompts: &PadPrompts, layout: ControllerLayout) -> String {
        let mut text = KEY_PROMPT.to_string();
        prompts.reword(&mut text, layout);
        text
    }

    fn pressed_on(family: PadFamily) -> [GameEvent; 2] {
        [
            GameEvent::PadInUse { family },
            GameEvent::PadButton {
                button: PadButton::South,
                pressed: true,
            },
        ]
    }

    #[test]
    fn the_prompt_follows_the_last_press() {
        let mut prompts = PadPrompts::new(true);
        assert_eq!(shown(&prompts, ControllerLayout::Remastered), KEY_PROMPT);
        for layout in [
            ControllerLayout::Remastered,
            ControllerLayout::ConsoleOriginal,
        ] {
            prompts.update(&pressed_on(PadFamily::PlayStation));
            assert_eq!(
                shown(&prompts, layout),
                "Press Triangle to Save, Cross to Continue"
            );
            prompts.update(&pressed_on(PadFamily::Xbox));
            assert_eq!(shown(&prompts, layout), "Press Y to Save, A to Continue");
        }
        assert_eq!(shown(&prompts, ControllerLayout::PcOriginal), KEY_PROMPT);
        // A release is not a press; a key is.
        prompts.update(&[GameEvent::PadButton {
            button: PadButton::South,
            pressed: false,
        }]);
        assert_ne!(shown(&prompts, ControllerLayout::Remastered), KEY_PROMPT);
        prompts.update(&[GameEvent::KeyDown(sdl2::keyboard::Keycode::Space)]);
        assert_eq!(shown(&prompts, ControllerLayout::Remastered), KEY_PROMPT);

        let mut off = PadPrompts::new(false);
        off.update(&pressed_on(PadFamily::Xbox));
        assert_eq!(shown(&off, ControllerLayout::Remastered), KEY_PROMPT);
    }

    #[v2k_test_support::retail_test]
    fn the_retail_prompt_is_matched_and_the_pad_lines_fit() {
        let session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail preload");
        let level = session.load_ovl_by_id(2, 1).expect("menu OVL");
        let fonts = MenuFonts::from_level(&level).unwrap();
        assert_eq!(level.strings[25], KEY_PROMPT);
        for line in [
            "Press Triangle to Save, Cross to Continue",
            "Press Y to Save, A to Continue",
        ] {
            assert!(line.chars().all(|c| fonts.normal.has_glyph(c)));
            assert!(fonts.normal.measure(line) <= fonts.virtual_w, "{line}");
        }
    }
}
