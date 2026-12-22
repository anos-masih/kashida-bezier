//! Kashida eligibility rules, optimal flat-span cut detection, nuqta centering,
//! and seamless advance/offset updates.

use crate::geometry::{contour_bbox, stretch_contours, BBox, Contour, OutlineCollector};
use crate::svg_path::contours_to_svg_d;
use crate::GlyphPath;
use std::collections::HashMap;
use ttf_parser::GlyphId;

/// Default eligible Urdu, Arabic, and Persian base letters for vector Kashida.
///
/// Includes sweeping-bowl finals and broad medial/initial connectors:
/// `ب پ ت ٹ ث س ش ص ض ف ق ک گ ی ے` plus Arabic variants `ك ب ي`.
pub const DEFAULT_ELIGIBLE_CHARS: &[char] = &[
    'ب', 'پ', 'ت', 'ٹ', 'ث', 'س', 'ش', 'ص', 'ض', 'ف', 'ق', 'ک', 'گ', 'ی', 'ے', 'ك', 'ي',
];

/// Tuning parameters for vector Bezier Kashida elongation.
#[derive(Debug, Clone)]
pub struct KashidaConfig {
    /// Maximum allowed stroke slope `|dy/dx|` at the cut line (default `0.45`).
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

/// Find the safest, flattest vertical cut coordinate `cut_x` across a glyph's
/// main stroke contour while avoiding inner counters (e.g. eye of `ف`, `ص`, `ق`)
/// and multi-tooth crossings (e.g. teeth of `س`, `ش`).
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

    let (main_idx, _) = bbs
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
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

        // Skip any cut line that would slice through a secondary contour
        // (such as an inner eye counter or an embedded dot directly above/below).
        let hits_secondary = bbs
            .iter()
            .enumerate()
            .any(|(i, bb)| i != main_idx && main_bb.contains(bb, 1.0) && bb.min_x <= cx && cx <= bb.max_x);
        if hits_secondary {
            continue;
        }

        // Collect all vertical intersections with the main contour.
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

        // Require exactly 2 crossings (single solid baseline stroke: bottom + top edge).
        // This automatically rejects multi-tooth loops and vertical ascenders.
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

struct StretchRecord {
    base_idx: usize,
    cut_x: f64,
    bowl_left: f64,
    stretch_dx: i32,
}

/// Apply pure-geometry vector Bezier Kashida elongation directly to shaped glyphs.
///
/// Returns the number of base glyphs that were stretched.
pub fn apply_vector_kashida_with_config(
    face: &rustybuzz::Face,
    glyphs: &mut [GlyphPath],
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
    strength: f32,
    config: &KashidaConfig,
) -> usize {
    if !strength.is_finite() || strength <= 0.0 || glyphs.is_empty() || glyphs.len() != infos.len() {
        return 0;
    }
    let strength = (strength as f64).clamp(0.0, 2.0);

    // Record original pen-X positions for accurate separate-mark re-centering.
    let mut base_pen_x = Vec::with_capacity(glyphs.len());
    let mut pen: i32 = 0;
    for g in glyphs.iter() {
        base_pen_x.push(pen);
        pen = pen.saturating_add(g.x_advance);
    }

    let mut cluster_shifts: HashMap<u32, StretchRecord> = HashMap::new();
    let mut stretched_count = 0usize;

    for i in 0..glyphs.len() {
        if glyphs[i].x_advance <= 0 {
            continue;
        }
        let Some(ch) = char_at_cluster(text, infos[i].cluster) else {
            continue;
        };
        if !config.eligible_chars.contains(&ch) {
            continue;
        }

        let gid = GlyphId(infos[i].glyph_id as u16);
        let mut collector = OutlineCollector::new();
        if face.outline_glyph(gid, &mut collector).is_none() {
            continue;
        }
        let contours = collector.into_contours();
        let upem = glyphs[i].units_per_em.max(1) as f64;

        let Some(cut) = find_best_cut(&contours, upem, config) else {
            continue;
        };

        let width_ratio = cut.main_width / upem;
        let stretch_dx = if width_ratio < 0.42 {
            (strength * upem * 0.28).round() as i32
        } else {
            let base_stretch = upem * (0.35 + 0.55 * width_ratio.min(1.0));
            (strength * base_stretch).round() as i32
        };

        if stretch_dx <= 0 {
            continue;
        }

        let stretched = stretch_contours(
            &contours,
            cut.main_idx,
            &cut.bbs,
            cut.cut_x,
            stretch_dx as f64,
            cut.bowl_left,
        );

        glyphs[i].path_d = contours_to_svg_d(&stretched);
        glyphs[i].x_advance = glyphs[i].x_advance.saturating_add(stretch_dx);

        cluster_shifts.insert(
            infos[i].cluster,
            StretchRecord {
                base_idx: i,
                cut_x: cut.cut_x,
                bowl_left: cut.bowl_left,
                stretch_dx,
            },
        );
        stretched_count += 1;
    }

    // Re-center separate zero-advance mark/nuqta glyphs (as used by NotoNastaliqUrdu).
    if !cluster_shifts.is_empty() {
        for m_idx in 0..glyphs.len() {
            if glyphs[m_idx].x_advance != 0 {
                continue;
            }
            let Some(rec) = cluster_shifts.get(&infos[m_idx].cluster) else {
                continue;
            };
            let gid = GlyphId(infos[m_idx].glyph_id as u16);
            let mut collector = OutlineCollector::new();
            let mark_cx = if face.outline_glyph(gid, &mut collector).is_some() {
                let cs = collector.into_contours();
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                for c in &cs {
                    if let Some(bb) = contour_bbox(c) {
                        min_x = min_x.min(bb.min_x);
                        max_x = max_x.max(bb.max_x);
                    }
                }
                if min_x <= max_x {
                    0.5 * (min_x + max_x)
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let mark_abs_x = base_pen_x[m_idx] as f64 + glyphs[m_idx].x_offset as f64 + mark_cx;
            let base_abs_origin =
                base_pen_x[rec.base_idx] as f64 + glyphs[rec.base_idx].x_offset as f64;
            let local_x = mark_abs_x - base_abs_origin;

            if local_x >= rec.cut_x {
                glyphs[m_idx].x_offset = glyphs[m_idx].x_offset.saturating_add(rec.stretch_dx);
            } else if local_x >= rec.bowl_left {
                glyphs[m_idx].x_offset = glyphs[m_idx]
                    .x_offset
                    .saturating_add((rec.stretch_dx as f64 * 0.5).round() as i32);
            }
        }
    }

    stretched_count
}
