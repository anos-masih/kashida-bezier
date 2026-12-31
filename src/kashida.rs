//! Kashida joining-form analysis, `kashida-e-seen` curve replacement (`س`/`ش`),
//! curved tapered bowl slicing, nuqta/diacritic safety, Urdu punctuation word
//! splitting, and per-word priority capping (`v0.9.1`).

use crate::geometry::{
    bridge_single_cubic_crescent, contour_bbox, stretch_contours_curved_ex, BBox, Contour,
    OutlineCollector, Point, Segment,
};
use crate::probe::{probe_profile, FontKashidaProfile};
use crate::qat::{
    eye_dot_clearance, is_classic_murakkab, measure_qat, seen_curve_dip, KASHISH_QAT,
};
use crate::tables::{bigram_corpus_bonus, classical_drill_bonus, is_invalid_seen_kashida_pair, seen_kashish_priority_adj};
use crate::svg_path::contours_to_svg_d;
use crate::GlyphPath;
use std::collections::HashMap;
use ttf_parser::GlyphId;

/// Seen/Sheen letters eligible for dedicated `build_kashida_curve()` replacement
/// when in `Initial` or `Medial` joining form (never naively tooth-sliced).
pub const SEEN_CHARS: &[char] = &['س', 'ش'];

/// Default sweeping-bowl letters eligible for curved vertical-cut stretching in
/// `Final` or `Isolated` joining form.
pub const FINAL_BOWL_CHARS: &[char] = &[
    'ف', 'ب', 'پ', 'ت', 'ٹ', 'ث', 'ک', 'ك', 'گ',
];

/// Broad medial letters eligible for lower-priority curved medial sweeps.
pub const MEDIAL_SWEEP_CHARS: &[char] = &['ص', 'ض', 'ب', 'پ', 'ت', 'ٹ', 'ث', 'ک', 'گ', 'ع', 'م', 'ل'];

/// Broad initial letters eligible for lower-priority curved initial sweeps (e.g., `خصوصی`, `موافق`).
pub const INITIAL_SWEEP_CHARS: &[char] = &['ع', 'م', 'ص', 'ض', 'ب', 'پ', 'ت', 'ٹ', 'ث', 'ک', 'گ'];

/// Default eligible characters across all modes.
pub const DEFAULT_ELIGIBLE_CHARS: &[char] = &[
    'ب', 'پ', 'ت', 'ٹ', 'ث', 'ج', 'چ', 'ح', 'خ', 'س', 'ش', 'ص', 'ض', 'ع', 'غ', 'ف', 'ک', 'گ', 'ل',
    'م', 'ی', 'ے', 'ۓ', 'ك',
];

/// Contextual Arabic/Urdu joining form derived from the surrounding cluster text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoiningForm {
    Isolated,
    Initial,
    Medial,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JoiningType {
    Dual,
    Right,
    Transparent,
    NonJoining,
}

/// Returns `true` for Urdu/Arabic combining diacritics (zabar, zer/izafat, pesh,
/// tashdeed, khada zabar, sukun, tanween, hamza above, etc.) that must never be
/// stretched or detached from their base cluster.
#[inline]
pub fn is_transparent_mark(ch: char) -> bool {
    let o = ch as u32;
    (0x0610..=0x061A).contains(&o)
        || (0x064B..=0x065F).contains(&o)
        || o == 0x0670
        || (0x06D6..=0x06ED).contains(&o)
}

/// Returns `true` on whitespace, ZWNJ, ASCII punctuation, and Urdu/Arabic
/// sentence/clause punctuation (`،`, `۔`, `؟`, `؛`, quotes, dashes, newlines).
#[inline]
pub fn is_word_break(ch: char) -> bool {
    ch.is_whitespace()
        || ch == '\u{200C}'
        || ch.is_ascii_punctuation()
        || matches!(
            ch,
            '،' | '۔' | '؟' | '؛' | '«' | '»' | '“' | '”' | '‘' | '’' | '—' | '–' | '…'
        )
}

#[inline]
fn joining_type(ch: char) -> JoiningType {
    if is_transparent_mark(ch) {
        return JoiningType::Transparent;
    }
    match ch {
        'آ' | 'أ' | 'ؤ' | 'إ' | 'ا' | 'ة' | 'د' | 'ذ' | 'ر' | 'ژ' | 'ز' | 'ڈ' | 'ڑ' | 'و' | 'ے'
        | 'ۓ' | 'ۂ' | 'ۃ' => JoiningType::Right,
        'ب' | 'پ' | 'ت' | 'ٹ' | 'ث' | 'ج' | 'چ' | 'ح' | 'خ' | 'س' | 'ش' | 'ص' | 'ض' | 'ط' | 'ظ'
        | 'ع' | 'غ' | 'ف' | 'ق' | 'ک' | 'ك' | 'گ' | 'ل' | 'م' | 'ن' | 'ں' | 'ھ' | 'ہ' | 'ه' | 'ی'
        | 'ئ' | 'ي' | 'ى' => JoiningType::Dual,
        _ => JoiningType::NonJoining,
    }
}

/// Compute `(char, JoiningForm, word_id)` keyed by UTF-8 byte offset in `text`.
///
/// Words are delimited cleanly across spaces, newlines, ZWNJ, ASCII punctuation,
/// and Urdu/Arabic punctuation (`،`, `۔`, `؟`, `؛`).
/// Returns true for internal connector/spacer glyphs used by character-based
/// fonts (e.g. Beaconhouse Nastaliq `uni2009`) that bridge two joined letters.
#[inline]
pub fn is_connector_glyph(name: &str) -> bool {
    matches!(
        name,
        "uni2009"
            | "sp0"
            | "uni0640"
            | "tatweel"
            | "Tatweel"
            | "TatweelNS"
            | "hv_ka"
            | "b1"
            | "bm"
            | "bm1"
            | "jm"
            | "im"
            | "s_1"
            | "s_2"
            | "bf1"
            | "onena"
            | "twona"
            | "threena"
    )
}

pub fn compute_joining_forms(text: &str) -> HashMap<u32, (char, JoiningForm, usize)> {
    let mut chars: Vec<(u32, char, JoiningType, usize)> = Vec::new();
    let mut word_id: usize = 0;
    let mut in_word = false;

    for (byte_idx, ch) in text.char_indices() {
        if is_word_break(ch) {
            if in_word {
                word_id += 1;
                in_word = false;
            }
            chars.push((byte_idx as u32, ch, JoiningType::NonJoining, word_id));
        } else {
            in_word = true;
            chars.push((byte_idx as u32, ch, joining_type(ch), word_id));
        }
    }

    let mut out = HashMap::with_capacity(chars.len());
    for i in 0..chars.len() {
        let (bp, ch, jt, wid) = chars[i];
        if matches!(jt, JoiningType::Transparent | JoiningType::NonJoining) {
            out.insert(bp, (ch, JoiningForm::Isolated, wid));
            continue;
        }

        let mut prev_joins_left = false;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let pj = chars[j].2;
            if pj == JoiningType::Transparent {
                continue;
            }
            prev_joins_left = pj == JoiningType::Dual;
            break;
        }

        let mut next_joins_right = false;
        for next in &chars[(i + 1)..] {
            if next.2 == JoiningType::Transparent {
                continue;
            }
            next_joins_right = matches!(next.2, JoiningType::Dual | JoiningType::Right);
            break;
        }

        let form = match jt {
            JoiningType::Dual => match (prev_joins_left, next_joins_right) {
                (true, true) => JoiningForm::Medial,
                (false, true) => JoiningForm::Initial,
                (true, false) => JoiningForm::Final,
                (false, false) => JoiningForm::Isolated,
            },
            JoiningType::Right => {
                if prev_joins_left {
                    JoiningForm::Final
                } else {
                    JoiningForm::Isolated
                }
            }
            _ => JoiningForm::Isolated,
        };
        out.insert(bp, (ch, form, wid));
    }

    out
}

/// Gutub & Al-Nazer Table 1: returns `true` if a Kashida/tatweel may be placed
/// **after** `ch` (dual-joining letters only; never after right-joining letters).
#[inline]
pub fn accepts_kashida_after(ch: char) -> bool {
    joining_type(ch) == JoiningType::Dual
}

/// Gutub & Al-Nazer Table 1: returns `true` if a Kashida/tatweel may be placed
/// **before** `ch` (any right- or dual-joining letter).
#[inline]
pub fn accepts_kashida_before(ch: char) -> bool {
    matches!(joining_type(ch), JoiningType::Dual | JoiningType::Right)
}

