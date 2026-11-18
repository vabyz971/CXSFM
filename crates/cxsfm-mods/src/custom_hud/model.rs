//! HUD layouts (TOML) + live values + pure helpers. No Unity, no IO:
//! everything here is unit-tested.
//!
//! A config holds named `[sources]` (game values, bound by field path
//! as found with the Explorer tab) and any number of `[[hud]]` blocks;
//! each HUD is a box anchored on the screen and drawn from
//! `[[hud.widget]]` entries (`bar` bound to a source, with bounds that
//! are numbers or sources; `text` with `{source}` placeholders).
//! Parsing is tolerant like the save files: a bad widget/key is
//! skipped with a warning, only a TOML syntax error rejects the whole
//! file (the last good layout then stays on screen).

use egui::Color32;

/// Schema version written in the example file.
pub(crate) const SCHEMA_VERSION: i64 = 2;

/// Default repaint rate while a HUD is visible (frames per second).
pub(crate) const DEFAULT_FPS: u32 = 30;

/// Screen anchor of a HUD box (the box corner/edge matching the
/// anchor sits on that screen point, then `offset` shifts it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "top_left" => Anchor::TopLeft,
            "top" => Anchor::Top,
            "top_right" => Anchor::TopRight,
            "left" => Anchor::Left,
            "center" => Anchor::Center,
            "right" => Anchor::Right,
            "bottom_left" => Anchor::BottomLeft,
            "bottom" => Anchor::Bottom,
            "bottom_right" => Anchor::BottomRight,
            _ => return None,
        })
    }

    /// Horizontal / vertical factors (0 = left/top, 1 = right/bottom).
    pub(crate) fn factors(self) -> (f32, f32) {
        match self {
            Anchor::TopLeft => (0.0, 0.0),
            Anchor::Top => (0.5, 0.0),
            Anchor::TopRight => (1.0, 0.0),
            Anchor::Left => (0.0, 0.5),
            Anchor::Center => (0.5, 0.5),
            Anchor::Right => (1.0, 0.5),
            Anchor::BottomLeft => (0.0, 1.0),
            Anchor::Bottom => (0.5, 1.0),
            Anchor::BottomRight => (1.0, 1.0),
        }
    }
}

/// A bar bound: a constant or a named source (per-car ranges).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Bound {
    Num(f32),
    Src(String),
}

impl Bound {
    pub(crate) fn eval(&self, v: &Values) -> Option<f32> {
        match self {
            Bound::Num(x) => Some(*x),
            Bound::Src(name) => v.get(name),
        }
    }
}

/// Text alignment relative to the widget `pos`. `Justify` (labels
/// with a `max_width` only) spreads each wrapped line to both edges;
/// it is placed like `Left`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
    Justify,
}

/// Primitive shape of a [`Widget::Shape`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ShapeKind {
    Rect,
    Ellipse,
    Line,
}

impl ShapeKind {
    /// TOML `type` of the widget.
    pub(crate) fn key(self) -> &'static str {
        match self {
            ShapeKind::Rect => "rect",
            ShapeKind::Ellipse => "ellipse",
            ShapeKind::Line => "line",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Widget {
    /// Horizontal fill bar. `segments = 0` is a continuous fill; the
    /// fill turns `redline_color` past `redline`. Not drawn while its
    /// source or a bound is unavailable. `from_right`: the fill grows
    /// from the right edge back to the value's position (the value
    /// lands at the same spot either way).
    Bar {
        source: String,
        from_right: bool,
        /// Degrees clockwise around `pos` (the bar's top-left corner).
        rotation: f32,
        opacity: f32,
        /// Segmented bars: height fraction of the first / last segment
        /// (bottom-aligned ramp), `taper_curve` > 1 = flat then steep.
        taper: Option<[f32; 2]>,
        taper_curve: f32,
        min: Bound,
        max: Bound,
        redline: Option<Bound>,
        pos: [f32; 2],
        size: [f32; 2],
        segments: u32,
        color: Color32,
        redline_color: Color32,
        track_color: Color32,
    },
    /// Circle / arc (ring or filled disc/pie). Angles in degrees,
    /// 0 = top, clockwise; `rotation` shifts both ends. Without a
    /// source it is a static shape in `color`; with one, `track_color`
    /// draws the whole arc and `color` the part up to the value
    /// (`from_end`: from `end` back to the value), redline like `Bar`.
    Arc {
        source: Option<String>,
        min: Bound,
        max: Bound,
        redline: Option<Bound>,
        from_end: bool,
        pos: [f32; 2],
        radius: f32,
        thickness: f32,
        start: f32,
        end: f32,
        rotation: f32,
        filled: bool,
        color: Color32,
        track_color: Color32,
        redline_color: Color32,
        opacity: f32,
    },
    /// Needle from `inner` to `length` (radii) around the centre
    /// `pos`, pointing at the value's angle between `start` and `end`;
    /// optional `tail` past the centre. Turns `redline_color` at or
    /// past `redline`.
    Needle {
        source: String,
        min: Bound,
        max: Bound,
        redline: Option<Bound>,
        pos: [f32; 2],
        start: f32,
        end: f32,
        rotation: f32,
        length: f32,
        inner: f32,
        tail: f32,
        width: f32,
        color: Color32,
        redline_color: Color32,
        opacity: f32,
    },
    /// Dial graduations on a circle around `pos`: `count` major
    /// intervals split in `minor` sub-intervals, ticks pointing inward
    /// from `radius`, optional numeric labels `label_min..label_max`.
    Ticks {
        pos: [f32; 2],
        radius: f32,
        start: f32,
        end: f32,
        rotation: f32,
        /// `None` = auto: one major per label unit.
        count: Option<u32>,
        minor: u32,
        major_length: f32,
        minor_length: f32,
        major_width: f32,
        minor_width: f32,
        color: Color32,
        minor_color: Color32,
        labels: bool,
        label_min: f32,
        /// Number or source (e.g. max RPM in thousands), + margin.
        label_max: Bound,
        label_margin: f32,
        label_decimals: usize,
        label_radius: Option<f32>,
        label_size: f32,
        label_color: Color32,
        opacity: f32,
    },
    /// Text with `{source}` / `{source:N}` placeholders. `rotation`
    /// turns it around `pos` (its alignment point).
    Text {
        text: String,
        pos: [f32; 2],
        size: f32,
        align: Align,
        color: Color32,
        mono: bool,
        rotation: f32,
        opacity: f32,
        /// Italic-like lean in degrees (positive = leans right).
        skew: f32,
        /// Halo radius in px (0 = none), colour defaults to `color`.
        glow: f32,
        glow_color: Option<Color32>,
    },
    /// Full text widget: template (numbers and text sources), length
    /// limits, case, font family, faux bold, outline, halo, background,
    /// letter spacing and wrapping. Not drawn while a placeholder is
    /// unresolved and `hide_unresolved` is set.
    Label {
        text: String,
        trim: TrimSpec,
        font: FontKind,
        bold: bool,
        size: f32,
        align: Align,
        color: Color32,
        pos: [f32; 2],
        rotation: f32,
        opacity: f32,
        skew: f32,
        letter_spacing: f32,
        line_height: Option<f32>,
        /// Wrap width (0 = one line).
        max_width: f32,
        outline: f32,
        outline_color: Color32,
        glow: f32,
        glow_color: Option<Color32>,
        background: Option<Color32>,
        padding: [f32; 2],
        corner: f32,
    },
    /// Primitive shape. `rect` (rounded `corner`) and `ellipse`
    /// (inscribed in the box) fill `pos..pos + size` and turn around
    /// their centre; `line` goes from `pos` to `pos + size` and turns
    /// around `pos`. `fill = None` = outline only; `stroke` 0 = no
    /// outline (a line's `stroke` is its thickness).
    Shape {
        kind: ShapeKind,
        pos: [f32; 2],
        size: [f32; 2],
        rotation: f32,
        corner: f32,
        fill: Option<Color32>,
        stroke: f32,
        stroke_color: Color32,
        opacity: f32,
    },
}

/// Font family of a `label`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FontKind {
    /// Rajdhani (the menu font).
    Sans,
    /// Fixed width (digits that do not "dance").
    Mono,
    /// PT Serif.
    Serif,
    /// Bebas Neue (condensed capitals).
    Title,
}

/// Letter case applied to a `label` text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Case {
    Keep,
    Upper,
    Lower,
}

/// How a `label` shortens its text (characters, not bytes).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TrimSpec {
    /// Dropped from the start / end first (fixed prefixes, units…).
    pub(crate) skip_start: usize,
    pub(crate) skip_end: usize,
    /// Then at most this many characters (0 = no limit)…
    pub(crate) max_chars: usize,
    /// …keeping the end instead of the start.
    pub(crate) keep_end: bool,
    /// Marker added on the cut side when the limit cut something.
    pub(crate) ellipsis: String,
    pub(crate) case: Case,
    /// Strip surrounding spaces / line breaks (`trim = true`).
    pub(crate) trim_spaces: bool,
    /// Rich-text tags of the game's TMP labels (`<color=…>`, `<b>`…)
    /// removed (`strip_tags = true`).
    pub(crate) strip_tags: bool,
}

impl Default for TrimSpec {
    fn default() -> Self {
        Self {
            skip_start: 0,
            skip_end: 0,
            max_chars: 0,
            keep_end: false,
            ellipsis: String::new(),
            case: Case::Keep,
            trim_spaces: true,
            strip_tags: true,
        }
    }
}

