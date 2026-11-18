//! Live game values (phase 3), tick side.
//!
//! RULE EXCEPTION (user-approved 2026-10-16, see AGENTS.md): the root
//! instance (e.g. `UITachometer`) is KEPT between reads instead of
//! being re-found each time — re-finding means `FindObjectsOfType`
//! (managed call + allocation + an unlocked walk of Unity's native
//! object list) at read rate, the profile that crashed the old gauge.
//! Bounds on the exception:
//! - before EVERY read: root header readable + `m_CachedPtr` alive +
//!   runtime class still the root class (a recycled address holding
//!   another object fails this); every reference hop checked readable
//!   (+ alive for Unity objects);
//! - `FindObjectsOfType` runs ONLY once the instance is gone, at most
//!   every [`MISSING_RETRY_TICKS`] (~5 s). A periodic ~2 s re-find
//!   while driving crashed the game (SIGSEGV while the car moves —
//!   the game streams objects in and out; 2026-10-16), so it is gone;
//! - reads are raw field copies (`il2cpp_field_get_value`): no getter,
//!   no managed code, no allocation, never a write. A `string` value
//!   field is copied out of the managed string (UTF-16 → UTF-8,
//!   capped at [`MAX_TEXT`] characters) and becomes a text source;
//! - SECOND EXCEPTION (user-approved 2026-11-17): "follow the game HUD"
//!   ([`LiveReader::probe_shown`]) calls READ-ONLY Unity getters on the
//!   kept root (`activeInHierarchy`, then `CanvasGroup.alpha` /
//!   `Canvas.enabled` up its parents), at most every
//!   [`SHOWN_EVERY_TICKS`] (~4 Hz), after the same validity checks.
//!   Still never a write, never a search.

use super::bind::is_unity_object;
use super::model::{SourceDef, Values, decode_number, primitive_size, te};
use cxsfm_sys::il2cpp::{self, Il2cppApi};
use cxsfm_sys::unity::UnityCache;
use std::collections::HashMap;

/// Re-find cadence while the root instance is missing (ticks, ~5 s
/// at 60 Hz — same as the speedo/map HUD-root probe).
pub(crate) const MISSING_RETRY_TICKS: u64 = 300;
/// Class lookup retry cadence when a root class is unknown (~10 s).
const CLASS_RETRY_TICKS: u64 = 600;
/// "Is the game's HUD on screen" probe cadence (ticks, ~4 Hz).
pub(crate) const SHOWN_EVERY_TICKS: u64 = 15;
/// Parents climbed by that probe (HUD panel → its canvas root).
const SHOWN_CLIMB: usize = 12;
/// Text sources longer than this are cut (characters).
const MAX_TEXT: usize = 512;

/// One source reading.
enum Reading {
    Num(f32),
    Text(String),
}

type Ptr = *mut std::ffi::c_void;

#[derive(Default)]
struct RootSlot {
    /// Class pointer (process-stable metadata), 0 = not found yet.
    klass: usize,
    class_tried: u64,
    /// Live instance address (the bounded exception), 0 = none.
    inst: usize,
    tried: u64,
}

/// Resolved instance field (class metadata, process-stable).
#[derive(Clone, Copy)]
struct FieldSlot {
    field: usize,
    te: i32,
    size: usize,
    reference: bool,
    /// `System.String` value field (text source).
    string: bool,
}

/// Tick-only reader state (behind a mutex for `Sync`, never contended).
#[derive(Default)]
pub(crate) struct LiveReader {
    roots: HashMap<String, RootSlot>,
    fields: HashMap<(usize, String), Option<FieldSlot>>,
    unity_class: HashMap<usize, bool>,
    /// Last "game HUD shown" probe: `(result, tick)`.
    shown: Option<(Option<bool>, u64)>,
}

/// What the control window shows about live reading.
#[derive(Clone, Default)]
pub(crate) struct LiveStatus {
    /// `(root, instance found)`.
    pub(crate) roots: Vec<(String, bool)>,
    /// `(source, reason)` for sources that produced no value.
    pub(crate) errors: Vec<(String, String)>,
}

impl LiveReader {
    /// Exact short-name class lookup across loaded images (cached).
    unsafe fn find_root_class(api: &Il2cppApi, name: &str) -> Option<Ptr> {
        // SAFETY: attached tick thread; metadata enumeration only.
        unsafe {
            let domain = il2cpp::domain_checked(api)?;
            for img in il2cpp::all_images(api, domain) {
                let n = il2cpp::image_class_count(api, img).unwrap_or(0).min(200_000);
                for i in 0..n {
                    let Some(k) = il2cpp::image_class(api, img, i) else {
                        continue;
                    };
                    if il2cpp::class_name(api, k).as_deref() == Some(name) {
                        return Some(k);
                    }
                }
            }
        }
        None
    }

