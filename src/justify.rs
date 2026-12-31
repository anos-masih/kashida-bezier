//! Unified 3-tier line-level Kashida justification engine (`v2.0.0`).
//!
//! Pipeline (highest calligraphic fidelity available for any given font):
//! 1. **Tier 1 — OpenType `jalt` (or `swsh`)**: Per-word byte-range feature activation
//!    using `rustybuzz::Feature` ranges (e.g. **Gulzar**, SIL OFL — true hand-drawn
//!    calligraphic Kashida alternates!).
//! 2. **Tier 2 — Font-Native `U+0640` (Tatweel)**: Driven by `raqim-kashida`
//!    (`arabic-nastaliq` / `arabic-naskh`) with round-robin priority distribution and
//!    HarfBuzz safe-insertion verification (e.g. **Jameel Noori Kasheeda**, **Amiri**,
//!    **Noto Naskh Arabic**).
//! 3. **Tier 3 — Pure-Geometry Synthetic Bezier**: Artifact-free calligraphic Bezier
//!    elongation with line-level proportional slack distribution (e.g. **Beaconhouse
//!    Nastaliq**, **Noto Nastaliq Urdu**, **Mehr Nastaliq Web**, **Jameel Noori Nastaleeq
//!    Regular**).
//!
//! Only falls back to `extra_word_spacing_px` when Kashida cannot cover the remaining slack
//! (never double-justifies when Kashida fills the line).

use crate::kashida::{is_sacred_word, KashidaConfig};
use crate::probe::{probe_font_capability, FontKashidaCapability, KashidaStrategy};
use crate::shaper::{measure_bidi_advance, shape_bidi_line, shape_bidi_line_with_features};
use crate::sites::{
    find_line_kashida_sites, insert_tatweels_at_offsets, split_word_spans, KashidaScriptStyle,
};
use crate::GlyphPath;
use rustybuzz::{Face, Feature};
use std::collections::HashMap;
use ttf_parser::Tag;

/// Strategy actually applied to justify a given line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppliedStrategy {
    /// Line already met target width (or empty / no slack).
    None,
    /// Hand-drawn OpenType `jalt` glyph alternates.
    OpenTypeJalt,
    /// Hand-drawn OpenType `swsh` glyph alternates.
    OpenTypeSwsh,
    /// Font-native `U+0640` tatweel elongation (with safe-insertion check).
    NativeTatweel,
    /// Pure-geometry calligraphic cubic Bezier elongation.
    SyntheticBezier,
    /// No Kashida opportunities worked; fell back to inter-word spacing.
    WordSpacing,
}

impl AppliedStrategy {
    /// Machine-readable label compatible with SafhaSaz's `JustifiedLineResult.strategy`.
    pub fn as_str(&self) -> &'static str {
        match self {
            AppliedStrategy::None => "none",
            AppliedStrategy::OpenTypeJalt => "kashida_jalt",
            AppliedStrategy::OpenTypeSwsh => "kashida_swsh",
            AppliedStrategy::NativeTatweel => "kashida_tatweel",
            AppliedStrategy::SyntheticBezier => "kashida_bezier",
            AppliedStrategy::WordSpacing => "word_spacing",
        }
    }

    /// Returns `true` if any Kashida strategy (native or synthetic) was applied.
    pub fn is_kashida(&self) -> bool {
        matches!(
            self,
            AppliedStrategy::OpenTypeJalt
                | AppliedStrategy::OpenTypeSwsh
                | AppliedStrategy::NativeTatweel
                | AppliedStrategy::SyntheticBezier
        )
    }
}

/// Configuration for [`justify_line_v2`] and [`justify_line_with_face`].
#[derive(Debug, Clone)]
pub struct JustifyOptions {
    /// Pattern set for `raqim-kashida` (`Nastaliq` default for Urdu).
    pub style: KashidaScriptStyle,
    /// Maximum consecutive `U+0640` insertions per word for native-tatweel fonts (default `4`).
    pub max_tatweels_per_word: usize,
    /// Maximum synthetic Bezier stretches per word (default `1`).
    pub max_synthetic_per_word: usize,
    /// Allow falling back to `extra_word_spacing_px` when Kashida cannot fill the entire slack.
    /// When Kashida fills within tolerance (`0.5px`), word-spacing is ALWAYS `0.0`.
    pub allow_space_fallback: bool,
    /// Allow synthetic Bezier fallback when the font lacks native `jalt`/`swsh`/`tatweel`.
    pub allow_synthetic_fallback: bool,
    /// Optional forced strategy override (useful for testing/comparison UIs).
    pub force_strategy: Option<KashidaStrategy>,
    /// Underlying Bezier config for Tier 3 synthetic fallback.
    pub bezier_config: KashidaConfig,
}

