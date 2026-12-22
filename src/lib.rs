//! # kashida-bezier
//!
//! Pure-geometry vector Bezier Kashida elongation engine for Urdu, Arabic, and
//! Persian TTF/OTF fonts. Works directly on shaped glyph outlines at runtime —
//! zero font patching and no proprietary fonts bundled.

pub mod geometry;
pub mod kashida;
pub mod shaper;
pub mod svg_path;

pub use kashida::{
    apply_vector_kashida_with_config, find_best_cut, CutCandidate, KashidaConfig,
    DEFAULT_ELIGIBLE_CHARS,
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

/// Apply authentic horizontal vector Kashida elongations directly to a slice
/// of shaped [`GlyphPath`]s using [`KashidaConfig::default()`].
///
/// - Preserves right-hand loops, inner counters (eyes of `ف`, `ص`, `ق`), and joins.
/// - Splits crossing Bezier segments analytically via de Casteljau subdivision.
/// - Keeps floating nuqta contours and separate zero-advance mark glyphs centered.
/// - Updates `x_advance` and mark `x_offset` for seamless, gap-free word joins.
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
