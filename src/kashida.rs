//! Kashida joining-form analysis, `kashida-e-seen` curve replacement (`س`/`ش`),
//! curved tapered bowl slicing, nuqta centering, and per-word priority capping.

use crate::geometry::{
    contour_bbox, stretch_contours_curved, BBox, Contour, OutlineCollector, Point, Segment,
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
    'ف', 'ق', 'ب', 'پ', 'ت', 'ٹ', 'ث', 'ک', 'ك', 'گ', 'ی', 'ي', 'ے', 'ص', 'ض',
];

/// Broad medial letters eligible for lower-priority curved medial sweeps.
pub const MEDIAL_SWEEP_CHARS: &[char] = &['ص', 'ض', 'ب', 'پ', 'ت', 'ٹ', 'ث', 'ک', 'گ'];

/// Default eligible characters across all modes.
pub const DEFAULT_ELIGIBLE_CHARS: &[char] = &[
    'ب', 'پ', 'ت', 'ٹ', 'ث', 'س', 'ش', 'ص', 'ض', 'ف', 'ق', 'ک', 'گ', 'ی', 'ے', 'ك', 'ي',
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

#[inline]
fn is_transparent_mark(ch: char) -> bool {
    let o = ch as u32;
    (0x0610..=0x061A).contains(&o)
        || (0x064B..=0x065F).contains(&o)
        || o == 0x0670
        || (0x06D6..=0x06ED).contains(&o)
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
pub fn compute_joining_forms(text: &str) -> HashMap<u32, (char, JoiningForm, usize)> {
    let mut chars: Vec<(u32, char, JoiningType, usize)> = Vec::new();
    let mut word_id: usize = 0;
    let mut in_word = false;

    for (byte_idx, ch) in text.char_indices() {
        let is_break = ch.is_whitespace() || ch == '\u{200C}' || ch.is_ascii_punctuation();
        if is_break {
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

/// Tuning parameters for vector Bezier Kashida elongation (`v0.4.0`).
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
}

/// Replace initial/medial `س` or `ش` saw-tooth contours with ONE smooth,
/// tapered sweeping cubic Bezier bowl (*kashida-e-seen* / *madd-e-seen*).
///
/// Preserves the exact left exit join height from the shaped glyph so the
/// connection to the following letter (to the left in RTL) stays seamless.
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

    // Measure actual left-join and right-tip vertical bounds from the font glyph.
    let mut left_min_y = f64::INFINITY;
    let mut left_max_y = f64::NEG_INFINITY;
    let mut right_min_y = f64::INFINITY;
    let mut right_max_y = f64::NEG_INFINITY;

    let edge_band = (units_per_em * 0.048).max(24.0);
    let mut check_pt = |p: Point| {
        if p.x <= main_bb.min_x + edge_band {
            left_min_y = left_min_y.min(p.y);
            left_max_y = left_max_y.max(p.y);
        }
        if p.x >= main_bb.max_x - edge_band {
            right_min_y = right_min_y.min(p.y);
            right_max_y = right_max_y.max(p.y);
        }
    };

    for seg in main {
        match *seg {
            Segment::Line(a, b) => {
                check_pt(a);
                check_pt(b);
            }
            Segment::Quad(a, b, c) => {
                check_pt(a);
                check_pt(b);
                check_pt(c);
            }
            Segment::Cubic(a, b, c, d) => {
                check_pt(a);
                check_pt(b);
                check_pt(c);
                check_pt(d);
            }
        }
    }

    if left_min_y > left_max_y {
        left_min_y = main_bb.min_y;
        left_max_y = main_bb.min_y + units_per_em * 0.09;
    }
    if right_min_y > right_max_y {
        right_min_y = main_bb.max_y - units_per_em * 0.14;
        right_max_y = main_bb.max_y;
    }

    let left_thick = (left_max_y - left_min_y).clamp(units_per_em * 0.055, units_per_em * 0.135);
    let ly_mid = 0.5 * (left_min_y + left_max_y);
    let ly_bot = ly_mid - 0.5 * left_thick;
    let ly_top = ly_mid + 0.5 * left_thick;

    // Gentle qalam taper toward the right entry tip for initial forms.
    let taper = if form == JoiningForm::Initial { 0.62 } else { 0.88 };
    let right_thick = left_thick * taper;
    let ry_mid = 0.5 * (right_min_y + right_max_y);

    let lx = main_bb.min_x;
    let rx = main_bb.max_x + stretch_dx;
    let span = (rx - lx).max(units_per_em * 0.25);

    let dip = (span * 0.125).min(units_per_em * 0.145);
    let belly_extra = left_thick * 0.14;

    let l_bot = Point::new(lx, ly_bot);
    let l_top = Point::new(lx, ly_top);
    let r_bot = Point::new(rx, ry_mid - 0.5 * right_thick);
    let r_top = Point::new(rx, ry_mid + 0.5 * right_thick);

    let top_c1 = Point::new(lx + span * 0.30, ly_top - dip * 0.65);
    let top_c2 = Point::new(lx + span * 0.72, (ly_top + r_top.y) * 0.44 - dip * 0.90);

    let bot_c1 = Point::new(
        lx + span * 0.72,
        (ly_bot + r_bot.y) * 0.44 - dip * 0.90 - belly_extra,
    );
    let bot_c2 = Point::new(
        lx + span * 0.30,
        ly_bot - dip * 0.68 - belly_extra * 0.65,
    );

    let cap_tip = Point::new(rx + right_thick * 0.28, ry_mid + right_thick * 0.25);

    let curve_contour = vec![
        Segment::Cubic(l_top, top_c1, top_c2, r_top),
        Segment::Quad(r_top, cap_tip, r_bot),
        Segment::Cubic(r_bot, bot_c1, bot_c2, l_bot),
        Segment::Line(l_bot, l_top),
    ];

    let center_x = 0.5 * (lx + rx);
    let apex_y = top_c1.y.max(top_c2.y).max(r_top.y);

    Some(KashidaCurve {
        contours: vec![curve_contour],
        center_x,
        apex_y,
    })
}

/// Find the safest, flattest vertical cut coordinate `cut_x` across a glyph's
/// main stroke contour while avoiding inner counters and multi-tooth crossings.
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
    SeenCurve {
        form: JoiningForm,
    },
    CurvedCut {
        cut: CutCandidate,
    },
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
        cut_x: f64,
        bowl_left: f64,
        stretch_dx: i32,
    },
}

/// Apply contextual, pure-geometry vector Bezier Kashida elongation (`v0.4.0`)
/// directly to shaped glyphs.
///
/// Enforces `config.max_stretches_per_word` using calligraphic priority scoring
/// (preferring final sweeping bowls and initial/medial `kashida-e-seen` curves).
/// Returns the total number of base glyphs stretched.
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

    // Record original pen-X positions for accurate separate-mark re-centering.
    let mut base_pen_x = Vec::with_capacity(glyphs.len());
    let mut pen: i32 = 0;
    for g in glyphs.iter() {
        base_pen_x.push(pen);
        pen = pen.saturating_add(g.x_advance);
    }

    // Group scored candidates by word_id.
    let mut by_word: HashMap<usize, Vec<CandidateEntry>> = HashMap::new();

    for i in 0..glyphs.len() {
        if glyphs[i].x_advance <= 0 {
            continue;
        }
        let Some(&(ch, form, word_id)) = forms.get(&infos[i].cluster) else {
            continue;
        };
        if !config.eligible_chars.contains(&ch) {
            continue;
        }

        let gid = GlyphId(infos[i].glyph_id as u16);
        let upem = glyphs[i].units_per_em.max(1) as f64;

        // 1) Initial / medial Seen & Sheen -> dedicated kashida-e-seen curve.
        if SEEN_CHARS.contains(&ch) {
            if config.enable_seen_curve && matches!(form, JoiningForm::Initial | JoiningForm::Medial)
            {
                let priority = if form == JoiningForm::Initial {
                    90.0
                } else {
                    82.0
                };
                by_word.entry(word_id).or_default().push(CandidateEntry {
                    priority,
                    glyph_idx: i,
                    action: StretchAction::SeenCurve { form },
                });
            }
            // Never fall through to naive tooth-slicing for any Seen/Sheen form.
            continue;
        }

        // 2) Sweeping final/isolated bowls (e.g. ف، ق، ب، پ، ت، ٹ، ث، ک، گ، ی، ے، ص، ض).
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
                    'ف' | 'ق' | 'ب' | 'پ' | 'ت' | 'ٹ' | 'ث' | 'ے' => 100.0,
                    _ => 88.0,
                };
                by_word.entry(word_id).or_default().push(CandidateEntry {
                    priority: base_prio - cut.score * 10.0,
                    glyph_idx: i,
                    action: StretchAction::CurvedCut { cut },
                });
            }
            continue;
        }

        // 3) Lower-priority broad medial sweeps.
        if MEDIAL_SWEEP_CHARS.contains(&ch) && form == JoiningForm::Medial {
            let mut collector = OutlineCollector::new();
            if face.outline_glyph(gid, &mut collector).is_none() {
                continue;
            }
            let contours = collector.into_contours();
            if let Some(cut) = find_best_cut(&contours, upem, config) {
                if cut.main_width >= upem * 0.48 {
                    by_word.entry(word_id).or_default().push(CandidateEntry {
                        priority: 55.0 - cut.score * 10.0,
                        glyph_idx: i,
                        action: StretchAction::CurvedCut { cut },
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
                    let stretch_dx = (strength * upem * 0.72).round() as i32;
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
                StretchAction::CurvedCut { cut } => {
                    let width_ratio = (cut.main_width / upem).min(1.0);
                    let base_stretch = upem * (0.35 + 0.55 * width_ratio);
                    let stretch_dx = (strength * base_stretch).round() as i32;
                    if stretch_dx <= 0 {
                        continue;
                    }
                    let y_mid = 0.5 * (cut.y_bottom + cut.y_top);
                    let stretched = stretch_contours_curved(
                        &contours,
                        cut.main_idx,
                        &cut.bbs,
                        cut.cut_x,
                        stretch_dx as f64,
                        cut.bowl_left,
                        y_mid,
                        upem,
                    );
                    glyphs[i].path_d = contours_to_svg_d(&stretched);
                    glyphs[i].x_advance = glyphs[i].x_advance.saturating_add(stretch_dx);
                    cluster_shifts.insert(
                        infos[i].cluster,
                        MarkShift::CurvedCut {
                            base_idx: i,
                            cut_x: cut.cut_x,
                            bowl_left: cut.bowl_left,
                            stretch_dx,
                        },
                    );
                    stretched_count += 1;
                }
            }
        }
    }

    // Re-center separate zero-advance mark/nuqta glyphs (as used by NotoNastaliqUrdu).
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

                    let min_clear = glyphs[base_idx].y_offset as f64 + curve_apex_y + upem * 0.07;
                    if (glyphs[m_idx].y_offset as f64 + mark_min_y) < min_clear {
                        glyphs[m_idx].y_offset = (glyphs[base_idx].y_offset as f64
                            + curve_apex_y
                            + upem * 0.11
                            - mark_min_y)
                            .round() as i32;
                    }
                }
                MarkShift::CurvedCut {
                    base_idx,
                    cut_x,
                    bowl_left,
                    stretch_dx,
                } => {
                    let mark_abs_x =
                        base_pen_x[m_idx] as f64 + glyphs[m_idx].x_offset as f64 + mark_cx;
                    let base_abs_origin =
                        base_pen_x[base_idx] as f64 + glyphs[base_idx].x_offset as f64;
                    let local_x = mark_abs_x - base_abs_origin;

                    if local_x >= cut_x {
                        glyphs[m_idx].x_offset =
                            glyphs[m_idx].x_offset.saturating_add(stretch_dx);
                    } else if local_x >= bowl_left {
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
