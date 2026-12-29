//! # kashida-bezier (v3.1.0)
//!
//! Hybrid Urdu, Nastaliq, Arabic, and Persian Kashida justification engine in pure Rust:
//! 1. **OpenType `jalt` / `swsh` alternates** (per-word byte-range activation — e.g. **Gulzar**).
//! 2. **Font-native `U+0640` (tatweel)** driven by `raqim-kashida` (`arabic-nastaliq` /
//!    `arabic-naskh`) with safe-insertion verification (e.g. **Jameel Noori Kasheeda**, **Amiri**,
//!    **Noto Naskh Arabic**).
//! 3. **Calligraphic Bezier fallback** for fonts without native kashida (e.g. **Beaconhouse
//!    Nastaliq**, **Noto Nastaliq Urdu**, **Mehr Nastaliq Web**, **Jameel Noori Nastaleeq**).
//!
//! Zero font patching, no proprietary fonts bundled, and built-in `unicode-bidi` support for
//! mixed Urdu + English + numbers lines.

pub mod geometry;
pub mod justify;
pub mod kashida;
pub mod probe;
pub mod qat;
pub mod shaper;
pub mod sites;
pub mod svg_path;
pub mod tables;

pub use geometry::{
    bridge_curved_span, bridge_curved_span_tangent, bridge_double_cubic,
    bboxes_intersect, bridge_double_cubic_asymmetric, bridge_double_cubic_tangent,
    bridge_single_cubic_crescent, contour_has_inflection, max_splice_angle_error_deg,
    remap_dot_x_proportional, tangent_angle_error_deg,
};
pub use justify::{
    justify_line_v2, justify_line_with_face, AppliedStrategy, JustifyOptions, LineJustifyResult,
};
pub use kashida::{
    apply_vector_kashida_with_config, build_kashida_curve, build_kashida_curve_with_profile,
    compute_joining_forms, find_best_cut, has_right_overhang, justify_line_vector_kashida,
    justify_line_vector_kashida_v3, site_quality, CutCandidate, JoiningForm, KashidaConfig,
    KashidaCurve, DEFAULT_ELIGIBLE_CHARS, FINAL_BOWL_CHARS, MEDIAL_SWEEP_CHARS, SEEN_CHARS,
};
pub use probe::{
    probe_font_capability, probe_font_capability_from_bytes, probe_kashida_capable,
    probe_profile, FontCapabilityCache, FontKashidaCapability, FontKashidaProfile,
    KashidaStrategy,
};
pub use qat::{
    eye_dot_clearance, is_classic_murakkab, measure_qat, nib_bevel_ratio_from_angle,
    qat_to_units, qat_unit, seen_curve_dip, DEFAULT_NIB_ANGLE_DEG, DEFAULT_NIB_BEVEL_RATIO,
    KASHISH_QAT, NIB_ANGLE_DEG,
};
pub use shaper::{
    measure_bidi_advance, measure_rtl_advance, shape_bidi_line, shape_bidi_line_with_features,
    shape_rtl, shape_rtl_with_features,
};
pub use sites::{
    find_line_kashida_sites, insert_tatweels_at_offsets, split_word_spans, strip_bare_tatweels,
    KashidaScriptStyle, KashidaSite, WordSpan,
};
pub use tables::{
    bigram_corpus_bonus, classical_drill_bonus, is_classical_drill_pair,
    is_invalid_seen_kashida_pair, is_tooth_letter, seen_kashish_priority_adj,
    CLASSICAL_DRILL_PAIRS, CORPUS_TOKEN_COUNT,
};

/// Shaped glyph path compatible with SafhaSaz's `src-tauri/src/shaper.rs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphPath {
    pub path_d: String,
    pub x_offset: i32,
    pub y_offset: i32,
    pub x_advance: i32,
    pub y_advance: i32,
    pub cluster: u32,
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
}

/// Apply contextual calligraphic vector Kashida elongations directly
/// to a slice of shaped [`GlyphPath`]s using [`KashidaConfig::default()`].
///
/// Kept for full API compatibility with SafhaSaz v1.x. For full line-level
/// justification (auto-selecting OpenType `jalt`, native `U+0640`, or synthetic
/// Bezier fallback), prefer [`justify_line_v2`].
pub fn apply_vector_kashida(
    face: &rustybuzz::Face,
    glyphs: &mut [GlyphPath],
    infos: &[rustybuzz::GlyphInfo],
    text: &str,
    strength: f32,
) -> usize {
    let config = KashidaConfig::default();
    apply_vector_kashida_with_config(face, glyphs, infos, text, strength, &config)
}
