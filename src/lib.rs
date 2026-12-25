//! # kashida-bezier (v1.0.0)
//!
//! Pure-geometry vector Bezier Kashida elongation engine for Urdu, Arabic, and
//! Persian TTF/OTF fonts. Works directly on shaped glyph outlines at runtime —
//! zero font patching and no proprietary fonts bundled.

pub mod geometry;
pub mod kashida;
pub mod shaper;
pub mod svg_path;

pub use geometry::{bridge_curved_span, bridge_curved_span_tangent};
pub use kashida::{
    apply_vector_kashida_with_config, build_kashida_curve, justify_line_vector_kashida, compute_joining_forms, find_best_cut, has_right_overhang,
    CutCandidate, JoiningForm, KashidaConfig, KashidaCurve, DEFAULT_ELIGIBLE_CHARS,
    FINAL_BOWL_CHARS, MEDIAL_SWEEP_CHARS, SEEN_CHARS,
};
pub use shaper::shape_rtl;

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

/// Apply contextual calligraphic vector Kashida elongations (`v1.0.0`) directly
/// to a slice of shaped [`GlyphPath`]s using [`KashidaConfig::default()`].
///
/// - Replaces initial/medial `س`/`ش` teeth with one smooth tapered `kashida-e-seen` curve.
/// - Stretches sweeping final/isolated bowls (`ف`, `ق`, `ب`, `پ`, `ت`, `ٹ`, `ث`, `ک`, `گ`, `ی`, `ے`)
///   with shallow curved, tapered cubic Bezier spans instead of flat horizontal rods.
/// - Keeps floating nuqta contours and separate zero-advance mark glyphs centered.
/// - Caps stretches per word (`max_stretches_per_word = 1` by default) via priority scoring.
/// - Returns the number of base glyphs stretched.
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