/// Returns `true` for mandatory Lam-Alef ligatures (`لا`, `لآ`, `لأ`, `لإ`) that
/// must never be pulled apart across any Arabic/Urdu/Persian TTF/OTF font.
#[inline]
pub fn is_lam_alef_pair(ch: char, next_ch: Option<char>) -> bool {
    ch == 'ل' && matches!(next_ch, Some('ا' | 'آ' | 'أ' | 'إ'))
}

/// Returns `true` for the Divine Name (`الله` / `اللہ`), which traditional
/// Arabic/Urdu calligraphy leaves unstretched.
#[inline]
pub fn is_sacred_word(word: &str) -> bool {
    let base: String = word.chars().filter(|&c| !is_transparent_mark(c)).collect();
    matches!(base.as_str(), "الله" | "اللہ" | "لله" | "للہ")
}

/// Returns `true` for adjacent pairs that must NOT be stretched across any font:
/// mandatory Lam-Alef ligatures (`لا`/`لآ`/`لأ`/`لإ`) and tight Nastaliq joins
/// (`ص`/`ض` + `و` in `خصوصی`, `م` + `و`/`ی` in `موافق`/`صمیم`).
#[inline]
pub fn is_forbidden_kashida_pair(ch: char, next_ch: Option<char>) -> bool {
    is_lam_alef_pair(ch, next_ch)
        || matches!((ch, next_ch), ('ص' | 'ض', Some('و' | 'م')) | ('م', Some('و' | 'ی')))
}

/// Map each UTF-8 byte offset to the previous non-transparent base character in the same word.
fn prev_base_char_map(text: &str) -> HashMap<u32, Option<char>> {
    let pts: Vec<(u32, char)> = text.char_indices().map(|(i, c)| (i as u32, c)).collect();
    let mut out = HashMap::with_capacity(pts.len());
    for i in 0..pts.len() {
        let (bp, ch) = pts[i];
        if is_word_break(ch) || is_transparent_mark(ch) {
            out.insert(bp, None);
            continue;
        }
        let mut prv = None;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let pch = pts[j].1;
            if is_transparent_mark(pch) {
                continue;
            }
            if is_word_break(pch) {
                break;
            }
            prv = Some(pch);
            break;
        }
        out.insert(bp, prv);
    }
    out
}

/// Map each UTF-8 byte offset to the next non-transparent base character in the same word.
fn next_base_char_map(text: &str) -> HashMap<u32, Option<char>> {
    let pts: Vec<(u32, char)> = text.char_indices().map(|(i, c)| (i as u32, c)).collect();
    let mut out = HashMap::with_capacity(pts.len());
    for i in 0..pts.len() {
        let (bp, ch) = pts[i];
        if is_word_break(ch) || is_transparent_mark(ch) {
            out.insert(bp, None);
            continue;
        }
        let mut nxt = None;
        for &(_, nch) in &pts[(i + 1)..] {
            if is_transparent_mark(nch) {
                continue;
            }
            if is_word_break(nch) {
                break;
            }
            nxt = Some(nch);
            break;
        }
        out.insert(bp, nxt);
    }
    out
}

/// Tuning parameters for vector Bezier Kashida elongation (`v0.9.1`).
#[derive(Debug, Clone)]
pub struct KashidaConfig {
    /// Maximum number of Kashida stretches applied within a single word (default `1`).
    pub max_stretches_per_word: usize,
    /// Replace initial/medial `س` and `ش` teeth with a smooth tapered curve (default `true`).
    pub enable_seen_curve: bool,
    /// Maximum allowed stroke slope `|dy/dx|` at a vertical cut line (default `0.45`).
    pub max_slope: f64,
    /// Minimum main-contour width as a fraction of `units_per_em` (default `0.25`).
    pub min_width_ratio: f64,
    /// Minimum stroke thickness at the cut line as a fraction of `units_per_em` (default `0.015`).
    pub min_thickness_ratio: f64,
    /// Maximum stroke thickness at the cut line as a fraction of `units_per_em` (default `0.22`).
    pub max_thickness_ratio: f64,
    /// Minimum horizontal scan position inside main bbox `[0.0, 1.0]` (default `0.15`).
    pub scan_start: f64,
    /// Maximum horizontal scan position inside main bbox `[0.0, 1.0]` (default `0.85`).
    pub scan_end: f64,
    /// Custom eligible characters (defaults to [`DEFAULT_ELIGIBLE_CHARS`]).
    pub eligible_chars: Vec<char>,
    /// Enable v3.0.0 upgrades (measured *qat*, 6-*qat* sheen *kashish*, proportional
    /// dot reparametrization, unified `site_quality()`, and *nuqta* collision guard).
    /// Defaults to `false` so existing v2.3.0 callers remain byte-identical until opted in.
    pub v3_mode: bool,
    /// Optional per-font scalar calibration profile (`v3.0.0`).
    pub profile: Option<FontKashidaProfile>,
}

impl Default for KashidaConfig {
    fn default() -> Self {
        Self {
            max_stretches_per_word: 1,
            enable_seen_curve: true,
            max_slope: 0.45,
            min_width_ratio: 0.25,
            min_thickness_ratio: 0.015,
            max_thickness_ratio: 0.22,
            scan_start: 0.15,
            scan_end: 0.85,
            eligible_chars: DEFAULT_ELIGIBLE_CHARS.to_vec(),
            v3_mode: true,
            profile: Some(FontKashidaProfile::default()),
        }
    }
}

impl KashidaConfig {
    /// Return a v3.x configuration enabling all classical *qat* and geometric upgrades.
    pub fn v3_default() -> Self {
        Self {
            v3_mode: true,
            profile: Some(FontKashidaProfile::default()),
            ..Self::default()
        }
    }

    /// Return the legacy v2.3.0 configuration (`v3_mode: false`, uncalibrated defaults)
    /// for byte-identical backwards compatibility.
    pub fn legacy_v2() -> Self {
        Self {
            v3_mode: false,
            profile: None,
            ..Self::default()
        }
    }

    /// Return a v3.0.0 configuration calibrated with a probed [`FontKashidaProfile`].
    pub fn with_profile(profile: FontKashidaProfile) -> Self {
        Self {
            v3_mode: true,
            profile: Some(profile),
            ..Self::default()
        }
    }
}

/// Unified calligraphic site quality score (`v3.0.0`) consolidating the legacy
/// `base_prio` ladder with corpus frequency, classic *murakkabat*, *Zamana-e-Tahriri*
/// raise-only drill-pair bonuses, *nuqta*-load penalty, and vertical-stack ban.
///
/// Returns `f64::NEG_INFINITY` when `is_vertical_stack` is `true` so stacked
/// Nastaliq sub-groups are never torn apart by synthetic stretching.
#[inline]
pub fn site_quality(
    base_prio: f64,
    corpus_bonus: f64,
    is_murakkab: bool,
    drill_bonus: f64,
    cut_score: f64,
    nuqta_count: usize,
    is_vertical_stack: bool,
) -> f64 {
    if is_vertical_stack {
        return f64::NEG_INFINITY;
    }
    let murakkab_b = if is_murakkab { 2.0 } else { 0.0 };
    let nuqta_penalty = (nuqta_count.saturating_sub(1) as f64) * 1.75;
    base_prio + corpus_bonus + murakkab_b + drill_bonus.max(0.0) - cut_score * 10.0 - nuqta_penalty
}

/// Optimal vertical cut candidate discovered on a glyph's main connected contour.
#[derive(Debug, Clone)]
pub struct CutCandidate {
    pub score: f64,
    pub cut_x: f64,
    pub main_idx: usize,
    pub bowl_left: f64,
    pub main_width: f64,
    pub y_bottom: f64,
    pub y_top: f64,
    pub bbs: Vec<BBox>,
}

/// Result of `build_kashida_curve()`: a single smooth, tapered sweeping contour
/// replacing the 3 saw-tooth teeth (*dandane*) of initial/medial `س` or `ش`.
#[derive(Debug, Clone)]
pub struct KashidaCurve {
    pub contours: Vec<Contour>,
    pub center_x: f64,
    pub apex_y: f64,
    pub left_anchor: Point,
    pub right_anchor: Point,
}

fn sample_vertical_slice(contour: &[Segment], x: f64) -> Option<(f64, f64)> {
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut count = 0usize;
    for seg in contour {
        for t in seg.solve_x(x) {
            let y = seg.eval(t).y;
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            count += 1;
        }
    }
    if count >= 2 && min_y <= max_y {
        Some((min_y, max_y))
    } else {
        None
    }
}