/// `<…>` rich-text tags removed (unclosed `<` kept as text).
pub(crate) fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        match rest[open..].find('>') {
            Some(close) => rest = &rest[open + close + 1..],
            None => {
                out.push_str(&rest[open..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Apply a `label`'s limits to its resolved text.
pub(crate) fn shape_text(s: &str, t: &TrimSpec) -> String {
    let s = if t.strip_tags { strip_tags(s) } else { s.to_string() };
    let s = if t.trim_spaces { s.trim().to_string() } else { s };
    let chars: Vec<char> = s.chars().collect();
    let lo = t.skip_start.min(chars.len());
    let hi = chars.len().saturating_sub(t.skip_end).max(lo);
    let mut body: Vec<char> = chars[lo..hi].to_vec();
    // Skipping may expose spaces at the cut ("LAP 3/5" → " 3/5").
    if t.trim_spaces {
        while body.first().is_some_and(|c| c.is_whitespace()) {
            body.remove(0);
        }
        while body.last().is_some_and(|c| c.is_whitespace()) {
            body.pop();
        }
    }
    if t.max_chars > 0 && body.len() > t.max_chars {
        let mark: Vec<char> = t.ellipsis.chars().collect();
        let keep = t.max_chars.saturating_sub(mark.len()).max(1).min(body.len());
        body = if t.keep_end {
            mark.into_iter().chain(body[body.len() - keep..].iter().copied()).collect()
        } else {
            body[..keep].iter().copied().chain(mark).collect()
        };
    }
    let out: String = body.into_iter().collect();
    match t.case {
        Case::Keep => out,
        Case::Upper => out.to_uppercase(),
        Case::Lower => out.to_lowercase(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hud {
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) anchor: Anchor,
    pub(crate) offset: [f32; 2],
    /// Box size before `scale` (widget coordinates live inside it).
    pub(crate) size: [f32; 2],
    pub(crate) scale: f32,
    pub(crate) opacity: f32,
    pub(crate) background: Color32,
    /// Hide while no game value is available (menus, loading).
    pub(crate) hide_when_missing: bool,
    /// Hide while the game hides its own HUD (phone, cinematic camera,
    /// garage, dealership…): see `live::LiveReader::probe_shown`.
    pub(crate) follow_game_hud: bool,
    /// Shown only while this `[states]` entry (or source, non-zero) is
    /// active; empty = always.
    pub(crate) show_if: String,
    /// Hidden while this `[states]` entry (or source, non-zero) is
    /// active; empty = never.
    pub(crate) hide_if: String,
    pub(crate) widgets: Vec<Placed>,
    /// Position of this `[[hud]]` in the file (editor writes).
    pub(crate) index: usize,
    /// Length of its `[[hud.widget]]` array in the file (skipped
    /// widgets included): the index a new widget gets.
    pub(crate) slots: usize,
}

/// A widget plus its shared-colour hook: while the named `[states]`
/// entry is active, the widget's main colour becomes `color`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub(crate) w: Widget,
    pub(crate) alert: Option<Alert>,
    /// Position in the HUD's `[[hud.widget]]` array (editor writes).
    pub(crate) index: usize,
    /// `name = "…"`: free label to find the widget in the editor
    /// (empty = none). Never drawn.
    pub(crate) name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Alert {
    pub(crate) state: String,
    pub(crate) color: Color32,
}

/// Named condition shared by any number of widgets (`[states]`):
/// active while `source >= above` and/or `source <= below` (bounds are
/// numbers or sources; neither = active while the value is non-zero),
/// optionally blinking at `blink` Hz.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StateDef {
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) above: Option<Bound>,
    pub(crate) below: Option<Bound>,
    pub(crate) blink: f32,
}

impl StateDef {
    /// Whether the state shows at time `t` (seconds; blink phase).
    pub(crate) fn active(&self, v: &Values, t: f64) -> bool {
        let Some(x) = v.get(&self.source) else {
            return false;
        };
        let above = match &self.above {
            Some(b) => match b.eval(v) {
                Some(lim) => x >= lim,
                None => return false,
            },
            None => true,
        };
        let below = match &self.below {
            Some(b) => match b.eval(v) {
                Some(lim) => x <= lim,
                None => return false,
            },
            None => true,
        };
        let on = if self.above.is_none() && self.below.is_none() { x != 0.0 } else { above && below };
        if !on || !(self.blink > 0.0) || !t.is_finite() {
            return on;
        }
        ((t * f64::from(self.blink) * 2.0).floor() as i64).rem_euclid(2) == 0
    }
}

/// `show_if` / `hide_if` condition `name`: a `[states]` entry (no
/// blink), else a value read as "non-zero". `None` = unknown name or no
/// value yet.
pub(crate) fn condition(name: &str, states: &[StateDef], v: &Values) -> Option<bool> {
    if let Some(s) = states.iter().find(|s| s.name == name) {
        return v.get(&s.source).map(|_| s.active(v, f64::NAN));
    }
    v.get(name).map(|x| x != 0.0)
}

/// Whether HUD `h` shows this frame. `game_hud` = the game's own HUD
/// visibility (`None` = unknown → not hidden by it).
pub(crate) fn hud_visible(h: &Hud, states: &[StateDef], v: &Values, game_hud: Option<bool>) -> bool {
    if h.hide_when_missing && v.is_empty() {
        return false;
    }
    if h.follow_game_hud && game_hud == Some(false) {
        return false;
    }
    if !h.show_if.is_empty() && condition(&h.show_if, states, v) != Some(true) {
        return false;
    }
    if !h.hide_if.is_empty() && condition(&h.hide_if, states, v) == Some(true) {
        return false;
    }
    true
}

/// Copy of `w` with its main colour replaced (alert): fill/needle/text
/// colour; ticks recolour marks and labels. Tracks and redline colours
/// keep their own meaning.
pub(crate) fn with_main_color(w: &Widget, c: Color32) -> Widget {
    let mut w = w.clone();
    match &mut w {
        Widget::Bar { color, .. }
        | Widget::Arc { color, .. }
        | Widget::Needle { color, .. }
        | Widget::Text { color, .. }
        | Widget::Label { color, .. } => *color = c,
        Widget::Ticks { color, minor_color, label_color, .. } => {
            *color = c;
            *minor_color = c;
            *label_color = c;
        }
        Widget::Shape { fill: Some(fill), .. } => *fill = c,
        Widget::Shape { fill: None, stroke_color, .. } => *stroke_color = c,
    }
    w
}

/// Where values come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
    /// Read the game through `[sources]` (phase 3).
    Live,
    /// Synthetic loop (layout work without driving).
    Demo,
}

/// One named game value: `Root/ref/…/field`, then `raw * scale + offset`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceDef {
    pub(crate) name: String,
    /// Root class short name (found with `FindObjectsOfType`).
    pub(crate) root: String,
    /// Reference fields walked from the root, then the value field.
    pub(crate) refs: Vec<String>,
    pub(crate) field: String,
    pub(crate) scale: f32,
    pub(crate) offset: f32,
}

impl SourceDef {
    /// `"Root/a/b/field"` → root + refs + field (at least root/field).
    pub(crate) fn from_path(name: &str, path: &str, scale: f32, offset: f32) -> Option<Self> {
        let parts: Vec<&str> = path.split('/').map(str::trim).collect();
        if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
            return None;
        }
        Some(SourceDef {
            name: name.to_string(),
            root: parts[0].to_string(),
            refs: parts[1..parts.len() - 1].iter().map(|s| s.to_string()).collect(),
            field: parts[parts.len() - 1].to_string(),
            scale,
            offset,
        })
    }
}

/// Source computed from another one: linear remap of `from` from
/// `[in0, in1]` to `[out0, out1]` (bounds are numbers or sources).
/// `clamp` (default) keeps the result inside the output range; without
/// it the line extends past both ends (e.g. revs above the redline).
/// `round` > 0 snaps the result to a multiple (digital tach steps).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DerivedDef {
    pub(crate) name: String,
    pub(crate) from: String,
    pub(crate) input: [Bound; 2],
    pub(crate) output: [Bound; 2],
    pub(crate) clamp: bool,
    pub(crate) round: f32,
}

/// Linear remap `x: [i0, i1] → [o0, o1]`, optionally clamped and
/// snapped. A degenerate input range yields `None`.
pub(crate) fn remap(x: f32, i0: f32, i1: f32, o0: f32, o1: f32, clamp: bool, round: f32) -> Option<f32> {
    let span = i1 - i0;
    if !(span.abs() > f32::EPSILON) || !x.is_finite() {
        return None;
    }
    let mut t = (x - i0) / span;
    if clamp {
        t = t.clamp(0.0, 1.0);
    }
    let mut y = o0 + (o1 - o0) * t;
    if round > 0.0 {
        y = (y / round).round() * round;
    }
    y.is_finite().then_some(y)
}

/// Add every derived source to `v` (missing inputs = left out).
/// TOML tables come key-sorted, so declaration order is lost: run
/// passes until nothing new resolves (chains work in any order).
pub(crate) fn apply_derived(v: &mut Values, defs: &[DerivedDef]) {
    let mut done = vec![false; defs.len()];
    for _ in 0..=defs.len() {
        let mut progress = false;
        for (d, done) in defs.iter().zip(done.iter_mut()) {
            if *done {
                continue;
            }
            let (Some(x), Some(i0), Some(i1), Some(o0), Some(o1)) = (
                v.get(&d.from),
                d.input[0].eval(v),
                d.input[1].eval(v),
                d.output[0].eval(v),
                d.output[1].eval(v),
            ) else {
                continue;
            };
            // Degenerate input range: resolved as "unavailable".
            *done = true;
            progress = true;
            if let Some(y) = remap(x, i0, i1, o0, o1, d.clamp, d.round) {
                v.set(&d.name, y);
            }
        }
        if !progress {
            break;
        }
    }
}

/// Height fraction of segment `i` of `n` on a taper ramp `[a, b]`
/// shaped by `curve` (1 = linear).
pub(crate) fn segment_height(i: u32, n: u32, taper: [f32; 2], curve: f32) -> f32 {
    let t = if n <= 1 { 1.0 } else { i as f32 / (n - 1) as f32 };
    let t = t.clamp(0.0, 1.0).powf(curve.max(0.01));
    (taper[0] + (taper[1] - taper[0]) * t).clamp(0.0, 1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HudConfig {
    pub(crate) fps: u32,
    pub(crate) mode: Mode,
    pub(crate) sources: Vec<SourceDef>,
    pub(crate) derived: Vec<DerivedDef>,
    pub(crate) states: Vec<StateDef>,
    pub(crate) huds: Vec<Hud>,
}

/// One frame of named values: numbers, plus texts read from string
/// fields (game UI labels). Small (a handful of entries): a linear
/// scan beats a map here. `speed_mph` derives from `speed` (km/h).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Values {
    pub(crate) nums: Vec<(String, f32)>,
    pub(crate) texts: Vec<(String, String)>,
}

impl Values {
    pub(crate) fn get(&self, name: &str) -> Option<f32> {
        if let Some((_, v)) = self.nums.iter().find(|(n, _)| n == name) {
            return Some(*v);
        }
        if name == "speed_mph" {
            return self.get("speed").map(|kmh| kmh * 0.621_371);
        }
        None
    }

    pub(crate) fn set(&mut self, name: &str, v: f32) {
        match self.nums.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = v,
            None => self.nums.push((name.to_string(), v)),
        }
    }

    /// Text source (string field).
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        self.texts.iter().find(|(n, _)| n == name).map(|(_, t)| t.as_str())
    }

    pub(crate) fn set_text(&mut self, name: &str, t: String) {
        match self.texts.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = t,
            None => self.texts.push((name.to_string(), t)),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.nums.is_empty() && self.texts.is_empty()
    }
}

/// `R` / `N` / `1`…
pub(crate) fn gear_label(gear: i32) -> String {
    match gear {
        g if g < 0 => "R".to_string(),
        0 => "N".to_string(),
        g => g.to_string(),
    }
}

