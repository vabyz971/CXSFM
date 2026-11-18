//! Custom HUDs, minimalist GT style, laid out in `custom_hud.toml`.
//!
//! `$XDG_CONFIG_HOME/cxsfm/custom_hud.toml` (else `~/.config/cxsfm/`) holds
//! any number of `[[hud]]` blocks (see `model::DEFAULT_CONFIG`, written
//! on first enable when the file is missing). The tick re-reads it when
//! its fingerprint changes (~1 s), so edits show up in game without a
//! restart; a broken file keeps the last good layout on screen.
//!
//! Values: `mode = "live"` reads the `[sources]` field paths at the
//! config fps through `live` (raw field copies, bounded root-pointer
//! exception — see that module); `mode = "demo"` animates
//! `model::demo_values` (zero Unity traffic).
//!
//! PHASE 2: the "Explorer" tab finds where the game keeps those
//! values — class search (metadata only) + on-demand field dumps of a
//! live instance, following reference fields from a re-found root.
//! Read-only: nothing in the game is ever written.
//!
//! EDITOR: the "Editor" tab lays HUDs out on screen (select, drag,
//! magnetic snapping, align / distribute, primitive shapes, value
//! binding); Save writes only the touched keys back into the file,
//! comments kept (`edit` = pure side, `editor` = present side).
//!
//! Layout: `model` (config, values, explorer decoding, pure helpers +
//! tests), `bind` (explorer, tick side, on demand only), `ui`
//! (present-thread rendering + control window), `edit` / `editor`. Disabling only hides
//! the HUDs (nothing in the game was changed).

pub mod i18n;

mod bind;
mod edit;
mod editor;
mod live;
pub(crate) mod model;
mod ui;

/// Log tag.
pub(crate) const MOD_ID: &str = "custom_hud";

use cxsfm_api::{Mod, TileIcon};
use cxsfm_api::common::lock;
use cxsfm_ui::tool::ToolChrome;
use cxsfm_sys::unity::UnityCache;
use live::{LiveReader, LiveStatus};
use model::{ExploreReq, ExploreView, HudConfig, Mode, Values};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

/// Control-window tabs.
pub(crate) const TAB_HUD: usize = 0;
pub(crate) const TAB_EDIT: usize = 1;
pub(crate) const TAB_EXPLORE: usize = 2;

/// Reload probe cadence (ticks, ~1 s at 60 Hz).
const RELOAD_EVERY_TICKS: u64 = 60;

/// Control-window status (tick writes, render clones).
#[derive(Clone, Default)]
pub(crate) struct Status {
    pub(crate) path: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) warnings: Vec<String>,
}

/// Mod version (shown on the phone; bump with its features).
pub const VERSION: &str = "0.5.0";

pub struct HudMod {
    pub(crate) enabled: AtomicBool,
    pub(crate) tick: AtomicU64,
    /// Re-read the file on next tick (enable, Reload button).
    pub(crate) reload_now: AtomicBool,
    /// Fingerprint of the last file read (`u64::MAX` = never).
    pub(crate) last_fp: AtomicU64,
    /// Published layout (tick swaps, render clones the `Arc`).
    pub(crate) config: Mutex<Option<Arc<HudConfig>>>,
    pub(crate) status: Mutex<Status>,
    /// Control-window chrome (present thread only).
    pub(crate) tool: ToolChrome,
    /// Explorer: Unity cache (resolved on first Open), pending request
    /// (render → tick, one at a time), published view (tick → render).
    pub(crate) unity: Mutex<Option<UnityCache>>,
    pub(crate) explore_req: Mutex<Option<ExploreReq>>,
    pub(crate) explore: Mutex<ExploreView>,
    /// Present thread only: active tab (`TAB_*`), search box text,
    /// variable being added from the Explorer (name, field path).
    pub(crate) tab: usize,
    pub(crate) query: String,
    pub(crate) new_var: Option<(String, String)>,
    /// Layout editor (present thread only).
    pub(crate) editor: editor::Editor,
    /// Edits to write into the file (render stages, tick applies).
    pub(crate) save_req: Mutex<Option<Vec<edit::Edit>>>,
    /// Outcome of the last write, for the editor panel.
    pub(crate) save_status: Mutex<Option<String>>,
    /// Live values (tick reads at the config fps, render clones).
    pub(crate) live: Mutex<Values>,
    pub(crate) live_status: Mutex<LiveStatus>,
    /// Game's own HUD on screen (tick probes, render reads): 0 =
    /// unknown, 1 = shown, 2 = hidden.
    pub(crate) game_hud: AtomicU8,
    /// Tick-only reader state (bounded root-pointer exception).
    pub(crate) reader: Mutex<LiveReader>,
}

