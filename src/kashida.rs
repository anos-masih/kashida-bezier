//! Kashida joining-form analysis, `kashida-e-seen` curve replacement (`س`/`ش`),
//! curved tapered bowl slicing, nuqta/diacritic safety, Urdu punctuation word
//! splitting, and per-word priority capping (`v0.9.1`).

use crate::geometry::{
    contour_bbox, stretch_contours_curved_ex, BBox, Contour, OutlineCollector, Point, Segment,
};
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
        | 'ع' | 'غ' | 'ف' | 'ق' | 'ک' | 'ك' | 'گ' | 'ل' | 'م' | 'ن' | 'ں' | 'ھ' | 'ہ' | 'ی' | 'ئ'
        | 'ي' => JoiningType::Dual,
        _ => JoiningType::NonJoining,
    }
}

/// Compute `(char, JoiningForm, word_id)` keyed by UTF-8 byte offset in `text`.
///
/// Words are delimited cleanly across spaces, newlines, ZWNJ, ASCII punctuation,
/// and Urdu/Arabic punctuation (`،`, `۔`, `؟`, `؛`).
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
        }
    }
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

    let lx_probe = main_bb.min_x + (w * 0.04).clamp(14.0, 34.0);
    let rx_probe = main_bb.max_x - (w * 0.05).clamp(16.0, 40.0);
    let l_slice = sample_vertical_slice(main, lx_probe);
    let r_slice = sample_vertical_slice(main, rx_probe);

    let (mut ly_bot, mut ly_top) = if let Some(s) = l_slice {
        s
    } else {
        let mut lmin = f64::INFINITY;
        let mut lmax = f64::NEG_INFINITY;
        let band = (units_per_em * 0.042).max(24.0);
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
            (main_bb.min_y, main_bb.min_y + units_per_em * 0.085)
        }
    };

    let (mut ry_bot, mut ry_top) = if let Some(s) = r_slice {
        s
    } else {
        let mut rmin = f64::INFINITY;
        let mut rmax = f64::NEG_INFINITY;
        let band = (units_per_em * 0.042).max(24.0);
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
            (main_bb.max_y - units_per_em * 0.12, main_bb.max_y)
        }
    };

    // Authentic Nastaliq qalam taper (`v0.9.3`):
    // - Strong left exit stroke (never razor-thin hairline on high-contrast fonts like Gulzar).
    // - Gracefully tapered right entry (~0.42–0.58 of left exit) so the curve swells thin -> thick.
    let left_thick = (ly_top - ly_bot).clamp(units_per_em * 0.072, units_per_em * 0.128);
    let ly_mid = 0.5 * (ly_bot + ly_top);
    ly_bot = ly_mid - 0.5 * left_thick;
    ly_top = ly_mid + 0.5 * left_thick;

    let right_raw = (ry_top - ry_bot).max(0.0);
    let mut right_thick = if right_raw > 0.0 {
        right_raw.min(left_thick * 0.62)
    } else {
        left_thick * 0.48
    }
    .clamp(units_per_em * 0.034, left_thick * 0.62);
    if form == JoiningForm::Initial {
        right_thick = right_thick.min(left_thick * 0.50);
    }
    let ry_mid = 0.5 * (ry_bot + ry_top);
    ry_bot = ry_mid - 0.5 * right_thick;
    ry_top = ry_mid + 0.5 * right_thick;

    let lx = main_bb.min_x;
    let rx = main_bb.max_x + stretch_dx.max(0.0);
    let span = (rx - lx).max(units_per_em * 0.25);

    // Authentic InPage K-Always curved & tapered madd-e-seen (`v0.9.3`):
    // Visible graceful downward arc + bold qalam belly swelling smoothly thin -> thick
    // from right entry toward the left exit join (no flat hairline, no S-wave).
    let dip = (span * 0.046).min(units_per_em * 0.056);
    let belly_extra = left_thick * 0.44;

    let l_bot = Point::new(lx, ly_bot);
    let l_top = Point::new(lx, ly_top);
    let r_bot = Point::new(rx, ry_bot);
    let r_top = Point::new(rx, ry_top);

    let top_c1 = Point::new(lx + span * 0.32, ly_top + (r_top.y - ly_top) * 0.32 - dip * 0.72);
    let top_c2 = Point::new(lx + span * 0.68, ly_top + (r_top.y - ly_top) * 0.68 - dip * 0.48);

    // Bottom edge bows deeper toward the left exit (belly_extra * 1.15 vs 0.42 on entry)
    let bot_c1 = Point::new(
        lx + span * 0.68,
        ly_bot + (r_bot.y - ly_bot) * 0.68 - dip * 0.62 - belly_extra * 0.42,
    );
    let bot_c2 = Point::new(
        lx + span * 0.32,
        ly_bot + (r_bot.y - ly_bot) * 0.32 - dip * 1.05 - belly_extra * 1.15,
    );

    let cap_tip = Point::new(rx + right_thick * 0.14, ry_mid + right_thick * 0.14);

    let curve_contour = vec![
        Segment::Cubic(l_top, top_c1, top_c2, r_top),
        Segment::Quad(r_top, cap_tip, r_bot),
        Segment::Cubic(r_bot, bot_c1, bot_c2, l_bot),
        Segment::Line(l_bot, l_top),
    ];

    let center_x = 0.5 * (lx + rx);
    let apex_y = top_c1.y.max(top_c2.y).max(r_top.y).max(ly_top);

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
        if p_thick < thickness * 0.62 || p_thick > thickness * 1.45 {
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
        let cx = main_bb.min_x + main_width * (step as f64 / 100.0);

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
        let score = avg_slope * 2.0 + max_slope * 0.5 + (thickness / units_per_em) * 1.5;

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

    let next_chars = next_base_char_map(text);
    let cluster_spans = compute_cluster_spans(infos, text);
    // Protect sacred words (`الله` / `اللہ`) and compute per-word end positions for
    // Microsoft/Blink nearest-to-word-end tie-breaking.
    let mut sacred_words: HashMap<usize, bool> = HashMap::new();
    let mut word_texts: HashMap<usize, String> = HashMap::new();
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
            let base_len = w.chars().filter(|&c| !is_transparent_mark(c)).count();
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
                || (matches!(ch, 'ی' | 'ي')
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
        if is_ligature {
            if is_sacred_word(span_text) || span_text.contains('ے') || span_text.contains('ۓ') {
                continue;
            }
            let gid = GlyphId(infos[i].glyph_id as u16);
            let upem = glyphs[i].units_per_em.max(1) as f64;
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
        let nxt = next_chars.get(&infos[i].cluster).copied().flatten();
        if is_forbidden_kashida_pair(ch, nxt) {
            continue;
        }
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
                let base_prio = match ch {
                    'ے' | 'ۓ' => 108.0,
                    'ف' | 'ب' | 'پ' | 'ت' | 'ٹ' | 'ث' => 100.0,
                    _ => 92.0,
                };
                by_word.entry(word_id).or_default().push(CandidateEntry {
                    priority: base_prio - cut.score * 10.0,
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
                    priority: base_prio - cut.score * 10.0,
                    glyph_idx: i,
                    action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                });
            }
            continue;
        }

        if form == JoiningForm::Initial
            && (INITIAL_SWEEP_CHARS.contains(&ch) || matches!(ch, 'غ' | 'ج' | 'چ' | 'ح' | 'خ'))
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
                        priority: base_prio - cut.score * 10.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                    });
                }
            }
            continue;
        }

        // Tier 3: Initial / medial Seen & Sheen -> seamless diagonal kashida-e-seen curve.
        if SEEN_CHARS.contains(&ch) {
            if config.enable_seen_curve && matches!(form, JoiningForm::Initial | JoiningForm::Medial)
            {
                let priority = if form == JoiningForm::Initial {
                    82.0
                } else {
                    76.0
                };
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
                        priority: 56.0 - cut.score * 10.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut { cut, form, is_ligature: false },
                    });
                }
            }
        }
    }

    let mut cluster_shifts: HashMap<u32, MarkShift> = HashMap::new();
    let mut stretched_count = 0usize;

    let mut word_ids: Vec<usize> = by_word.keys().copied().collect();
    word_ids.sort_unstable();

    for wid in word_ids {
        let mut entries = by_word.remove(&wid).unwrap_or_default();
        entries.sort_by(|a, b| {
            b.priority
                .partial_cmp(&a.priority)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.glyph_idx.cmp(&b.glyph_idx))
        });

        for entry in entries.into_iter().take(config.max_stretches_per_word) {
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
                    let stretch_dx = (strength * upem * 0.78).round() as i32;
                    if stretch_dx <= 0 {
                        continue;
                    }
                    let Some(curve) = build_kashida_curve(&contours, form, stretch_dx as f64, upem)
                    else {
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
                        // Balanced InPage K-Always medial & initial connector length.
                        upem * (0.62 + 0.18 * width_ratio)
                    } else {
                        // Sleek, authoritative final/isolated bowl sweep.
                        upem * (0.60 + 0.28 * width_ratio)
                    };
                    let stretch_dx = (strength * base_stretch).round() as i32;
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

                    let min_clear = glyphs[base_idx].y_offset as f64 + curve_apex_y + upem * 0.055;
                    if (glyphs[m_idx].y_offset as f64 + mark_min_y) < min_clear {
                        glyphs[m_idx].y_offset = (glyphs[base_idx].y_offset as f64
                            + curve_apex_y
                            + upem * 0.09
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
                        let target_cx = 0.5 * (main_min_x + main_max_x + stretch_dx as f64);
                        let dx = (target_cx - local_x).clamp(0.0, stretch_dx as f64);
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

    // Probe unit gain at strength = 1.0 on a cloned glyph slice (fast, pure in-memory).
    let mut probe = glyphs.to_vec();
    let probe_count = apply_vector_kashida_with_config(face, &mut probe, infos, text, 1.0, config);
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

    // Solve proportional strength so the line flushes cleanly without overshooting.
    let target_strength = ((slack_units as f64) / (unit_gain as f64)).clamp(0.10, 1.35) as f32;
    let count =
        apply_vector_kashida_with_config(face, glyphs, infos, text, target_strength, config);
    let final_adv: i32 = glyphs
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance));
    (final_adv.saturating_sub(natural_adv), count)
}