/// Fill `{name}` (0 decimals; `gear` as R/N/1…) and `{name:N}`
/// (N decimals, max 6); a text source is inserted as is. Unknown or
/// unavailable names stay literal (a typo stays visible on screen).
pub(crate) fn format_template(t: &str, v: &Values) -> String {
    if !t.contains('{') {
        return t.to_string();
    }
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &after[..close];
        let (name, decimals) = match inner.split_once(':') {
            Some((n, d)) => (n, d.parse::<usize>().ok().map(|d| d.min(6))),
            None => (inner, None),
        };
        match v.get(name) {
            Some(x) if name == "gear" && decimals.is_none() => out.push_str(&gear_label(x.round() as i32)),
            Some(x) => out.push_str(&format!("{:.*}", decimals.unwrap_or(0), x)),
            None if v.text(name).is_some() => out.push_str(v.text(name).unwrap_or_default()),
            None => {
                out.push('{');
                out.push_str(inner);
                out.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Fill fraction 0..=1 (degenerate ranges and NaN read as empty).
pub(crate) fn bar_fraction(v: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if !(span > 0.0) || !v.is_finite() {
        return 0.0;
    }
    ((v - min) / span).clamp(0.0, 1.0)
}

/// Point on a circle: angle in degrees, 0 = top, clockwise (screen
/// y grows downward).
pub(crate) fn arc_point(center: [f32; 2], radius: f32, deg: f32) -> [f32; 2] {
    let a = deg.to_radians();
    [center[0] + radius * a.sin(), center[1] - radius * a.cos()]
}

/// Polyline along an arc from `a0` to `a1` (degrees, either order),
/// ~3° per step, at least 2 points; spans clamp to one full turn.
pub(crate) fn arc_points(center: [f32; 2], radius: f32, a0: f32, a1: f32) -> Vec<[f32; 2]> {
    let span = (a1 - a0).clamp(-360.0, 360.0);
    if !span.is_finite() || !radius.is_finite() {
        return Vec::new();
    }
    let steps = ((span.abs() / 3.0).ceil() as usize).clamp(1, 120);
    (0..=steps)
        .map(|i| arc_point(center, radius, a0 + span * i as f32 / steps as f32))
        .collect()
}

/// Rotate `p` around `pivot` by `deg` degrees clockwise (screen).
pub(crate) fn rotate_about(p: [f32; 2], pivot: [f32; 2], deg: f32) -> [f32; 2] {
    if deg == 0.0 || !deg.is_finite() {
        return p;
    }
    let (s, c) = deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - pivot[0], p[1] - pivot[1]);
    [pivot[0] + dx * c - dy * s, pivot[1] + dx * s + dy * c]
}

/// One graduation: its angle and, for major ticks, its index (0 =
/// first major at `start`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tick {
    pub(crate) angle: f32,
    pub(crate) major: Option<u32>,
}

/// Graduations from `start` to `end`: `count + 1` majors, `minor - 1`
/// minors between consecutive majors.
pub(crate) fn tick_layout(start: f32, end: f32, count: u32, minor: u32) -> Vec<Tick> {
    let count = count.clamp(1, 100);
    let minor = minor.clamp(1, 20);
    let steps = count * minor;
    (0..=steps)
        .map(|i| Tick {
            angle: start + (end - start) * i as f32 / steps as f32,
            major: (i % minor == 0).then_some(i / minor),
        })
        .collect()
}

/// Effective `(count, label_max)` of a ticks widget this frame:
/// `label_max` (number or source) + margin; auto count = one major per
/// label unit (clamped 1..=100). `None` while a source is missing.
pub(crate) fn ticks_range(
    count: Option<u32>,
    label_min: f32,
    label_max: &Bound,
    margin: f32,
    v: &Values,
) -> Option<(u32, f32)> {
    let hi = label_max.eval(v)? + margin;
    if !hi.is_finite() {
        return None;
    }
    let n = match count {
        Some(n) => n,
        None => ((hi - label_min).abs().round() as u32).clamp(1, 100),
    };
    Some((n, hi))
}

/// Label of major tick `i` of `count`: linear `lo..=hi`.
pub(crate) fn tick_label(i: u32, count: u32, lo: f32, hi: f32, decimals: usize) -> String {
    let t = i as f32 / count.max(1) as f32;
    format!("{:.*}", decimals, lo + (hi - lo) * t)
}

/// Demo source: a looping launch (6 upshifts, then a short idle at N),
/// in the same units as the live `UITachometer` values (km/h, RPM as
/// the dial fill amount with its own min/max). Pure function of time.
pub(crate) fn demo_values(t: f64) -> Values {
    const GEAR_S: f64 = 1.5;
    const GEARS: i32 = 6;
    const IDLE_S: f64 = 1.5;
    const TOPS: [f32; 6] = [60.0, 95.0, 130.0, 165.0, 200.0, 240.0];
    const MIN_FILL: f32 = 0.1;
    const MAX_FILL: f32 = 0.9;
    let period = GEAR_S * GEARS as f64 + IDLE_S;
    let p = if t.is_finite() { t.rem_euclid(period) } else { 0.0 };
    let (speed, k, gear) = if p >= GEAR_S * GEARS as f64 {
        (0.0, 0.05, 0)
    } else {
        let idx = (p / GEAR_S) as usize;
        let k = 0.35 + 0.6 * ((p - idx as f64 * GEAR_S) / GEAR_S) as f32;
        (TOPS[idx.min(5)] * k, k, idx as i32 + 1)
    };
    let mut v = Values::default();
    v.set("speed", speed);
    v.set("gear", gear as f32);
    v.set("max_gear", GEARS as f32);
    v.set("rpm", MIN_FILL + (MAX_FILL - MIN_FILL) * k);
    v.set("rpm_min", MIN_FILL);
    v.set("rpm_max", MAX_FILL);
    v.set("redline", MIN_FILL + (MAX_FILL - MIN_FILL) * 0.85);
    v
}

fn num(v: &toml::Value) -> Option<f32> {
    v.as_float()
        .map(|f| f as f32)
        .or_else(|| v.as_integer().map(|i| i as f32))
        .filter(|f| f.is_finite())
}

fn pair(v: &toml::Value) -> Option<[f32; 2]> {
    let a = v.as_array()?;
    if a.len() != 2 {
        return None;
    }
    Some([num(&a[0])?, num(&a[1])?])
}

fn bound(v: &toml::Value) -> Option<Bound> {
    num(v).map(Bound::Num).or_else(|| v.as_str().map(|s| Bound::Src(s.to_string())))
}

/// `#RRGGBB` or `#RRGGBBAA` (alpha unmultiplied, like CSS).
pub(crate) fn parse_color(s: &str) -> Option<Color32> {
    let h = s.strip_prefix('#')?;
    if !h.is_ascii() || (h.len() != 6 && h.len() != 8) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    let a = if h.len() == 8 { byte(6)? } else { 255 };
    Some(Color32::from_rgba_unmultiplied(byte(0)?, byte(2)?, byte(4)?, a))
}

/// Typed field reader: absent → default, mistyped → default + warning.
struct Fields<'a> {
    t: &'a toml::Table,
    ctx: String,
    warnings: &'a mut Vec<String>,
}

impl Fields<'_> {
    fn warn(&mut self, key: &str) {
        self.warnings.push(format!("{}: `{key}` invalide, ignoré", self.ctx));
    }
    fn get<T>(&mut self, key: &str, def: T, f: impl Fn(&toml::Value) -> Option<T>) -> T {
        match self.t.get(key) {
            None => def,
            Some(v) => match f(v) {
                Some(x) => x,
                None => {
                    self.warn(key);
                    def
                }
            },
        }
    }
    fn f32(&mut self, key: &str, def: f32) -> f32 {
        self.get(key, def, num)
    }
    fn pair(&mut self, key: &str, def: [f32; 2]) -> [f32; 2] {
        self.get(key, def, pair)
    }
    fn color(&mut self, key: &str, def: Color32) -> Color32 {
        self.get(key, def, |v| v.as_str().and_then(parse_color))
    }
    fn bool(&mut self, key: &str, def: bool) -> bool {
        self.get(key, def, |v| v.as_bool())
    }
    fn str(&mut self, key: &str, def: &str) -> String {
        self.get(key, def.to_string(), |v| v.as_str().map(str::to_string))
    }
    fn bound(&mut self, key: &str, def: Bound) -> Bound {
        self.get(key, def, bound)
    }
}

