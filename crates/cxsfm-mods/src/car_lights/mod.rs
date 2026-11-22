//! Car Lights mod (phone app): police-style headlight flashes on the
//! player car — pattern (double, triple, quad, strobe, pulse), speed and
//! delay sliders, start / stop.
//!
//! Driven through the game's own light controller (see `control`).
//! ONLINE EXCEPTION (user agreement 2026-11-21): the game replicates its
//! headlights state, so other players may see the flashes — the app
//! shows a warning that must be accepted (once per session) first.
//! Stop / disable put the headlights back as found.
//!
//! Layout: `control` (tick side), `ui` (phone app).

pub mod i18n;

mod control;
mod ui;

use cxsfm_api::common::lock;
use cxsfm_api::{Mod, TileIcon};
use cxsfm_sys::unity::UnityCache;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Mod version (shown on the phone; bump with its features).
pub const VERSION: &str = "0.3.0";
const NAME: &str = "Car Lights";

pub struct CarLightsMod {
    enabled: AtomicBool,
    unity: Mutex<Option<UnityCache>>,
    /// Pending request (render → tick, latest wins).
    action: Mutex<Option<control::Action>>,
    /// Outcome of the last request (tick → render).
    pub(crate) note: Mutex<String>,
    ctl: Mutex<control::Ctl>,
    /// A pattern runs (tick → render).
    pub(crate) flashing: AtomicBool,
    /// Online-risk warning accepted this session.
    pub(crate) ack: AtomicBool,
    /// Render-side settings.
    pub(crate) edit: ui::Edit,
    /// Pad focus of the rows.
    pub(crate) nav: cxsfm_ui::game::NavState,
}

// SAFETY: shared state is atomics or mutex-guarded plain data; the
// Unity cache holds process-stable class/method pointers only.
unsafe impl Send for CarLightsMod {}
unsafe impl Sync for CarLightsMod {}

impl CarLightsMod {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            unity: Mutex::new(None),
            action: Mutex::new(None),
            note: Mutex::new(String::new()),
            ctl: Mutex::new(control::Ctl::default()),
            flashing: AtomicBool::new(false),
            ack: AtomicBool::new(false),
            edit: ui::Edit::default(),
            nav: Default::default(),
        }
    }

    pub(crate) fn send(&self, a: control::Action) {
        *lock(&self.action) = Some(a);
    }

    /// Unity cache on demand (tick thread).
    fn cache(&self, api: &cxsfm_sys::il2cpp::Il2cppApi) -> Option<UnityCache> {
        let mut u = lock(&self.unity);
        if u.is_none() {
            // SAFETY: attached tick thread, null-checked chain.
            *u = unsafe { cxsfm_sys::il2cpp::domain_checked(api).and_then(|d| cxsfm_sys::unity::init(api, d)) };
        }
        *u
    }
}

impl Default for CarLightsMod {
    fn default() -> Self {
        Self::new()
    }
}

impl Mod for CarLightsMod {
    fn name(&self) -> &'static str {
        NAME
    }

    fn mod_id(&self) -> &'static str {
        "car_lights"
    }

    fn menu_label_key(&self) -> &'static str {
        "mod_car_lights"
    }

    fn version(&self) -> &'static str {
        VERSION
    }

    fn menu_icon(&self) -> TileIcon {
        TileIcon::Scout
    }

    fn describe_in(&self, lang_code: &str) -> &'static str {
        self::i18n::describe(lang_code)
    }

    fn on_update(&mut self, _delta_time: f32) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }
        let Some(api) = cxsfm_sys::il2cpp_api() else { return };
        let Some(cache) = self.cache(api) else { return };
        // Bind-then-use: the request is taken before the work.
        let pending = lock(&self.action).take();
        let mut ctl = lock(&self.ctl);
        if let Some(a) = pending {
            // SAFETY: attached tick thread, never during teardown.
            let note = unsafe { ctl.run(api, &cache, &a) };
            *lock(&self.note) = note;
        }
        // SAFETY: as above.
        unsafe { ctl.tick(api, &cache) };
        self.flashing.store(ctl.running(), Ordering::Relaxed);
    }

    fn app_tabs(&self) -> &'static [&'static str] {
        ui::TABS
    }

    fn on_draw_app(&mut self, ui: &mut egui::Ui, tab: usize) -> Option<String> {
        self.draw_app(ui, tab)
    }

    fn on_enable(&mut self) {
        self.enabled.store(true, Ordering::SeqCst);
        cxsfm_api::log_line("car_lights: armed (nothing touched until Start)");
    }

    fn on_disable(&mut self) {
        // Headlights back as found (on_disable runs on the tick thread).
        self.enabled.store(false, Ordering::SeqCst);
        *lock(&self.action) = None;
        if let Some(api) = cxsfm_sys::il2cpp_api()
            && let Some(cache) = self.cache(api)
        {
            // SAFETY: attached tick thread, never during teardown.
            unsafe { lock(&self.ctl).stop(api, &cache) };
        }
        self.flashing.store(false, Ordering::Relaxed);
        lock(&self.note).clear();
        cxsfm_ui::app::close_if(NAME);
        cxsfm_api::log_line("car_lights: off");
    }
}

/// Register disarmed: boots quiet, user opts in from the menu tile.
pub fn register() {
    cxsfm_api::i18n::register_tile_label("mod_car_lights", i18n::tile_label);
    cxsfm_api::register_mod(Box::new(CarLightsMod::new()));
}