    /// Keep/refresh the root instance under the bounded-exception rules.
    unsafe fn root(&mut self, api: &Il2cppApi, cache: &UnityCache, name: &str, tick: u64) -> Option<Ptr> {
        let slot = self.roots.entry(name.to_string()).or_default();
        // SAFETY: attached tick thread; see module docs for the rules.
        unsafe {
            if slot.klass == 0 {
                if slot.class_tried != 0 && tick.saturating_sub(slot.class_tried) < CLASS_RETRY_TICKS {
                    return None;
                }
                slot.class_tried = tick.max(1);
                slot.klass = Self::find_root_class(api, name).map(|k| k as usize).unwrap_or(0);
                if slot.klass == 0 {
                    return None;
                }
            }
            if slot.inst == 0 && (slot.tried == 0 || tick.saturating_sub(slot.tried) >= MISSING_RETRY_TICKS) {
                slot.tried = tick.max(1);
                let objs = cxsfm_sys::unity::find_objects_of_class(api, cache, slot.klass as Ptr);
                let alive: Vec<Ptr> = objs
                    .into_iter()
                    .filter(|&o| cxsfm_sys::unity::object_alive(api, cache, o) == Some(true))
                    .collect();
                // Prefer the instance on an active branch (a garage
                // preview may hold a second, hidden tachometer).
                let pick = alive
                    .iter()
                    .copied()
                    .find(|&o| cxsfm_sys::unity::component_active(api, cache, o) == Some(true))
                    .or_else(|| alive.first().copied());
                slot.inst = pick.map(|p| p as usize).unwrap_or(0);
                if slot.inst != 0 {
                    cxsfm_api::log_line(&format!("hud: {name} trouvé ({} vivant(s))", alive.len()));
                }
            }
            if slot.inst == 0 {
                return None;
            }
            let p = slot.inst as Ptr;
            let valid = cxsfm_sys::memory::ptr_readable(slot.inst, 16)
                && cxsfm_sys::unity::object_alive(api, cache, p) == Some(true)
                && il2cpp::object_class(api, p).map(|k| k as usize) == Some(slot.klass);
            if !valid {
                // Gone (scene change): the next re-find waits for the
                // missing-retry window, counted from now.
                cxsfm_api::log_line(&format!("hud: {name} perdu, nouvelle recherche dans ~5 s"));
                slot.inst = 0;
                slot.tried = tick.max(1);
                return None;
            }
            Some(p)
        }
    }

    /// Is the game's own HUD on screen? Probes every kept root instance
    /// (already found by [`read_all`](Self::read_all)) at most every
    /// [`SHOWN_EVERY_TICKS`]; in between the last answer is served.
    /// `Some(true)` = at least one root shown, `Some(false)` = every
    /// probed root hidden (phone, cinematic, garage…), `None` = unknown
    /// (no root, getters missing) — callers must not hide on `None`.
    ///
    /// # Safety
    /// Attached tick thread, never during teardown.
    pub(crate) unsafe fn probe_shown(&mut self, api: &Il2cppApi, cache: &UnityCache, tick: u64) -> Option<bool> {
        if let Some((r, at)) = self.shown
            && tick.saturating_sub(at) < SHOWN_EVERY_TICKS
        {
            return r;
        }
        let mut any_shown = false;
        let mut any_hidden = false;
        for slot in self.roots.values() {
            if slot.inst == 0 {
                continue;
            }
            let p = slot.inst as Ptr;
            // SAFETY: same validity gate as `root` before any call;
            // getters only (second exception, module docs).
            let r = unsafe {
                let valid = cxsfm_sys::memory::ptr_readable(slot.inst, 16)
                    && cxsfm_sys::unity::object_alive(api, cache, p) == Some(true)
                    && il2cpp::object_class(api, p).map(|k| k as usize) == Some(slot.klass);
                if valid { cxsfm_sys::unity::ui_shown(api, cache, p, SHOWN_CLIMB) } else { None }
            };
            match r {
                Some(true) => any_shown = true,
                Some(false) => any_hidden = true,
                None => {}
            }
        }
        let r = if any_shown {
            Some(true)
        } else if any_hidden {
            Some(false)
        } else {
            None
        };
        if self.shown.map(|(old, _)| old) != Some(r) && r.is_some() {
            cxsfm_api::log_line(&format!("hud: HUD du jeu {}", if r == Some(true) { "affiché" } else { "masqué" }));
        }
        self.shown = Some((r, tick));
        r
    }

