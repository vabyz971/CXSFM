//! Headlight flashes, tick side: police-style patterns on the player
//! car's headlights through the GAME'S OWN light controller
//! (`CarModelSystem.CarLightsController.SetState`, Main group).
//!
//! Path (found by the 2026-11-21 scans, docs/field-notes.md): the car
//! root is the GameObject carrying `CarCrashBlink`, then
//! `m_carBehaviour` → `<carModel>k__BackingField` → `m_carLightsController`.
//!
//! ONLINE EXCEPTION (user agreement 2026-11-21, AGENTS.md): the game
//! replicates its headlights state, so other players may see the
//! flashes; the UI warns before the first use.
//!
//! RULE EXCEPTION (user agreement 2026-11-21, AGENTS.md): the car root
//! is KEPT between ticks only while a pattern runs — ONE
//! `FindObjectsOfType` at start, then before EVERY `SetState` it must be
//! readable, alive (`m_CachedPtr`) and of the same class, and the path
//! is re-walked. A failed check stops the pattern. At stop, the Main
//! fade and ON/OFF state go back as found.

use cxsfm_sys::il2cpp::{self, Il2cppApi};
use cxsfm_sys::unity::{self, UnityCache};

type Ptr = *mut std::ffi::c_void;

/// Car root → light controller.
const CONTROLLER_PATH: &[&str] = &["m_carBehaviour", "<carModel>k__BackingField", "m_carLightsController"];
/// `CarLightGroup.Main` (headlights; police bars light with it).
const MAIN: i32 = 1;
/// Fade time of the Main group while a pattern runs (s): crisp flashes.
const FLASH_FADE: f32 = 0.02;

/// Flash pattern: `(on, milliseconds)` steps, looped.
pub(crate) type Steps = Vec<(bool, u32)>;

/// Pattern names (police light bar timings).
pub(crate) const PRESETS: &[&str] = &["DOUBLE", "TRIPLE", "QUAD", "STROBE", "PULSE"];

/// `(flashes per burst, on ms, off ms)` of each preset at speed 1.
const SHAPES: [(u32, u32, u32); 5] = [(2, 70, 70), (3, 50, 50), (4, 40, 40), (1, 60, 60), (1, 500, 500)];

/// Steps of preset `i`: flash timings divided by `speed` (2 = twice as
/// fast), then `delay_ms` of darkness after each burst.
pub(crate) fn pattern(i: usize, speed: f32, delay_ms: u32) -> Steps {
    let (n, on, off) = SHAPES[i.min(SHAPES.len() - 1)];
    let speed = if speed.is_finite() { speed.clamp(0.25, 4.0) } else { 1.0 };
    let scale = |ms: u32| ((ms as f32 / speed).round() as u32).clamp(20, 4000);
    let mut v: Steps = (0..n).flat_map(|_| [(true, scale(on)), (false, scale(off))]).collect();
    if let Some(last) = v.last_mut() {
        last.1 = last.1.saturating_add(delay_ms.min(5000));
    }
    v
}

/// State wanted at `ms` into a looped pattern.
pub(crate) fn phase(steps: &[(bool, u32)], ms: u64) -> bool {
    let total: u64 = steps.iter().map(|(_, d)| u64::from(*d)).sum();
    if total == 0 {
        return false;
    }
    let mut t = ms % total;
    for (on, d) in steps {
        let d = u64::from(*d);
        if t < d {
            return *on;
        }
        t -= d;
    }
    false
}

/// UI → tick request.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    /// Start, or retime the running pattern without restarting it.
    Flash(Steps),
    Stop,
}

/// A running pattern (see the module docs for the kept root).
struct Run {
    steps: Steps,
    start: std::time::Instant,
    root: usize,
    car: String,
    last: Option<bool>,
    orig_fade: Option<f32>,
    orig_on: bool,
}

#[derive(Default)]
pub(crate) struct Ctl {
    crash_klass: usize,
    run: Option<Run>,
}

/// `UnityEngine.Object` or a subclass.
unsafe fn is_unity_object(api: &Il2cppApi, mut k: Ptr) -> bool {
    // SAFETY: caller contract; metadata reads, bounded climb.
    unsafe {
        for _ in 0..64 {
            if il2cpp::class_name(api, k).as_deref() == Some("Object")
                && il2cpp::class_namespace(api, k).as_deref() == Some("UnityEngine")
            {
                return true;
            }
            match il2cpp::class_parent(api, k) {
                Some(p) => k = p,
                None => return false,
            }
        }
    }
    false
}