impl Default for JustifyOptions {
    fn default() -> Self {
        Self {
            style: KashidaScriptStyle::Nastaliq,
            max_tatweels_per_word: 4,
            max_synthetic_per_word: 1,
            allow_space_fallback: true,
            allow_synthetic_fallback: true,
            force_strategy: None,
            bezier_config: KashidaConfig::default(),
        }
    }
}

/// Result of justifying a single line with [`justify_line_v2`].
#[derive(Debug, Clone)]
pub struct LineJustifyResult {
    /// Strategy used for this line.
    pub strategy: AppliedStrategy,
    /// Final positioned vector glyph paths ready for SVG/Canvas rendering.
    pub glyphs: Vec<GlyphPath>,
    /// Natural unstretched line width in font units.
    pub natural_width_units: i32,
    /// Final line width in font units (excluding `extra_word_spacing_px`).
    pub final_width_units: i32,
    /// Number of words/glyphs elongated via Kashida.
    pub stretched_count: usize,
    /// Residual inter-word spacing in pixels (0.0 whenever Kashida covers the line).
    pub extra_word_spacing_px: f32,
    /// Modified text with `U+0640` inserted when [`AppliedStrategy::NativeTatweel`] was used.
    pub text_with_tatweel: Option<String>,
    /// Detected font capability used during justification.
    pub capability: FontKashidaCapability,
}

fn total_advance(glyphs: &[GlyphPath]) -> i32 {
    glyphs
        .iter()
        .fold(0i32, |acc, g| acc.saturating_add(g.x_advance))
}

/// Count word-space separators suitable for residual word-spacing fallback.
fn count_spaces(text: &str) -> usize {
    text.trim().chars().filter(|&c| c == ' ').count()
}

/// Verify HarfBuzz safe-insertion (LibreOffice commit 9a6b673 spirit):
/// - Zero `.notdef` (`glyph_id == 0`) regressions introduced.
/// - Strictly positive advance width increase.
fn is_safe_tatweel_insertion(
    face: &Face,
    before_text: &str,
    after_text: &str,
    before_width: i32,
    before_notdefs: usize,
) -> Option<i32> {
    let (after_width, after_notdefs) = measure_bidi_advance(face, after_text, &[]);
    if after_notdefs > before_notdefs {
        return None;
    }
    if after_width <= before_width {
        return None;
    }
    // Sanity bound: a single tatweel shouldn't jump by > 2.5 em (corrupt ligature fallback).
    let upem = face.units_per_em().max(1) as i32;
    let delta = after_width - before_width;
    if delta > upem * 5 / 2 {
        return None;
    }
    let _ = before_text;
    Some(after_width)
}

/// Primary line-level Kashida justification API accepting font bytes and pixel widths.
pub fn justify_line_v2(
    line_text: &str,
    target_width_px: f32,
    font_size_px: f32,
    font_bytes: &[u8],
    options: &JustifyOptions,
) -> Option<LineJustifyResult> {
    let face = Face::from_slice(font_bytes, 0)?;
    let cap = probe_font_capability(&face);
    let upem = face.units_per_em().max(1) as f32;
    let scale = if font_size_px > 0.0 {
        font_size_px / upem
    } else {
        1.0
    };
    let target_units = (target_width_px / scale).round() as i32;
    let mut res = justify_line_with_face(&face, line_text, target_units, &cap, options);
    // Convert any unit-based residual word spacing into pixels accurately.
    let spaces = count_spaces(line_text);
    if options.allow_space_fallback && spaces > 0 {
        let leftover_units = (target_units - res.final_width_units).max(0);
        let leftover_px = leftover_units as f32 * scale;
        res.extra_word_spacing_px = if leftover_px > 0.75 {
            leftover_px / spaces as f32
        } else {
            0.0
        };
    } else {
        res.extra_word_spacing_px = 0.0;
    }
    Some(res)
}

