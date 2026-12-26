//! HarfBuzz/rustybuzz shaping helpers with full Urdu/Arabic OpenType features
//! and `unicode-bidi` mixed RTL/LTR/number line reordering.

use crate::geometry::OutlineCollector;
use crate::svg_path::contours_to_svg_d;
use crate::GlyphPath;
use rustybuzz::{Direction, Face, Feature, GlyphInfo, Language, UnicodeBuffer};
use std::str::FromStr;
use ttf_parser::{GlyphId, Tag};
use unicode_bidi::{BidiInfo, Level};

/// Standard Arabic/Urdu OpenType shaping features matching HarfBuzz / SafhaSaz.
pub fn default_arabic_features() -> Vec<Feature> {
    vec![
        Feature::new(Tag::from_bytes(b"ccmp"), 1, ..),
        Feature::new(Tag::from_bytes(b"locl"), 1, ..),
        Feature::new(Tag::from_bytes(b"rlig"), 1, ..),
        Feature::new(Tag::from_bytes(b"liga"), 1, ..),
        Feature::new(Tag::from_bytes(b"calt"), 1, ..),
        Feature::new(Tag::from_bytes(b"curs"), 1, ..),
        Feature::new(Tag::from_bytes(b"kern"), 1, ..),
        Feature::new(Tag::from_bytes(b"mark"), 1, ..),
        Feature::new(Tag::from_bytes(b"mkmk"), 1, ..),
    ]
}