/// Follow one reference field (target checked readable, and alive when
/// it is a Unity object).
unsafe fn hop(api: &Il2cppApi, cache: &UnityCache, obj: Ptr, field: &str) -> Option<Ptr> {
    // SAFETY: caller checked `obj`; copies only, target re-checked.
    unsafe {
        let k = il2cpp::object_class(api, obj)?;
        let f = il2cpp::find_field(api, k, field)?;
        let mut b = [0u8; 8];
        if !il2cpp::field_get_raw(api, obj, f, &mut b) {
            return None;
        }
        let p = usize::from_le_bytes(b) as Ptr;
        if p.is_null() || !cxsfm_sys::memory::ptr_readable(p as usize, 16) {
            return None;
        }
        let pk = il2cpp::object_class(api, p)?;
        if is_unity_object(api, pk) && unity::object_alive(api, cache, p) != Some(true) {
            return None;
        }
        Some(p)
    }
}

/// Address of element `i` of a managed array field of `obj`, bounds-
/// and readability-checked.
unsafe fn array_slot(api: &Il2cppApi, obj: Ptr, field: &str, i: usize, elem: usize) -> Option<usize> {
    // SAFETY: caller checked `obj`; header and slot checked readable.
    unsafe {
        let (len, hdr) = (api.array_length?, api.array_object_header_size?);
        let k = il2cpp::object_class(api, obj)?;
        let f = il2cpp::find_field(api, k, field)?;
        let mut b = [0u8; 8];
        if !il2cpp::field_get_raw(api, obj, f, &mut b) {
            return None;
        }
        let arr = usize::from_le_bytes(b);
        if arr == 0 || !cxsfm_sys::memory::ptr_readable(arr, 32) || i >= len(arr as Ptr) as usize {
            return None;
        }
        let addr = arr.checked_add(hdr() as usize)?.checked_add(i.checked_mul(elem)?)?;
        cxsfm_sys::memory::ptr_readable(addr, elem).then_some(addr)
    }
}

impl Ctl {
    pub(crate) fn running(&self) -> bool {
        self.run.is_some()
    }

    /// The player car root: ONE `FindObjectsOfType`, active one first.
    unsafe fn find_root(&mut self, api: &Il2cppApi, cache: &UnityCache) -> Option<Ptr> {
        // SAFETY: attached tick thread; every instance alive-checked.
        unsafe {
            if self.crash_klass == 0 {
                let d = il2cpp::domain_checked(api)?;
                self.crash_klass = il2cpp::find_class(api, d, None, "Prototype.Views.Cars.CarLights", "CarCrashBlink")
                    .map_or(0, |k| k as usize);
            }
            if self.crash_klass == 0 {
                return None;
            }
            let alive: Vec<Ptr> = unity::find_objects_of_class(api, cache, self.crash_klass as Ptr)
                .into_iter()
                .filter(|&o| unity::object_alive(api, cache, o) == Some(true))
                .collect();
            alive
                .iter()
                .copied()
                .find(|&o| unity::component_active(api, cache, o) == Some(true))
                .or_else(|| alive.first().copied())
        }
    }

    /// Controller from a kept root, after the full check.
    unsafe fn controller(&self, api: &Il2cppApi, cache: &UnityCache, root: usize) -> Option<Ptr> {
        // SAFETY: readable + alive + same class before any field read.
        unsafe {
            let p = root as Ptr;
            let ok = root != 0
                && cxsfm_sys::memory::ptr_readable(root, 16)
                && unity::object_alive(api, cache, p) == Some(true)
                && il2cpp::object_class(api, p).map(|k| k as usize) == Some(self.crash_klass);
            if !ok {
                return None;
            }
            let mut obj = p;
            for seg in CONTROLLER_PATH {
                obj = hop(api, cache, obj, seg)?;
            }
            Some(obj)
        }
    }

    /// `SetState(bool, CarLightGroup, bool)` on the Main group.
    unsafe fn set_main(api: &Il2cppApi, c: Ptr, on: bool) -> bool {
        // SAFETY: live controller; argument types match the signature.
        unsafe {
            let Some(m) = il2cpp::object_class(api, c).and_then(|k| il2cpp::get_method(api, k, "SetState", 3)) else {
                return false;
            };
            let (mut on, mut g, mut third) = (u8::from(on), MAIN, 0u8);
            let params = [&mut on as *mut u8 as Ptr, &mut g as *mut i32 as Ptr, &mut third as *mut u8 as Ptr];
            il2cpp::invoke_void(api, m, c, &params)
        }
    }