/// Zero-copy line justification operating directly on an already-parsed `rustybuzz::Face`
/// and cached [`FontKashidaCapability`].
pub fn justify_line_with_face(
    face: &Face,
    line_text: &str,
    target_width_units: i32,
    capability: &FontKashidaCapability,
    options: &JustifyOptions,
) -> LineJustifyResult {
    let (natural_glyphs, natural_infos) = shape_bidi_line(face, line_text);
    let natural_width = total_advance(&natural_glyphs);
    let upem = face.units_per_em().max(1) as i32;
    let tolerance = (upem / 120).max(4);
    let spaces = count_spaces(line_text);

    if line_text.trim().is_empty() || natural_width >= target_width_units - tolerance {
        return LineJustifyResult {
            strategy: AppliedStrategy::None,
            glyphs: natural_glyphs,
            natural_width_units: natural_width,
            final_width_units: natural_width,
            stretched_count: 0,
            extra_word_spacing_px: 0.0,
            text_with_tatweel: None,
            capability: capability.clone(),
        };
    }

    let strategy = options.force_strategy.unwrap_or(capability.strategy);

    // Tier 1: OpenType `jalt` or `swsh` per-word activation (works on mixed bidi lines too!).
    if matches!(
        strategy,
        KashidaStrategy::OpenTypeJalt | KashidaStrategy::OpenTypeSwsh
    ) {
        let tag_bytes = if strategy == KashidaStrategy::OpenTypeJalt && capability.supports_jalt {
            b"jalt"
        } else if capability.supports_swsh {
            b"swsh"
        } else {
            b"jalt"
        };
        let applied = if tag_bytes == b"jalt" {
            AppliedStrategy::OpenTypeJalt
        } else {
            AppliedStrategy::OpenTypeSwsh
        };

        if let Some(res) = try_justify_opentype_feature(
            face,
            line_text,
            target_width_units,
            natural_width,
            tag_bytes,
            applied,
            capability,
            options,
        ) {
            return res;
        }
    }

    // Tier 2: Font-native `U+0640` (tatweel) with `raqim-kashida` + safe-insertion check.
    if strategy == KashidaStrategy::NativeTatweel && capability.supports_tatweel {
        if let Some(res) = try_justify_native_tatweel(
            face,
            line_text,
            target_width_units,
            natural_width,
            capability,
            options,
        ) {
            return res;
        }
    }

    // Tier 3: Pure-geometry synthetic Bezier elongation with proportional line slack allocation.
    if options.allow_synthetic_fallback {
        let mut glyphs = natural_glyphs.clone();
        let mut cfg = options.bezier_config.clone();
        cfg.max_stretches_per_word = options.max_synthetic_per_word.max(1);
        let slack = target_width_units.saturating_sub(natural_width);
        let (_added, stretched) = if cfg.v3_mode {
            crate::kashida::justify_line_vector_kashida_v3(
                face,
                &mut glyphs,
                &natural_infos,
                line_text,
                slack,
                &cfg,
            )
        } else {
            crate::kashida::justify_line_vector_kashida(
                face,
                &mut glyphs,
                &natural_infos,
                line_text,
                slack,
                &cfg,
            )
        };
        if stretched > 0 {
            let final_w = total_advance(&glyphs);
            let extra_space = if options.allow_space_fallback && spaces > 0 {
                let left = (target_width_units - final_w).max(0);
                if left > tolerance {
                    left as f32 / spaces as f32
                } else {
                    0.0
                }
            } else {
                0.0
            };
            return LineJustifyResult {
                strategy: AppliedStrategy::SyntheticBezier,
                glyphs,
                natural_width_units: natural_width,
                final_width_units: final_w,
                stretched_count: stretched,
                extra_word_spacing_px: extra_space,
                text_with_tatweel: None,
                capability: capability.clone(),
            };
        }
    }

    // Fallback: inter-word spacing only (zero kashida applied).
    let extra_space = if options.allow_space_fallback && spaces > 0 {
        (target_width_units - natural_width).max(0) as f32 / spaces as f32
    } else {
        0.0
    };
    LineJustifyResult {
        strategy: AppliedStrategy::WordSpacing,
        glyphs: natural_glyphs,
        natural_width_units: natural_width,
        final_width_units: natural_width,
        stretched_count: 0,
        extra_word_spacing_px: extra_space,
        text_with_tatweel: None,
        capability: capability.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
fn try_justify_opentype_feature(
    face: &Face,
    line_text: &str,
    target_width_units: i32,
    natural_width: i32,
    tag_bytes: &[u8; 4],
    applied: AppliedStrategy,
    capability: &FontKashidaCapability,
    options: &JustifyOptions,
) -> Option<LineJustifyResult> {
    let tag = Tag::from_bytes(tag_bytes);
    let words = split_word_spans(line_text);
    let (_, base_notdefs) = measure_bidi_advance(face, line_text, &[]);

    // Rank words using `raqim-kashida` scores when available, keeping non-sacred >2-letter words.
    let sites = find_line_kashida_sites(line_text, options.style);
    let mut word_score: HashMap<usize, f64> = HashMap::new();
    for s in sites {
        word_score
            .entry(s.word_id)
            .and_modify(|v| {
                if s.score > *v {
                    *v = s.score;
                }
            })
            .or_insert(s.score);
    }

    let mut ranked_words: Vec<(f64, usize, usize, usize, i32)> = Vec::new();
    for w in &words {
        if w.base_char_count <= 2 || is_sacred_word(w.text) {
            continue;
        }
        // O(1)-per-word probe: shape only the word itself, never the full line.
        let (nw, nd0) = measure_bidi_advance(face, w.text, &[]);
        let feat_local = Feature::new(tag, 1, 0..w.text.len());
        let (fw, nd1) = measure_bidi_advance(face, w.text, &[feat_local]);
        let delta = fw - nw;
        if nd1 > nd0 || delta <= 5 {
            continue;
        }
        let sc = word_score.get(&w.word_id).copied().unwrap_or(50.0);
        ranked_words.push((sc, w.word_id, w.byte_start, w.byte_end, delta));
    }
    if ranked_words.is_empty() {
        return None;
    }
    ranked_words.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });

    // Greedily activate words by priority in O(1) using pre-measured per-word deltas.
    let mut active_feats: Vec<Feature> = Vec::new();
    let mut best_width = natural_width;
    let slack_tol = (face.units_per_em().max(1) as i32) / 100;
    for (_, _, bs, be, delta) in ranked_words {
        if best_width + delta > target_width_units + slack_tol {
            continue;
        }
        active_feats.push(Feature::new(tag, 1, bs..be));
        best_width += delta;
        if target_width_units - best_width <= slack_tol {
            break;
        }
    }
    let _ = base_notdefs;

    if active_feats.is_empty() {
        return None;
    }

    let (glyphs, _infos) = shape_bidi_line_with_features(face, line_text, &active_feats);
    let final_w = total_advance(&glyphs);

    let spaces = count_spaces(line_text);
    let extra_space = if options.allow_space_fallback && spaces > 0 {
        let left = (target_width_units - final_w).max(0);
        if left > slack_tol {
            left as f32 / spaces as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    Some(LineJustifyResult {
        strategy: applied,
        glyphs,
        natural_width_units: natural_width,
        final_width_units: final_w,
        stretched_count: active_feats.len(),
        extra_word_spacing_px: extra_space,
        text_with_tatweel: None,
        capability: capability.clone(),
    })
}

fn try_justify_native_tatweel(
    face: &Face,
    line_text: &str,
    target_width_units: i32,
    natural_width: i32,
    capability: &FontKashidaCapability,
    options: &JustifyOptions,
) -> Option<LineJustifyResult> {
    let all_sites = find_line_kashida_sites(line_text, options.style);
    if all_sites.is_empty() {
        return None;
    }

    // Keep strictly the highest-scoring site per word (InPage/Raqim 1-site-per-word discipline).
    let mut best_by_word: Vec<crate::sites::KashidaSite> = Vec::new();
    let mut seen_words = std::collections::HashSet::new();
    for s in all_sites {
        if seen_words.insert(s.word_id) {
            best_by_word.push(s);
        }
    }
    if best_by_word.is_empty() {
        return None;
    }

    let (_, base_notdefs) = measure_bidi_advance(face, line_text, &[]);
    let mut counts = vec![0usize; best_by_word.len()];
    let mut best_text = line_text.to_string();
    let mut best_width = natural_width;
    let slack_tol = (face.units_per_em().max(1) as i32) / 100;
    let cap = options.max_tatweels_per_word.max(1);

    'outer: for _round in 0..cap {
        let mut grew_round = false;
        for (idx, site) in best_by_word.iter().enumerate() {
            if counts[idx] >= site.max_stretch.min(cap) {
                continue;
            }
            counts[idx] += 1;
            let insertions: Vec<(usize, usize)> = best_by_word
                .iter()
                .enumerate()
                .filter(|&(k, _)| counts[k] > 0)
                .map(|(k, st)| (st.insert_after_byte, counts[k]))
                .collect();
            let candidate = insert_tatweels_at_offsets(line_text, &insertions);

            if let Some(w) = is_safe_tatweel_insertion(face, &best_text, &candidate, best_width, base_notdefs) {
                if w <= target_width_units + slack_tol {
                    best_text = candidate;
                    best_width = w;
                    grew_round = true;
                    if target_width_units - best_width <= slack_tol {
                        break 'outer;
                    }
                    continue;
                }
            }
            // Undo unsafe or overflowing tatweel insertion.
            counts[idx] -= 1;
        }
        if !grew_round {
            break;
        }
    }

    let stretched_words = counts.iter().filter(|&&c| c > 0).count();
    if stretched_words == 0 {
        return None;
    }

    let (glyphs, _) = shape_bidi_line_with_features(face, &best_text, &[]);
    let final_w = total_advance(&glyphs);
    let spaces = count_spaces(line_text);
    let extra_space = if options.allow_space_fallback && spaces > 0 {
        let left = (target_width_units - final_w).max(0);
        if left > slack_tol {
            left as f32 / spaces as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    Some(LineJustifyResult {
        strategy: AppliedStrategy::NativeTatweel,
        glyphs,
        natural_width_units: natural_width,
        final_width_units: final_w,
        stretched_count: stretched_words,
        extra_word_spacing_px: extra_space,
        text_with_tatweel: Some(best_text),
        capability: capability.clone(),
    })
}
