# CarX Street Framework Mod (CXSFM)

> Open-source modding framework for CarX Street - Built with Rust (Edition 2024)

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Rust Edition](https://img.shields.io/badge/Rust-2024-orange.svg)](https://doc.rust-lang.org/edition-guide/editions/2024.html)
[![egui](https://img.shields.io/badge/egui-0.36-FF0000)](https://github.com/emilk/egui)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue)](https://github.com/CXSFM/cxsfm)
[![Version](https://img.shields.io/badge/version-0.7.0-informational)](Cargo.toml)

## What is CXSFM?

CXSFM is a **framework for creating in-game mods** for CarX Street. It provides:

- 🎨 **Cosmetic UI Overlays** - Inject egui-based interfaces into the game
- 📷 **Camera Manipulation** - Modify camera perspective (FPV, drone, etc.)
- 🛡️ **Visual-only by design** - Reads game state for display; never
  touches gameplay, economy, physics or the network
- 🔌 **Modular Architecture** - Easy-to-implement trait-based mod system
- 🚀 **Cross-Platform layout** - Builds as `.dll` / `.so` / `.dylib`;
  only **Linux is proven in-game** (Windows/macOS paths below are
  unvalidated scaffolds — see Injection Guide).

![CXSFM overlay in CarX Street: egui windows, software cursor, and the
HUD version tag applied to the game's own nickname label](docs/overlay-proof.png)

## Status (proven in-game, Linux)

- ✅ Implicit Vulkan layer negotiated, `vkQueuePresentKHR` routed
- ✅ egui 0.36 overlay rendered into swapchain images (draggable windows,
  checkboxes, software cursor, full text)
- ✅ X11 input capture (grab + event pump) + SDL — the UI is clickable
  (Unity `Input` path dropped: it segfaulted at teardown)
- ✅ IL2CPP bridge: camera FOV, UI text read/write, scene inspection,
  field reflection (class search, field dumps, raw field reads)
- ✅ Phone-style menu (the in-game phone look): rounded colored tiles
  per mod, per-mod version + description on hover, close button on
  active mods, Settings / About / Quit tiles; game fonts (Bebas Neue +
  Rajdhani, SIL OFL)
- ✅ Gamepad navigation ("mod mode", **L3 + R3**) — own thread, so a slow
  mod update never delays the menu
- ✅ Bundled mods (version shown on the phone):

| Mod | Version | What it does |
|---|---|---|
| Scene Inspector | 1.0.0 | read-only scene tree |
| Game Log | 1.0.0 | `Player.log` viewer |
| [Speedometer](crates/cxsfm-mods/src/speedometer/README.md) | 0.5.4 | HUD restyle; edits kept on disable, Restore button, saves auto-applied at launch |
| [Minimap](crates/cxsfm-mods/src/map/README.md) | 0.2.0 | same pattern for the minimap |
| [Custom HUD](crates/cxsfm-mods/src/custom_hud/README.md) | 0.5.0 | HUDs from a hot-reloaded `custom_hud.toml`: bars, arcs, needles, dial ticks, text/labels, shapes (rect, ellipse, line); live game values through field paths found with its Explorer tab (~16 min of driving validated); on-screen **Editor** (move, magnetic snap, align/distribute, justify, bind variables, named widgets + search — Save keeps the file's comments); hides itself with the game HUD (phone, cinematics, garage, dealership) + `show_if` / `hide_if` conditions |
| Engine Sound | 0.3.0 | pitch / volume of the FMOD engine events (cosmetic audio), phone app (Engine / Events / Parameters) |
| FPV Drone | 0.7.0 | free quadcopter camera on the pad: rigid-body flight (per-motor lag, flight-controller loop, airmode, rotor drag, inflow, vortex ring/prop wash, ground effect, battery sag) with 3 airframes (3" whoop, 5", 7"), collisions, rebindable controls; sound rebuilt per motor (blade-pass tone + motor whine) + prop noise + airflow; phone app (Status, Flight, World, Cam & sound, Controls) driven by `fpv_drone.toml` |
| Car Lights | 0.3.0 | phone app: police-style headlight flashes (double, triple, quad, strobe, pulse) with speed and delay sliders, through the game's own headlight function; headlights back as found on stop. **Online: the game replicates its headlights, other players may see the flashes** (warning to accept first) |

- ✅ Stability: stale-handle re-resolve, `object_alive` readability
  guard, no crash on scene change (garage ↔ race); the overlay can no
  longer freeze the game's present (a dead fence pauses the overlay
  instead) and no longer replays stale draw ranges over new vertices
  after a page change
- ⚠️ Quit: CarX's own exit is fragile (vanilla SIGSEGVs in its exit
  handlers). CXSFM detaches its threads from IL2CPP before the runtime
  shuts down; if a quit still hangs, run `tools/cxsfm-hang-dump.sh`
  before killing the game
- ⏸️ FPV Camera mod (parked until per-frame application is possible)
- 🔑 Single hotkey: **F8** = UI visibility + input capture (mods
  persist independently, toggled from the manager window)

See [docs/field-notes.md](docs/field-notes.md) for the full verified
findings log (input paths, layer bring-up, incidents and fixes).

## Using CXSFM

- **F8** opens/closes the menu (the phone) and captures input while it
  is open. Mods are tiles: enabling a tile arms the mod (all mods boot
  disarmed); the **×** on an active tile turns it off; **Quit** closes
  the menu (mods keep running). Windows can be pinned to stay visible
  with the menu closed.
- **Phone apps** (FPV Drone, Engine Sound): their tile opens the mod
  inside the phone: tabs under the app title (click, or LB/RB), game
  rows below, the focused row's help in the bottom strip. **BACK** (in
  the title bar, or B on the pad) returns to the tiles with the mod
  still on; the **power** button next to it turns it off.
- **Gamepad**: **L3 + R3** enters/leaves mod mode (opens the menu);
  D-pad / left stick move, A select, B back, X reset/open window,
  Y alternate action, LB/RB tabs. The game still reads the pad too —
  use it from a menu or photo mode.
- **Settings → auto-load**: speedometer/map saves are re-applied a few
  seconds after arriving in game, even with their tiles closed.
- Files (outside the game install dir, hand-editable):

| File | Content |
|---|---|
| `~/.config/cxsfm/settings.toml` | framework settings (auto-load) |
| `~/.config/cxsfm/saves.toml` | speedometer/map saved edits, by object path (`[speedometer."path"]`, `.bak` kept on save) |
| `~/.config/cxsfm/fpv_drone.toml` | which FPV Drone parameters the simple view shows, with limits |
| `~/.config/cxsfm/custom_hud.toml` | Custom HUD layouts (hot-reloaded) — see [its README](crates/cxsfm-mods/src/custom_hud/README.md) |
| `~/.cache/cxsfm/cxsfm.log` | framework log (next to the staged layer; `CXSF_LOG` overrides) |

- Diagnostics: the log starts with `diag: cxsfm base=…` / `il2cpp
  base=…` (to attribute raw `Player.log` crash frames to a module);
  `tools/cxsfm-hang-dump.sh` snapshots every thread of a frozen game.

## Why CXSFM Respects CarX Street's CGU

We strictly adhere to CarX Street's Terms of Service by focusing **exclusively** on:

| Allowed (Cosmetic/UI) | Forbidden (Gameplay) |
|----------------------|---------------------|
| ✅ Camera manipulation | ❌ Money modification |
| ✅ HUD overlay | ❌ Speed modification |
| ✅ Visual effects | ❌ Inventory manipulation |
| ✅ FPV camera mod | ❌ Physics modification |
| ✅ UI elements | ❌ Game data alteration |

**No modifications are made to:**
- Player currency or economy
- Vehicle performance stats
- Game progression or unlocks
- Physics simulation
- Network protocol (anti-cheat evasion)

## Quick Start

### Prerequisites

- Nix with flakes enabled (`nix develop` provides the Rust 1.98
  toolchain — no system Rust/CMake/C++ needed, everything is pure Rust)
- Or plain Rust >= 1.95 (MSRV of egui 0.36) with network access for crates

### Building

```bash
# Nix (recommended, pinned toolchain)
nix develop --command cargo build --release

# Then stage the Vulkan layer (after every rebuild)
./tools/cxsfm-setup.sh

# Plain cargo
cargo build --release
```

Cross-compiling uses the standard target triples
(`--target x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`,
`x86_64-apple-darwin`).

### Output Files

After building, you'll find:
- `target/x86_64-pc-windows-msvc/release/cxsfm.dll` (Windows)
- `target/x86_64-unknown-linux-gnu/release/libcxsfm.so` (Linux)
- `target/x86_64-apple-darwin/release/libcxsfm.dylib` (macOS)

## Injection Guide

> Proven path: **Linux implicit Vulkan layer**. The Windows/macOS
> routes below are documented intent, **never validated in-game**
> (Windows target std isn't even installed in this dev env; DXGI is a
> scaffold, Metal is a stub).

### Windows (DLL Injection — unvalidated)

1. Use a DLL injector tool (e.g., Process Hacker, or manual `CreateRemoteThread`)
2. Target: CarXStreet.exe
3. Path: `cxsfm.dll`
4. The framework auto-initializes via `#[ctor]`

### Linux — implicit Vulkan layer (recommended)

The loader-sanctioned path (same mechanism as the Steam overlay): no
patching, no scanning, no ptrace. The loader discovers the framework via
a manifest and routes present calls through it.

```bash
# 1. Stage once (and after every rebuild)
./tools/cxsfm-setup.sh

# 2. Steam launch options (set once, kept by Steam)
VK_ADD_LAYER_PATH="$HOME/.cache/cxsfm" VK_INSTANCE_LAYERS=VK_LAYER_CXSFM_overlay %command%
```

Launch normally afterwards: the game loads the framework itself at
startup. Check `~/.cache/cxsfm/cxsfm.log` for
`render/layer: negotiated with Vulkan loader`.

### Linux — ptrace injection (fallback)

Injecting into the **running** game also works and needs no Steam
configuration: the engine is fully initialized, no loader-order races,
no env inheritance by helper processes.

```bash
# 1. Build the injector (resolves the target's own symbols via its
#    link_map, so injector and game may use different libcs)
make -C tools

# 2. Verify it on itself (no game needed)
./tools/cxsym-inject --self-test   # expect 3x MATCH

# 3a. Automatic: watchdog waits for the main menu in Player.log,
#     then injects (default 15 s later — click TO CITY meanwhile)
./tools/cxsfm-watchdog.sh

# 3b. Manual: game running, then (sudo needed unless
#     kernel.yama.ptrace_scope=0). NOTE: copy the .so under ~/.cache —
#     the game's container has a private /tmp, so a /tmp copy fails
#     dlopen with "No such file or directory".
PID=$(pgrep -n -f 'CarX_Street\.x86_64')
mkdir -p ~/.cache/cxsfm
cp target/release/libcxsfm.so ~/.cache/cxsfm/cxsfm-$$.so
sudo ./tools/cxsym-inject "$PID" ~/.cache/cxsfm/cxsfm-$$.so
```

Keep `tools/` **outside** the game install dir (anti-cheat scans it).
Check the log for the init sequence: `CXSF_LOG` if set, else
`cxsfm.log` next to the loaded `.so` (`~/.cache/cxsfm/` here), else
`/tmp/cxsfm.log`.

### Linux — LD_PRELOAD (alternative)

1. Set `LD_PRELOAD` to the shared library:
   ```bash
   LD_PRELOAD=./libcxsfm.so ./CarXStreet
   ```
   Or via Steam launch options:
   ```
   env LD_PRELOAD="/abs/path/libcxsfm.so" CXSF_LOG="$HOME/cxsfm.log" %command%
   ```

### macOS (dynamic loading — unvalidated, Metal stub)

1. Use `DYLD_INSERT_LIBRARIES`:
   ```bash
   DYLD_INSERT_LIBRARIES=./libcxsfm.dylib ./CarXStreet
   ```

## Framework API

Mods are compiled into the framework: one folder under
`crates/cxsfm-mods/src/`, registered in `register_all()` of
`crates/cxsfm-mods/src/lib.rs`. The full walkthrough (folder layout,
i18n, Unity rules) is in [docs/plugin-guide.md](docs/plugin-guide.md).

### Creating a Mod

Implement the `Mod` trait (only `name` and `on_update` are required):

```rust
use cxsfm_api::{Mod, TileIcon};
use cxsfm_ui::{kit, tool::ToolChrome};

#[derive(Default)]
struct MyMod {
    tool: ToolChrome, // window chrome: pin, opacity, header, position
}

impl Mod for MyMod {
    fn name(&self) -> &'static str { "My Mod" }          // unique
    fn menu_label_key(&self) -> &'static str { "mod_my" } // menu tile key
    fn menu_icon(&self) -> TileIcon { TileIcon::Tag }

    // Tick thread, ~60 Hz, while enabled. Unity calls allowed here.
    fn on_update(&mut self, _dt: f32) {}
    // Tick thread, while DISABLED (opt-in background work; default no-op).
    fn on_background_update(&mut self, _dt: f32) {}
    // Present thread: egui only, never Unity.
    fn on_draw_ui(&mut self, ctx: &egui::Context) {
        self.tool.show(ctx, "My Mod", egui::vec2(400.0, 300.0), |ui, _controls| {
            kit::card(ui, "Hello", |ui| kit::kv(ui, "from", "CXSFM"));
        });
    }
    // Transitions run on the tick thread, never on the UI thread.
    fn on_enable(&mut self) {}
    fn on_disable(&mut self) {}  // restore what you changed
    // Keep drawing with the menu closed (view-only).
    fn is_pinned(&self) -> bool { self.tool.pin }
    // Version shown on the phone (defaults to the framework version).
    fn version(&self) -> &'static str { "0.1.0" }
}
```

Every hook runs under `catch_unwind`: a panicking mod is quarantined,
the menu and the other mods keep running.

Draw windows with the shared helpers so every mod looks the same and
one edit restyles them all: `ToolChrome::show` for the window itself,
`ui::kit` inside it (`card`, `field`, `kv`, `xyz`, `percent`, `search`,
`tabs`, `tree_group` / `tree_item`, `two_panes`, `hint` / `note` /
`warn` / `error`). The speedometer and the minimap share a whole
editor window (`mods/speedometer/editor.rs`).

New-generation mods are **phone apps**: `Mod::app_tabs` lists the
tabs shown under the app title and `Mod::on_draw_app(ui, tab)` draws
one tab's body inside the phone with the `cxsfm_ui::game` rows
(`Nav::begin(ui, …, cxsfm_ui::app::PAD_OWNER)`), returning the focused
row's help for the bottom strip. The tile then opens the app instead of
toggling (see `fpv_drone` and `engine_audio`); `on_draw_ui` stays for
windows drawn over the game (e.g. pinned telemetry).

### Registering a Mod

```rust
// crates/cxsfm-mods/src/my_mod/mod.rs — called from `register_all()`
pub fn register() {
    cxsfm_api::i18n::register_tile_label("mod_my", i18n::tile_label);
    cxsfm_api::register_mod(Box::new(MyMod::default())); // boots disarmed
}
```

## Project Structure

A Cargo workspace: five library crates under `crates/`, and the
`cxsfm` crate that links them into the one `libcxsfm.so` loaded in
game. Dependencies only point downwards:
`cxsfm` → `cxsfm-mods` → `cxsfm-ui` → `cxsfm-input` → `cxsfm-sys` → `cxsfm-api`.

```
cxsfm/
├── Cargo.toml            # Workspace: members, shared deps + lints, release profile
├── .cargo/config.toml    # Linux: -Wl,--wrap=fmod (Steam Runtime glibc)
├── flake.nix             # Pinned Nix toolchain
├── README.md · CONTRIBUTING.md · OBJECTIVES.md · AGENTS.md
├── docs/                 # architecture, plugin guide, field notes
├── tools/                # cxsfm-setup.sh, watchdog, hang dump, ptrace injector
└── crates/
    ├── cxsfm-api/        # Mod trait, registry (panic quarantine), manager,
    │                     # config (settings/paths/atomic IO), i18n (7 languages),
    │                     # framework log, fmod link shim
    ├── cxsfm-sys/        # FFI: memory (maps, AOB), il2cpp (+ reflection),
    │                     # unity/ (object, camera, scene, text, video), fmod,
    │                     # mainthread (methodPointer swap, parked)
    ├── cxsfm-input/      # hotkey (F8, SDL/X11 capture), gamepad (evdev),
    │                     # padnav (mod mode, own thread)
    ├── cxsfm-ui/         # theme, fonts (+ assets/fonts, SIL OFL), tool
    │                     # (ToolChrome), kit (tool-window widgets), game
    │                     # (rows/tabs), app (phone apps + tab strip), paramfile
    ├── cxsfm-mods/       # bundled mods, one folder each (mod/bind/model/ui/i18n):
    │                     # inspector, gamelog, speedometer (+ shared editor,
    │                     # saves format), map, custom_hud, engine_audio,
    │                     # fpv_drone, fpv_camera (parked)
    └── cxsfm/            # cdylib: lib.rs (#[ctor], init + tick threads),
                          # layer.rs (implicit Vulkan layer), render/ (overlay,
                          # vk fallback, dxgi/metal scaffolds), menu/ (phone,
                          # Settings/About pages)
```

Only `cxsfm-ui` forbids `unsafe` today; the FFI lives in `cxsfm-sys`,
`cxsfm-input` and the `cxsfm` render path (mods still carry some —
moving it behind safe `cxsfm-sys` APIs is tracked in OBJECTIVES).

## Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| egui | 0.36 (+`default_fonts`) | In-game UI rendering |
| egui-ash-renderer | 0.13 | egui → Vulkan pipeline (egui 0.36 line) |
| egui_material_icons | 0.8 | Material Symbols tile glyphs |
| toml | 0.8 | settings / saves / HUD layout files |
| ash | 0.38 | Vulkan calls through layer-resolved pointers |
| glam | 0.29 | 3D math vectors/matrices |
| ctor | 0.2 | Library constructor (auto-init) |
| libc | 0.2 | Cross-platform C library bindings |
| iced-x86 | 1 | Instruction decoding (inline-hook analysis) |
| bitflags | 2.9 | Bitflag types |
| windows-sys | 0.59 | Windows API bindings (Windows only) |
| objc | 0.2 | Objective-C runtime (macOS only) |

## Thread Safety

CXSFM uses thread-safe primitives throughout:
- `std::sync::Mutex` for mod collection
- `std::sync::LazyLock` for global instances
- `std::sync::atomic` for mod state flags

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## License

MIT License - See [LICENSE](LICENSE) for details.

## Disclaimer

This project is for educational purposes only. Modifying games may violate
their Terms of Service. Use at your own risk. The authors are not responsible
for any bans or account restrictions resulting from mod usage.