fn parse_widget(t: &toml::Table, ctx: String, warnings: &mut Vec<String>) -> Option<Widget> {
    let mut f = Fields { t, ctx, warnings };
    let kind = f.str("type", "");
    match kind.as_str() {
        "bar" => {
            let source = f.str("source", "");
            if source.is_empty() {
                f.warnings.push(format!("{}: `source` manquante, widget ignoré", f.ctx));
                return None;
            }
            let redline = match f.t.get("redline") {
                None => None,
                Some(v) => match bound(v) {
                    Some(b) => Some(b),
                    None => {
                        f.warn("redline");
                        None
                    }
                },
            };
            let from_right = match f.str("fill", "left").as_str() {
                "left" => false,
                "right" => true,
                _ => {
                    f.warn("fill");
                    false
                }
            };
            Some(Widget::Bar {
                source,
                from_right,
                rotation: f.f32("rotation", 0.0),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
                taper: f.t.get("taper").and_then(|v| match pair(v) {
                    Some([a, b]) => Some([a.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]),
                    None => {
                        f.warnings.push(format!("{}: `taper` invalide ([début, fin] attendu), ignoré", f.ctx));
                        None
                    }
                }),
                taper_curve: f.f32("taper_curve", 1.0).clamp(0.1, 10.0),
                min: f.bound("min", Bound::Num(0.0)),
                max: f.bound("max", Bound::Num(1.0)),
                redline,
                pos: f.pair("pos", [0.0, 0.0]),
                size: f.pair("size", [200.0, 8.0]),
                segments: f.f32("segments", 0.0).clamp(0.0, 200.0) as u32,
                color: f.color("color", Color32::WHITE),
                redline_color: f.color("redline_color", Color32::from_rgb(0xE0, 0x30, 0x30)),
                track_color: f.color("track_color", Color32::from_white_alpha(40)),
            })
        }
        "arc" => {
            let source = match f.t.get("source") {
                None => None,
                Some(v) => match v.as_str() {
                    Some(s) if !s.is_empty() => Some(s.to_string()),
                    _ => {
                        f.warn("source");
                        None
                    }
                },
            };
            let redline = match f.t.get("redline") {
                None => None,
                Some(v) => match bound(v) {
                    Some(b) => Some(b),
                    None => {
                        f.warn("redline");
                        None
                    }
                },
            };
            let from_end = match f.str("fill", "start").as_str() {
                "start" => false,
                "end" => true,
                _ => {
                    f.warn("fill");
                    false
                }
            };
            Some(Widget::Arc {
                source,
                min: f.bound("min", Bound::Num(0.0)),
                max: f.bound("max", Bound::Num(1.0)),
                redline,
                from_end,
                pos: f.pair("pos", [50.0, 50.0]),
                radius: f.f32("radius", 50.0).clamp(1.0, 2000.0),
                thickness: f.f32("thickness", 6.0).clamp(0.5, 1000.0),
                start: f.f32("start", -135.0),
                end: f.f32("end", 135.0),
                rotation: f.f32("rotation", 0.0),
                filled: f.bool("filled", false),
                color: f.color("color", Color32::WHITE),
                track_color: f.color("track_color", Color32::from_white_alpha(40)),
                redline_color: f.color("redline_color", Color32::from_rgb(0xE0, 0x30, 0x30)),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
            })
        }
        "needle" => {
            let source = f.str("source", "");
            if source.is_empty() {
                f.warnings.push(format!("{}: `source` manquante, widget ignoré", f.ctx));
                return None;
            }
            let redline = match f.t.get("redline") {
                None => None,
                Some(v) => match bound(v) {
                    Some(b) => Some(b),
                    None => {
                        f.warn("redline");
                        None
                    }
                },
            };
            Some(Widget::Needle {
                source,
                min: f.bound("min", Bound::Num(0.0)),
                max: f.bound("max", Bound::Num(1.0)),
                redline,
                pos: f.pair("pos", [50.0, 50.0]),
                start: f.f32("start", -135.0),
                end: f.f32("end", 135.0),
                rotation: f.f32("rotation", 0.0),
                length: f.f32("length", 50.0).clamp(0.0, 2000.0),
                inner: f.f32("inner", 0.0).clamp(0.0, 2000.0),
                tail: f.f32("tail", 0.0).clamp(0.0, 2000.0),
                width: f.f32("width", 3.0).clamp(0.5, 200.0),
                color: f.color("color", Color32::WHITE),
                redline_color: f.color("redline_color", Color32::from_rgb(0xE0, 0x30, 0x30)),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
            })
        }
        "ticks" => {
            let count = match f.t.get("count") {
                None => Some(8),
                Some(v) if v.as_str() == Some("auto") => None,
                Some(v) => match num(v) {
                    Some(x) => Some(x.clamp(1.0, 100.0) as u32),
                    None => {
                        f.warn("count");
                        Some(8)
                    }
                },
            };
            let label_radius = match f.t.get("label_radius") {
                None => None,
                Some(v) => match num(v) {
                    Some(x) => Some(x),
                    None => {
                        f.warn("label_radius");
                        None
                    }
                },
            };
            let color = f.color("color", Color32::from_white_alpha(160));
            Some(Widget::Ticks {
                pos: f.pair("pos", [50.0, 50.0]),
                radius: f.f32("radius", 50.0).clamp(1.0, 2000.0),
                start: f.f32("start", -135.0),
                end: f.f32("end", 135.0),
                rotation: f.f32("rotation", 0.0),
                count,
                minor: f.f32("minor", 4.0).clamp(1.0, 20.0) as u32,
                major_length: f.f32("major_length", 10.0).clamp(0.0, 500.0),
                minor_length: f.f32("minor_length", 5.0).clamp(0.0, 500.0),
                major_width: f.f32("major_width", 2.0).clamp(0.5, 50.0),
                minor_width: f.f32("minor_width", 1.0).clamp(0.5, 50.0),
                minor_color: f.color("minor_color", color),
                color,
                labels: f.bool("labels", true),
                label_min: f.f32("label_min", 0.0),
                label_max: f.bound("label_max", Bound::Num(count.unwrap_or(8) as f32)),
                label_margin: f.f32("label_margin", 0.0),
                label_decimals: f.f32("label_decimals", 0.0).clamp(0.0, 6.0) as usize,
                label_radius,
                label_size: f.f32("label_size", 14.0).clamp(4.0, 300.0),
                label_color: f.color("label_color", Color32::from_white_alpha(160)),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
            })
        }
        "text" => {
            let align = match f.str("align", "left").as_str() {
                "left" => Align::Left,
                "center" => Align::Center,
                "right" => Align::Right,
                _ => {
                    f.warn("align");
                    Align::Left
                }
            };
            Some(Widget::Text {
                text: f.str("text", ""),
                pos: f.pair("pos", [0.0, 0.0]),
                size: f.f32("size", 16.0).clamp(4.0, 300.0),
                align,
                color: f.color("color", Color32::WHITE),
                mono: f.bool("mono", false),
                rotation: f.f32("rotation", 0.0),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
                skew: f.f32("skew", 0.0).clamp(-45.0, 45.0),
                glow: f.f32("glow", 0.0).clamp(0.0, 40.0),
                glow_color: f.t.get("glow_color").and_then(|v| match v.as_str().and_then(parse_color) {
                    Some(c) => Some(c),
                    None => {
                        f.warnings.push(format!("{}: `glow_color` invalide, ignoré", f.ctx));
                        None
                    }
                }),
            })
        }
        "label" => {
            let align = match f.str("align", "left").as_str() {
                "left" => Align::Left,
                "center" => Align::Center,
                "right" => Align::Right,
                "justify" => Align::Justify,
                _ => {
                    f.warn("align");
                    Align::Left
                }
            };
            let font = match f.str("font", "sans").as_str() {
                "sans" => FontKind::Sans,
                "mono" => FontKind::Mono,
                "serif" => FontKind::Serif,
                "title" => FontKind::Title,
                _ => {
                    f.warn("font");
                    FontKind::Sans
                }
            };
            let case = match f.str("case", "keep").as_str() {
                "keep" => Case::Keep,
                "upper" => Case::Upper,
                "lower" => Case::Lower,
                _ => {
                    f.warn("case");
                    Case::Keep
                }
            };
            let keep_end = match f.str("keep", "start").as_str() {
                "start" => false,
                "end" => true,
                _ => {
                    f.warn("keep");
                    false
                }
            };
            // `source = "name"` is shorthand for `text = "{name}"`.
            let source = f.str("source", "");
            let text = match (f.str("text", ""), source.is_empty()) {
                (t, true) => t,
                (t, false) if t.is_empty() => format!("{{{source}}}"),
                (t, false) => {
                    f.warnings.push(format!("{}: `text` et `source` donnés, `source` ignoré", f.ctx));
                    t
                }
            };
            let count = |f: &mut Fields, k: &str| f.f32(k, 0.0).clamp(0.0, 10_000.0) as usize;
            let trim = TrimSpec {
                skip_start: count(&mut f, "skip_start"),
                skip_end: count(&mut f, "skip_end"),
                max_chars: count(&mut f, "max_chars"),
                keep_end,
                ellipsis: f.str("ellipsis", "…"),
                case,
                trim_spaces: f.bool("trim", true),
                strip_tags: f.bool("strip_tags", true),
            };
            let opt_color = |f: &mut Fields, k: &str| {
                f.t.get(k).and_then(|v| match v.as_str().and_then(parse_color) {
                    Some(c) => Some(c),
                    None => {
                        f.warnings.push(format!("{}: `{k}` invalide, ignoré", f.ctx));
                        None
                    }
                })
            };
            let color = f.color("color", Color32::WHITE);
            Some(Widget::Label {
                text,
                trim,
                font,
                bold: f.bool("bold", false),
                size: f.f32("size", 16.0).clamp(4.0, 300.0),
                align,
                color,
                pos: f.pair("pos", [0.0, 0.0]),
                rotation: f.f32("rotation", 0.0),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
                skew: f.f32("skew", 0.0).clamp(-45.0, 45.0),
                letter_spacing: f.f32("letter_spacing", 0.0).clamp(-20.0, 100.0),
                line_height: f.t.get("line_height").and_then(num).map(|v| v.clamp(4.0, 600.0)),
                max_width: f.f32("max_width", 0.0).clamp(0.0, 10_000.0),
                outline: f.f32("outline", 0.0).clamp(0.0, 20.0),
                outline_color: f.color("outline_color", Color32::BLACK),
                glow: f.f32("glow", 0.0).clamp(0.0, 40.0),
                glow_color: opt_color(&mut f, "glow_color"),
                background: opt_color(&mut f, "background"),
                padding: f.pair("padding", [4.0, 2.0]),
                corner: f.f32("corner", 0.0).clamp(0.0, 100.0),
            })
        }
        "rect" | "ellipse" | "line" => {
            let kind = match kind.as_str() {
                "rect" => ShapeKind::Rect,
                "ellipse" => ShapeKind::Ellipse,
                _ => ShapeKind::Line,
            };
            let line = kind == ShapeKind::Line;
            // `fill = "none"` (or absent on a line) = outline only.
            let fill = match f.t.get("fill") {
                None if line => None,
                None => Some(Color32::WHITE),
                Some(v) if v.as_str() == Some("none") => None,
                Some(v) => match v.as_str().and_then(parse_color) {
                    Some(c) => Some(c),
                    None => {
                        f.warn("fill");
                        if line { None } else { Some(Color32::WHITE) }
                    }
                },
            };
            Some(Widget::Shape {
                kind,
                pos: f.pair("pos", [0.0, 0.0]),
                size: f.pair("size", if line { [100.0, 0.0] } else { [100.0, 40.0] }),
                rotation: f.f32("rotation", 0.0),
                corner: f.f32("corner", 0.0).clamp(0.0, 1000.0),
                fill,
                stroke: f.f32("stroke", if line { 2.0 } else { 0.0 }).clamp(0.0, 200.0),
                stroke_color: f.color("stroke_color", Color32::WHITE),
                opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
            })
        }
        other => {
            f.warnings.push(format!("{}: type `{other}` inconnu, widget ignoré", f.ctx));
            None
        }
    }
}

/// One widget from a `[[hud.widget]]`-like table (editor: new widgets
/// are built from the very keys written to the file). Warnings dropped.
pub(crate) fn widget_from_table(t: &toml::Table) -> Option<Widget> {
    let mut warnings = Vec::new();
    parse_widget(t, String::new(), &mut warnings)
}

/// Outline of a rect (rounded `corner`) or ellipse filling `min..max`,
/// turned `deg` clockwise around its centre (convex, clockwise points).
pub(crate) fn shape_outline(kind: ShapeKind, min: [f32; 2], max: [f32; 2], corner: f32, deg: f32) -> Vec<[f32; 2]> {
    let (x0, x1) = (min[0].min(max[0]), min[0].max(max[0]));
    let (y0, y1) = (min[1].min(max[1]), min[1].max(max[1]));
    let c = [(x0 + x1) * 0.5, (y0 + y1) * 0.5];
    let (hw, hh) = ((x1 - x0) * 0.5, (y1 - y0) * 0.5);
    let mut pts = Vec::new();
    match kind {
        ShapeKind::Ellipse => {
            for i in 0..48 {
                let a = (i as f32 / 48.0) * std::f32::consts::TAU;
                pts.push([c[0] + hw * a.sin(), c[1] - hh * a.cos()]);
            }
        }
        _ => {
            let r = corner.clamp(0.0, hw.min(hh));
            if r <= 0.0 {
                pts = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            } else {
                // Corner centres clockwise from top-right, 8 steps each.
                let corners = [([x1 - r, y0 + r], 0.0f32), ([x1 - r, y1 - r], 90.0), ([x0 + r, y1 - r], 180.0), ([x0 + r, y0 + r], 270.0)];
                for (cc, a0) in corners {
                    for k in 0..=8 {
                        let a = (a0 + 90.0 * k as f32 / 8.0).to_radians();
                        pts.push([cc[0] + r * a.sin(), cc[1] - r * a.cos()]);
                    }
                }
            }
        }
    }
    if deg != 0.0 {
        for q in &mut pts {
            *q = rotate_about(*q, c, deg);
        }
    }
    pts
}

/// `[sources]`: `name = "Root/…/field"` or
/// `name = { path = "…", scale = 1.0, offset = 0.0 }`.
fn parse_sources(root: &toml::Table, warnings: &mut Vec<String>) -> (Vec<SourceDef>, Vec<DerivedDef>) {
    let mut out = Vec::new();
    let mut derived = Vec::new();
    let Some(table) = root.get("sources") else {
        return (out, derived);
    };
    let Some(table) = table.as_table() else {
        warnings.push("`sources` doit être une table, ignoré".into());
        return (out, derived);
    };
    for (name, v) in table {
        let def = match v {
            toml::Value::String(path) => SourceDef::from_path(name, path, 1.0, 0.0),
            // Derived: { from = "rpm", in = [a, b], out = [c, d] }
            toml::Value::Table(t) if t.contains_key("from") => {
                let two = |key: &str| -> Option<[Bound; 2]> {
                    let a = t.get(key)?.as_array()?;
                    if a.len() != 2 {
                        return None;
                    }
                    Some([bound(&a[0])?, bound(&a[1])?])
                };
                match (t.get("from").and_then(|f| f.as_str()), two("in"), two("out")) {
                    (Some(from), Some(input), Some(output)) => {
                        let mut f = Fields { t, ctx: format!("source `{name}`"), warnings };
                        let clamp = f.bool("clamp", true);
                        let round = f.f32("round", 0.0).max(0.0);
                        derived.push(DerivedDef {
                            name: name.clone(),
                            from: from.to_string(),
                            input,
                            output,
                            clamp,
                            round,
                        })
                    }
                    _ => warnings.push(format!(
                        "source `{name}` : dérivée attendue {{ from = \"…\", in = [a, b], out = [c, d] }}, ignorée"
                    )),
                }
                continue;
            }
            toml::Value::Table(t) => {
                let mut f = Fields { t, ctx: format!("source `{name}`"), warnings };
                let path = f.str("path", "");
                let scale = f.f32("scale", 1.0);
                let offset = f.f32("offset", 0.0);
                SourceDef::from_path(name, &path, scale, offset)
            }
            _ => None,
        };
        match def {
            Some(d) => out.push(d),
            None => warnings.push(format!("source `{name}` : chemin `Classe/…/champ` attendu, ignorée")),
        }
    }
    (out, derived)
}

/// `[states]`: `name = { source = "rpm", above = "redline", below = …,
/// blink = 4.0 }`.
fn parse_states(root: &toml::Table, warnings: &mut Vec<String>) -> Vec<StateDef> {
    let mut out = Vec::new();
    let Some(table) = root.get("states") else {
        return out;
    };
    let Some(table) = table.as_table() else {
        warnings.push("`states` doit être une table, ignoré".into());
        return out;
    };
    for (name, v) in table {
        let Some(t) = v.as_table() else {
            warnings.push(format!("état `{name}` : table {{ source = …, above = … }} attendue, ignoré"));
            continue;
        };
        let mut f = Fields { t, ctx: format!("état `{name}`"), warnings };
        let source = f.str("source", "");
        if source.is_empty() {
            f.warnings.push(format!("état `{name}` : `source` manquante, ignoré"));
            continue;
        }
        let opt_bound = |f: &mut Fields, key: &str| match f.t.get(key) {
            None => None,
            Some(v) => match bound(v) {
                Some(b) => Some(b),
                None => {
                    f.warn(key);
                    None
                }
            },
        };
        let above = opt_bound(&mut f, "above");
        let below = opt_bound(&mut f, "below");
        out.push(StateDef {
            name: name.clone(),
            source,
            above,
            below,
            blink: f.f32("blink", 0.0).clamp(0.0, 30.0),
        });
    }
    out
}

