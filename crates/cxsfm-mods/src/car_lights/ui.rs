//! Car Lights phone app: one tab, the headlight flashes (pattern,
//! speed, delay, start / stop), behind the online-risk warning.

use super::CarLightsMod;
use super::control::{Action, PRESETS, pattern};
use cxsfm_api::common::lock;
use cxsfm_ui::app::PAD_OWNER;
use cxsfm_ui::game::{self, Nav};
use std::sync::atomic::Ordering;

/// Phone tabs (see `Mod::app_tabs`).
pub(crate) const TABS: &[&str] = &["Flash"];

/// Render-side settings.
pub(crate) struct Edit {
    pattern: usize,
    /// Flash speed multiplier (1 = the preset's own timing).
    speed: f32,
    /// Dark time after each burst (ms).
    delay: f32,
    /// Last timing sent to a running pattern.
    sent: Option<(usize, u32, u32)>,
}

impl Default for Edit {
    fn default() -> Self {
        Self { pattern: 1, speed: 1.0, delay: 400.0, sent: None }
    }
}

impl Edit {
    fn key(&self) -> (usize, u32, u32) {
        (self.pattern, (self.speed * 100.0).round() as u32, self.delay.round() as u32)
    }
}

const WARNING: &str = "Online: the flashes go through the game's own headlight function. \
The game sends its headlights state to the server, so other players may see them, \
and changing the game while online carries a risk with the anti-cheat. Use at your own risk; \
the headlights go back as they were when you stop.";

impl CarLightsMod {
    /// Body of the Flash tab; returns the focused row's help.
    pub(crate) fn draw_app(&mut self, ui: &mut egui::Ui, _tab: usize) -> Option<String> {
        let mut nav = Nav::begin(ui, &mut self.nav, PAD_OWNER);
        if !self.ack.load(Ordering::Relaxed) {
            game::section(ui, "Before you start");
            game::warning(ui, "ONLINE RISK — read before use");
            ui.add_space(6.0);
            game::help_text(ui, WARNING);
            ui.add_space(8.0);
            let out = game::button_row(ui, &mut nav, "cl_ack", "I understand", "", "A  ACCEPT", "Unlocks the flashes for this session.");
            let help = nav.help.clone();
            nav.finish();
            if out.accept {
                self.ack.store(true, Ordering::Relaxed);
            }
            return help;
        }
        let flashing = self.flashing.load(Ordering::Relaxed);
        let note = lock(&self.note).clone();
        game::section(ui, "Headlight flashes");
        if !note.is_empty() {
            game::dim(ui, &note);
        }
        game::choice_row(ui, &mut nav, "cl_pattern", "Pattern", &mut self.edit.pattern, PRESETS, "DOUBLE, TRIPLE, QUAD: bursts of 2 / 3 / 4 flashes, like a police light bar. STROBE: regular fast flashes. PULSE: slow on / off.");
        game::slider_row(ui, &mut nav, "cl_speed", "Speed", &mut self.edit.speed, (0.25, 4.0), 0.05, 2, "x", "Flash speed: 2.00x = flashes twice as short, 0.50x = twice as long.");
        game::slider_row(ui, &mut nav, "cl_delay", "Delay", &mut self.edit.delay, (0.0, 3000.0), 50.0, 0, " ms", "Dark time after each burst, before the next one.");
        let (label, hint) = if flashing { ("Stop", "A  STOP") } else { ("Start", "A  START") };
        let o = game::button_row(ui, &mut nav, "cl_flash", label, if flashing { "FLASHING" } else { "" }, hint, "Runs the pattern until Stop; the headlights go back as they were. Settings change live while it runs.");
        game::dim(ui, "Police light bars (skyliner34 roof) belong to the headlights group: they flash too.");
        let help = nav.help.clone();
        nav.finish();

        let key = self.edit.key();
        let steps = || pattern(self.edit.pattern, self.edit.speed, self.edit.delay.round() as u32);
        if o.accept {
            if flashing {
                self.send(Action::Stop);
                self.edit.sent = None;
            } else {
                self.send(Action::Flash(steps()));
                self.edit.sent = Some(key);
            }
        } else if flashing && self.edit.sent != Some(key) {
            // Live retime of the running pattern.
            self.send(Action::Flash(steps()));
            self.edit.sent = Some(key);
        }
        help
    }
}
