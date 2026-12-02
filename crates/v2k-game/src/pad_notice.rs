//! The port's one-line message when a controller is plugged in or out
//! (`fixes.pad_notice`). The original says nothing.

use std::cell::Cell;

use v2k_game::menu_text::{MenuFont, MenuFonts};
use v2k_render::{GameEvent, RenderScene, Renderer, UiMapping, UiMappingRequest};

use super::draw_menu_text;

const SHOW_MICROS: u64 = 2_500_000;

#[derive(Default)]
pub(super) struct PadNotice {
    enabled: bool,
    /// The device's name and what it did.
    line: Option<(String, &'static str)>,
    left_micros: u64,
    /// The last frame drawn carries the line.
    on_screen: Cell<bool>,
}

impl PadNotice {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    /// One frame: age the line, then take this frame's plugging in and out.
    /// The newest line replaces the one showing.
    pub(super) fn update(&mut self, events: &[GameEvent], elapsed_micros: u64) {
        self.left_micros = self.left_micros.saturating_sub(elapsed_micros);
        if self.left_micros == 0 {
            self.line = None;
        }
        for event in events {
            let line = match event {
                GameEvent::PadConnected { name } => (name, "connected"),
                GameEvent::PadRemoved { name, .. } => (name, "disconnected"),
                _ => continue,
            };
            if self.enabled {
                self.line = Some((line.0.clone(), line.1));
                self.left_micros = SHOW_MICROS;
            }
        }
    }

    /// The line to show: with the device's name where the font can write it
    /// within `width` pixels.
    fn text(&self, font: &MenuFont, width: f32) -> Option<String> {
        let (name, did) = self.line.as_ref()?;
        let named = format!("{name} {did}");
        Some(
            if !name.is_empty()
                && named.chars().all(|c| font.has_glyph(c))
                && font.measure(&named) <= width
            {
                named
            } else {
                format!("Controller {did}")
            },
        )
    }

    /// A pause freezes the picture last shown; with the line on it, the world
    /// has to be drawn again.
    pub(super) fn on_screen(&self) -> bool {
        self.on_screen.get()
    }

    /// Top centre of the authored canvas, over a dark box.
    pub(super) fn draw(&self, renderer: &mut dyn Renderer, fonts: Option<&MenuFonts>) {
        self.on_screen.set(false);
        let Some(fonts) = fonts else { return };
        let font = &fonts.normal;
        let Some(text) = self.text(font, fonts.virtual_w * 0.9) else {
            return;
        };
        let (width, height) = renderer.viewport_size();
        let mapping = UiMapping::new(UiMappingRequest {
            viewport: [width, height],
            authored_canvas: [fonts.virtual_w as u32, fonts.virtual_h as u32],
            policy: renderer.ui_submission_policy(),
        });
        let baseline = (fonts.virtual_h * 0.08).round();
        let pad = (font.line_step * 0.4).round();
        let box_width = font.measure(&text) + 2.0 * pad;
        let left = ((fonts.virtual_w - box_width) * 0.5).round();
        let w = (box_width * mapping.scale).round().max(1.0) as u32;
        let h = ((font.line_step + pad) * mapping.scale).round().max(1.0) as u32;
        let dark = [0, 0, 0, 160].repeat(w as usize * h as usize);
        self.on_screen.set(true);
        renderer.begin_scene(RenderScene::Menu);
        renderer.set_sprite_clip(None);
        renderer.draw_sprite(
            &dark,
            w,
            h,
            mapping.offset_x + (left * mapping.scale) as i32,
            mapping.offset_y + ((baseline - font.line_step) * mapping.scale) as i32,
        );
        draw_menu_text(
            renderer,
            font,
            &text,
            [fonts.virtual_w * 0.5, baseline],
            true,
            usize::MAX,
            mapping,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2k_game::session::GameSession;

    fn plugged(name: &str) -> [GameEvent; 1] {
        [GameEvent::PadConnected { name: name.into() }]
    }

    #[test]
    fn a_notice_lasts_two_and_a_half_seconds_and_the_newest_replaces_it() {
        let mut notice = PadNotice::new(true);
        notice.update(&plugged("One"), 20_000);
        notice.update(&[], SHOW_MICROS - 1);
        assert_eq!(notice.line, Some(("One".into(), "connected")));
        notice.update(
            &[GameEvent::PadRemoved {
                name: "Two".into(),
                was_active: false,
            }],
            1,
        );
        assert_eq!(notice.line, Some(("Two".into(), "disconnected")));
        notice.update(&[], SHOW_MICROS);
        assert_eq!(notice.line, None);

        let mut off = PadNotice::new(false);
        off.update(&plugged("One"), 20_000);
        assert_eq!(off.line, None);
    }

    #[v2k_test_support::retail_test]
    fn the_line_names_the_device_only_where_the_font_can_write_it() {
        let session = GameSession::init(&v2k_test_support::retail_dir()).expect("retail preload");
        let level = session.load_ovl_by_id(2, 1).expect("menu OVL");
        let fonts = MenuFonts::from_level(&level).unwrap();
        let font = &fonts.normal;
        let width = fonts.virtual_w * 0.9;
        for c in "Controller disconnected".chars() {
            assert!(font.has_glyph(c), "{c:?}");
        }
        let text = |name: &str| {
            let mut notice = PadNotice::new(true);
            notice.update(&plugged(name), 0);
            notice.text(font, width).unwrap()
        };
        assert_eq!(text("Xbox 360 Controller"), "Xbox 360 Controller connected");
        // A name the font cannot write, one too long for the screen, none.
        for name in ["\u{30b3}", &"Wireless ".repeat(20), ""] {
            assert_eq!(text(name), "Controller connected", "{name:?}");
        }
    }
}