/// Parse a whole `custom_hud.toml`. `Err` = syntax error (keep the previous
/// layout); `Ok` carries the per-key warnings.
pub(crate) fn parse_config(text: &str) -> Result<(HudConfig, Vec<String>), String> {
    let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.message().to_string())?;
    let mut warnings = Vec::new();
    // Tolerant reader (same policy as saves.toml): a mismatch warns.
    if let Some(v) = root.get("version").and_then(|v| v.as_integer()) {
        if v != SCHEMA_VERSION {
            warnings.push(format!("version {v} (attendue {SCHEMA_VERSION}), lecture quand même"));
        }
    }
    let fps = match root.get("fps").and_then(num) {
        Some(f) => (f as u32).clamp(5, 60),
        None => DEFAULT_FPS,
    };
    let mode = match root.get("mode").and_then(|v| v.as_str()) {
        None | Some("live") => Mode::Live,
        Some("demo") => Mode::Demo,
        Some(other) => {
            warnings.push(format!("mode `{other}` inconnu (live | demo), live utilisé"));
            Mode::Live
        }
    };
    let (sources, derived) = parse_sources(&root, &mut warnings);
    let states = parse_states(&root, &mut warnings);
    let mut huds = Vec::new();
    let list = root.get("hud").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    for (i, h) in list.iter().enumerate() {
        let Some(t) = h.as_table() else {
            warnings.push(format!("hud #{}: pas une table, ignoré", i + 1));
            continue;
        };
        let mut f = Fields { t, ctx: format!("hud #{}", i + 1), warnings: &mut warnings };
        let name = f.str("name", &format!("hud {}", i + 1));
        f.ctx = format!("hud `{name}`");
        let anchor_s = f.str("anchor", "bottom_right");
        let anchor = Anchor::parse(&anchor_s).unwrap_or_else(|| {
            f.warn("anchor");
            Anchor::BottomRight
        });
        let mut hud = Hud {
            enabled: f.bool("enabled", true),
            anchor,
            offset: f.pair("offset", [0.0, 0.0]),
            size: f.pair("size", [300.0, 100.0]),
            scale: f.f32("scale", 1.0).clamp(0.1, 10.0),
            opacity: f.f32("opacity", 1.0).clamp(0.0, 1.0),
            background: f.color("background", Color32::TRANSPARENT),
            hide_when_missing: f.bool("hide_when_missing", true),
            follow_game_hud: f.bool("follow_game_hud", true),
            show_if: f.str("show_if", "").trim().to_string(),
            hide_if: f.str("hide_if", "").trim().to_string(),
            widgets: Vec::new(),
            index: i,
            slots: 0,
            name,
        };
        let ctx = f.ctx.clone();
        let widgets = t.get("widget").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        hud.slots = widgets.len();
        for (j, w) in widgets.iter().enumerate() {
            let wctx = format!("{ctx} widget #{}", j + 1);
            match w.as_table() {
                Some(wt) => {
                    // Shared-colour hook, common to every widget type.
                    let alert = match wt.get("alert").and_then(|a| a.as_str()) {
                        Some(state) => {
                            if !states.iter().any(|s| s.name == state) {
                                warnings.push(format!("{wctx}: état `{state}` absent de [states]"));
                            }
                            let mut f = Fields { t: wt, ctx: wctx.clone(), warnings: &mut warnings };
                            let color = f.color("alert_color", Color32::from_rgb(0xE0, 0x30, 0x30));
                            Some(Alert { state: state.to_string(), color })
                        }
                        None => None,
                    };
                    if let Some(w) = parse_widget(wt, wctx, &mut warnings) {
                        let name = wt.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                        hud.widgets.push(Placed { w, alert, index: j, name });
                    }
                }
                None => warnings.push(format!("{wctx}: pas une table, ignoré")),
            }
        }
        for cond in [&hud.show_if, &hud.hide_if] {
            let known = cond.is_empty()
                || states.iter().any(|s| &s.name == cond)
                || sources.iter().any(|s| &s.name == cond)
                || derived.iter().any(|d| &d.name == cond);
            if !known {
                warnings.push(format!("{ctx}: condition `{cond}` absente de [states] / [sources]"));
            }
        }
        huds.push(hud);
    }
    if mode == Mode::Live && sources.is_empty() && !huds.is_empty() {
        warnings.push(
            "mode live sans [sources] : aucune valeur, HUD masqués (ajoute [sources] ou supprime custom_hud.toml pour régénérer l'exemple)"
                .into(),
        );
    }
    Ok((HudConfig { fps, mode, sources, derived, states, huds }, warnings))
}

/// Example written on first enable when no `custom_hud.toml` exists.
pub(crate) const DEFAULT_CONFIG: &str = r##"# CXSFM — HUD personnalisés (rechargé à chaud : enregistre, regarde en jeu).
#
# mode = "live" lit le jeu via [sources] ; "demo" anime des valeurs
# factices (pour travailler la mise en page sans rouler).
#
# [sources] : nom = "Classe/réf/…/champ" (chemins trouvés avec l'onglet
# Explorateur ; survole un champ pour copier son chemin), ou
# nom = { path = "…", scale = 1.0, offset = 0.0 } → valeur*scale+offset.
# `speed_mph` est dérivée de `speed` (km/h) automatiquement.
#
# Plusieurs [[hud]] possibles. Chaque HUD est une boîte `size` (avant
# `scale`) posée sur un coin/bord de l'écran (`anchor` : top_left, top,
# top_right, left, center, right, bottom_left, bottom, bottom_right),
# décalée de `offset` (px). Les widgets se placent DANS la boîte (`pos`).
# `hide_when_missing` (défaut true) cache le HUD hors course (menus).
# `follow_game_hud` (défaut true) le cache quand le jeu cache son propre
# HUD (phone, caméra cinématique, garage, concessionnaire…).
# `show_if = "état"` : visible seulement quand cet état [states] (ou une
# source non nulle) est actif ; `hide_if = "état"` : caché quand il l'est.
#
# Widgets :
#   type = "bar"  : source = nom, min / max / redline = nombre OU nom de
#                   source, segments (0 = continu), fill = "left" (défaut)
#                   | "right" (remplit depuis le bord droit jusqu'à la
#                   valeur), color, redline_color, track_color
#   type = "arc"  : cercle / arc. pos = centre, radius, thickness (largeur
#                   de l'anneau), start / end en degrés (0 = haut, sens
#                   horaire ; 0→360 = cercle complet, -90→90 = demi),
#                   rotation, filled = true (disque / part pleine),
#                   color, track_color, opacity. Optionnel : source +
#                   min / max / redline / redline_color comme une barre,
#                   fill = "start" (défaut) | "end".
#   type = "text" : text avec {nom} (0 décimale ; {gear} → R/N/1…) ou
#                   {nom:2} (2 décimales), size, align = "left" | "center"
#                   | "right", mono, color
#   type = "needle" / "ticks" : aiguille et graduations de cadran.
#   type = "rect" / "ellipse" / "line" : formes (pos, size, corner, fill
#                   ou "none", stroke, stroke_color).
#   Onglet « Éditeur » du mod : déplace / aligne / ajoute à la souris,
#   Enregistrer n'écrit que les clés modifiées (commentaires gardés).
#   Tous les widgets : pos, rotation (degrés, 0 = haut, sens horaire),
#   opacity, alert = "état" + alert_color (couleur partagée, [states]),
#   name = "…" (libellé pour retrouver le widget dans l'éditeur). Doc complète + exemple de compteur à aiguille :
#   crates/cxsfm-mods/src/custom_hud/README.md du dépôt CXSFM.
# Couleurs : "#RRGGBB" ou "#RRGGBBAA".

version = 2
fps = 30
mode = "live"

[sources]
speed = "UITachometer/m_currentSpeed"
gear = "UITachometer/m_gear"
max_gear = "UITachometer/m_maxGear"
rpm = "UITachometer/m_rpmFillImage/m_FillAmount"
rpm_min = "UITachometer/m_minRpmFillAmount"
rpm_max = "UITachometer/m_maxRpmFillAmount"
# m_readZoneRpm se mesure depuis l'AUTRE bout de la jauge : 1 - valeur.
redline = { path = "UITachometer/m_readZoneRpm", scale = -1.0, offset = 1.0 }

[[hud]]
name = "GT minimal"
enabled = true
anchor = "bottom_right"
offset = [-48.0, -48.0]
size = [320.0, 120.0]
scale = 1.0
opacity = 1.0
background = "#00000000"

  [[hud.widget]]
  type = "bar"
  source = "rpm"
  min = "rpm_min"
  max = "rpm_max"
  redline = "redline"
  pos = [0.0, 0.0]
  size = [320.0, 6.0]
  color = "#FFFFFF"
  redline_color = "#E03030"
  track_color = "#FFFFFF28"

  [[hud.widget]]
  type = "text"
  text = "{gear}"
  pos = [0.0, 18.0]
  size = 56
  mono = true
  color = "#F5C518"

  [[hud.widget]]
  type = "text"
  text = "{speed}"
  pos = [320.0, 12.0]
  size = 64
  align = "right"
  mono = true

  [[hud.widget]]
  type = "text"
  text = "km/h"
  pos = [320.0, 84.0]
  size = 16
  align = "right"
  color = "#FFFFFFA0"

# Deuxième HUD (désactivé) : passe `enabled` à true pour l'essayer.
[[hud]]
name = "Bandeau"
enabled = false
anchor = "top"
offset = [0.0, 24.0]
size = [240.0, 40.0]
background = "#000000A0"

  [[hud.widget]]
  type = "bar"
  source = "rpm"
  min = "rpm_min"
  max = "rpm_max"
  redline = "redline"
  segments = 20
  pos = [8.0, 6.0]
  size = [224.0, 8.0]

  [[hud.widget]]
  type = "text"
  text = "{gear}/{max_gear}  ·  {speed} km/h"
  pos = [120.0, 18.0]
  size = 16
  align = "center"
"##;

// --- Field explorer (phase 2): pure decoding + view data ---------------------

/// `Il2CppTypeEnum` values the explorer understands.
pub(crate) mod te {
    pub(crate) const BOOLEAN: i32 = 0x02;
    pub(crate) const CHAR: i32 = 0x03;
    pub(crate) const I1: i32 = 0x04;
    pub(crate) const U1: i32 = 0x05;
    pub(crate) const I2: i32 = 0x06;
    pub(crate) const U2: i32 = 0x07;
    pub(crate) const I4: i32 = 0x08;
    pub(crate) const U4: i32 = 0x09;
    pub(crate) const I8: i32 = 0x0a;
    pub(crate) const U8: i32 = 0x0b;
    pub(crate) const R4: i32 = 0x0c;
    pub(crate) const R8: i32 = 0x0d;
    pub(crate) const STRING: i32 = 0x0e;
    pub(crate) const PTR: i32 = 0x0f;
    pub(crate) const VALUETYPE: i32 = 0x11;
    pub(crate) const CLASS: i32 = 0x12;
    pub(crate) const ARRAY: i32 = 0x14;
    pub(crate) const GENERICINST: i32 = 0x15;
    pub(crate) const I: i32 = 0x18;
    pub(crate) const U: i32 = 0x19;
    pub(crate) const OBJECT: i32 = 0x1c;
    pub(crate) const SZARRAY: i32 = 0x1d;
}