// SAFETY: shared state is atomics or mutex-guarded plain data; the
// Unity cache holds process-stable class/method pointers only.
unsafe impl Send for HudMod {}
unsafe impl Sync for HudMod {}

impl HudMod {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            tick: AtomicU64::new(0),
            reload_now: AtomicBool::new(false),
            last_fp: AtomicU64::new(u64::MAX),
            config: Mutex::new(None),
            status: Mutex::new(Status::default()),
            tool: ToolChrome::new(),
            unity: Mutex::new(None),
            explore_req: Mutex::new(None),
            explore: Mutex::new(ExploreView::default()),
            tab: TAB_HUD,
            query: String::new(),
            new_var: None,
            editor: editor::Editor::default(),
            save_req: Mutex::new(None),
            save_status: Mutex::new(None),
            live: Mutex::new(Values::default()),
            live_status: Mutex::new(LiveStatus::default()),
            game_hud: AtomicU8::new(0),
            reader: Mutex::new(LiveReader::default()),
        }
    }

    /// Tick thread: (re)load `custom_hud.toml` when forced or changed. Writes
    /// the example first when the file does not exist.
    fn reload(&self, force: bool) {
        let code = cxsfm_api::i18n::current().code();
        let Some(path) = cxsfm_api::config::hud_path() else {
            if force {
                cxsfm_api::log_line(&i18n::log_no_home(code).replace("{tag}", MOD_ID));
            }
            return;
        };
        let shown = path.display().to_string();
        if !path.exists() {
            match cxsfm_api::config::save_toml(&path, model::DEFAULT_CONFIG) {
                Ok(()) => cxsfm_api::log_line(
                    &i18n::log_example_written(code)
                        .replace("{tag}", MOD_ID)
                        .replace("{path}", &shown),
                ),
                Err(e) => {
                    lock(&self.status).error = Some(e.to_string());
                    return;
                }
            }
        }
        let fp = cxsfm_api::config::file_fingerprint(&path).unwrap_or(0);
        if !force && self.last_fp.load(Ordering::SeqCst) == fp {
            return;
        }
        self.last_fp.store(fp, Ordering::SeqCst);
        let parsed = cxsfm_api::config::load_toml(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| model::parse_config(&text));
        let mut st = lock(&self.status);
        st.path = Some(shown);
        match parsed {
            Ok((cfg, warnings)) => {
                cxsfm_api::log_line(
                    &i18n::log_loaded(code)
                        .replace("{tag}", MOD_ID)
                        .replace("{n}", &cfg.huds.len().to_string())
                        .replace("{w}", &warnings.len().to_string()),
                );
                st.error = None;
                st.warnings = warnings;
                drop(st);
                *lock(&self.config) = Some(Arc::new(cfg));
            }
            Err(e) => {
                cxsfm_api::log_line(&i18n::log_error(code).replace("{tag}", MOD_ID).replace("{e}", &e));
                st.error = Some(e);
            }
        }
    }
}

impl HudMod {
    /// Tick thread: write the editor's staged edits into the file
    /// (comments kept, `.bak` of the previous version), then reload.
    fn save_edits(&self) {
        let Some(edits) = lock(&self.save_req).take() else {
            return;
        };
        let code = cxsfm_api::i18n::current().code();
        let Some(path) = cxsfm_api::config::hud_path() else {
            return;
        };
        let result = cxsfm_api::config::load_toml(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| edit::apply_edits(&text, &edits))
            .and_then(|(text, skipped)| {
                cxsfm_api::config::save_toml(&path, &text).map_err(|e| e.to_string())?;
                Ok(skipped)
            });
        let msg = match result {
            Ok(skipped) if skipped.is_empty() => i18n::ed(code, "saved").replace("{n}", &edits.len().to_string()),
            Ok(skipped) => {
                for w in &skipped {
                    cxsfm_api::log_line(&format!("{MOD_ID}: editor: {w}"));
                }
                i18n::ed(code, "saved_skipped").replace("{w}", &skipped.len().to_string())
            }
            Err(e) => i18n::ed(code, "save_error").replace("{e}", &e),
        };
        cxsfm_api::log_line(&format!("{MOD_ID}: editor: {msg}"));
        *lock(&self.save_status) = Some(msg);
        self.reload(true);
    }