fn shape_segment(
    face: &Face,
    text: &str,
    dir: Direction,
    extra_features: &[Feature],
) -> (Vec<GlyphPath>, Vec<GlyphInfo>) {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(dir);
    if dir == Direction::RightToLeft {
        buffer.set_script(rustybuzz::script::ARABIC);
        if let Ok(lang) = Language::from_str("ur") {
            buffer.set_language(lang);
        }
    } else {
        buffer.guess_segment_properties();
    }

    let mut features = default_arabic_features();
    features.extend_from_slice(extra_features);

    let output = rustybuzz::shape(face, &features, buffer);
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

/// Shape a right-to-left Urdu/Arabic/Persian string with `rustybuzz` and extract
/// SVG vector outlines for every glyph.
pub fn shape_rtl(face: &Face, text: &str) -> (Vec<GlyphPath>, Vec<GlyphInfo>) {
    shape_segment(face, text, Direction::RightToLeft, &[])
}

/// Shape an RTL string with additional OpenType features (e.g., per-word `jalt` or `swsh` ranges).
pub fn shape_rtl_with_features(
    face: &Face,
    text: &str,
    extra_features: &[Feature],
) -> (Vec<GlyphPath>, Vec<GlyphInfo>) {
    shape_segment(face, text, Direction::RightToLeft, extra_features)
}

/// Fast advance-only width measurement for RTL text with optional extra OpenType features.
pub fn measure_rtl_advance(face: &Face, text: &str, extra_features: &[Feature]) -> (i32, usize) {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(Direction::RightToLeft);
    buffer.set_script(rustybuzz::script::ARABIC);
    if let Ok(lang) = Language::from_str("ur") {
        buffer.set_language(lang);
    }

    let mut features = default_arabic_features();
    features.extend_from_slice(extra_features);

    let output = rustybuzz::shape(face, &features, buffer);
    let mut width = 0i32;
    let mut notdefs = 0usize;
    for (info, pos) in output
        .glyph_infos()
        .iter()
        .zip(output.glyph_positions().iter())
    {
        width = width.saturating_add(pos.x_advance);
        if info.glyph_id == 0 {
            notdefs += 1;
        }
    }
    (width, notdefs)
}

/// Shape a mixed bidirectional line (e.g. Urdu + English + digits like `"صفحہ 25 پر SafhaSaz"`)
/// using `unicode-bidi` visual reordering, forwarding any byte-range OpenType features
/// (such as per-word `jalt` or `swsh`) to the overlapping run(s).
///
/// Cluster offsets in the returned [`GlyphPath`]s and [`GlyphInfo`]s are adjusted back to
/// the original UTF-8 byte offsets of `text`.
pub fn shape_bidi_line_with_features(
    face: &Face,
    text: &str,
    extra_features: &[Feature],
) -> (Vec<GlyphPath>, Vec<GlyphInfo>) {
    if text.is_empty() {
        return (Vec::new(), Vec::new());
    }
    // Fast path: pure RTL text without ASCII digits or Latin letters.
    let has_ltr_or_digit = text
        .chars()
        .any(|c| c.is_ascii_alphanumeric() || ('\u{00C0}'..='\u{024F}').contains(&c));
    if !has_ltr_or_digit {
        return shape_segment(face, text, Direction::RightToLeft, extra_features);
    }

    let bidi = BidiInfo::new(text, Some(Level::rtl()));
    let Some(para) = bidi.paragraphs.first() else {
        return shape_segment(face, text, Direction::RightToLeft, extra_features);
    };
    let line_range = para.range.clone();
    let (_levels, runs) = bidi.visual_runs(para, line_range);

    let mut all_glyphs = Vec::new();
    let mut all_infos = Vec::new();
    for run in runs {
        let slice = &text[run.clone()];
        let dir = if bidi.levels[run.start].is_rtl() {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        // Remap global UTF-8 byte feature ranges into this run's local byte space.
        let mut local_feats = Vec::new();
        for f in extra_features {
            if dir != Direction::RightToLeft {
                continue;
            }
            let f_start = f.start as usize;
            let f_end = f.end as usize;
            let ov_start = f_start.max(run.start);
            let ov_end = f_end.min(run.end);
            if ov_start < ov_end {
                local_feats.push(Feature::new(
                    f.tag,
                    f.value,
                    (ov_start - run.start)..(ov_end - run.start),
                ));
            }
        }
        let (mut gs, mut ins) = shape_segment(face, slice, dir, &local_feats);
        let base_offset = run.start as u32;
        for g in &mut gs {
            g.cluster = g.cluster.saturating_add(base_offset);
        }
        for i in &mut ins {
            i.cluster = i.cluster.saturating_add(base_offset);
        }
        all_glyphs.extend(gs);
        all_infos.extend(ins);
    }
    (all_glyphs, all_infos)
}

/// Fast advance-only width measurement for mixed bidirectional text with optional OpenType features.
pub fn measure_bidi_advance(face: &Face, text: &str, extra_features: &[Feature]) -> (i32, usize) {
    if text.is_empty() {
        return (0, 0);
    }
    let has_ltr_or_digit = text
        .chars()
        .any(|c| c.is_ascii_alphanumeric() || ('\u{00C0}'..='\u{024F}').contains(&c));
    if !has_ltr_or_digit {
        return measure_rtl_advance(face, text, extra_features);
    }

    let bidi = BidiInfo::new(text, Some(Level::rtl()));
    let Some(para) = bidi.paragraphs.first() else {
        return measure_rtl_advance(face, text, extra_features);
    };
    let (_levels, runs) = bidi.visual_runs(para, para.range.clone());
    let mut total_w = 0i32;
    let mut total_nd = 0usize;
    for run in runs {
        let slice = &text[run.clone()];
        let dir = if bidi.levels[run.start].is_rtl() {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(slice);
        buffer.set_direction(dir);
        let mut features = default_arabic_features();
        if dir == Direction::RightToLeft {
            buffer.set_script(rustybuzz::script::ARABIC);
            if let Ok(lang) = Language::from_str("ur") {
                buffer.set_language(lang);
            }
            for f in extra_features {
                let ov_start = (f.start as usize).max(run.start);
                let ov_end = (f.end as usize).min(run.end);
                if ov_start < ov_end {
                    features.push(Feature::new(
                        f.tag,
                        f.value,
                        (ov_start - run.start)..(ov_end - run.start),
                    ));
                }
            }
        } else {
            buffer.guess_segment_properties();
        }
        let out = rustybuzz::shape(face, &features, buffer);
        for (info, pos) in out.glyph_infos().iter().zip(out.glyph_positions().iter()) {
            total_w = total_w.saturating_add(pos.x_advance);
            if info.glyph_id == 0 {
                total_nd += 1;
            }
        }
    }
    (total_w, total_nd)
}

/// Shape a mixed bidirectional line (e.g. Urdu + English + digits like `"صفحہ 25 پر SafhaSaz"`)
/// using `unicode-bidi` visual reordering before shaping each run in its proper direction.
///
/// Cluster offsets in the returned [`GlyphPath`]s and [`GlyphInfo`]s are adjusted back to
/// the original UTF-8 byte offsets of `text`.
pub fn shape_bidi_line(face: &Face, text: &str) -> (Vec<GlyphPath>, Vec<GlyphInfo>) {
    shape_bidi_line_with_features(face, text, &[])
}