/// Payload size of a primitive / pointer-sized type (`None` = not a
/// fixed-size primitive: value types ask the runtime instead).
pub(crate) fn primitive_size(t: i32) -> Option<usize> {
    Some(match t {
        te::BOOLEAN | te::I1 | te::U1 => 1,
        te::CHAR | te::I2 | te::U2 => 2,
        te::I4 | te::U4 | te::R4 => 4,
        te::I8 | te::U8 | te::R8 | te::I | te::U | te::PTR => 8,
        te::STRING | te::CLASS | te::OBJECT | te::SZARRAY | te::ARRAY => 8,
        _ => return None,
    })
}

/// C#-style name of a primitive (`None` = use the class name).
pub(crate) fn primitive_name(t: i32) -> Option<&'static str> {
    Some(match t {
        te::BOOLEAN => "bool",
        te::CHAR => "char",
        te::I1 => "sbyte",
        te::U1 => "byte",
        te::I2 => "short",
        te::U2 => "ushort",
        te::I4 => "int",
        te::U4 => "uint",
        te::I8 => "long",
        te::U8 => "ulong",
        te::R4 => "float",
        te::R8 => "double",
        te::STRING => "string",
        te::I => "nint",
        te::U => "nuint",
        te::PTR => "ptr",
        _ => return None,
    })
}

/// Reference-typed payload (a pointer to another managed object).
pub(crate) fn is_reference(t: i32) -> bool {
    matches!(t, te::STRING | te::CLASS | te::OBJECT | te::SZARRAY | te::ARRAY)
}

fn le<const N: usize>(b: &[u8]) -> Option<[u8; N]> {
    b.get(..N)?.try_into().ok()
}

/// Display a numeric primitive payload (`None` = not numeric).
pub(crate) fn decode_primitive(t: i32, b: &[u8]) -> Option<String> {
    Some(match t {
        te::BOOLEAN => (b.first()? != &0).to_string(),
        te::CHAR => char::from_u32(u16::from_le_bytes(le(b)?) as u32)
            .map(|c| format!("'{c}'"))
            .unwrap_or_else(|| "?".into()),
        te::I1 => (b.first()?.cast_signed()).to_string(),
        te::U1 => b.first()?.to_string(),
        te::I2 => i16::from_le_bytes(le(b)?).to_string(),
        te::U2 => u16::from_le_bytes(le(b)?).to_string(),
        te::I4 => i32::from_le_bytes(le(b)?).to_string(),
        te::U4 => u32::from_le_bytes(le(b)?).to_string(),
        te::I8 | te::I => i64::from_le_bytes(le(b)?).to_string(),
        te::U8 | te::U => u64::from_le_bytes(le(b)?).to_string(),
        te::R4 => format!("{:.3}", f32::from_le_bytes(le(b)?)),
        te::R8 => format!("{:.3}", f64::from_le_bytes(le(b)?)),
        te::PTR => format!("{:#x}", u64::from_le_bytes(le(b)?)),
        _ => return None,
    })
}

/// Numeric reading of a payload for live sources: primitives (bool,
/// ints, floats) and small value types (enums) as integers. `None` for
/// references and wider structs.
pub(crate) fn decode_number(t: i32, b: &[u8]) -> Option<f32> {
    Some(match t {
        te::BOOLEAN => f32::from(*b.first()? != 0),
        te::I1 => f32::from(b.first()?.cast_signed()),
        te::U1 => f32::from(*b.first()?),
        te::I2 | te::CHAR => f32::from(i16::from_le_bytes(le(b)?)),
        te::U2 => f32::from(u16::from_le_bytes(le(b)?)),
        te::I4 => i32::from_le_bytes(le(b)?) as f32,
        te::U4 => u32::from_le_bytes(le(b)?) as f32,
        te::I8 | te::I => i64::from_le_bytes(le(b)?) as f32,
        te::U8 | te::U => u64::from_le_bytes(le(b)?) as f32,
        te::R4 => f32::from_le_bytes(le(b)?),
        te::R8 => f64::from_le_bytes(le(b)?) as f32,
        te::VALUETYPE => match b.len() {
            1 => f32::from(b[0]),
            2 => f32::from(i16::from_le_bytes([b[0], b[1]])),
            4 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
            8 => i64::from_le_bytes(le(b)?) as f32,
            _ => return None,
        },
        _ => return None,
    })
    .filter(|x| x.is_finite())
}

/// Display a value-type payload: known Unity structs as floats, small
/// payloads (enums, packed ints) as an integer, else leading hex.
pub(crate) fn decode_struct(class_name: &str, b: &[u8]) -> String {
    let floats = |n: usize| -> Option<String> {
        let v: Option<Vec<String>> = (0..n)
            .map(|i| le::<4>(b.get(i * 4..)?).map(|x| format!("{:.3}", f32::from_le_bytes(x))))
            .collect();
        v.map(|v| format!("({})", v.join(", ")))
    };
    let known = match class_name {
        "Vector2" => floats(2),
        "Vector3" => floats(3),
        "Vector4" | "Quaternion" | "Color" => floats(4),
        _ => None,
    };
    if let Some(s) = known {
        return s;
    }
    match b.len() {
        1 => b[0].to_string(),
        2 => i16::from_le_bytes([b[0], b[1]]).to_string(),
        4 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string(),
        8 => le::<8>(b).map(|x| i64::from_le_bytes(x).to_string()).unwrap_or_default(),
        _ => {
            let hex: Vec<String> = b.iter().take(16).map(|x| format!("{x:02x}")).collect();
            format!("[{}{}]", hex.join(" "), if b.len() > 16 { " …" } else { "" })
        }
    }
}

/// Binding path of a field, the syntax phase 3 will accept in
/// `custom_hud.toml`: `Root/ref/ref/field`.
pub(crate) fn binding_path(root: &str, path: &[String], field: &str) -> String {
    let mut s = root.to_string();
    for seg in path.iter().map(String::as_str).chain(std::iter::once(field)) {
        s.push('/');
        s.push_str(seg);
    }
    s
}

/// One class-search hit (class pointer is process-stable metadata).
#[derive(Clone, Debug)]
pub(crate) struct ClassHit {
    pub(crate) klass: usize,
    pub(crate) full: String,
    pub(crate) image: String,
}

/// One displayed field of the opened object.
#[derive(Clone, Debug)]
pub(crate) struct FieldRow {
    pub(crate) name: String,
    pub(crate) type_name: String,
    pub(crate) value: String,
    /// Non-null object reference: the UI offers to step into it.
    pub(crate) follow: bool,
}

/// Opened object: root class instance, then a chain of reference
/// fields re-walked from that root on every (re)read.
#[derive(Clone, Debug, Default)]
pub(crate) struct OpenView {
    pub(crate) klass: usize,
    pub(crate) root: String,
    pub(crate) path: Vec<String>,
    pub(crate) instance: usize,
    pub(crate) instances: usize,
    /// Runtime class of the object reached at the end of `path`.
    pub(crate) at_class: String,
    pub(crate) fields: Vec<FieldRow>,
    pub(crate) error: Option<String>,
}

/// Render → tick explorer request (one pending at a time).
#[derive(Clone, Debug)]
pub(crate) enum ExploreReq {
    Search(String),
    Open { klass: usize, root: String, path: Vec<String>, instance: usize },
}

/// Tick → render explorer state.
#[derive(Clone, Debug, Default)]
pub(crate) struct ExploreView {
    pub(crate) hits: Vec<ClassHit>,
    pub(crate) truncated: bool,
    pub(crate) searched: Option<String>,
    pub(crate) open: Option<OpenView>,
    pub(crate) error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses_cleanly() {
        let (cfg, warnings) = parse_config(DEFAULT_CONFIG).expect("example must parse");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(cfg.fps, 30);
        assert_eq!(cfg.mode, Mode::Live);
        assert_eq!(cfg.sources.len(), 7);
        assert_eq!(cfg.huds.len(), 2);
        assert_eq!(cfg.huds[0].widgets.len(), 4);
        assert!(cfg.huds[0].enabled && !cfg.huds[1].enabled);
        let rpm = cfg.sources.iter().find(|s| s.name == "rpm").unwrap();
        assert_eq!(rpm.root, "UITachometer");
        assert_eq!(rpm.refs, vec!["m_rpmFillImage".to_string()]);
        assert_eq!(rpm.field, "m_FillAmount");
    }

    /// Every source name the example HUDs use exists in demo values,
    /// so `mode = "demo"` renders the full layout.
    #[test]
    fn demo_covers_example_sources() {
        let (cfg, _) = parse_config(DEFAULT_CONFIG).unwrap();
        let v = demo_values(1.0);
        for s in &cfg.sources {
            assert!(v.get(&s.name).is_some(), "demo lacks {}", s.name);
        }
    }

