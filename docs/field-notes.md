# CXSFM Field Notes — in-game findings

> Context-reload document. Everything below was **verified in-game**
> unless marked [hypothesis]. Empty `~/.cache/cxsfm/cxsfm.log` before
> each session — two sessions share the file otherwise.

## Session environment

- NixOS + niri (Wayland). XWayland on `:0`, `WAYLAND_DISPLAY=wayland-1`.
- Game Steam LaunchOptions:
  `SDL_VIDEODRIVER=x11 VK_ADD_LAYER_PATH="$HOME/.cache/cxsfm" VK_INSTANCE_LAYERS=VK_LAYER_CXSFM_overlay %command%`
- Game process env (from `/proc/<pid>/environ`): `SDL_VIDEODRIVER=x11`,
  `DISPLAY=:0`, `XDG_SESSION_TYPE=wayland`.
- The user's global `SDL_VIDEODRIVER=wayland` (niri.nix) does **not**
  leak into the game — launch options override it.

## Load path — layer ONLY

- `./tools/cxsfm-setup.sh` stages `target/release/libcxsfm.so` →
  `~/.cache/cxsfm/libcxsfm_layer.so` + `VkLayer_CXSFM.json`. The Vulkan
  loader `dlopen`s it (ctor runs) around `vkCreateInstance`.
- `tools/cxsfm-watchdog.sh` (ptrace) is the **alternative** for
  already-running games. **Never both**: double tick threads, and two
  toggles per keypress cancel out.
- No `negotiated with Vulkan loader` line → negotiation does **not**
  complete (next work item). The framework still boots via loader dlopen.
- Log lives at `~/.cache/cxsfm/cxsfm.log` (`own_module_dir` via
  `dladdr`; `CXSF_LOG` overrides). O_APPEND single-`write_all` lines
  (atomic records), `[+Xs]` timestamps, mirrored to stderr.

## Input — three paths, verdicts

Diagnostic line (zero keypresses needed):
`input: unity cache resolved (GetKey ...), sdl ..., x11 ...`

- Toggle key: **O** — SDL scancode 18, `KeyCode.O` = 111, X11 keycode
  32 (positional: same physical key on QWERTY and AZERTY).