/// Replace initial/medial `س` or `ش` saw-tooth contours with ONE smooth,
/// tapered sweeping cubic Bezier bowl (*kashida-e-seen* / *madd-e-seen*).
///
/// Probes exact vertical stroke slices near the real left exit join and right
/// entry join so the diagonal sweep connects seamlessly with zero step, zero
/// gap, and zero double-thick overlap.
pub fn build_kashida_curve(
    contours: &[Contour],
    form: JoiningForm,
    stretch_dx: f64,
    units_per_em: f64,
) -> Option<KashidaCurve> {
    build_kashida_curve_with_profile(
        contours,
        form,
        stretch_dx,
        units_per_em,
        &FontKashidaProfile::default(),
    )
}

/// Profile-calibrated variant of [`build_kashida_curve`] (`v3.0.0`).
/// Uses explicit `profile.nib_bevel_ratio()` (default `atan(1/0.34) ≈ 71.2°`)
/// and `profile.swell_gain` (default `0.16`).
pub fn build_kashida_curve_with_profile(
    contours: &[Contour],
    form: JoiningForm,
    stretch_dx: f64,
    units_per_em: f64,
    profile: &FontKashidaProfile,
) -> Option<KashidaCurve> {
    if contours.is_empty() || units_per_em <= 0.0 {
        return None;
    }

    let mut bbs = Vec::with_capacity(contours.len());
    for c in contours {
        bbs.push(contour_bbox(c)?);
    }

    let (main_idx, _) = bbs.iter().enumerate().max_by(|(_, a), (_, b)| {
        a.area()
            .partial_cmp(&b.area())
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    let main_bb = bbs[main_idx];
    let main = &contours[main_idx];
    let w = main_bb.width();

    let lx_probe = main_bb.min_x + (w * 0.05).clamp(units_per_em * 0.012, units_per_em * 0.035);
    let rx_probe = main_bb.max_x - (w * 0.06).clamp(units_per_em * 0.015, units_per_em * 0.045);
    let l_slice = sample_vertical_slice(main, lx_probe);
    let r_slice = sample_vertical_slice(main, rx_probe);

    let (ly_bot, ly_top) = if let Some(s) = l_slice {
        s
    } else {
        let mut lmin = f64::INFINITY;
        let mut lmax = f64::NEG_INFINITY;
        let band = (units_per_em * 0.042).max(units_per_em * 0.02);
        for seg in main {
            for p in [seg.start(), seg.end()] {
                if p.x <= main_bb.min_x + band {
                    lmin = lmin.min(p.y);
                    lmax = lmax.max(p.y);
                }
            }
        }
        if lmin <= lmax {
            (lmin, lmax)
        } else {
            (main_bb.min_y, main_bb.min_y + units_per_em * 0.065)
        }
    };

    let (ry_bot, ry_top) = if let Some(s) = r_slice {
        s
    } else {
        let mut rmin = f64::INFINITY;
        let mut rmax = f64::NEG_INFINITY;
        let band = (units_per_em * 0.042).max(units_per_em * 0.02);
        for seg in main {
            for p in [seg.start(), seg.end()] {
                if p.x >= main_bb.max_x - band {
                    rmin = rmin.min(p.y);
                    rmax = rmax.max(p.y);
                }
            }
        }
        if rmin <= rmax {
            (rmin, rmax)
        } else {
            (main_bb.max_y - units_per_em * 0.10, main_bb.max_y)
        }
    };

    // Match the font's real stroke weight; for high-upem TrueType Nastaliq fonts
    // (e.g. Beaconhouse 2048 upem) enforce authentic qalam body thickness at thin join tips.
    let slice_thick = ly_top - ly_bot;
    let l_thick = if units_per_em >= 1500.0 {
        slice_thick
            .max(units_per_em * 0.052)
            .clamp(units_per_em * 0.048, units_per_em * 0.086)
    } else {
        slice_thick.clamp(units_per_em * 0.028, units_per_em * 0.086)
    };
    let ly_mid = 0.5 * (ly_bot + ly_top);
    let right_raw = (ry_top - ry_bot).max(0.0);
    let r_cap = if form == JoiningForm::Initial {
        l_thick * 0.72
    } else {
        l_thick * 1.05
    };
    let r_min = if form == JoiningForm::Initial {
        (l_thick * 0.46).max(units_per_em * 0.028)
    } else {
        (l_thick * 0.78).max(units_per_em * 0.036)
    };
    let r_thick = if right_raw > 0.0 {
        right_raw.min(r_cap)
    } else {
        l_thick * 0.62
    }
    .clamp(r_min, r_cap.max(r_min));

    // If rx_probe clipped a tall vertical tooth, anchor near the base entry stroke.
    let ry_mid = if right_raw > l_thick * 1.45 {
        ry_bot + l_thick * 0.45
    } else {
        0.5 * (ry_bot + ry_top)
    };

    let lx = main_bb.min_x;
    let rx = main_bb.max_x + stretch_dx.max(0.0);
    let span = (rx - lx).max(units_per_em * 0.25);

    // Subtle overlap feathers the seam against adjacent glyphs to prevent hairline gaps.
    let join_overlap = if form == JoiningForm::Medial {
        (units_per_em * 0.008).min(l_thick * 0.18)
    } else {
        (units_per_em * 0.005).min(l_thick * 0.14)
    };
    let lx_draw = lx - join_overlap;
    let rx_draw = if form == JoiningForm::Medial {
        rx + join_overlap
    } else {
        rx
    };
    let _ = seen_curve_dip;

    // Upem-invariant taut Nastaliq crescent arch (previously over-bowed 3.4x at 2048 upem):
    // - Sleek, flowing sweep (~3.4% of span, clamped to [0.014, 0.042] em).
    // - Crisp controlled reed-pen belly swell (never puffy or banana-shaped).
    let bow_top = (span * 0.034).clamp(units_per_em * 0.014, units_per_em * 0.042);
    let swell_gain = profile.swell_gain.clamp(0.08, 0.24);
    let belly_extra = (l_thick * swell_gain).clamp(units_per_em * 0.008, units_per_em * 0.020);
    let bow_bot = bow_top + belly_extra;

    // Explicit qalam bevel offset derived from profile.nib_angle_deg (~71.2 deg default).
    let nib_bevel_x = if form == JoiningForm::Initial {
        r_thick * profile.nib_bevel_ratio()
    } else {
        0.0
    };
    let top_l = Point::new(lx_draw, ly_mid + l_thick * 0.46);
    let bot_l = Point::new(lx_draw, ly_mid - l_thick * 0.54);
    let top_r = Point::new(rx_draw + nib_bevel_x * 0.55, ry_mid + r_thick * 0.46);
    let bot_r = Point::new(rx_draw - nib_bevel_x * 0.45, ry_mid - r_thick * 0.54);

    // Attenuate bow slightly on steeper diagonals so sweeps stay straight-flowing and monotonic.
    let edge_diag_slope = ((ry_mid - ly_mid) / (rx_draw - lx_draw).abs().max(1.0)).abs();
    let diag_damp = 1.0 / (1.0 + 1.5 * edge_diag_slope * edge_diag_slope);
    let top_dip = bow_top * diag_damp;
    let bot_dip = bow_bot * diag_damp;

    // Sample real contour edge tangents at the splice columns (clamped to ±0.14 slope
    // so noisy outlines never kick the curve), eliminating kinks on diagonal joins (`ک/گ`).
    let edge_slope_cap = 0.14_f64;
    let sample_edge_dir = |x_probe: f64, prefer_top: bool| -> Point {
        let mut best_y = if prefer_top { f64::NEG_INFINITY } else { f64::INFINITY };
        let mut best_d: Option<Point> = None;
        for seg in main {
            for t in seg.solve_x(x_probe) {
                let p = seg.eval(t);
                let better = if prefer_top { p.y > best_y } else { p.y < best_y };
                if better {
                    let eps = 0.01_f64;
                    let t0 = (t - eps).max(0.0);
                    let t1 = (t + eps).min(1.0);
                    let p0 = seg.eval(t0);
                    let p1 = seg.eval(t1);
                    let mut vx = p1.x - p0.x;
                    let mut vy = p1.y - p0.y;
                    if vx < 0.0 {
                        vx = -vx;
                        vy = -vy;
                    }
                    if vx > 1e-6 {
                        let slope = (vy / vx).clamp(-edge_slope_cap, edge_slope_cap);
                        let norm = (1.0 + slope * slope).sqrt();
                        best_y = p.y;
                        best_d = Some(Point::new(1.0 / norm, slope / norm));
                    }
                }
            }
        }
        best_d.unwrap_or(Point::new(0.0, 0.0))
    };

    let l_probe_x = main_bb.min_x + (main_bb.width() * 0.03).max(units_per_em * 0.008);
    let r_probe_x = main_bb.max_x - (main_bb.width() * 0.03).max(units_per_em * 0.008);
    let top_in_tan = sample_edge_dir(l_probe_x, true);
    let top_out_tan = sample_edge_dir(r_probe_x, true);
    let bot_in_l = sample_edge_dir(l_probe_x, false);
    let bot_out_r = sample_edge_dir(r_probe_x, false);
    // `bot_seg` runs right-to-left (`bot_r` -> `bot_l`), so reverse left-to-right tangents.
    let bot_start_tan = Point::new(-bot_out_r.x, -bot_out_r.y);
    let bot_end_tan = Point::new(-bot_in_l.x, -bot_in_l.y);

    // Use each edge's OWN chord frame via `bridge_single_cubic_crescent` with zero-inflection
    // guarantee (prevents S-bends into the next letter even on tapered diagonal `س`/`ش`).
    let top_seg = bridge_single_cubic_crescent(
        top_l,
        top_r,
        top_dip,
        0.44,
        top_in_tan,
        top_out_tan,
        units_per_em,
    );
    let bot_seg = bridge_single_cubic_crescent(
        bot_r,
        bot_l,
        bot_dip,
        0.56,
        bot_start_tan,
        bot_end_tan,
        units_per_em,
    );

    // Crisp slanted qalam nib entry cap (Initial) or tight join cap (Medial),
    // keeping total contour to exactly 4 pure cubic segments.
    let right_cap = if form == JoiningForm::Initial {
        let p1 = top_r.lerp(bot_r, 1.0 / 3.0);
        let p2 = top_r.lerp(bot_r, 2.0 / 3.0);
        Segment::Cubic(
            top_r,
            Point::new(p1.x + nib_bevel_x * 0.08, p1.y),
            Point::new(p2.x + nib_bevel_x * 0.04, p2.y),
            bot_r,
        )
    } else {
        let r_nib_out = join_overlap * 0.50;
        Segment::Cubic(
            top_r,
            Point::new(top_r.x + r_nib_out, top_r.y),
            Point::new(bot_r.x + r_nib_out, bot_r.y),
            bot_r,
        )
    };
    let l_nib_out = join_overlap * 0.50;
    let left_cap = Segment::Cubic(
        bot_l,
        Point::new(bot_l.x - l_nib_out, bot_l.y),
        Point::new(top_l.x - l_nib_out, top_l.y),
        top_l,
    );

    let mut apex_y = f64::NEG_INFINITY;
    for k in 0..=32 {
        apex_y = apex_y.max(top_seg.eval(k as f64 / 32.0).y);
    }

    let curve_contour = vec![top_seg, right_cap, bot_seg, left_cap];
    let center_x = 0.5 * (lx + rx);

    Some(KashidaCurve {
        contours: vec![curve_contour],
        center_x,
        apex_y,
        left_anchor: Point::new(lx, ly_mid),
        right_anchor: Point::new(rx, ry_mid),
    })
}

/// Find the safest, flattest vertical cut coordinate `cut_x` across a glyph's
/// main stroke contour while avoiding inner counters and multi-tooth crossings.

/// Check that a cut candidate sits inside a locally flat horizontal stroke segment
/// (`cx - eps` and `cx + eps` both cross exactly 2 edges with matching thickness).
/// Prevents slicing across tight diagonal stems or joints inside whole-word ligatures
/// (such as Jameel Noori Nastaleeq Regular).
fn cut_stability_penalty(
    main: &[Segment],
    cut_x: f64,
    thickness: f64,
    ref_slope: f64,
    units_per_em: f64,
) -> f64 {
    let eps = (units_per_em * 0.022).max(12.0);
    let mut max_rel_delta = 0.0f64;
    let mut max_slope_delta = 0.0f64;
    for probe_x in [cut_x - eps, cut_x + eps] {
        let mut ys = Vec::with_capacity(4);
        let mut slopes = Vec::with_capacity(4);
        for seg in main {
            for t in seg.solve_x(probe_x) {
                ys.push(seg.eval(t).y);
                let d = seg.deriv(t);
                let s = if d.x.abs() > 1e-5 {
                    (d.y / d.x).abs()
                } else {
                    999.0
                };
                slopes.push(s);
            }
        }
        if ys.len() != 2 {
            return 1.60;
        }
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p_thick = ys[1] - ys[0];
        let ratio = p_thick / thickness.max(1e-6);
        if !(0.60..=1.45).contains(&ratio) {
            return 1.60;
        }
        max_rel_delta = max_rel_delta.max((ratio - 1.0).abs());
        let p_avg_slope = 0.5 * (slopes[0] + slopes[1]);
        max_slope_delta = max_slope_delta.max((p_avg_slope - ref_slope).abs());
    }
    if max_rel_delta <= 0.26 && max_slope_delta <= 0.24 {
        max_rel_delta * 0.45
    } else {
        0.65 + max_rel_delta * 0.65
    }
}

fn is_stable_cut_run(
    main: &[Segment],
    cut_x: f64,
    thickness: f64,
    units_per_em: f64,
) -> bool {
    let eps = (units_per_em * 0.022).max(12.0);
    for probe_x in [cut_x - eps, cut_x + eps] {
        let mut ys = Vec::with_capacity(4);
        for seg in main {
            for t in seg.solve_x(probe_x) {
                ys.push(seg.eval(t).y);
            }
        }
        if ys.len() != 2 {
            return false;
        }
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p_thick = ys[1] - ys[0];
        if p_thick < thickness * 0.74 || p_thick > thickness * 1.30 {
            return false;
        }
    }
    true
}

/// Compute per-glyph covered base-character span from sorted unique HarfBuzz cluster
/// offsets. Detects whole-word ligatures in fonts like Jameel Noori Nastaleeq Regular
/// where a single glyph covers multiple logical characters.
fn compute_cluster_spans(
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
) -> HashMap<u32, (usize, String)> {
    let mut clusters: Vec<u32> = infos.iter().map(|i| i.cluster).collect();
    clusters.sort_unstable();
    clusters.dedup();
    let mut out = HashMap::with_capacity(clusters.len());
    let len = text.len();
    for (idx, &start_u32) in clusters.iter().enumerate() {
        let start = (start_u32 as usize).min(len);
        let end = clusters
            .get(idx + 1)
            .map(|&n| (n as usize).min(len))
            .unwrap_or(len);
        if start >= end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            out.insert(start_u32, (1, String::new()));
            continue;
        }
        let slice = &text[start..end];
        let mut base_chars = String::new();
        for ch in slice.chars() {
            if is_word_break(ch) {
                break;
            }
            if !is_transparent_mark(ch) {
                base_chars.push(ch);
            }
        }
        let count = base_chars.chars().count().max(1);
        out.insert(start_u32, (count, base_chars));
    }
    out
}

pub fn find_best_cut(
    contours: &[Contour],
    units_per_em: f64,
    config: &KashidaConfig,
) -> Option<CutCandidate> {
    if contours.is_empty() || units_per_em <= 0.0 {
        return None;
    }

    let mut bbs = Vec::with_capacity(contours.len());
    for c in contours {
        bbs.push(contour_bbox(c)?);
    }

    let (main_idx, _) = bbs.iter().enumerate().max_by(|(_, a), (_, b)| {
        a.area()
            .partial_cmp(&b.area())
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;

    let main_bb = bbs[main_idx];
    let main_width = main_bb.width();
    if main_width < units_per_em * config.min_width_ratio {
        return None;
    }

    let main = &contours[main_idx];
    let start_pct = (config.scan_start * 100.0).round() as i32;
    let end_pct = (config.scan_end * 100.0).round() as i32;
    let min_thick = units_per_em * config.min_thickness_ratio;
    let max_thick = units_per_em * config.max_thickness_ratio;

    let mut best: Option<CutCandidate> = None;

    for step in start_pct..=end_pct {
        let frac = step as f64 / 100.0;
        let cx = main_bb.min_x + main_width * frac;

        let hits_secondary = bbs.iter().enumerate().any(|(i, bb)| {
            i != main_idx && main_bb.contains(bb, 1.0) && bb.min_x <= cx && cx <= bb.max_x
        });
        if hits_secondary {
            continue;
        }

        let mut crossings: Vec<(f64, f64)> = Vec::with_capacity(4);
        for seg in main {
            for t in seg.solve_x(cx) {
                let pt = seg.eval(t);
                let d = seg.deriv(t);
                let slope = if d.x.abs() > 1e-5 {
                    (d.y / d.x).abs()
                } else {
                    999.0
                };
                crossings.push((pt.y, slope));
            }
        }

        if crossings.len() != 2 {
            continue;
        }

        crossings.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let (y_bottom, s_bot) = crossings[0];
        let (y_top, s_top) = crossings[1];
        let thickness = y_top - y_bottom;
        if thickness < min_thick || thickness > max_thick {
            continue;
        }

        let max_slope = s_bot.max(s_top);
        if max_slope > config.max_slope {
            continue;
        }

        let avg_slope = 0.5 * (s_bot + s_top);
        let stability_penalty = cut_stability_penalty(main, cx, thickness, avg_slope, units_per_em);
        let center_bias = (frac - 0.5).abs() * 0.12;
        let score = avg_slope * 2.0
            + max_slope * 0.5
            + (thickness / units_per_em) * 1.5
            + stability_penalty
            + center_bias;

        let is_better = best.as_ref().map_or(true, |b| score < b.score);
        if is_better {
            best = Some(CutCandidate {
                score,
                cut_x: cx,
                main_idx,
                bowl_left: main_bb.min_x + 0.12 * main_width,
                main_width,
                y_bottom,
                y_top,
                bbs: bbs.clone(),
            });
        }
    }

    best
}

/// Extract the first Unicode scalar value starting at a UTF-8 byte cluster offset.
#[inline]
pub fn char_at_cluster(text: &str, cluster: u32) -> Option<char> {
    let idx = cluster as usize;
    text.get(idx..)?.chars().next()
}

enum StretchAction {
    SeenCurve { form: JoiningForm },
    CurvedCut { cut: CutCandidate, form: JoiningForm, is_ligature: bool },
}

struct CandidateEntry {
    priority: f64,
    glyph_idx: usize,
    action: StretchAction,
}

enum MarkShift {
    SeenCurve {
        base_idx: usize,
        curve_cx: f64,
        curve_apex_y: f64,
    },
    CurvedCut {
        base_idx: usize,
        stretch_dx: i32,
        main_min_x: f64,
        main_max_x: f64,
        cut_x: f64,
        is_ligature: bool,
        eye_bbs: Vec<BBox>,
    },
}

/// Returns `true` if a glyph's main outline extends significantly right past its
/// own `x_advance` (such as Nastaliq `YehBarreeFin` for `ے`/`ۓ`), meaning the
/// following glyph sits physically over its tail. Slicing inside an overhang
/// shifts the preceding letter off the neck join and breaks the word apart.
#[inline]
pub fn has_right_overhang(contours: &[Contour], x_advance: i32, units_per_em: f64) -> bool {
    let mut max_x = f64::NEG_INFINITY;
    for c in contours {
        if let Some(bb) = contour_bbox(c) {
            max_x = max_x.max(bb.max_x);
        }
    }
    max_x.is_finite() && max_x > x_advance as f64 + units_per_em * 0.15
}

/// Apply contextual, pure-geometry vector Bezier Kashida elongation (`v0.9.1`)
/// directly to shaped glyphs.
///
/// Enforces `config.max_stretches_per_word` across spaces and Urdu punctuation
/// (`،`, `۔`, `؟`, `؛`, newlines) using calligraphic priority scoring.
/// Never stretches zero-advance diacritics (zabar, zer/izafat, pesh, tashdeed).
pub fn apply_vector_kashida_with_config(
    face: &rustybuzz::Face,
    glyphs: &mut [GlyphPath],
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
    strength: f32,
    config: &KashidaConfig,
) -> usize {
    apply_vector_kashida_internal(face, glyphs, infos, text, strength, config, None)
}

fn apply_vector_kashida_internal(
    face: &rustybuzz::Face,
    glyphs: &mut [GlyphPath],
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
    strength: f32,
    config: &KashidaConfig,
    max_line_words: Option<usize>,
) -> usize {
    if !strength.is_finite()
        || strength <= 0.0
        || glyphs.is_empty()
        || glyphs.len() != infos.len()
        || config.max_stretches_per_word == 0
    {
        return 0;
    }
    let strength = (strength as f64).clamp(0.0, 2.0);
    let forms = compute_joining_forms(text);

    let mut base_pen_x = Vec::with_capacity(glyphs.len());
    let mut pen: i32 = 0;
    for g in glyphs.iter() {
        base_pen_x.push(pen);
        pen = pen.saturating_add(g.x_advance);
    }

    // Identify right-overhanging glyphs (e.g. YehBarreeFin for `ے`/`ۓ`) so neither
    // the overhanging glyph nor any letter perched directly over its tail gets split.
    let mut word_has_overhang: HashMap<usize, bool> = HashMap::new();
    for i in 0..glyphs.len() {
        if glyphs[i].x_advance <= 0 {
            continue;
        }
        let Some(&(ch, form, word_id)) = forms.get(&infos[i].cluster) else {
            continue;
        };
        if matches!(ch, 'ے' | 'ۓ') && form == JoiningForm::Final {
            word_has_overhang.insert(word_id, true);
            continue;
        }
        // Keep Bari Yeh (ے/ۓ) Final guard only; Nastaliq cascades naturally.
    }

    let prev_chars = prev_base_char_map(text);
    let next_chars = next_base_char_map(text);
    let cluster_spans = compute_cluster_spans(infos, text);
    // Protect sacred words (`الله` / `اللہ`) and compute per-word end positions for
    // Microsoft/Blink nearest-to-word-end tie-breaking.
    let mut sacred_words: HashMap<usize, bool> = HashMap::new();
    let mut word_texts: HashMap<usize, String> = HashMap::new();
    let mut word_texts_clean: HashMap<usize, String> = HashMap::new();
    let mut word_texts_len: HashMap<usize, usize> = HashMap::new();
    let mut word_last_cluster: HashMap<usize, u32> = HashMap::new();
    for (&bp, &(ch, _, wid)) in &forms {
        if !is_word_break(ch) {
            word_last_cluster
                .entry(wid)
                .and_modify(|m| {
                    if bp > *m {
                        *m = bp;
                    }
                })
                .or_insert(bp);
        }
    }
    {
        let mut cur_wid: usize = 0;
        let mut in_w = false;
        for ch in text.chars() {
            if is_word_break(ch) {
                if in_w {
                    cur_wid += 1;
                    in_w = false;
                }
            } else {
                in_w = true;
                word_texts.entry(cur_wid).or_default().push(ch);
            }
        }
        for (wid, w) in word_texts {
            let base_str: String = w.chars().filter(|&c| !is_transparent_mark(c)).collect();
            let base_len = base_str.chars().count();
            word_texts_clean.insert(wid, base_str);
            word_texts_len.insert(wid, base_len);
            if is_sacred_word(&w) {
                sacred_words.insert(wid, true);
            }
        }
    }
    // Protect multi-mark `YehBarreeFin` words (`لیے` YBc1, `پیسے` YBc1+YBc2) where separate
    // positioned marks sit far along the tail overhang (`x_offset >= 0.50 * upem`).
    let mut remote_mark_words: HashMap<usize, bool> = HashMap::new();
    for i in 0..glyphs.len() {
        if glyphs[i].x_advance != 0 {
            continue;
        }
        let upem = glyphs[i].units_per_em.max(1) as f64;
        if glyphs[i].x_offset as f64 >= upem * 0.50 {
            if let Some(&(ch, form, wid)) = forms.get(&infos[i].cluster) {
                if matches!(ch, 'ے' | 'ۓ') && form == JoiningForm::Final {
                    remote_mark_words.insert(wid, true);
                }
            }
        }
    }

    let mut by_word: HashMap<usize, Vec<CandidateEntry>> = HashMap::new();

    for i in 0..glyphs.len() {
        if glyphs[i].x_advance <= 0 {
            continue;
        }
        let Some(&(ch, form, word_id)) = forms.get(&infos[i].cluster) else {
            continue;
        };
        let (span_base_count, span_text) = cluster_spans
            .get(&infos[i].cluster)
            .map(|(c, t)| (*c, t.as_str()))
            .unwrap_or((1, ""));
        let is_ligature = span_base_count > 1;

        if is_transparent_mark(ch) {
            continue;
        }
        // For single-char glyphs, require eligible_chars.
        // For multi-char ligatures (Jameel Noori Nastaleeq Regular), NEVER use SeenCurve
        // (it would erase the other letters in the ligature!). Only allow safe CurvedCut.
        // Explicit Nastaliq rules (`v1.0.2`):
        // - Noon Ghunna (`ں`), Bari Yeh (`ے`/`ۓ`), and Final/Isolated Choti Yeh (`ی`/`ي`)
        //   are never stretched (keeps کے، ہے، رہتے، پیسے، کرتے، کی، میں unbroken).
        if !is_ligature
            && (matches!(ch, 'ں' | 'ے' | 'ۓ')
                || (matches!(ch, 'ی' | 'ي' | 'ى')
                    && matches!(form, JoiningForm::Final | JoiningForm::Isolated))
                || !config.eligible_chars.contains(&ch))
        {
            continue;
        }
        // Tuts+ calligraphy rule: avoid stretching 2-letter words (`کے`, `ہے`, `کی`, etc.).
        if !is_ligature {
            let word_base_len = word_texts_len.get(&word_id).copied().unwrap_or(0);
            if word_base_len <= 2 {
                continue;
            }
        }
        let gid = GlyphId(infos[i].glyph_id as u16);
        let upem = glyphs[i].units_per_em.max(1) as f64;
        if let Some(gname) = face.glyph_name(gid) {
            if is_connector_glyph(gname) {
                continue;
            }
        }
        // In character-based fonts (e.g. Beaconhouse), skip tiny joint glyphs when a full body exists.
        if !is_ligature && (glyphs[i].x_advance as f64) < upem * 0.16 {
            continue;
        }
        if is_ligature {
            let all_arabic = !span_text.is_empty()
                && span_text
                    .chars()
                    .all(|c| ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{FB50}'..='\u{FEFF}').contains(&c));
            if !all_arabic
                || is_sacred_word(span_text)
                || span_text.contains('ے')
                || span_text.contains('ۓ')
            {
                continue;
            }
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            let mut lig_cfg = config.clone();
            lig_cfg.max_slope = lig_cfg.max_slope.min(0.32);
            lig_cfg.min_width_ratio = lig_cfg.min_width_ratio.max(0.45);
            lig_cfg.scan_start = 0.22;
            lig_cfg.scan_end = 0.78;
            if let Some(cut) = find_best_cut(&contours, upem, &lig_cfg) {
                let thickness = cut.y_top - cut.y_bottom;
                if is_stable_cut_run(&contours[cut.main_idx], cut.cut_x, thickness, upem) {
                    by_word.entry(word_id).or_default().push(CandidateEntry {
                        priority: 88.0 - cut.score * 10.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut {
                            cut,
                            form: JoiningForm::Final,
                            is_ligature: true,
                        },
                    });
                }
            }
            continue;
        }
        // Protect connected `ے`/`ۓ` combos from breaking apart: never stretch a preceding
        // glyph perched over `YehBarreeFin`'s overhang — only allow stretching `ے`/`ۓ` itself,
        // where shifting `x >= cut_x` and `x_advance` by `+stretch_dx` keeps the neck join locked.
        let prv = prev_chars.get(&infos[i].cluster).copied().flatten();
        let nxt = next_chars.get(&infos[i].cluster).copied().flatten();
        if is_forbidden_kashida_pair(ch, nxt) {
            continue;
        }
        let corpus_bonus = if config.v3_mode {
            let cb = nxt.map_or(0.0, |n| bigram_corpus_bonus(ch, n));
            let mk = nxt.map_or(false, |n| is_classic_murakkab(ch, n));
            let db = nxt.map_or(0.0, |n| classical_drill_bonus(ch, n));
            site_quality(0.0, cb, mk, db, 0.0, 0, false)
        } else {
            nxt.map_or(0.0, |n| bigram_corpus_bonus(ch, n))
                + if nxt.map_or(false, |n| is_classic_murakkab(ch, n)) { 2.0 } else { 0.0 }
        };
        // Gutub & Al-Nazer Table 1: only allow stretching after dual-joining letters
        // (keeping Bari Yeh Final self-stretch allowed since it elongates its own bowl).
        if !accepts_kashida_after(ch) && !(matches!(ch, 'ے' | 'ۓ') && form == JoiningForm::Final) {
            continue;
        }
        if sacred_words.get(&word_id).copied().unwrap_or(false) {
            continue;
        }
        if remote_mark_words.get(&word_id).copied().unwrap_or(false) {
            continue;
        }
        if word_has_overhang.get(&word_id).copied().unwrap_or(false)
            && !(matches!(ch, 'ے' | 'ۓ') && form == JoiningForm::Final)
        {
            continue;
        }

        let gid = GlyphId(infos[i].glyph_id as u16);
        let upem = glyphs[i].units_per_em.max(1) as f64;

        // v1.3.0: ص/ض medial connector (classic murakkab: صا، صت، صف، صک...)
        if matches!(ch, 'ص' | 'ض')
            && form == JoiningForm::Medial
            && nxt.map_or(false, accepts_kashida_before)
            && !is_forbidden_kashida_pair(ch, nxt)
        {
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_some() {
                let contours = collector.into_contours();
                if let Some(cut) = find_best_cut(&contours, upem, config) {
                    by_word.entry(word_id).or_default().push(CandidateEntry {
                        priority: 106.0 + corpus_bonus - cut.score * 8.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                    });
                }
            }
            continue;
        }

        // Tier 1: Final/Isolated sweeping flat bowls (`ف`, `ب`, `پ`, `ت`, `ٹ`, `ث`, `ک`, `گ`, `ے`).
        if FINAL_BOWL_CHARS.contains(&ch)
            && matches!(form, JoiningForm::Final | JoiningForm::Isolated)
        {
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            if let Some(cut) = find_best_cut(&contours, upem, config) {
                // Prioritize clean flat Final daraz bowls (`ب`/`پ`/`ت`/`ٹ`/`ث`/`ف`, e.g. نشست/حرمت/محنت)
                // just like Jameel Noori Kasheeda; Isolated bowls stay low-priority fallback.
                let base_prio = match (ch, form) {
                    ('ے' | 'ۓ', _) => 108.0,
                    ('ف' | 'ب' | 'پ' | 'ت' | 'ٹ' | 'ث', JoiningForm::Final) => 104.0,
                    ('ف' | 'ب' | 'پ' | 'ت' | 'ٹ' | 'ث', JoiningForm::Isolated) => 32.0,
                    ('ک' | 'ك' | 'گ', JoiningForm::Final) => 96.0,
                    ('ک' | 'ك' | 'گ', JoiningForm::Isolated) => 30.0,
                    _ => 55.0,
                };
                by_word.entry(word_id).or_default().push(CandidateEntry {
                    priority: base_prio + corpus_bonus - cut.score * 10.0,
                    glyph_idx: i,
                    action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                });
            }
            continue;
        }

        // Tier 2: Authentic Nastaliq medial/initial calligraphic joints (`ع`, `چ`/`ج`/`ح`/`خ`, `ف`, `ی`, `م`).
        if form == JoiningForm::Medial
            && matches!(ch, 'ع' | 'غ' | 'چ' | 'ج' | 'ح' | 'خ' | 'ف' | 'ی')
            && nxt.map_or(false, accepts_kashida_before)
        {
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            if let Some(cut) = find_best_cut(&contours, upem, config) {
                let base_prio = match ch {
                    'ع' => 96.0,
                    'چ' => 95.0,
                    'ف' => 94.0,
                    'ی' => 92.0,
                    _ => 86.0,
                };
                by_word.entry(word_id).or_default().push(CandidateEntry {
                    priority: base_prio + corpus_bonus - cut.score * 10.0,
                    glyph_idx: i,
                    action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                });
            }
            continue;
        }

        if form == JoiningForm::Initial
            && INITIAL_SWEEP_CHARS.contains(&ch)
            && nxt.map_or(false, accepts_kashida_before)
            && !matches!(nxt, Some('و' | 'ی'))
        {
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            if let Some(cut) = find_best_cut(&contours, upem, config) {
                if cut.main_width >= upem * 0.22 {
                    let base_prio = match ch {
                        'ع' => 91.0,
                        'م' => 84.0,
                        _ => 78.0,
                    };
                    by_word.entry(word_id).or_default().push(CandidateEntry {
                        priority: base_prio + corpus_bonus - cut.score * 10.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                    });
                }
            }
            continue;
        }

        // Tier 3: Initial / medial Seen & Sheen -> seamless diagonal kashida-e-seen curve.
        // Incorporates Rashid Hasan Khan (`Ibarat Kaisay Likhain`, pp. 47-48) rules:
        // - Blocks invalid `شخ`/`سخ` kashish (`Fan-e-Khushnawisi`, p. 27).
        // - Prefers `ش` kashish when both `س` and `ش` appear in the same word (`شمس`).
        // - Boosts kashish adjacent to tooth letters (`ب/پ/ت/ٹ/ث/ن/ی/ئ`).
        if matches!(ch, 'ا' | 'آ' | 'أ' | 'إ' | 'ٱ' | 'ء') {
            continue;
        }
        if SEEN_CHARS.contains(&ch) {
            // Only apply SeenCurve before baseline/safe joining letters.
            let safe_seen_next = nxt.map_or(false, |nc| {
                matches!(
                    nc,
                    'ب' | 'پ' | 'ت' | 'ٹ' | 'ث' | 'ن' | 'ں' | 'ی' | 'ے' | 'ئ'
                        | 'ر' | 'ڑ' | 'ز' | 'ژ' | 'د' | 'ڈ' | 'ذ' | 'ف' | 'ق'
                        | 'ل' | 'م' | 'ہ' | 'ھ' | 'س' | 'ش'
                )
            });
            if config.enable_seen_curve
                && matches!(form, JoiningForm::Initial | JoiningForm::Medial)
                && safe_seen_next
                && !is_invalid_seen_kashida_pair(ch, nxt)
            {
                let word_clean = word_texts_clean.get(&word_id).map(String::as_str).unwrap_or("");
                let seen_adj = seen_kashish_priority_adj(word_clean, ch, prv, nxt);
                let base_seen = if form == JoiningForm::Initial { 82.0 } else { 76.0 };
                let priority = base_seen + seen_adj + corpus_bonus;
                by_word.entry(word_id).or_default().push(CandidateEntry {
                    priority,
                    glyph_idx: i,
                    action: StretchAction::SeenCurve { form },
                });
            }
            continue;
        }

        // Tier 4: Fallback broad medial sweeps (`ل`, `ب`, `ت`, `ک`, `گ`, `ص`, `ض`).
        if MEDIAL_SWEEP_CHARS.contains(&ch) && form == JoiningForm::Medial {
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            if let Some(cut) = find_best_cut(&contours, upem, config) {
                if cut.main_width >= upem * 0.22 {
                    by_word.entry(word_id).or_default().push(CandidateEntry {
                        priority: 56.0 + corpus_bonus - cut.score * 10.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                    });
                }
            }
        }
    }

    let mut cluster_shifts: HashMap<u32, MarkShift> = HashMap::new();
    let mut stretched_count = 0usize;

    let mut word_order: Vec<(f64, usize, usize)> = by_word
        .iter()
        .map(|(&wid, entries)| {
            let best_prio = entries
                .iter()
                .map(|e| e.priority)
                .fold(f64::NEG_INFINITY, f64::max);
            let wlen = word_texts_len.get(&wid).copied().unwrap_or(0);
            let rank = best_prio + (wlen.min(7) as f64) * 1.5;
            (rank, wlen, wid)
        })
        .collect();
    if let Some(cap) = max_line_words {
        word_order.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        word_order.truncate(cap);
    } else {
        word_order.sort_by_key(|&(_, _, wid)| wid);
    }
    let word_ids: Vec<usize> = word_order.into_iter().map(|(_, _, wid)| wid).collect();

    for wid in word_ids {
        let mut entries = by_word.remove(&wid).unwrap_or_default();
        entries.sort_by(|a, b| {
            b.priority
                .partial_cmp(&a.priority)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.glyph_idx.cmp(&b.glyph_idx))
        });

        let word_base_len = word_texts_len.get(&wid).copied().unwrap_or(4);
        let len_weight = match word_base_len {
            0..=3 => 0.74,
            4 => 0.90,
            _ => 1.06,
        };

        // If the word has any internal (non-isolated) connector candidate,
        // ignore Isolated bowls (so انصاف stretches ص-ا, not isolated ف).
        let has_internal = entries.iter().any(|e| e.priority >= 70.0);
        let filtered: Vec<CandidateEntry> = entries
            .into_iter()
            .filter(|e| {
                !has_internal
                    || !matches!(
                        e.action,
                        StretchAction::CurvedCut {
                            form: JoiningForm::Isolated,
                            ..
                        }
                    )
            })
            .collect();
        for entry in filtered.into_iter().take(config.max_stretches_per_word) {
            let i = entry.glyph_idx;
            let gid = GlyphId(infos[i].glyph_id as u16);
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            let upem = glyphs[i].units_per_em.max(1) as f64;

            match entry.action {
                StretchAction::SeenCurve { form } => {
                    let active_profile = config.profile.unwrap_or_default();
                    let (qat, kashish_qat) = if config.v3_mode {
                        let q = measure_qat(active_profile.stroke_thickness_em * upem, upem);
                        (q, KASHISH_QAT)
                    } else {
                        (upem / 14.0, 5.0)
                    };
                    let stretch_dx = (strength * kashish_qat * qat * len_weight).round() as i32;
                    if stretch_dx <= 0 {
                        continue;
                    }
                    let Some(curve) = build_kashida_curve_with_profile(
                        &contours,
                        form,
                        stretch_dx as f64,
                        upem,
                        &active_profile,
                    ) else {
                        continue;
                    };
                    glyphs[i].path_d = contours_to_svg_d(&curve.contours);
                    glyphs[i].x_advance = glyphs[i].x_advance.saturating_add(stretch_dx);
                    cluster_shifts.insert(
                        infos[i].cluster,
                        MarkShift::SeenCurve {
                            base_idx: i,
                            curve_cx: curve.center_x,
                            curve_apex_y: curve.apex_y,
                        },
                    );
                    stretched_count += 1;
                }
                StretchAction::CurvedCut { cut, form, is_ligature } => {
                    let width_ratio = (cut.main_width / upem).min(1.0);
                    let base_stretch = if is_ligature {
                        // Conservative, proportional stretch for whole-word ligatures (JNN Regular).
                        upem * (0.48 + 0.16 * width_ratio)
                    } else if matches!(form, JoiningForm::Medial | JoiningForm::Initial) {
                        // Balanced medial & initial connector length.
                        upem * (0.62 + 0.18 * width_ratio)
                    } else {
                        // Sleek, authoritative final/isolated bowl sweep.
                        upem * (0.60 + 0.28 * width_ratio)
                    };
                    let stretch_dx = (strength * base_stretch * len_weight).round() as i32;
                    if stretch_dx <= 0 {
                        continue;
                    }
                    let y_mid = 0.5 * (cut.y_bottom + cut.y_top);
                    let stretched = stretch_contours_curved_ex(
                        &contours,
                        cut.main_idx,
                        &cut.bbs,
                        cut.cut_x,
                        stretch_dx as f64,
                        cut.bowl_left,
                        y_mid,
                        upem,
                        is_ligature,
                    );
                    glyphs[i].path_d = contours_to_svg_d(&stretched);
                    glyphs[i].x_advance = glyphs[i].x_advance.saturating_add(stretch_dx);
                    let main_bb = cut.bbs[cut.main_idx];
                    let eye_bbs: Vec<BBox> = cut
                        .bbs
                        .iter()
                        .enumerate()
                        .filter(|&(idx, bb)| idx != cut.main_idx && main_bb.contains(bb, 1.0))
                        .map(|(_, &bb)| bb)
                        .collect();
                    cluster_shifts.insert(
                        infos[i].cluster,
                        MarkShift::CurvedCut {
                            base_idx: i,
                            stretch_dx,
                            main_min_x: main_bb.min_x,
                            main_max_x: main_bb.max_x,
                            cut_x: cut.cut_x,
                            is_ligature,
                            eye_bbs,
                        },
                    );
                    stretched_count += 1;
                }
            }
        }
    }

    // Re-center separate zero-advance nuqta glyphs while keeping diacritics attached.
    if !cluster_shifts.is_empty() {
        for m_idx in 0..glyphs.len() {
            if glyphs[m_idx].x_advance != 0 {
                continue;
            }
            let Some(shift) = cluster_shifts.get(&infos[m_idx].cluster) else {
                continue;
            };

            let gid = GlyphId(infos[m_idx].glyph_id as u16);
            let mut collector = OutlineCollector::new();
            let (mark_cx, mark_min_y) = if face.outline_glyph(gid, &mut collector).is_some() {
                let cs = collector.into_contours();
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                for c in &cs {
                    if let Some(bb) = contour_bbox(c) {
                        min_x = min_x.min(bb.min_x);
                        max_x = max_x.max(bb.max_x);
                        min_y = min_y.min(bb.min_y);
                    }
                }
                if min_x <= max_x {
                    (0.5 * (min_x + max_x), min_y)
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };

            match *shift {
                MarkShift::SeenCurve {
                    base_idx,
                    curve_cx,
                    curve_apex_y,
                } => {
                    let upem = glyphs[base_idx].units_per_em.max(1) as f64;
                    let desired_abs_x = base_pen_x[base_idx] as f64
                        + glyphs[base_idx].x_offset as f64
                        + curve_cx;
                    let cur_abs_x =
                        base_pen_x[m_idx] as f64 + glyphs[m_idx].x_offset as f64 + mark_cx;
                    let dx = (desired_abs_x - cur_abs_x).round() as i32;
                    glyphs[m_idx].x_offset = glyphs[m_idx].x_offset.saturating_add(dx);

                    let eye_clear = if config.v3_mode {
                        let prof = config.profile.unwrap_or_default();
                        eye_dot_clearance(prof.qat_units(upem), upem)
                    } else {
                        upem * 0.09
                    };
                    let min_clear = glyphs[base_idx].y_offset as f64
                        + curve_apex_y
                        + (eye_clear * 0.62).max(upem * 0.055);
                    if (glyphs[m_idx].y_offset as f64 + mark_min_y) < min_clear {
                        glyphs[m_idx].y_offset = (glyphs[base_idx].y_offset as f64
                            + curve_apex_y
                            + eye_clear
                            - mark_min_y)
                            .round() as i32;
                    }
                }
                MarkShift::CurvedCut {
                    base_idx,
                    stretch_dx,
                    main_min_x,
                    main_max_x,
                    cut_x,
                    is_ligature,
                    ref eye_bbs,
                } => {
                    let upem = glyphs[base_idx].units_per_em.max(1) as f64;
                    let eye_tol = upem * 0.08;
                    let mark_abs_x =
                        base_pen_x[m_idx] as f64 + glyphs[m_idx].x_offset as f64 + mark_cx;
                    let base_abs_origin =
                        base_pen_x[base_idx] as f64 + glyphs[base_idx].x_offset as f64;
                    let local_x = mark_abs_x - base_abs_origin;

                    // Dots anchored over a closed loop head (ف، ق، ص، ض) follow +stretch_dx.
                    // Bowl dots (ب، پ، ت، ٹ، ث) truly re-center over the stretched bowl midpoint.
                    let over_eye = eye_bbs
                        .iter()
                        .any(|e| local_x >= e.min_x - eye_tol && local_x <= e.max_x + eye_tol);
                    if over_eye {
                        glyphs[m_idx].x_offset =
                            glyphs[m_idx].x_offset.saturating_add(stretch_dx);
                    } else if is_ligature {
                        let cut_band = upem * 0.12;
                        let dx = if local_x > cut_x + cut_band {
                            stretch_dx
                        } else if local_x < cut_x - cut_band {
                            0
                        } else {
                            (stretch_dx as f64 * 0.5).round() as i32
                        };
                        glyphs[m_idx].x_offset = glyphs[m_idx].x_offset.saturating_add(dx);
                    } else if local_x >= main_min_x - eye_tol && local_x <= main_max_x + eye_tol {
                        let dx = if config.v3_mode {
                            let target_x = crate::geometry::remap_dot_x_proportional(
                                local_x,
                                main_min_x,
                                main_max_x,
                                stretch_dx as f64,
                            );
                            (target_x - local_x).clamp(0.0, stretch_dx as f64)
                        } else {
                            let target_cx = 0.5 * (main_min_x + main_max_x + stretch_dx as f64);
                            (target_cx - local_x).clamp(0.0, stretch_dx as f64)
                        };
                        glyphs[m_idx].x_offset =
                            glyphs[m_idx].x_offset.saturating_add(dx.round() as i32);
                    } else {
                        glyphs[m_idx].x_offset = glyphs[m_idx]
                            .x_offset
                            .saturating_add((stretch_dx as f64 * 0.5).round() as i32);
                    }
                }
            }
        }
    }

    stretched_count
}


/// Line-level vector Bezier Kashida justification (`v1.0.0`).
///
/// Allocates `slack_units` across the line's eligible words instead of applying
/// one uniform `strength` globally. Preserves every `v0.9.4` safety guard
/// (multi-char ligature detection, `is_stable_cut_run`, `stretch_contours_curved_ex`,
/// `لا`/`اللہ`, `ص+و`/`م+و/ی`, `ں` exclusion, and multi-mark `YehBarreeFin` protection).
///
/// Returns `(total_added_advance_units, stretched_glyph_count)`.
pub fn justify_line_vector_kashida(
    face: &rustybuzz::Face,
    glyphs: &mut [GlyphPath],
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
    slack_units: i32,
    config: &KashidaConfig,
) -> (i32, usize) {
    if slack_units <= 0
        || glyphs.is_empty()
        || glyphs.len() != infos.len()
        || config.max_stretches_per_word == 0
    {
        return (0, 0);
    }

    let natural_adv: i32 = glyphs
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));

    // Probe unit gain at strength = 1.0 on a cloned glyph slice (pure in-memory, O(N)).
    let mut probe = glyphs.to_vec();
    let probe_count =
        apply_vector_kashida_internal(face, &mut probe, infos, text, 1.0, config, None);
    if probe_count == 0 {
        return (0, 0);
    }
    let unit_adv: i32 = probe
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));
    let unit_gain = unit_adv.saturating_sub(natural_adv);
    if unit_gain <= 0 {
        return (0, 0);
    }

    // Soft per-line cap: on dense lines (>= 6 stretched candidates), prefer fewer
    // higher-priority sites when they can comfortably absorb the slack.
    let mut selected_cap: Option<usize> = None;
    let mut selected_gain = unit_gain;
    if probe_count >= 6 {
        let soft_cap = ((probe_count as f64) * 0.68).ceil().max(4.0) as usize;
        if soft_cap < probe_count {
            let mut capped_probe = glyphs.to_vec();
            let capped_count = apply_vector_kashida_internal(
                face,
                &mut capped_probe,
                infos,
                text,
                1.0,
                config,
                Some(soft_cap),
            );
            let capped_adv: i32 = capped_probe
                .iter()
                .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));
            let capped_gain = capped_adv.saturating_sub(natural_adv);
            if capped_count > 0 && (slack_units as f64) <= (capped_gain as f64) * 1.15 {
                selected_cap = Some(soft_cap);
                selected_gain = capped_gain;
            }
        }
    }

    // Solve proportional strength so the line flushes cleanly without overshooting.
    let target_strength =
        ((slack_units as f64) / (selected_gain as f64)).clamp(0.10, 1.35) as f32;
    let count = apply_vector_kashida_internal(
        face,
        glyphs,
        infos,
        text,
        target_strength,
        config,
        selected_cap,
    );
    let final_adv: i32 = glyphs
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));
    (final_adv.saturating_sub(natural_adv), count)
}