    unsafe fn field(&mut self, api: &Il2cppApi, cls: Ptr, name: &str) -> Option<FieldSlot> {
        let key = (cls as usize, name.to_string());
        if let Some(cached) = self.fields.get(&key) {
            return *cached;
        }
        // SAFETY: caller contract; metadata reads only.
        let slot = unsafe {
            il2cpp::find_field(api, cls, name)
                .and_then(|f| il2cpp::field_info(api, f))
                .filter(|d| !d.is_static)
                .and_then(|d| {
                    let vt_generic = d.type_enum == te::GENERICINST
                        && il2cpp::class_is_valuetype(api, d.type_class) == Some(true);
                    let reference = matches!(d.type_enum, te::CLASS | te::OBJECT)
                        || (d.type_enum == te::GENERICINST && !vt_generic);
                    let size = if reference {
                        Some(8)
                    } else if d.type_enum == te::VALUETYPE {
                        il2cpp::class_value_size(api, d.type_class)
                    } else {
                        primitive_size(d.type_enum)
                    }?;
                    let string = d.type_enum == te::STRING;
                    (size <= 8).then_some(FieldSlot { field: d.field as usize, te: d.type_enum, size, reference, string })
                })
        };
        self.fields.insert(key, slot);
        slot
    }

    unsafe fn is_unity(&mut self, api: &Il2cppApi, cls: Ptr) -> bool {
        // SAFETY: caller contract.
        *self.unity_class.entry(cls as usize).or_insert_with(|| unsafe { is_unity_object(api, cls) })
    }

    /// One source: hop the reference chain, read the value field.
    unsafe fn read_source(
        &mut self,
        api: &Il2cppApi,
        cache: &UnityCache,
        root: Ptr,
        s: &SourceDef,
    ) -> Result<Reading, String> {
        let mut obj = root;
        // SAFETY: every hop checked readable (+ alive when Unity).
        unsafe {
            for seg in &s.refs {
                let cls = il2cpp::object_class(api, obj).ok_or_else(|| format!("objet illisible avant `{seg}`"))?;
                let f = self
                    .field(api, cls, seg)
                    .filter(|f| f.reference)
                    .ok_or_else(|| format!("`{seg}` : pas une référence lisible"))?;
                let mut buf = [0u8; 8];
                if !il2cpp::field_get_raw(api, obj, f.field as Ptr, &mut buf) {
                    return Err(format!("lecture de `{seg}` impossible"));
                }
                let next = usize::from_le_bytes(buf) as Ptr;
                if next.is_null() {
                    return Err(format!("`{seg}` est null"));
                }
                let next_cls = il2cpp::object_class(api, next).ok_or_else(|| format!("`{seg}` illisible"))?;
                if self.is_unity(api, next_cls) && cxsfm_sys::unity::object_alive(api, cache, next) != Some(true) {
                    return Err(format!("`{seg}` : objet Unity détruit"));
                }
                obj = next;
            }
            let cls = il2cpp::object_class(api, obj).ok_or("objet illisible")?;
            let f = self
                .field(api, cls, &s.field)
                .filter(|f| !f.reference)
                .ok_or_else(|| format!("`{}` : champ numérique ou texte introuvable", s.field))?;
            let mut buf = [0u8; 8];
            if !il2cpp::field_get_raw(api, obj, f.field as Ptr, &mut buf) {
                return Err(format!("lecture de `{}` impossible", s.field));
            }
            if f.string {
                let p = usize::from_le_bytes(buf) as Ptr;
                if p.is_null() {
                    return Ok(Reading::Text(String::new()));
                }
                if !cxsfm_sys::memory::ptr_readable(p as usize, 32) {
                    return Err(format!("`{}` : texte illisible", s.field));
                }
                let t: String = il2cpp::read_string(api, p).unwrap_or_default().chars().take(MAX_TEXT).collect();
                return Ok(Reading::Text(t));
            }
            let raw = decode_number(f.te, &buf[..f.size]).ok_or_else(|| format!("`{}` : type non numérique", s.field))?;
            Ok(Reading::Num(raw * s.scale + s.offset))
        }
    }

    /// Read every source once (tick thread). Missing roots/sources are
    /// simply absent from the returned values.
    ///
    /// # Safety
    /// Attached tick thread, never during teardown (the tick skips mod
    /// updates then).
    pub(crate) unsafe fn read_all(
        &mut self,
        api: &Il2cppApi,
        cache: &UnityCache,
        sources: &[SourceDef],
        tick: u64,
    ) -> (Values, LiveStatus) {
        let mut values = Values::default();
        let mut status = LiveStatus::default();
        let mut live_roots: Vec<(String, Option<Ptr>)> = Vec::new();
        // SAFETY: forwarded caller contract.
        unsafe {
            for s in sources {
                if !live_roots.iter().any(|(n, _)| n == &s.root) {
                    let r = self.root(api, cache, &s.root, tick);
                    status.roots.push((s.root.clone(), r.is_some()));
                    live_roots.push((s.root.clone(), r));
                }
                let Some(root) = live_roots.iter().find(|(n, _)| n == &s.root).and_then(|(_, r)| *r) else {
                    continue;
                };
                match self.read_source(api, cache, root, s) {
                    Ok(Reading::Num(v)) => values.set(&s.name, v),
                    Ok(Reading::Text(t)) => values.set_text(&s.name, t),
                    Err(e) => status.errors.push((s.name.clone(), e)),
                }
            }
        }
        (values, status)
    }
}