    /// Serve one UI request; returns a note for the app.
    ///
    /// # Safety
    /// Attached tick thread, never during teardown.
    pub(crate) unsafe fn run(&mut self, api: &Il2cppApi, cache: &UnityCache, a: &Action) -> String {
        // SAFETY: caller contract.
        unsafe {
            match a {
                Action::Stop => {
                    self.stop(api, cache);
                    "stopped".into()
                }
                Action::Flash(steps) => {
                    if let Some(r) = self.run.as_mut() {
                        r.steps = steps.clone();
                        return format!("flashing on {}", r.car);
                    }
                    self.start(api, cache, steps.clone())
                }
            }
        }
    }

    unsafe fn start(&mut self, api: &Il2cppApi, cache: &UnityCache, steps: Steps) -> String {
        // SAFETY: caller contract.
        unsafe {
            let Some(root) = self.find_root(api, cache) else { return "player car not found".into() };
            let car = unity::component_gameobject(api, cache, root).map(|g| unity::object_name(api, cache, g)).unwrap_or_default();
            let Some(c) = self.controller(api, cache, root as usize) else { return "light controller not reachable".into() };
            let orig_on = array_slot(api, c, "m_states", MAIN as usize, 1).is_some_and(|a| std::ptr::read_unaligned(a as *const u8) != 0);
            let orig_fade = array_slot(api, c, "m_durations", MAIN as usize, 4).map(|a| {
                let v = std::ptr::read_unaligned(a as *const f32);
                std::ptr::write_unaligned(a as *mut f32, FLASH_FADE);
                v
            });
            cxsfm_api::log_line(&format!("car_lights: flashing started on {car}"));
            self.run = Some(Run { steps, start: std::time::Instant::now(), root: root as usize, car: car.clone(), last: None, orig_fade, orig_on });
            format!("flashing on {car}")
        }
    }

    /// Stop: Main fade and ON/OFF state back as found.
    ///
    /// # Safety
    /// Attached tick thread, never during teardown.
    pub(crate) unsafe fn stop(&mut self, api: &Il2cppApi, cache: &UnityCache) {
        let Some(run) = self.run.take() else { return };
        // SAFETY: same checks as every pattern call.
        unsafe {
            if let Some(c) = self.controller(api, cache, run.root) {
                if let (Some(v), Some(a)) = (run.orig_fade, array_slot(api, c, "m_durations", MAIN as usize, 4)) {
                    std::ptr::write_unaligned(a as *mut f32, v.clamp(0.0, 5.0));
                }
                Self::set_main(api, c, run.orig_on);
            }
        }
        cxsfm_api::log_line(&format!("car_lights: flashing stopped on {}", run.car));
    }

    /// Per tick while a pattern runs: switch Main when the phase flips.
    ///
    /// # Safety
    /// Attached tick thread, never during teardown.
    pub(crate) unsafe fn tick(&mut self, api: &Il2cppApi, cache: &UnityCache) {
        let Some(run) = self.run.as_ref() else { return };
        let want = phase(&run.steps, run.start.elapsed().as_millis() as u64);
        if run.last == Some(want) {
            return;
        }
        let root = run.root;
        // SAFETY: full check before the call.
        unsafe {
            let Some(c) = self.controller(api, cache, root) else {
                cxsfm_api::log_line("car_lights: car gone, flashing stopped");
                self.run = None;
                return;
            };
            if Self::set_main(api, c, want) {
                if let Some(r) = self.run.as_mut() {
                    r.last = Some(want);
                }
            } else {
                cxsfm_api::log_line("car_lights: SetState refused, flashing stopped");
                self.stop(api, cache);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_scale_with_speed_and_delay() {
        let triple = pattern(1, 1.0, 400);
        assert_eq!(triple.len(), 6);
        assert_eq!(triple.iter().map(|(_, d)| d).sum::<u32>(), 300 + 400);
        assert!(phase(&triple, 0) && !phase(&triple, 60) && phase(&triple, 110));
        assert!(!phase(&triple, 600), "dark during the delay");
        assert!(phase(&triple, 700), "loops");
        let fast = pattern(1, 2.0, 0);
        assert_eq!(fast[0], (true, 25));
        assert_eq!(pattern(3, 100.0, 0)[0], (true, 20), "speed and steps clamped");
        assert_eq!(pattern(99, f32::NAN, 99_999).last().unwrap().1, 500 + 5000);
        assert!(!phase(&[], 10));
    }
}