    #[test]
    fn version_mismatch_warns_but_parses() {
        let (cfg, w) = parse_config("version = 99\nmode = \"demo\"\n[[hud]]").unwrap();
        assert_eq!(cfg.huds.len(), 1);
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn live_without_sources_warns() {
        let (_, w) = parse_config("[[hud]]").unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn syntax_error_is_rejected() {
        assert!(parse_config("[[hud]\nname = ").is_err());
    }

    #[test]
    fn bad_widget_is_skipped_with_warning() {
        let text = r##"
[[hud]]
name = "x"
anchor = "nowhere"
  [[hud.widget]]
  type = "bar"
  [[hud.widget]]
  type = "text"
  text = "{speed}"
  color = "red"
"##;
        let (cfg, warnings) = parse_config(&format!("mode = \"demo\"\n{text}")).unwrap();
        assert_eq!(cfg.huds[0].anchor, Anchor::BottomRight);
        assert_eq!(cfg.huds[0].widgets.len(), 1);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
    }

    #[test]
    fn arc_parses_with_defaults_and_options() {
        let text = "mode = \"demo\"\n[[hud]]\n[[hud.widget]]\ntype = \"arc\"\n[[hud.widget]]\ntype = \"arc\"\nsource = \"rpm\"\nstart = 0\nend = 360\nfilled = true\nfill = \"end\"\nopacity = 0.5";
        let (cfg, w) = parse_config(text).unwrap();
        assert!(w.is_empty(), "{w:?}");
        match (&cfg.huds[0].widgets[0].w, &cfg.huds[0].widgets[1].w) {
            (
                Widget::Arc { source: None, start, end, filled: false, .. },
                Widget::Arc { source: Some(s), filled: true, from_end: true, opacity, end: e2, .. },
            ) => {
                assert_eq!((*start, *end), (-135.0, 135.0));
                assert_eq!((s.as_str(), *opacity, *e2), ("rpm", 0.5, 360.0));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn needle_and_ticks_parse() {
        let text = "mode = \"demo\"\n[[hud]]\n\
            [[hud.widget]]\ntype = \"needle\"\nsource = \"rpm\"\nlength = 120\ntail = 10\n\
            [[hud.widget]]\ntype = \"needle\"\n\
            [[hud.widget]]\ntype = \"ticks\"\ncount = 8\nminor = 4\nlabel_max = 8\nlabel_radius = 90\n\
            [[hud.widget]]\ntype = \"text\"\ntext = \"x\"\nrotation = -10\nopacity = 0.5\n\
            [[hud.widget]]\ntype = \"bar\"\nsource = \"rpm\"\nrotation = 90";
        let (cfg, w) = parse_config(text).unwrap();
        assert_eq!(w.len(), 1, "{w:?}"); // needle without source
        let ws: Vec<&Widget> = cfg.huds[0].widgets.iter().map(|p| &p.w).collect();
        assert_eq!(ws.len(), 4);
        assert!(matches!(ws[0], Widget::Needle { length, tail, .. } if *length == 120.0 && *tail == 10.0));
        assert!(matches!(ws[1], Widget::Ticks { count: Some(8), minor: 4, label_radius: Some(r), .. } if *r == 90.0));
        assert!(matches!(ws[2], Widget::Text { rotation, opacity, .. } if *rotation == -10.0 && *opacity == 0.5));
        assert!(matches!(ws[3], Widget::Bar { rotation, .. } if *rotation == 90.0));
    }

    #[test]
    fn rotation_and_ticks_geometry() {
        let p = rotate_about([10.0, 0.0], [0.0, 0.0], 90.0);
        assert!((p[0]).abs() < 1e-4 && (p[1] - 10.0).abs() < 1e-4, "{p:?}");
        assert_eq!(rotate_about([3.0, 4.0], [1.0, 1.0], 0.0), [3.0, 4.0]);
        let t = tick_layout(-120.0, 120.0, 8, 4);
        assert_eq!(t.len(), 33);
        assert_eq!(t.iter().filter(|x| x.major.is_some()).count(), 9);
        assert_eq!((t[0].angle, t[0].major), (-120.0, Some(0)));
        assert_eq!((t[32].angle, t[32].major), (120.0, Some(8)));
        assert_eq!(t[1].major, None);
        assert_eq!(tick_label(4, 8, 0.0, 8.0, 0), "4");
        assert_eq!(tick_label(1, 4, 0.0, 1.0, 2), "0.25");
    }

    #[test]
    fn hud_visibility_rules() {
        let text = r##"
mode = "demo"
[sources]
photo = "UIPhoto/m_isOpen"
[states]
pause = { source = "speed", below = 0.5 }
[[hud]]
name = "a"
show_if = "pause"
hide_if = "photo"
[[hud]]
name = "b"
follow_game_hud = false
hide_when_missing = false
[[hud]]
name = "c"
show_if = "nope"
"##;
        let (cfg, w) = parse_config(text).unwrap();
        assert_eq!(w.len(), 1, "{w:?}"); // `nope` unknown
        let (a, b) = (&cfg.huds[0], &cfg.huds[1]);
        assert!(a.follow_game_hud && !b.follow_game_hud);
        assert_eq!((a.show_if.as_str(), a.hide_if.as_str()), ("pause", "photo"));
        let st = &cfg.states;
        let mut v = Values::default();
        // No value at all: hidden unless hide_when_missing is off.
        assert!(!hud_visible(a, st, &v, None));
        assert!(hud_visible(b, st, &v, Some(false)), "b ignores the game HUD");
        v.set("speed", 0.0);
        assert!(hud_visible(a, st, &v, None));
        assert!(hud_visible(a, st, &v, Some(true)));
        assert!(!hud_visible(a, st, &v, Some(false)), "game HUD hidden → hidden");
        v.set("photo", 1.0);
        assert!(!hud_visible(a, st, &v, None), "hide_if active");
        v.set("photo", 0.0);
        v.set("speed", 80.0);
        assert!(!hud_visible(a, st, &v, None), "show_if inactive");
        assert!(!hud_visible(&cfg.huds[2], st, &v, None), "unknown show_if never shows");
    }

    #[test]
    fn states_and_alerts() {
        let text = r##"
mode = "demo"
[states]
rouge = { source = "rpm", above = "redline" }
plage = { source = "speed", above = 50, below = 100 }
flash = { source = "rpm", above = 0.5, blink = 2 }
neutre = { source = "gear" }
bad = { above = 1 }
[[hud]]
  [[hud.widget]]
  type = "text"
  text = "{speed}"
  alert = "rouge"
  alert_color = "#FF0000"
  [[hud.widget]]
  type = "text"
  alert = "nope"
"##;
        let (cfg, w) = parse_config(text).unwrap();
        assert_eq!(cfg.states.len(), 4);
        assert_eq!(w.len(), 2, "{w:?}"); // `bad` without source, `nope` unknown
        let a = cfg.huds[0].widgets[0].alert.as_ref().unwrap();
        assert_eq!((a.state.as_str(), a.color), ("rouge", Color32::from_rgb(255, 0, 0)));
        let st = |n: &str| cfg.states.iter().find(|s| s.name == n).unwrap();
        let mut v = Values::default();
        v.set("rpm", 0.9);
        v.set("redline", 0.85);
        v.set("speed", 70.0);
        v.set("gear", 0.0);
        assert!(st("rouge").active(&v, 0.0));
        assert!(st("plage").active(&v, 0.0));
        assert!(!st("neutre").active(&v, 0.0));
        assert!(st("flash").active(&v, 0.1) && !st("flash").active(&v, 0.3));
        v.set("rpm", 0.5);
        assert!(!st("rouge").active(&v, 0.0));
        v.set("speed", 120.0);
        assert!(!st("plage").active(&v, 0.0));
        let red = with_main_color(&cfg.huds[0].widgets[0].w, Color32::RED);
        assert!(matches!(red, Widget::Text { color, .. } if color == Color32::RED));
    }

    #[test]
    fn ticks_auto_range() {
        let mut v = Values::default();
        v.set("max_rpm_k", 7.0);
        let src = Bound::Src("max_rpm_k".into());
        assert_eq!(ticks_range(None, 0.0, &src, 2.0, &v), Some((9, 9.0)));
        assert_eq!(ticks_range(Some(4), 0.0, &src, 2.0, &v), Some((4, 9.0)));
        assert_eq!(ticks_range(None, 0.0, &Bound::Num(8.0), 0.0, &v), Some((8, 8.0)));
        assert_eq!(ticks_range(None, 0.0, &Bound::Src("nope".into()), 2.0, &v), None);
        let (cfg, w) = parse_config("mode = \"demo\"\n[[hud]]\n[[hud.widget]]\ntype = \"ticks\"\ncount = \"auto\"\nlabel_max = \"max_rpm_k\"\nlabel_margin = 2").unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert!(matches!(&cfg.huds[0].widgets[0].w, Widget::Ticks { count: None, label_margin, .. } if *label_margin == 2.0));
    }

    #[test]
    fn derived_sources_and_taper() {
        let text = r##"
mode = "demo"
[sources]
rpm = "UITachometer/m_rpmFillImage/m_FillAmount"
a_rpm_k = { from = "rpm_tr", in = [0, 8000], out = [0, 8] }
rpm_tr = { from = "rpm", in = ["rpm_min", "rpm_max"], out = [0, 8000] }
bad = { from = "rpm", in = [0] }
[[hud]]
  [[hud.widget]]
  type = "bar"
  source = "rpm"
  segments = 10
  taper = [0.2, 1.0]
  taper_curve = 2
  [[hud.widget]]
  type = "text"
  skew = 12
  glow = 4
  glow_color = "#00FFFF60"
"##;
        let (cfg, w) = parse_config(text).unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
        assert_eq!((cfg.sources.len(), cfg.derived.len()), (1, 2));
        let mut v = Values::default();
        v.set("rpm", 0.5);
        v.set("rpm_min", 0.1);
        v.set("rpm_max", 0.9);
        apply_derived(&mut v, &cfg.derived);
        // `a_rpm_k` sorts first but depends on `rpm_tr`: multi-pass.
        assert!((v.get("rpm_tr").unwrap() - 4000.0).abs() < 0.01);
        assert!((v.get("a_rpm_k").unwrap() - 4.0).abs() < 1e-4);
        assert!(matches!(&cfg.huds[0].widgets[0].w, Widget::Bar { taper: Some([a, b]), taper_curve, .. } if *a == 0.2 && *b == 1.0 && *taper_curve == 2.0));
        assert!(matches!(&cfg.huds[0].widgets[1].w, Widget::Text { skew, glow, glow_color: Some(_), .. } if *skew == 12.0 && *glow == 4.0));
        assert_eq!(segment_height(0, 10, [0.2, 1.0], 1.0), 0.2);
        assert_eq!(segment_height(9, 10, [0.2, 1.0], 1.0), 1.0);
        assert!(segment_height(5, 10, [0.2, 1.0], 2.0) < segment_height(5, 10, [0.2, 1.0], 1.0));
        assert_eq!(segment_height(0, 1, [0.2, 1.0], 1.0), 1.0);
    }

    #[test]
    fn rev_illusion_from_redline() {
        // Fill units: idle 0.1, redline 0.8, dial end 0.9. Redline is
        // pinned to 7000 rpm, the scale continues past it unclamped.
        let text = r##"
mode = "demo"
[sources]
rpm_tr = { from = "rpm", in = ["rpm_min", "redline"], out = [0, 7000], clamp = false, round = 50 }
rpm_max_k = { from = "rpm_max", in = ["rpm_min", "redline"], out = [0, 7], clamp = false }
"##;
        let (cfg, w) = parse_config(text).unwrap();
        assert!(w.is_empty(), "{w:?}");
        let mut v = Values::default();
        v.set("rpm_min", 0.1);
        v.set("redline", 0.8);
        v.set("rpm_max", 0.9);
        v.set("rpm", 0.9);
        apply_derived(&mut v, &cfg.derived);
        assert_eq!(v.get("rpm_tr"), Some(8000.0));
        assert!((v.get("rpm_max_k").unwrap() - 8.0).abs() < 1e-3);
        let mut v2 = v.clone();
        v2.set("rpm", 0.455);
        apply_derived(&mut v2, &cfg.derived);
        assert_eq!(v2.get("rpm_tr"), Some(3550.0)); // 3550 exactly, snapped
        assert_eq!(remap(5.0, 1.0, 1.0, 0.0, 1.0, true, 0.0), None);
        assert_eq!(remap(2.0, 0.0, 1.0, 0.0, 10.0, true, 0.0), Some(10.0));
        assert_eq!(remap(2.0, 0.0, 1.0, 0.0, 10.0, false, 0.0), Some(20.0));
        assert_eq!(remap(0.123, 0.0, 1.0, 0.0, 1000.0, false, 50.0), Some(100.0));
    }

    #[test]
    fn arc_geometry() {
        let top = arc_point([0.0, 0.0], 10.0, 0.0);
        assert!((top[0]).abs() < 1e-4 && (top[1] + 10.0).abs() < 1e-4);
        let right = arc_point([0.0, 0.0], 10.0, 90.0);
        assert!((right[0] - 10.0).abs() < 1e-4 && right[1].abs() < 1e-4);
        let pts = arc_points([0.0, 0.0], 10.0, -90.0, 90.0);
        assert!(pts.len() >= 3);
        assert!((pts[0][0] + 10.0).abs() < 1e-4);
        assert!((pts.last().unwrap()[0] - 10.0).abs() < 1e-4);
        assert_eq!(arc_points([0.0, 0.0], 10.0, 0.0, 720.0).len(), 121);
        assert!(arc_points([0.0, 0.0], f32::NAN, 0.0, 90.0).is_empty());
    }

    #[test]
    fn bar_fill_side() {
        let text = "mode = \"demo\"\n[[hud]]\n[[hud.widget]]\ntype = \"bar\"\nsource = \"rpm\"\nfill = \"right\"\n[[hud.widget]]\ntype = \"bar\"\nsource = \"rpm\"\nfill = \"up\"";
        let (cfg, w) = parse_config(text).unwrap();
        let sides: Vec<bool> = cfg.huds[0]
            .widgets
            .iter()
            .map(|p| matches!(p.w, Widget::Bar { from_right: true, .. }))
            .collect();
        assert_eq!(sides, vec![true, false]);
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn sources_forms_and_errors() {
        let text = r##"
mode = "warp"
[sources]
a = "Root/field"
b = { path = "Root/ref/field", scale = 3.6, offset = -1 }
c = "nofield"
d = 4
"##;
        let (cfg, w) = parse_config(text).unwrap();
        assert_eq!(cfg.mode, Mode::Live);
        assert_eq!(cfg.sources.len(), 2);
        let b = cfg.sources.iter().find(|s| s.name == "b").unwrap();
        assert_eq!((b.scale, b.offset), (3.6, -1.0));
        assert_eq!(b.refs, vec!["ref".to_string()]);
        assert_eq!(w.len(), 3, "{w:?}");
    }

    #[test]
    fn integers_accepted_where_floats_expected() {
        let (cfg, w) = parse_config("mode = \"demo\"\n[[hud]]\noffset = [-10, 5]\nscale = 2").unwrap();
        assert!(w.is_empty());
        assert_eq!(cfg.huds[0].offset, [-10.0, 5.0]);
        assert_eq!(cfg.huds[0].scale, 2.0);
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#FF0000"), Some(Color32::from_rgb(255, 0, 0)));
        assert_eq!(
            parse_color("#FFFFFF80"),
            Some(Color32::from_rgba_unmultiplied(255, 255, 255, 128))
        );
        assert_eq!(parse_color("FF0000"), None);
        assert_eq!(parse_color("#FFF"), None);
        assert_eq!(parse_color("#ééé"), None);
    }

    #[test]
    fn template_and_gear() {
        let mut v = Values::default();
        v.set("speed", 123.6);
        v.set("rpm", 0.4567);
        v.set("gear", 3.0);
        assert_eq!(format_template("{gear} {speed} {rpm:2}", &v), "3 124 0.46");
        assert_eq!(format_template("{speed_mph}", &v), "77");
        assert_eq!(format_template("{gear:1}", &v), "3.0");
        assert_eq!(format_template("{boost} x", &v), "{boost} x");
        assert_eq!(format_template("open {speed", &v), "open {speed");
        assert_eq!(format_template("km/h", &v), "km/h");
        assert_eq!(gear_label(-1), "R");
        assert_eq!(gear_label(0), "N");
    }

    #[test]
    fn bounds_eval() {
        let mut v = Values::default();
        v.set("rpm_max", 0.9);
        assert_eq!(Bound::Num(2.0).eval(&v), Some(2.0));
        assert_eq!(Bound::Src("rpm_max".into()).eval(&v), Some(0.9));
        assert_eq!(Bound::Src("nope".into()).eval(&v), None);
    }

    #[test]
    fn fraction_is_bounded() {
        assert_eq!(bar_fraction(4000.0, 0.0, 8000.0), 0.5);
        assert_eq!(bar_fraction(9000.0, 0.0, 8000.0), 1.0);
        assert_eq!(bar_fraction(-5.0, 0.0, 8000.0), 0.0);
        assert_eq!(bar_fraction(5.0, 10.0, 10.0), 0.0);
        assert_eq!(bar_fraction(f32::NAN, 0.0, 1.0), 0.0);
    }

    #[test]
    fn primitives_decode() {
        assert_eq!(decode_primitive(te::R4, &1.5f32.to_le_bytes()).unwrap(), "1.500");
        assert_eq!(decode_primitive(te::I4, &(-3i32).to_le_bytes()).unwrap(), "-3");
        assert_eq!(decode_primitive(te::BOOLEAN, &[1]).unwrap(), "true");
        assert_eq!(decode_primitive(te::I1, &[0xff]).unwrap(), "-1");
        assert_eq!(decode_primitive(te::R8, &[0; 2]), None);
        assert_eq!(decode_primitive(te::CLASS, &[0; 8]), None);
        assert_eq!(primitive_size(te::R4), Some(4));
        assert_eq!(primitive_size(te::VALUETYPE), None);
        assert!(is_reference(te::STRING) && !is_reference(te::R4));
    }

    #[test]
    fn numbers_decode() {
        assert_eq!(decode_number(te::R4, &2.5f32.to_le_bytes()), Some(2.5));
        assert_eq!(decode_number(te::I4, &(-1i32).to_le_bytes()), Some(-1.0));
        assert_eq!(decode_number(te::BOOLEAN, &[1]), Some(1.0));
        assert_eq!(decode_number(te::R8, &3.0f64.to_le_bytes()), Some(3.0));
        assert_eq!(decode_number(te::VALUETYPE, &4i32.to_le_bytes()), Some(4.0));
        assert_eq!(decode_number(te::VALUETYPE, &[1, 0]), Some(1.0));
        assert_eq!(decode_number(te::VALUETYPE, &[0; 12]), None);
        assert_eq!(decode_number(te::STRING, &[0; 8]), None);
    }

    #[test]
    fn structs_decode() {
        let mut b = Vec::new();
        for f in [1.0f32, 2.0, 3.0] {
            b.extend_from_slice(&f.to_le_bytes());
        }
        assert_eq!(decode_struct("Vector3", &b), "(1.000, 2.000, 3.000)");
        assert_eq!(decode_struct("Gear", &4i32.to_le_bytes()), "4");
        let big = decode_struct("Big", &[0xab; 20]);
        assert!(big.starts_with("[ab ab") && big.ends_with(" …]"), "{big}");
        assert_eq!(big.matches("ab").count(), 16);
        assert_eq!(decode_struct("Vector3", &[0; 4]), "0");
    }

    #[test]
    fn binding_paths() {
        assert_eq!(binding_path("UITach", &[], "rpm"), "UITach/rpm");
        assert_eq!(
            binding_path("UITach", &["car".into(), "engine".into()], "rpm"),
            "UITach/car/engine/rpm"
        );
        let s = SourceDef::from_path("x", &binding_path("UITach", &["car".into()], "rpm"), 1.0, 0.0).unwrap();
        assert_eq!((s.root.as_str(), s.refs.len(), s.field.as_str()), ("UITach", 1, "rpm"));
        assert!(SourceDef::from_path("x", "A//b", 1.0, 0.0).is_none());
    }

    #[test]
    fn demo_loops_through_gears() {
        assert_eq!(demo_values(0.0).get("gear"), Some(1.0));
        assert_eq!(demo_values(1.6).get("gear"), Some(2.0));
        assert_eq!(demo_values(9.5).get("gear"), Some(0.0));
        assert_eq!(demo_values(10.5).get("gear"), Some(1.0));
        for i in 0..200 {
            let v = demo_values(i as f64 * 0.07);
            let (rpm, lo, hi) = (v.get("rpm").unwrap(), v.get("rpm_min").unwrap(), v.get("rpm_max").unwrap());
            assert!((lo..=hi).contains(&rpm));
            assert!((0.0..=250.0).contains(&v.get("speed").unwrap()));
        }
        assert_eq!(demo_values(f64::NAN).get("gear"), Some(1.0));
    }

    #[test]
    fn label_text_shaping() {
        let t = |max: usize, end: bool| TrimSpec { max_chars: max, keep_end: end, ellipsis: "…".into(), ..TrimSpec::default() };
        assert_eq!(shape_text("  Tokyo Drift Club  ", &TrimSpec::default()), "Tokyo Drift Club");
        assert_eq!(shape_text("Tokyo Drift Club", &t(6, false)), "Tokyo…");
        assert_eq!(shape_text("Tokyo Drift Club", &t(5, true)), "…Club");
        assert_eq!(shape_text("Tokyo", &t(10, false)), "Tokyo");
        let skip = TrimSpec { skip_start: 4, skip_end: 3, case: Case::Upper, ..TrimSpec::default() };
        assert_eq!(shape_text("LAP 3/5 ok!", &skip), "3/5");
        assert_eq!(shape_text("<color=#fff>12</color> <b>km</b>", &TrimSpec::default()), "12 km");
        let raw = TrimSpec { strip_tags: false, ..TrimSpec::default() };
        assert_eq!(shape_text("<b>x</b>", &raw), "<b>x</b>");
        assert_eq!(strip_tags("a < b"), "a < b");
        assert_eq!(shape_text("é漢字😀", &t(2, false)), "é…");
    }

    #[test]
    fn label_parses_and_templates_take_text() {
        let toml = r##"
            [[hud]]
            name = "l"
              [[hud.widget]]
              type = "label"
              source = "track"
              max_chars = 12
              keep = "end"
              font = "serif"
              bold = true
              case = "upper"
              background = "#00000080"
              rotation = 10
        "##;
        let (cfg, w) = parse_config(toml).unwrap();
        assert!(w.iter().all(|x| !x.contains("label")), "{w:?}");
        match &cfg.huds[0].widgets[0].w {
            Widget::Label { text, trim, font, bold, background, .. } => {
                assert_eq!(text, "{track}");
                assert_eq!((trim.max_chars, trim.keep_end, trim.case), (12, true, Case::Upper));
                assert_eq!(*font, FontKind::Serif);
                assert!(*bold && background.is_some());
            }
            other => panic!("{other:?}"),
        }
        let mut v = Values::default();
        v.set("speed", 88.4);
        v.set_text("track", "Shibuya".into());
        assert_eq!(format_template("{track} {speed}", &v), "Shibuya 88");
        assert!(!v.is_empty());
        let (_, w) = parse_config("[[hud]]\nname=\"x\"\n[[hud.widget]]\ntype=\"label\"\nfont=\"comic\"").unwrap();
        assert!(w.iter().any(|x| x.contains("font")), "{w:?}");
    }

    #[test]
    fn shapes_parse_with_defaults() {
        let text = r##"
[[hud]]
  [[hud.widget]]
  type = "rect"
  corner = 6
  [[hud.widget]]
  type = "ellipse"
  fill = "none"
  stroke = 2
  stroke_color = "#FF0000"
  [[hud.widget]]
  type = "line"
  size = [50, 10]
  [[hud.widget]]
  type = "label"
  text = "a b c"
  align = "justify"
  max_width = 40
"##;
        let (cfg, w) = parse_config(text).unwrap();
        assert!(w.iter().all(|w| !w.contains("widget")), "{w:?}");
        let ws: Vec<&Widget> = cfg.huds[0].widgets.iter().map(|p| &p.w).collect();
        assert!(matches!(ws[0], Widget::Shape { kind: ShapeKind::Rect, corner, fill: Some(_), stroke, .. } if *corner == 6.0 && *stroke == 0.0));
        assert!(matches!(ws[1], Widget::Shape { kind: ShapeKind::Ellipse, fill: None, stroke_color, .. } if *stroke_color == Color32::RED));
        assert!(matches!(ws[2], Widget::Shape { kind: ShapeKind::Line, fill: None, stroke, size, .. } if *stroke == 2.0 && *size == [50.0, 10.0]));
        assert!(matches!(ws[3], Widget::Label { align: Align::Justify, .. }));
        // File positions follow the array (editor writes).
        let idx: Vec<usize> = cfg.huds[0].widgets.iter().map(|p| p.index).collect();
        assert_eq!(idx, vec![0, 1, 2, 3]);
        assert_eq!(cfg.huds[0].slots, 4);
        // Alert recolours the fill, or the outline without one.
        assert!(matches!(with_main_color(ws[0], Color32::BLUE), Widget::Shape { fill: Some(c), .. } if c == Color32::BLUE));
        assert!(matches!(with_main_color(ws[1], Color32::BLUE), Widget::Shape { stroke_color, .. } if stroke_color == Color32::BLUE));
    }

    #[test]
    fn shape_outlines() {
        let r = shape_outline(ShapeKind::Rect, [0.0, 0.0], [10.0, 4.0], 0.0, 0.0);
        assert_eq!(r, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [0.0, 4.0]]);
        // Rounded: corner capped at half the short side, 4 × 9 points.
        let rr = shape_outline(ShapeKind::Rect, [0.0, 0.0], [10.0, 4.0], 50.0, 0.0);
        assert_eq!(rr.len(), 36);
        assert!(rr.iter().all(|p| p[0] >= -0.001 && p[0] <= 10.001 && p[1] >= -0.001 && p[1] <= 4.001));
        let e = shape_outline(ShapeKind::Ellipse, [0.0, 0.0], [20.0, 10.0], 0.0, 90.0);
        // Turned 90° around (10, 5): now 10 wide, 20 tall.
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        for p in &e {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
        }
        assert!((x1 - x0 - 10.0).abs() < 0.1, "{x0}..{x1}");
    }
}