/// Marginal-gain line-level vector Kashida allocator (`v3.0.0`).
///
/// Follows *InPage* calligraphic discipline: prefers **fewer, stronger** stretches
/// on the highest-scoring sites before activating additional lower-priority words.
/// Automatically probes a clean-room [`FontKashidaProfile`] if `config.profile` is `None`.
pub fn justify_line_vector_kashida_v3(
    face: &rustybuzz::Face,
    glyphs: &mut [GlyphPath],
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
    slack_units: i32,
    config: &KashidaConfig,
) -> (i32, usize) {
    if slack_units <= 0
        || glyphs.is_empty()
        || glyphs.len() != infos.len()
        || config.max_stretches_per_word == 0
    {
        return (0, 0);
    }

    let mut cfg = config.clone();
    cfg.v3_mode = true;
    let profile = cfg.profile.unwrap_or_else(|| probe_profile(face));
    cfg.profile = Some(profile);

    let natural_adv: i32 = glyphs
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));

    // Step 1: Discover total available stretchable words at unit strength.
    let mut full_probe = glyphs.to_vec();
    let full_count =
        apply_vector_kashida_internal(face, &mut full_probe, infos, text, 1.0, &cfg, None);
    if full_count == 0 {
        return (0, 0);
    }
    let full_gain = full_probe
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance))
        .saturating_sub(natural_adv);
    if full_gain <= 0 {
        return (0, 0);
    }

    // Step 2: Marginal-gain search for the smallest top-K word set that absorbs
    // `slack_units` within `profile.max_stretch_ratio` (stronger, fewer kasheedas).
    let max_ratio = profile.max_stretch_ratio.clamp(1.0, 1.55);
    let mut chosen_k = full_count;
    let mut chosen_gain = full_gain;
    for k in 1..full_count {
        let mut probe_k = glyphs.to_vec();
        let cnt_k = apply_vector_kashida_internal(
            face,
            &mut probe_k,
            infos,
            text,
            1.0,
            &cfg,
            Some(k),
        );
        if cnt_k == 0 {
            continue;
        }
        let gain_k = probe_k
            .iter()
            .fold(0i32, |acc, g| acc.saturating_add(g.x_advance))
            .saturating_sub(natural_adv);
        if gain_k > 0 && (slack_units as f64) <= (gain_k as f64) * max_ratio {
            chosen_k = k;
            chosen_gain = gain_k;
            break;
        }
    }

    let target_strength =
        ((slack_units as f64) / (chosen_gain as f64)).clamp(0.10, max_ratio) as f32;
    let count = apply_vector_kashida_internal(
        face,
        glyphs,
        infos,
        text,
        target_strength,
        &cfg,
        Some(chosen_k),
    );
    let final_adv: i32 = glyphs
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));
    (final_adv.saturating_sub(natural_adv), count)
}