    /// Live sources at the config fps (tick thread). Demo mode, no
    /// sources or no visible HUD = zero Unity traffic.
    fn live_tick(&self, t: u64) {
        let Some(cfg) = lock(&self.config).clone() else {
            return;
        };
        if cfg.mode != Mode::Live || cfg.sources.is_empty() || !cfg.huds.iter().any(|h| h.enabled) {
            return;
        }
        let every = (60 / u64::from(cfg.fps.max(1))).max(1);
        if t % every != 0 {
            return;
        }
        let Some(api) = cxsfm_sys::il2cpp_api() else {
            return;
        };
        let Some(cache) = self.explore_unity(api) else {
            return;
        };
        // SAFETY: attached tick thread; the tick never runs mod updates
        // during teardown. Reader rules: see `live` module docs.
        let follow = cfg.huds.iter().any(|h| h.enabled && h.follow_game_hud);
        let (values, status, shown) = {
            let mut reader = lock(&self.reader);
            // SAFETY: as above; the probe only runs on roots `read_all`
            // just validated, read-only getters (live module docs).
            unsafe {
                let (values, status) = reader.read_all(api, &cache, &cfg.sources, t);
                let shown = if follow { reader.probe_shown(api, &cache, t) } else { None };
                (values, status, shown)
            }
        };
        self.game_hud.store(
            match shown {
                Some(true) => 1,
                Some(false) => 2,
                None => 0,
            },
            Ordering::Relaxed,
        );
        *lock(&self.live) = values;
        *lock(&self.live_status) = status;
    }
}

impl Default for HudMod {
    fn default() -> Self {
        Self::new()
    }
}

impl Mod for HudMod {
    fn name(&self) -> &'static str {
        "Custom HUD"
    }

    fn mod_id(&self) -> &'static str {
        MOD_ID
    }

    fn menu_label_key(&self) -> &'static str {
        "mod_custom_hud"
    }

    fn version(&self) -> &'static str {
        VERSION
    }

    fn menu_icon(&self) -> TileIcon {
        TileIcon::Gauge
    }

    fn describe_in(&self, lang_code: &str) -> &'static str {
        self::i18n::describe(lang_code)
    }

    /// Always "pinned": the HUDs must stay on screen with the menu
    /// closed (view-only — input capture follows the menu).
    fn is_pinned(&self) -> bool {
        true
    }

    fn on_update(&mut self, _delta_time: f32) {
        let t = self.tick.fetch_add(1, Ordering::SeqCst);
        let force = self.reload_now.swap(false, Ordering::SeqCst);
        if force || t % RELOAD_EVERY_TICKS == 0 {
            self.reload(force);
        }
        self.save_edits();
        // Explorer: on-demand only (no request = no Unity traffic).
        self.explore_tick();
        self.live_tick(t);
    }

    fn on_draw_ui(&mut self, ctx: &egui::Context) {
        self.draw(ctx);
    }

    fn on_enable(&mut self) {
        self.enabled.store(true, Ordering::SeqCst);
        self.reload_now.store(true, Ordering::SeqCst);
        cxsfm_api::log_line("hud: on");
    }

    fn on_disable(&mut self) {
        // Nothing in the game was touched: hiding is the full undo.
        // Drop the kept root instance with the values (re-found on
        // the next enable).
        self.enabled.store(false, Ordering::SeqCst);
        *lock(&self.reader) = LiveReader::default();
        *lock(&self.live) = Values::default();
        *lock(&self.live_status) = LiveStatus::default();
        self.game_hud.store(0, Ordering::Relaxed);
        cxsfm_api::log_line("hud: off");
    }
}

/// Register disarmed: boots quiet, user opts in from the menu tile.
pub fn register() {
    cxsfm_api::i18n::register_tile_label("mod_custom_hud", i18n::tile_label);
    cxsfm_api::register_mod(Box::new(HudMod::new()));
}
