//! Optional shaping helper matching SafhaSaz's `src-tauri/src/shaper.rs`.

use crate::geometry::OutlineCollector;
use crate::svg_path::contours_to_svg_d;
use crate::GlyphPath;
use rustybuzz::{Direction, Face, GlyphInfo, Language, UnicodeBuffer};
use std::str::FromStr;
use ttf_parser::GlyphId;

/// Shape a right-to-left Urdu/Arabic/Persian string with `rustybuzz` and extract
/// SVG vector outlines for every glyph.
pub fn shape_rtl(face: &Face, text: &str) -> (Vec<GlyphPath>, Vec<GlyphInfo>) {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(Direction::RightToLeft);
    if let Ok(lang) = Language::from_str("ur") {
        buffer.set_language(lang);
    }

    let output = rustybuzz::shape(face, &[], buffer);
    let infos = output.glyph_infos().to_vec();
    let positions = output.glyph_positions();

    // Explicit casts prevent E0308 across rustybuzz 0.20 (i32) and ttf-parser 0.25 (u16/i16).
    let units_per_em: u16 = face.units_per_em() as u16;
    let ascender: i16 = face.ascender() as i16;
    let descender: i16 = face.descender() as i16;

    let mut glyphs = Vec::with_capacity(infos.len());
    for (info, pos) in infos.iter().zip(positions.iter()) {
        let gid = GlyphId(info.glyph_id as u16);
        let mut collector = OutlineCollector::new();
        let path_d = if face.outline_glyph(gid, &mut collector).is_some() {
            contours_to_svg_d(&collector.into_contours())
        } else {
            String::new()
        };

        glyphs.push(GlyphPath {
            path_d,
            x_offset: pos.x_offset,
            y_offset: pos.y_offset,
            x_advance: pos.x_advance,
            y_advance: pos.y_advance,
            cluster: info.cluster,
            units_per_em,
            ascender,
            descender,
        });
    }

    (glyphs, infos)
}