- **Unity `Input.GetKey` (IL2CPP, tick thread): WORKS off-main-thread.**
  Proven: every O press fired via `(unity)`. Level + own edge detector
  (`GetKeyDown`'s single-frame flag could fall between 10 Hz polls).
- **SDL `SDL_GetKeyboardState`: resolves (live) but keyboard STALE.**
  The game pumps SDL for the controller only (that's what x11 is for);
  keyboard goes through Unity's native X11 input. Never won a race.
  Kept as fallback.
- **X11 `XQueryKeymap` (own `Display` connection): live**,
  focus-independent, immune to `SDL_VIDEODRIVER`. Backup, unfired so far.
- O flips the framework-UI flag + re-arms the HUD Scout; every
  transition is logged (`hotkey O (src): ...`, `hotkey O: HUD scout
  ...`, `hud: ...`). FPV is unregistered (user-deactivated); the parked
  module stays compiled for the render-hook future.

## The frozen-tick incident (self-deadlock)

- Symptom: tick thread alive in `/proc`, **0 voluntary ctxt switches
  over 300 ms**, log frozen at `init finished`, total input silence.
- Root cause: `match CACHE.lock().unwrap()...` — match-scrutinee
  temporaries (`MutexGuard`) live through the whole `match`; the `None`
  arm re-locked the same mutex → deterministic self-deadlock on the
  very first input poll, before the diagnostic line and before the X11
  path (evaluated after).
- Found via: futex uaddr in `/proc/<pid>/task/<tid>/syscall` → `nm`
  file offset → `poll_framework_input_edge::CACHE`.
- **RULE: bind-then-match** — `let snap = lock...; match snap {...}`.
  Never match directly on a lock guard when an arm can re-lock.
  Audited 2026-10-06: lib.rs was the only fatal site (fpv hardened too;
  `il2cpp_api()` is lock-free `OnceLock::get`).
- Why smoke missed it: no IL2CPP in smoke → early return before the
  mutex. **Smoke cannot cover IL2CPP-gated paths.**

## IL2CPP bridge notes

- 167 assemblies in-game; domain + attach on init AND tick threads
  (attach failure degrades, never crashes).
- `invoke` (value returns) vs `invoke_void` (**void setters**: the
  runtime returns NULL on success — NULL is success, only a managed
  exception is failure). Using `invoke` on setters = silent-failure
  trap: the set executes but reports failure.
- `find_class`: named-assembly fast path, then full image walk.
  Classes/methods cached (process-stable); objects re-resolved per use
  (go stale across scenes).
- `GetKey(KeyCode-as-int by address)` → boxed bool → `object_unbox`
  → byte. Template for other value-type returns.
- `UnityCache` also resolves `Input.GetKey`; Text pieces are optional
  (null = stripped build, degrade don't fail).
- **NO virtual dispatch** (PROVEN IN GAME 2026-10-16):
  `runtime_invoke` calls the exact `MethodInfo` it is given. A method
  resolved on a base class runs the BASE body even on a subclass that
  overrides it. Case: `Graphic.set_color` on a TMP text wrote the base
  `m_Color`, which TMP ignores (it renders `m_fontColor`) — invisible
  edit, and the read-back through the same base getter still
  "matched". Fix: resolve overridden members on the concrete class
  (`get_method` walks up from there, so it hits the override first) —
  `m_tmp_get/set_color` on `TextMeshProUGUI`, routed by `CompKind`
  (`speedometer::model::color_get/color_set`, shared with map). TMP text
  color now changes on screen (speedo + map).

## FPV mod — PARKED

- 1 Hz `set_fieldOfView` vs the game's per-frame camera control =
  user-confirmed zoom flicker. Unwinnable without per-frame timing.
- `PARKED = true`: zero game writes; enable/disable only flips state +
  logs. `base_fov`/restore machinery intact for unpark.
- Unpark condition: Present-thread application (**needs the render
  hook**), not faster tick polling.
- `register_mod` starts mods **disabled** (framework boots quiet).

## HUD Scout mod (read-only)

- `HUD Scout` auto-arms at registration, inventories every live
  `UnityEngine.UI.Text` **and** `TMPro.TextMeshProUGUI` once (`name` +
  truncated content → log), sets `done`, then idles. **Zero writes,
  nothing to restore.**
- In-game finding: **0 legacy Texts** — CarX renders UI through TMP.
  The cache resolves TMP by full image walk (no assembly-name guess).
- O re-arms per scene/menu: press O wherever you want inventoried.
- Purpose: the log inventory tells us which texts exist so a later
  HUD-rewrite mod can target static labels (dynamic readouts are
  rewritten per frame by the game — same fight as FOV, target statics).

## HUD Hide mod (hide, don't rewrite)

- Text rewrites ran exception-free yet never showed on screen
  (mesh-rebuild subtleties from a foreign thread, or non-rendered
  objects). Switched strategy: `Behaviour.set_enabled(false)` on the
  target component — one renderer-checked boolean, no strings, no mesh
  rebuild. `HUD Hide` (O opts in) hides `Text (TMP) Net`, restores the
  exact flag on disable. Read-back (`get_enabled`) on every write.
- Display-side lesson: `applied` in the log means the setter ran
  without exception, NOT that pixels changed. Every write now logs an
  immediate read-back plus the object's `activeInHierarchy`
  (`Component.get_gameObject` + `GameObject.get_activeInHierarchy`):
  readback==want + active==NO → writing a disabled branch nobody
  renders; readback==original → silent setter no-op. Pick targets with
  active==yes.
- Maintain loop: handle-less → gentle search (~0.2 Hz, exact name
  match, original flag captured before any write, never write blind);
  handle held → 1 Hz verify, re-hide on drift.
- Handles stored as `usize` (Send+Sync without wrappers); cleared on
  disable and on unreadable reads (scene change → re-search).
- Silent-maintain incident: `maintain` checked the mod's own cache
  before resolving it → empty cache = silent return, zero log lines
  (scout worked because it ensures first). Fix: `ensure_unity()` FIRST
  in `maintain`. Rule: any resolve-then-act function must ensure before
  checking.
- Disable restores the exact flag. O drives scout + hide together:
  one press = full HUD cycle for the current scene.
- PROVEN ON SCREEN 2026-10-06: `Text (TMP) Net` disappears on O,
  reappears on re-O. Off-thread IL2CPP writes DO affect rendering —
  the bridge pipeline (resolve → write → pixels → restore) is
  validated end-to-end. Earlier text-rewrite failures are now suspect
  to have been the silent-maintain bug (writes never executed), not
  mesh-rebuild issues: retrying `set_text` is legitimate.
- Follow-up: `HUD Version Tag` v2 stamps `<original> | CXSFM v0.1.0`
  onto `Nickname Text (TMP)` (static per-session username, same menu
  scenes — independent object from the hide target so one O press
  verifies both). Same fixed maintain + active/read-back
  instrumentation.
- PROVEN ON SCREEN 2026-10-07: nickname shows `vabyz971 | CXSFM
  v0.1.0` while `Net.` hides, both restored on re-O. TEXT REWRITES
  WORK from the tick thread — the earlier failures were the
  silent-maintain bug, never mesh-rebuild issues. The whole
  read/write IL2CPP pipeline is now proven on pixels.
- Arming runs `maintain` on the very next tick (`pending` flag): the
  5 s search cadence otherwise misses fast toggle on/off presses
  entirely (seen in log: arm→off in <1 s, zero maintain lines).

## Speedometer mod (scale-zero hide + custom readout)

- Hiding a whole tachometer via `Behaviour.set_enabled(false)` on the
  text component leaves the dial/needle visible; hiding via
  `GameObject.SetActive(false)` stops the text updates. Scale-zero
  (`Transform.localScale=(0,0,0)` on `Speedometer/Background`,
  `Speedometer/Tachometer`, `Speedometer/Arrow`, `Speedometer/Nitro`)
  keeps every object ACTIVE (texts keep updating every frame) while
  shrinking them to an invisible point. Original scale recorded BEFORE
  the first write, never a zero one (fallback `(1,1,1)`); restore writes
  back the recorded originals on disable/uncheck.
- Targeting rule: `GameObject.Find(<root>)` then `Transform.Find` for
  the child path — no recursive tree walk, no per-tick enumeration.
  Resolve only on arming, Refresh press, dead-pointer recheck, or the
  slow missing-target cadence (>= 5 s). ~1 Hz maintain re-hides after a
  menu/scene transition (compare-then-write, `activeInHierarchy` logged
  on changes only).
- Value pipeline: TMP handles for `Text (TMP) Speed` / `Text (TMP)
  Gear` bound once (alive-checked), read at ~15 Hz on the tick thread,
  published to atomics (`speed_bits`, `gear_val`, `valid`); the render
  thread only reads atomics + `stable_dt` smoothing — no Unity call, no
  Mutex on the present path. Speed parser takes the first number
  (tolerates `km/h`/`mph`, `.`/`,`); gear maps `N→0`, `R→-1`.
- Registration nuance: `ModInfo.enabled_by_default=false` ≠ disarmed
  (`enabled=false` in `new()`). `register()` only lists; the loader
  flips it on with a `pending` tick when the tile enables.
- REDESIGN 2026-10-09 (crash isolation): 5 min clean with the mod off,
  segfault ~1 min with it on — sustained foreign-thread traffic (even
  reads) is unsafe. Polling + custom egui gauge deleted. New design,
  Unity-Inspector style, strictly one-shot: discovery binds each
  checked target via `GameObject.Find` + `GetComponent` (direct
  lookups, zero enumeration — repeated enumeration from the tick had
  crashed another mod), snapshots scale/pos/rot/color/size/text once;
  edits queue single writes drained on the tick; idle ticks do zero
  Unity calls; missing targets never auto-retry (manual Refresh).
  Helpers added: `GameObject.GetComponent(Type)` (managed-exception
  mismatch degrades to missing, never crashes), `Graphic.get/set_color`
  (`Image`/`RawImage` only — WRONG for TMP, see IL2CPP bridge
  notes "NO virtual dispatch"), TMP
  `get/set_fontSize`. Originals recorded first-seen per address,
  restored on disable/Restore. UI mirrors the snapshot in render-side
  buffers (no present-thread locks except brief clone/queue pushes);
  egui `Color32` is gamma-premultiplied — convert through linear
  `Rgba`, never naive u8 scaling. All mod mutexes via `common::lock`
  (poison-recovering).
- BATCH APPLY 2026-10-09: per-change drains still crashed (~1 min —
  dragging a slider = dozens of Unity passes). Edits now stage in
  render-side buffers only; Appliquer sends everything in ONE pass
  then re-discovers. Rotation editable (euler UI ↔ quat writes,
  `tr_set_rotation`), opacity = color alpha slider (via linear Rgba).
  Overlay markers: one-shot `Camera.WorldToScreenPoint` anchor + X/Y
  calibration per object (same camera, signs automatic — no canvas
  knowledge); draggable windows whose deltas convert back to world
  offsets into Position; value edits re-anchor markers the same
  frame. Bundle autopsy (`uihud_assets_hudspeedometer`, LZ4 blocks
  decoded by hand — no pip on this box): prefab `HUDCarDashboard`,
  `SpeedometerAtlas`, needle = `ImgPointer`, `speedometer_bg`,
  `nitro_bar_new`, TMP texts, Orbitron/Digital fonts, driver scripts
  `UITach`/`AngleRpm`/`TurboValue` (game keeps owning values).
- MINIHUD 2026-10-09 (`/home/vabyz971/MODS/wyr`, wyr's C mod + cfg):
- WYR-MENU v0.2 strings (binary read 2026-10-15, `strings minhud.so` —
  static evidence, not runtime-proven): search roots `Speedometer`,
  `Odometer`, `Tachometer`, `Nitro`, `Turbo`, `TractionControl`,
  `Light`, `Background`, `Arrow`, `UIHUDMinimap`; path-form targets
  (`Map/Mask/Base/RoadImage`, `.../NetworkCarsRoot`,
  `.../DuelCarsRoot`, `.../IconsRoot`); hide via `SetActive`
  (confirms our OP_ACTIVE choice — same lifecycle-callback risk);
  `m_CachedPtr` aliveness probe logged when missing (same doctrine
  as our `object_alive`); opacity through `CanvasGroup`
  ("opacity: CanvasGroup missing" when absent — they AddComponent,
  we use-existing-only); `scale: '%s/%s'` = parent/child path writes
  (confirms path-shaped ops); hotkey via `Input.GetKey` with a
  missing-API degrade path like ours. Camera names for the parked
  FPV future: `RaceFirstRearCamera`, `RaceSecondRearCamera`,
  `RaceTestRearCamera`, `RaceDriverCockpitCamera`, `StaticRaceCamera`,
  `RearRaceCamera`, `StaticRaceBumperCamera`, `CockpitRaceCamera`
  (+ `Cinemachine`, `RaceCameraRecomposerExtension`).
  Adopted from this: speedo fallback roots when `UIHUDCarDashboard`
  is unmounted (same names), two-candidate path resolve.
- MINIMAP MOD 2026-10-15 (`src/mods/map`, same interface as speedo,
  shared `speedometer::model` types): roots `UIHUDMinimap` → `Map/...`
  (`ImgFrame`, `Mask/Base/RoadImage`, `PlayerIconContainer`,
  `NorthIcon`…), fallback `Map`; hide = `SetActive`, opacity =
  `CanvasGroup` (existing group else color alpha) — all straight from
  the wyr strings above. Tile globe, `mod_map` label key.
- ROADS ARE RAWIMAGE 2026-10-16: `RoadImage` carries
  `UnityEngine.UI.RawImage` (dynamic texture), NOT `Image` — our
  `GetComponent(Image)` probe missed it, hence no color/opacity rows
  at all. Fix: `UnityCache.rawimage_klass` + `CompKind::Raw` probed
  alongside (inherits `Graphic.color` without override); opacity card now shown
  for every entry (own group → ancestor climb → logged skip).
- PERSISTENCE 2026-10-16 (`src/config.rs`, `saves.toml` under
  `$XDG_CONFIG_HOME/cxsfm/`): Save diffs buffers vs first-seen
  originals (modified params only) into `[mod."object/path"]` tables,
  versioned + atomic (tmp+rename), hand-editable; Load stages one
  batched pass + re-discover. Paths only — never addresses, never
  originals. TOML chosen over JSON for comments + human editing
  (`toml` crate, pure Rust).
- AUTO-APPLY 2026-10-16 (Settings toggle, session-only like the
  language): gamelog classifies `[GameStateManager]` transition lines
  (menu/city/garage — only MainMenuState observed, any name bumps);
  speedo/map serve a fresh generation once HUD roots hold still 5 s
  past the last transition. Roots gone (menu/loading) restarts the
  window AND forces re-apply on return (no log lines needed);
  fingerprint (length + mtime) re-fires on file change. Throttled
  probe (~5 s, 1–2 Finds), zero Unity traffic when idle; quiet loads
  (only the apply summary logs).
  element names confirmed (`Tacho`, `Tachometer`, `Nitro`, `TextN2O`,
  `Odometer`, `Text (TMP) Speed/Gear`, `Speedometer`) + per-element
  opacity keys (`gear/speed/kmh/map_*_opacity`) and `gear_scale`.
  Proven shapes adopted: opacity via `CanvasGroup.set_alpha` (whole
  subtree, `AddComponent` if missing on their side — we only use an
  existing group, color-alpha fallback otherwise), position/rotation
  via LOCAL variants (`set_localPosition`, `set_localEulerAngles` —
  the Canvas layout recomputes world transforms from rect data and
  silently discards world-space writes, which is why moved objects
  never stuck). Their cfg also documents periodic searches stuttering
  the game ~1 s each — our zero-search design stands.

## How other tools modify Unity values (research 2026-10-06)

- **BepInEx/MelonLoader**: plugins are MonoBehaviours living on the
  game's MAIN thread (`Awake`/`Update` via `AddComponent`). All Unity
  API calls run main-thread — setters "just work". (We have no
  main-thread execution without ClassInjector or a loop hook.)
- **Cheat Engine / PINCE**: dissect metadata → field offsets
  (`object base + offset`), then DIRECT memory writes or
  `il2cpp_field_get/set_value`. Thread-agnostic for plain data.
  Strings: allocate via `il2cpp_string_new`, then field write.
- **Native C++ IL2CPP mods**: `thread_attach` + `runtime_invoke`
  (our current path) + field APIs for data. Same pattern as ours.
- Consequence for the invisible-write problem: our `set_text` invoke
  is the standard native-mod call; if readback confirms memory changed
  but pixels don't, suspects are wrong/inactive object or TMP mesh
  rebuild, NOT the invoke mechanism. Fallback per research: write the
  `m_text` field directly (`il2cpp_class_get_field_from_name` +
  `il2cpp_field_set_value`) + invoke `SetAllDirty()` — new bridge
  symbols, only if the setter path stays visually dead.

## Render hook status

- Static volk dispatch: no PLT slots (`vkQueuePresentKHR`,
  `vkGetDeviceProcAddr`) → GOT/inline strategies fail gracefully, table
  scan exceeds budget. The implicit layer is THE path (validated
  headless 2026-10-07: negotiate + instance + 2× device through our
  wrappers, `vulkaninfo --summary` rc=0).

## Vulkan layer bring-up (all verified against vulkaninfo + loader source)

- `LAYER_NEGOTIATE_INTERFACE_STRUCT` is **1**, not 2 (`vk_layer.h`).
  The old `2` failed the `s_type` check → loader skipped us after
  dlopen (ctor ran, framework booted, zero present routing). The
  negotiate function now logs success AND refusal reasons.
- Link-node sTypes are **47/48** (core range, `vulkan_core.h`), NOT
  1000016000/1. Symptom of the wrong constants: chain walk sails past
  our own node (the loader's four prepended sType-47 nodes show as
  `function` 3/2/1/0 = FEATURES/DATA_CB/CREATE_DEV_CB/LINK).
- `find_link_info` must SKIP same-sType non-link nodes (`function !=
  0`), not stop at them (DATA_CALLBACK nodes come first).
- `advance_link` (`pLayerInfo = pLayerInfo->pNext`) is MANDATORY before
  forwarding CreateInstance/CreateDevice, else the terminator walks a
  stale chain → `ERROR_INITIALIZATION_FAILED`.
- `layer_get_instance_proc_addr` MUST match **both** `vkCreateInstance`
  and `vkCreateDevice`. Transparently forwarding CreateDevice hands
  the loader the terminator's function → device creation bypasses our
  wrapper → empty device map → every device lookup NULL → crash on
  first NULL dispatch call (vulkaninfo SIGSEGV at 0x0).
- `pfnGetPhysicalDeviceProcAddr`: provide a real stub returning NULL
  per name, never a NULL pointer (jump-to-zero risk).
- Tuple-slot discipline in `next_procs(li, true)` → `(inst, dev)`:
  CreateDevice lookup via **inst** (link+8), per-device map stores
  **dev** (link+16). Swapping either way breaks one side silently.
- Headless validation recipe: `VK_ADD_LAYER_PATH=~/.cache/cxsfm
  VK_INSTANCE_LAYERS=VK_LAYER_CXSFM_overlay CXSF_LOG=/tmp/x.log
  NODEVICE_SELECT=1 nix shell nixpkgs#vulkan-tools -c vulkaninfo
  --summary` → expect `negotiated`, `instance created`, `device
  created`, rc=0. (vulkaninfo never presents; Present path validates
  in-game via `render: first present intercepted`.)
- Manifest `api_version` 1.3.0 (silences the loader's "older than app"
  warning; we use nothing beyond 1.0).
- PROVEN IN-GAME 2026-10-07: `negotiated (interface 2 -> 2)` →
  `layer-driven present routing active` → `render hook installed:
  Vulkan` → **`render: first present intercepted, hook is live`**.
  The game creates 2 VkInstances (both negotiate). Present routing
  works under pressure-vessel with the sniper loader.

## Overlay Phase 1b (in-process egui rendering, 2026-10-07)

- Renderer: `egui-ash-renderer 0.6.0` (last line for egui 0.29 — NO
  egui bump) + `ash 0.38`, default internal allocator (no
  gpu-allocator/vk-mem needed). `ash::Instance/Device::load_with`
  resolve through our captured chains (pointers are process-global;
  any live instance/device serves the lookup).
- Interception points: `vkCreateSwapchainKHR` (capture format/extent/
  images — `imageFormat@28`, `extent@36/40`) + `vkDestroySwapchainKHR`
  (forward + drop state) + `vkQueuePresentKHR` (draw + forward).
  Queues map carries the family (V2 parses `queueFamilyIndex@20`).
- Per present (single-swapchain only; multi → untouched): fence-wait
  predecessor → run egui headless → tessellate → `set_textures` →
  record (barrier PRESENT_SRC→COLOR_ATTACHMENT, render pass
  `loadOp=LOAD` preserving the game image, `cmd_draw`, barrier back)
  → submit waiting the present's own semaphores, signaling ours →
  real present waits ONLY on ours (binary single-wait rule). Any
  failure → ORIGINAL present (game never breaks for UI).
- Serialization: `in_flight_frames=1`, fence per present, no
  `vkQueueWaitIdle` (pipelining preserved). Empty UI (no primitives,
  no deltas) and zero enabled mods skip the submit entirely.
- PROVEN ON SCREEN 2026-10-07: egui windows render in-game over the
  live frame (loadOp=LOAD preserves the game image underneath), game
  stable past the cinematic. Non-interactive v1 (empty RawInput) —
  input routing (mouse/keyboard into the overlay) is the next step.
- STALE-INSTANCE CRASH (sigsegv in `loader_gpa_instance_terminator`
  from ash table loading, caught via Unity Player.log stack): the
  overlay resolved ash functions through the FIRST VkInstance, but the
  game creates a probe instance and destroys it — resolving through
  the corpse segfaults. Fix: `live_instances` set (insert on every
  CreateInstance, remove in new `vkDestroyInstance` interception);
  ash loading uses any live member, overlay degrades when empty.
  Rule: NEVER store a Vulkan handle across calls without tracking its
  destruction (`vkDestroyDevice` interception + full state cleanup
  included for the same reason — driver handle reuse).
- TEXTURE USE-AFTER-FREE (invisible text, working shapes/clicks):
  on atlas resize egui emits free+set for the SAME TextureId in one
  delta, and `set_textures` already destroys/replaces same-id
  occupants internally — so a deferred `free_textures` for a re-set
  id destroys the NEW texture. Fix: run egui first, drop pending
  frees for ids in the current set, then free, then upload. Rule: a
  pending free is obsolete iff its id is (re-)set. (Trigger here:
  non-ASCII titles like the em-dash force the first atlas growth.)
- Heartbeat: tick logs `render: N presents intercepted so far` every
  ~15 s (routing-liveness proof); `CreateDevice entry` logs every
  device creation (a bypassed second device would otherwise be
  invisible).
- TEARDOWN CRASH (sigsegv in tick `poll_framework_input_edge`,
  caught via Player.log stack): Unity kills its scripting domain
  while our tick keeps polling IL2CPP → Unity's crash handler hangs
  on black screen (Steam kill required). Fix layers: (1)
  `layer::shutting_down()` — true when object kinds that existed are
  all gone (swaps/devices/instances + had_* flags); tick skips ALL
  IL2CPP touch (framework input Unity path + `update_all_mods`) while
  true, SDL/X11/log keep running. (2) `il2cpp::domain_checked` —
  permanent IL2CPP stop after 3 consecutive `domain()` failures.
  Rule: teardown is detected via object lifetimes, never probed via
  the dying runtime itself.

## Overlay input: X11 capture + event pump (2026-10-07)

- Showing UI is not interacting: while the game owns input, clicks
  also drive the game. **F8** now toggles UI capture (F9/O retired,
  see hotkey section): `XGrabPointer` + `XGrabKeyboard` to our own invisible 1x1
  InputOnly window (mapped once by a dedicated event thread on its
  OWN display connection; `XInitThreads` once; `XSetErrorHandler`
  no-op installed — Xlib's default handler would `exit(1)` the game
  on any protocol error).
- Event thread blocks in `XNextEvent`, translates to `egui::Event`
  (buttons/wheel/motion/keys + `XLookupString` text, modifiers from
  the event state mask), pushes to a queue drained per frame. Keycode
  table is positional (same physical keys QWERTY/AZERTY); Shift/Ctrl/
  Alt/Caps produce no Key events (modifiers only). No key-repeat v1.
- Release pushes `PointerGone` (no stuck hover). Overlay paints a
  software cursor (halo + dot) in the foreground while captured —
  the game hides/confines the OS cursor.
- Edge states are per (source, key) (`edge()` map): O + F9 share no
  state across SDL/Unity/X11 paths.
- F8 (SDL 65, Unity 289, X11 74) is the ONLY hotkey: UI visibility
  + capture, both directions. O and F9 bindings removed (helpers
  stay, unused). F8 never touches mods (see decoupling below).
- UI/effects decoupled: F8 flips visibility + capture only, never
  mods (manager checkboxes own them; effects persist with menu
  closed). Overlay gate = mods-enabled OR ui-visible (gating on
  mods alone blanked empty menus — caught live: 21k presents, 0
  overlay attempts). `run_ui` gates `draw_ui_all` on `ui_visible`
  (mod windows hide with the menu, `on_update` effects continue).
- Heartbeat reports `presents (overlay, plain)` counters: a high
  plain/(overlay+plain) ratio with visible UI quantifies flicker
  (fallback rate) instead of guessing.
- CAUGHT: the re-targeted `VkPresentInfoKHR` local lost its
  `#[repr(C)]` during an edit — Rust layout is unspecified without
  it and the driver would read garbage. Always re-verify ABI markers
  after touching FFI structs.

## Code review pass (2026-10-07, user-reported fan noise + missing text)

## Kino-style menu + i18n auto-detect (2026-10-07)

## Flicker, second root cause: single buffer replayed on all images (2026-10-07)

- The replay submitted ONE command buffer for every present — but a
  recording embeds its target framebuffer/image. Presents cycling to
  another image drew the UI onto the wrong image: UI visible only on
  presents reusing the recorded index (~1/N frames = flicker).
- Fix: one command buffer + one recorded flag PER swapchain image;
  replay submits `cmd[image_index]`; content changes invalidate all
  images (each re-records on its next present, converging in one
  cycle). Single fence still serializes every submit.
- Menu polish same day: square corners everywhere (active stroke uses
  the same rect as the fill — identical corners), tiles 125x110
  (-2%), tile labels 18pt + footer 16pt + pages 18/15pt (labels wrap
  two lines), custom topbar drag (title_bar(false) kills the built-in
  one: drag strip + WIN_POS/WIN_RECT + Window::current_pos).
- Regression pass (flicker gone, French auto-detect confirmed on the
  screenshot): Grid justified columns across the whole window width
  (egui Grid takes all available width — hence the gaps) AND the long
  footer line stretched the window. Replaced with `horizontal_wrapped`
  flow (tiles butt together, reflow on resize — the responsive pattern
  from egui's own layouts); window is now resizable with a 3-column
  default size. Label widgets default to hover sense BUT
  `selectable_labels` (on by default) upgrades them to click-and-drag:
  that ate tile clicks and started selections — menu style now sets
  `selectable_labels = false` plus explicit hover-sense labels.
  Header strip is the full visible 44px bar (whole topbar drags).
  Tile label zone resized for two 18pt lines.

- YES, the game language is readable: no PlayerPrefs key exists, but
  Unity logs `System Language: xx` at startup — it comes from
  `Application.systemLanguage`. Read live via
  `il2cpp_resolve_icall("UnityEngine.Application::get_systemLanguage")`
  (new 14th bridge symbol; raw icall, no invoke/unbox). Values follow
  the engine enum (En=10, Fr=14, De=15, It=20, Pt=27, Ru=29, Es=33).
- Chain: game → `LANG`/`LC_ALL` → English; Settings tile pins a
  language (override). Raw value is logged (`i18n: game language
  raw=…`) so the mapping stays verifiable.
- Caveat: this machine is `LANG=fr_FR` yet the game logged
  `System Language: en` (Steam runtime locale?) — expect English
  auto-detect here, pin Français in Settings.
- Menu: single window (header version/title/HELP, 3-col tile grid,
  red lock footer with wrapping text), vector Painter icons per mod
  (no font/asset dependency), active tile = green accent border.
- Per-mod windows removed (tile IS the control); status detail stays
  in the log. `Mod` gains `menu_label_key`/`menu_icon` (defaults keep
  third-party mods working); manager snapshots tiles lock-free.
- 7 languages, English fallback per key (partial translations never
  blank the UI).

## Full overlay victory (2026-10-07, screenshot: docs/overlay-proof.png)

- Text + flicker fixed together: `default_fonts` (glyphs exist) and
  record/replay without `ONE_TIME_SUBMIT` (steady frames).
- On screen simultaneously: framework status + manager windows, HUD
  Scout/Hide/Version windows (all draggable, checkboxes working),
  software cursor, AND the game's own HUD showing
  `VABYZ971 | CXSFM v0.1.0` (version tag through the game's renderer).
- F8 = UI + capture only; mods persist via manager checkboxes.

- NO DEFAULT FONTS: `egui = { default-features = false }` drops
  `default_fonts` → zero glyphs tessellated, shapes fine (white UV).
  The census hinted it (94 textured verts total — starved font).
  Fix: `features = ["default_fonts"]` (no version change). Visible
  proof in the binary: .so 2.5 MB → 4 MB (embedded TTFs).
- REPLAY vs ONE_TIME_SUBMIT: recording with ONE_TIME_SUBMIT then
  re-submitting is undefined (blank/garbage frames). Fresh records
  (dragging = dirty every frame) looked fine, replays flickered —
  exactly the reported symptom. Fix: empty usage flags + explicit
  reset before re-record (fence still serializes).

- Record/replay (flicker fix): the naive gate (skip submit when
  idle) caused FLICKER — skipped frames present WITHOUT ui because
  the game redraws every frame. Now: egui re-runs only when dirty
  (events, repaint due, never recorded, enabled-set changed); the
  last recorded command buffer is REPLAYED every present
  (fence-cycled). No flicker, near-zero idle CPU (no egui run, no
  tessellation on replay). UI-hide invalidates the recording (no
  stale frames). `pixels_per_point` flows tessellate→cmd_draw.
- Teardown waits bounded: `drop_swapchain`/`drop_device` fence-wait
  with 1 s timeout instead of `device_wait_idle` (an unbounded device
  wait can hang quit behind stuck queue work); destroy anyway on
  timeout (leak beats hang).
- Mesh census upgraded: first NON-EMPTY frame with glyph UV bbox
  (sane [0,1] = sampling/atlas suspect; insane = transform bug;
  zero textured verts = tessellation).
- Shader review (`egui-ash-renderer` frag/vert): `oColor * tex`
  with `(ONE, ONE_MINUS_SRC_ALPHA)` blend + premultiplied font texels
  is correct by construction; solids sample the same atlas at
  WHITE_UV, so working shapes prove texture/descriptor/pipeline —
  narrowing text failure to atlas CONTENT or UVs.
- Fan-noise assessment: overlay adds one fullscreen LOAD+STORE pass +
  per-frame CPU wakeups; the dominant load remains the game's own
  (uncapped menus). Repaint gating removes the idle cost; remaining
  noise under interaction is expected overlay cost.
- INSTANT OVERFLOW ABORT (menu-open freeze/crash, caught via
  Player.log stack: `Instant::add` inside `draw_frame` ← present):
  `repaint_delay` is `Duration::MAX` for static UI and plain
  `Instant + delay` panics → abort through foreign frames → SIGABRT.
  Fix: `checked_add` saturating to +1h (events bypass the gate
  anyway). RULE: no unbounded arithmetic on render/present paths —
  panics there can't unwind (abort), so every op must be
  checked/saturating by construction.
- Open text hypotheses if census shows glyph verts present: font
  sampler/descriptor staleness across atlas resizes (beyond the fixed
  use-after-free), or partial-update (`delta.pos`) path in the
  renderer.
- Boot-quiet rule (2026-10-07): `UI_VISIBLE` defaults to false AND
  every mod registers disarmed (scout included — no more auto-arm).
  Nothing on screen or in the log until O/F8. Mod windows use
  `default_pos` (initial stagger) instead of `anchor` so all are
  draggable by title bar; positions persist in ctx memory.

## In-game test protocol

1. Rebuild, `./tools/cxsfm-setup.sh`, empty the log, launch.
2. Expect init block → `input: ...` line with no keypress.
3. Press F8 → `hotkey F8 (...)` + mod lines. Report the `(src)`.

## Mod transitions on the tick thread

- Symptom: freeze when **disabling** the camera mod (frozen image,
  sound alive) — `CameraMod::on_disable()` → `restore()` runs 3
  `FindObjectsOfType` + Unity writes. And if the tick is stuck in
  `on_update` during a scene churn, the UI thread waits on the shared
  entry lock and freezes too (process then killed as "crashed":
  Player.log ends in `SIGINT`+`SIGTERM`, no segfault).
- Cause: `set_enabled` ran `on_enable`/`on_disable` synchronously,
  under a lock, from the UI/present thread.
- Rule: `on_enable`/`on_disable` **never run on the UI thread**.
  `set_enabled` only records the intent (`desired`, state lock,
  returns immediately); the tick (`update_all`) applies pending
  transitions before `on_update` — so a disable runs `restore()` where
  Unity is callable. Entries have separate state/code locks: present
  only touches the state (+ cache via `try_lock`, stale served
  otherwise) and can no longer park behind a mod stuck inside Unity.
  During teardown the tick skips `update_all`: pending transitions are
  not applied — on purpose (never IL2CPP while Unity tears down its
  domain).
- `apply()` without snapshot: `apply()`/`do_boost()` reuse their own
  enumeration to refresh the UI rows (offset read back after the
  write) instead of re-running `snapshot()` (~5 enumerations right
  after writing). Durations logged
  (`camera: apply/boost/snapshot/restore took X ms, N enumerations`).

## m_CachedPtr rule: check an object is alive before writing

- Lead from a Cursor user (crashes on the same value changes): before
  writing (any value, not only the camera), check that the Unity
  object is still alive. If the wrapper's `m_CachedPtr` is null, the
  native object is gone and reading OR writing the wrapper crashes.
  After the check + a forced re-search that rebinds the replacement,
  no more crashes on value changes (camera or others).
- Implementation: `UnityCache.m_cached_ptr` (`Object.m_CachedPtr`,
  resolved once), `unity::object_alive()` (copies one IntPtr, no
  dereference; `None` = probe unavailable = treated as alive, as
  before). Applied before every camera write (`apply`, `do_boost`,
  `restore`), hud_hide and hud_text (`maintain` + `restore`): dead
  handle → log + immediate re-search that rebinds the replacement
  (maintain) or a logged skip (restore — a gone object has nothing to
  restore, a fresh scene recreates it clean).
- The old reasoning ("reads of dead objects return garbage but do not
  crash") is wrong: reads crash too. The `maintain`/`restore` comments
  were corrected accordingly.

## Main-thread tick (MethodInfo.methodPointer swap, PHASE 1)

- PARKED 2026-10-15 (auto-install OFF, `AUTO_INSTALL = false`):
  `MethodInfo` offset 0 (`methodPointer`) is the compiled NATIVE
  pointer, called with the method's native ABI (`(this, args…,
  MethodInfo*)`) — checked against two independent sources: the C++
  generated by IL2CPP (`methodPointer` dereferenced as `(...)(args…,
  method)`, Jackson Dunstan's article on IL2CPP/Burst) and the modding
  ABI guide (`methodPtr` called as `(Object*, MethodInfo*)`). The
  invoker is the SEPARATE `invoker_method` field (offset 8, 4-arg ABI
  `(methodPtr, method, obj, args)`). Our 5-arg hook matches NEITHER:
  it only survived by luck on argument-less void `Update()` (extra
  registers ignored). The module stays compiled (unit-tested probes);
  past `calls=` counters remain valid (the interception fired, only
  the hook shape was wrong). Possible comeback: native hooks per
  signature.
- Background: our Unity writes come from the `cxsfm-tick` thread
  (≠ main thread) — residual races (freezes, SIGSEGV). minhud runs
  every frame through hooks (main thread). `src/mainthread.rs`
  provides the equivalent: swapping the `methodPointer` word (offset 0
  of the `MethodInfo`, a pure data write like the `jmp [rip+off]` case
  in `vk.rs`), phase 1 = infra + probes + API, no mod migrated.
- Hypothesis to check in game: if every slot stays at `calls=0`, the
  engine does not call through this path (info, not an error →
  approach B next round).
- Lines to watch:
  - `mainthread: updater candidate Ns.Class::Update` (≤60, once)
  - `mainthread: found RearRaceCamera::PostPipelineStageCallback …`
  - `mainthread: <label> installed (orig=0x…, mi=0x…)` or the refusal
    reason (outside GameAssembly executable pages, method missing)
  - `mainthread: <label> calls=<n>/s thread=<main|other> cb_ms=<x>`
    (every 5 s, per installed slot)
  - `mainthread: <label> src=delegate? (…)` when installed + class
    alive + 0 calls (expected ManualUpdate case)
  - `mainthread: active slot latched: <label>` (≥20/s main × 3 s)
- If calls=0 everywhere: change nothing in the mods (they keep working
  as before); decide next (code hook + iced-x86 relocation, already a
  dependency).
- ABI: the pointer is the 5-arg INVOKER (not `(this, mi)`) — checked
  against il2cpp's `InvokerMethod` signature.
- Scenes: `sceneCount` is spelled `get_sceneCount` on the managed side
  (`unity: scene api count=… at=…` logged once); `DontDestroyOnLoad`
  grouped on manual refresh only; inspector children on demand (end of
  the truncated 3000-node walks).

## Custom HUD — live values (2026-10-16)

- `hud` mod: HUDs described in `~/.config/cxsfm/custom_hud.toml`
  (hot-reloaded), pure egui on a background layer, `is_pinned` =
  visible with the menu closed, `request_repaint_after(1/fps)` = smooth
  without the 10 Hz heartbeat. VALIDATED in game: smooth, no FPS loss.
- Values found with the Explorer tab (fields read by memory copy, path
  re-walked from the root on every click):
  `UITachometer/m_currentSpeed` (follows the unit chosen in the game),
  `m_gear`, `m_maxGear`, `m_readZoneRpm`, `m_minRpmFillAmount`,
  `m_maxRpmFillAmount`, `m_rpmFillImage/m_FillAmount` (revs = dial fill
  amount, not rpm). Gears displayed right without offset.
- PROVEN CRASH: reader v1 = instance kept BUT re-found with
  `FindObjectsOfType` every ~2 s (+ `component_active`) → SIGSEGV while
  driving, never when parked. `FindObjectsOfType` walks the native
  object list without a lock while the game streams city/traffic. Same
  family as "repeated enumeration from the tick" above: treat as
  FORBIDDEN on a periodic basis.
- VALIDATED fix (~16 min of driving, 0 SIGSEGV): instance kept while
  readable + `m_CachedPtr` alive + same runtime class (catches a
  recycled address); `FindObjectsOfType` only after a loss, ≤ once /
  5 s; 30 Hz reads = raw field copies. Log: a single `found` per
  arrival, `lost` at quit.
- Diagnostics: `diag: cxsfm/il2cpp base=…` at startup to attribute the
  frames of a `Player.log` stack (stripped binary: module only, no
  symbols).
- `render/overlay: frame draw failed` + a rising `plain` counter with
  the menu closed = empty UI (HUD hidden for lack of values), NOT a
  failure.
- Quitting the game WITHOUT CXSFM (2026-10-16, log cleared first): the
  game itself SIGSEGVs in `__run_exit_handlers` → `exit`, after
  `Vulkan PSO: Saved`. CarX's exit cleanup is fragile to begin with.
  With CXSFM: no SIGSEGV but SIGINT then SIGTERM ~2 s later (sent by a
  user process, uid 1000 = Steam killing the game stuck on exit). Game
  already closed + caches written in both cases: nothing to fix on the
  CXSFM side as long as it stays after the PSO save.

## egui 0.29 → 0.36 migration (egui-036 branch, 2026-10-10)

- Bump: `egui 0.36.2` + `egui-ash-renderer 0.13.0` (`ash 0.38`
  unchanged). rustup toolchain 1.99 (the flake stays on rustc 1.86,
  egui 0.36 MSRV = 1.95); final binary max `GLIBC_2.35` < sniper 2.36.
- API: `Renderer<DefaultAllocator>` + `RenderMode::RenderPass`;
  `set_texture`/`free_texture` per item (`TexturesDelta.set` =
  HashMap, `free` = HashSet); `ctx.run` → `begin_pass/end_pass`;
  `SidePanel` → `Panel` (`default_size`/`size_range`/`show`);
  `Rounding` → `CornerRadius`, `rect_stroke` + `StrokeKind::Middle`;
  `allocate_new_ui` → `scope_builder`; `ctx.style/set_style` →
  `style_mut_of(ctx.theme())` (`window_fill`/`window_corner_radius`
  in `visuals`); `screen_rect()` → `content_rect()`;
  `Event::MouseWheel` + `phase: TouchPhase::Move`.
- Pixel behaviour preserved (Middle strokes, same rects);
  `cargo test` 20/20. Still to validate in game (overlay + F8).

## Gamepad: never drive the game's SDL from our threads (2026-10-26)

- Symptom: with the pad thread (`padnav`, ~120 Hz) and FPV Drone both
  polling, the game aborted a few seconds into a flight:
  `malloc(): unaligned tcache chunk detected` / `tcache_double_free_verify`.
  Symbolized with an unstripped rebuild of the exact binary (same
  `.text`): the double free was inside the game's SDL2, called from
  `cxsfm::gamepad::poll` → `SDL_JoystickUpdate` on our pad thread.
  Later victims (`XQueryKeymap`, `FpvDroneMod::on_update`) only
  detected the already-corrupted heap.
- Serializing our two callers with a lock did not help. Dropping
  `SDL_JoystickUpdate` stopped the crash but froze the pad: the game
  never pumps that joystick itself.
- Fix: `gamepad` reads the pad straight from evdev
  (`/dev/input/event*`, read-only, non-blocking, `uaccess` ACL), with
  no SDL call at all. Buttons/axes keep SDL's Linux order and
  -32768..32767 scale, so bindings and pad mode are unchanged.
  Validated: 3 min of drone flight + menu, no crash; log shows
  `gamepad: opened … (evdev, 11 buttons, 6 axes)`.
- Rule: no SDL joystick call from a framework thread; read input
  through the kernel, never through the game's input stack.

## FPV Drone: random crashes (2026-11-17, 0.6.0 → 0.7.0)

- Two sessions died with the drone on (only the second left a
  `Player.log` trace):
  1. mod enabled while the garage **idle camera** (`[IdleCamera] Shot
     …`) cycled its shots: SIGSEGV less than 1 s after `fpv_drone: armed
     (mod on…)`, before the `takeover` line. Crash PC outside
     GameAssembly (`code:2`, 2 frames, unattributable). In that window
     the tick ran the takeover: `Camera.main` → transform →
     **`FindObjectsOfType(CinemachineBrain)`** → `set_enabled`. Same family
     as the proven HUD crash (global enumeration while the game creates
     / destroys objects).
  2. in flight, about 65 s after arming, nothing in the log (the trace of
     that `Player.log` was overwritten). 0.6.0 doubled the off-thread
     `Physics.Raycast` (ground-effect probe + collision ray, every tick):
     these queries race the game's physics step on the main thread.
     Suspect, not proven (an earlier 0.6.0 session flew 19 min without a
     crash).
- Fixes (0.7.0): the brain is taken from the main camera's own
  GameObject (`GetComponent`, proven on speedometer/map), no more global
  search at takeover (the opt-in "cut CameraController" stays the only
  enumeration); ground probe every 4 ticks (~15 Hz, height
  dead-reckoned in between), collision ray only when the drone moved
  ≥ 1 mm.
- To watch: a crash in flight despite this → next step is to turn off
  the world collisions by default (flat floor) until a main-thread
  hook exists.

## Car Lights: how the game drives car lights (scans 2026-11-21)

- Player car root = the GameObject carrying `Prototype.Views.Cars.
  CarLights.CarCrashBlink` (one instance, named after the car:
  `mazdamx5cabrio_90`, `skyliner34`). From it:
  `m_carBehaviour` → `<carModel>k__BackingField` (`CarModel`) →
  `m_carLightsController` (`CarModelSystem.CarLightsController`, a plain
  managed object, not a component: `FindObjectsOfType` sees nothing).
- `CarLightsController`: `SetState(bool, CarLightGroup, bool)`,
  `GetState(CarLightGroup)`, `Blink(int, CarLightGroup)`,
  `SetColor(Nullable<Color>, CarLightType)`, `SetLightColor(
  RealtimeLightAuthoring, Color)`, `SetDuration(float, CarLightGroup)`,
  `ForceUpdateLightSetupDatas()`. Arrays of 7 slots: `m_states`,
  `m_blinkCounters`, `m_timers`, `m_durations` (0.25/0.25/0.25/0.5/0.1/
  0.05), `m_lightsByGroup`, `m_lightsByType` (`List`), `m_lightColorsByType`
  (`Nullable<Color>`, 20 bytes; headlights set, others none).
- Enums: `CarLightGroup` Running 0, Main 1, Brake 2, Turn 3, Reverse 4,
  BackFire 5. `CarLightType` HeadLight 0, TailLight 1, BrakeLight 2,
  ReverseLight 3, Indicator 4, BackFire 5, PoliceFlashLight 6. Static
  `m_lightTypeNames` (17): headlight_l/r, taillight_l/r, brakelight_l/r,
  reverselight_l/r, indicator_lf/rf/lr/rr, backfirelight_0…3,
  policeflashlight.
- MX-5: Main 4 lights, BackFire 1, Turn group EMPTY. skyliner34 (police
  roof): Main 38 (6 headlights + 32 police flash lights), Brake 4, Turn
  EMPTY. The Turn group has no lights on these models: per-side signals
  would need per-light work (`SetLightColor` on `m_lightsByType` items).
- Police bar: `CarX.Street.PoliceLightsController` on the roof part
  (`…/Roof_stock-1(Clone)/lights_top`): `m_first` (1, 0, 0) /
  `m_second` (0, 0.16, 1) colours, `m_colorSpeed` 2, intensities 40/90.
- Game input: `CarLightController.OnLightPerformed` /
  `OnBlinkersPerformed` (a "blinkers" action exists); photo mode has
  `HeadLightsToggle` / `HazardLightsToggle`. Replication:
  `NetworkCarLightsBehaviour.Execute(bool, bool)` (main lights).
- Scan v2 freeze on the skyliner34: the free reference walk (≤ 600
  objects) froze the game; replaced by the fixed path above, no freeze
  since. Free walks over game objects = forbidden on the tick thread.
- Phase 2 (0.2.0, to validate): `SetState` / `Blink` invoked from the
  tick thread (third `SetState` bool unknown, passed false); colours =
  raw write of the `Nullable<Color>` slot + `ForceUpdateLightSetupDatas`
  (SetColor's Nullable argument is not passed through runtime_invoke on
  purpose); police = field writes + `enabled`. Colours / police restored
  on disable.
- 0.2.0 in game: `SetState` (civic, MX-5) and `Blink` (skyliner34) work;
  police roof colour / speed writes work (11 applies, no crash).
  CRASH right after `colour 0 … applied` (MX-5 headlights): raw slot
  write + `ForceUpdateLightSetupDatas()` invoked from the tick thread —
  the rebuild of the light setup off the main thread is the suspect.
  0.3.0: colours are written only (no invoke), marked experimental.
- Replication seen in game: headlight (Main) blink visible to others,
  tail-light blink only on our side (the game sends its main lights
  state, `NetworkCarLightsBehaviour`).
- 0.3.0 flash patterns: Main toggled with `SetState` on phase flips
  (≤ 1 call per flip, 60 Hz tick → ~16 ms steps), Main fade
  (`m_durations[1]`, 0.25 s) set to 0.02 s while running, put back at
  stop with the Main state found at start. Root kept under the third
  exception (AGENTS.md).
- 0.3.0 (user decision 2026-11-21): kept SIMPLE — headlight flash
  patterns only (pattern + speed + delay sliders). Colours (headlights
  and police bar), group toggles and the scan tab were removed; the
  scan findings above stay as the reference.
