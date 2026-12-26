//! Font Kashida capability probing and caching (`v2.0.0`).
//!
//! Safely classifies any TTF/OTF font into its highest-quality Kashida strategy:
//! 1. [`KashidaStrategy::OpenTypeJalt`] — hand-drawn GSUB `jalt` (or `swsh`) alternates
//!    (e.g. **Gulzar**, SIL OFL).
//! 2. [`KashidaStrategy::NativeTatweel`] — real `U+0640` / GSUB contextual kashida glyphs
//!    (e.g. **Jameel Noori Kasheeda**, **Amiri**, **Noto Naskh Arabic**).
//! 3. [`KashidaStrategy::SyntheticBezier`] — pure-geometry calligraphic Bezier elongation
//!    fallback for fonts without native kashida (e.g. **Beaconhouse Nastaliq**,
//!    **Noto Nastaliq Urdu**, **Mehr Nastaliq Web**, **Jameel Noori Nastaleeq Regular**).
//!
//! Fixes the classic `.notdef` false-positive bug where fonts missing `U+0640` (like Gulzar)
//! appear to widen on tatweel insertion simply because tofu boxes have positive advance width.

use rustybuzz::{Direction, Face, Feature, Language, UnicodeBuffer};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Mutex;
use ttf_parser::Tag;

/// Preferred Kashida rendering strategy detected for a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KashidaStrategy {
    /// OpenType `jalt` (Justification Alternates) hand-drawn glyph substitution.
    OpenTypeJalt,
    /// OpenType `swsh` (Swash) contextual alternate substitution.
    OpenTypeSwsh,
    /// Font-native `U+0640` (Tatweel) elongation with HarfBuzz safe-insertion checks.
    NativeTatweel,
    /// Pure-geometry calligraphic cubic Bezier elongation fallback.
    SyntheticBezier,
}

impl KashidaStrategy {
    /// Short machine-readable name (compatible with SafhaSaz strategy labels).
    pub fn as_str(&self) -> &'static str {
        match self {
            KashidaStrategy::OpenTypeJalt => "opentype_jalt",
            KashidaStrategy::OpenTypeSwsh => "opentype_swsh",
            KashidaStrategy::NativeTatweel => "native_tatweel",
            KashidaStrategy::SyntheticBezier => "synthetic_bezier",
        }
    }
}

/// Detailed capability probe result for a TTF/OTF font.
#[derive(Debug, Clone, PartialEq)]
pub struct FontKashidaCapability {
    /// Whether the font maps `U+0640` to a real glyph (not `.notdef`).
    pub has_tatweel_glyph: bool,
    /// Whether inserting `U+0640` genuinely widens words with zero `.notdef` glyphs.
    pub supports_tatweel: bool,
    /// Average font-unit width gain per single `U+0640` insertion (0.0 if unsupported).
    pub tatweel_delta_units: f32,
    /// Whether the font exposes a working OpenType `jalt` table that widens Urdu words.
    pub supports_jalt: bool,
    /// Whether the font exposes a working OpenType `swsh` table that widens Urdu words.
    pub supports_swsh: bool,
    /// Whether the font is predominantly whole-word ligature-based (e.g. JNN Regular).
    pub is_ligature_heavy: bool,
    /// Font's `units_per_em`.
    pub units_per_em: u16,
    /// Best available Kashida strategy for this font.
    pub strategy: KashidaStrategy,
}

impl FontKashidaCapability {
    /// Returns `true` when the font supports any native kashida mechanism (`jalt`, `swsh`, or `tatweel`).
    #[inline]
    pub fn is_native_capable(&self) -> bool {
        self.supports_jalt || self.supports_swsh || self.supports_tatweel
    }
}

/// Thread-safe per-font capability cache keyed by application font key (e.g. SafhaSaz `fontKey`).
#[derive(Default)]
pub struct FontCapabilityCache {
    inner: Mutex<HashMap<String, FontKashidaCapability>>,
}

impl FontCapabilityCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> Option<FontKashidaCapability> {
        self.inner.lock().ok()?.get(key).cloned()
    }

    pub fn get_or_probe(&self, key: &str, font_bytes: &[u8]) -> Option<FontKashidaCapability> {
        if let Some(cap) = self.get(key) {
            return Some(cap);
        }
        let cap = probe_font_capability_from_bytes(font_bytes)?;
        if let Ok(mut map) = self.inner.lock() {
            map.insert(key.to_string(), cap.clone());
        }
        Some(cap)
    }

    pub fn clear(&self) {
        if let Ok(mut map) = self.inner.lock() {
            map.clear();
        }
    }
}

fn shape_measure(face: &Face, text: &str, extra_feat: Option<&[u8; 4]>) -> (i32, usize, usize) {
    let mut buf = UnicodeBuffer::new();
    buf.push_str(text);
    buf.set_direction(Direction::RightToLeft);
    buf.set_script(rustybuzz::script::ARABIC);
    if let Ok(lang) = Language::from_str("ur") {
        buf.set_language(lang);
    }

    let mut feats = vec![
        Feature::new(Tag::from_bytes(b"ccmp"), 1, ..),
        Feature::new(Tag::from_bytes(b"locl"), 1, ..),
        Feature::new(Tag::from_bytes(b"rlig"), 1, ..),
        Feature::new(Tag::from_bytes(b"liga"), 1, ..),
        Feature::new(Tag::from_bytes(b"calt"), 1, ..),
        Feature::new(Tag::from_bytes(b"curs"), 1, ..),
        Feature::new(Tag::from_bytes(b"kern"), 1, ..),
        Feature::new(Tag::from_bytes(b"mark"), 1, ..),
        Feature::new(Tag::from_bytes(b"mkmk"), 1, ..),
    ];
    if let Some(tag) = extra_feat {
        feats.push(Feature::new(Tag::from_bytes(tag), 1, ..));
    }

    let out = rustybuzz::shape(face, &feats, buf);
    let mut width = 0i32;
    let mut notdefs = 0usize;
    let mut base_glyphs = 0usize;
    for (info, pos) in out.glyph_infos().iter().zip(out.glyph_positions().iter()) {
        width = width.saturating_add(pos.x_advance);
        if info.glyph_id == 0 {
            notdefs += 1;
        }
        if pos.x_advance > 0 {
            base_glyphs += 1;
        }
    }
    (width, notdefs, base_glyphs)
}

fn gsub_has_feature(face: &Face, tag_bytes: &[u8; 4]) -> bool {
    let tag = Tag::from_bytes(tag_bytes);
    face.tables()
        .gsub
        .map(|gsub| {
            (0..gsub.features.len())
                .any(|i| gsub.features.get(i).map(|f| f.tag == tag).unwrap_or(false))
        })
        .unwrap_or(false)
}

fn probe_feature_widens(face: &Face, tag_bytes: &[u8; 4]) -> bool {
    if !gsub_has_feature(face, tag_bytes) {
        return false;
    }
    const SAMPLES: &[&str] = &["نشست", "حرمت", "انصاف", "معاملات", "نسبت", "ست", "سلام"];
    let mut widened = 0usize;
    for &word in SAMPLES {
        let (w0, n0, _) = shape_measure(face, word, None);
        let (w1, n1, _) = shape_measure(face, word, Some(tag_bytes));
        if n1 == n0 && w1 - w0 > 10 {
            widened += 1;
        }
    }
    widened >= 1
}

/// Probe a parsed `rustybuzz::Face` for OpenType `jalt`/`swsh` and native `U+0640` support.
pub fn probe_font_capability(face: &Face) -> FontKashidaCapability {
    let units_per_em = face.units_per_em() as u16;
    let upem_f = units_per_em.max(1) as f32;

    // 1. Check whether U+0640 actually maps to a real glyph (prevents Gulzar .notdef false-positive).
    let has_tatweel_glyph = face
        .glyph_index('\u{0640}')
        .map(|g| g.0 != 0)
        .unwrap_or(false);

    // 2. Probe native U+0640 widening across multiple representative Urdu/Arabic joins.
    let mut supports_tatweel = false;
    let mut tatweel_delta_units = 0.0f32;
    if has_tatweel_glyph {
        const PAIRS: &[(&str, &str)] = &[
            ("بت", "ب\u{0640}\u{0640}\u{0640}ت"),
            ("ست", "س\u{0640}\u{0640}\u{0640}ت"),
            ("شرم", "ش\u{0640}\u{0640}\u{0640}رم"),
            ("حرمت", "حرم\u{0640}\u{0640}\u{0640}ت"),
            ("سلام", "س\u{0640}\u{0640}\u{0640}لام"),
        ];
        let mut positive_deltas = Vec::new();
        let mut broke_any = false;
        for &(plain, stretched) in PAIRS {
            let (w0, n0, _) = shape_measure(face, plain, None);
            let (w3, n3, _) = shape_measure(face, stretched, None);
            if n3 > n0 {
                broke_any = true;
                break;
            }
            let delta = w3 - w0;
            if delta > 15 && delta < (upem_f * 4.0) as i32 {
                positive_deltas.push(delta as f32 / 3.0);
            }
        }
        // Require at least 2 of 5 pairs to genuinely widen with zero .notdef regressions.
        if !broke_any && positive_deltas.len() >= 2 {
            supports_tatweel = true;
            tatweel_delta_units =
                positive_deltas.iter().sum::<f32>() / positive_deltas.len() as f32;
        }
    }

    // 3. Probe OpenType `jalt` (Justification Alternates) and `swsh` (Swash).
    let supports_jalt = probe_feature_widens(face, b"jalt");
    let supports_swsh = probe_feature_widens(face, b"swsh");

    // 4. Detect ligature-heavy fonts (e.g. Jameel Noori Nastaleeq Regular).
    const LIG_SAMPLE: &str = "پاکستان سلامت محبت زندگی معاملات";
    let base_chars = LIG_SAMPLE.chars().filter(|c| !c.is_whitespace()).count();
    let (_, _, base_glyphs) = shape_measure(face, LIG_SAMPLE, None);
    let is_ligature_heavy = base_chars >= 10 && base_glyphs * 10 < base_chars * 7;

    // 5. Choose highest-quality available strategy.
    // Prefer hand-drawn OpenType `jalt` alternates first, then native tatweel, then `swsh`,
    // and finally pure-geometry calligraphic Bezier elongation.
    let strategy = if supports_jalt {
        KashidaStrategy::OpenTypeJalt
    } else if supports_tatweel {
        KashidaStrategy::NativeTatweel
    } else if supports_swsh {
        KashidaStrategy::OpenTypeSwsh
    } else {
        KashidaStrategy::SyntheticBezier
    };

    FontKashidaCapability {
        has_tatweel_glyph,
        supports_tatweel,
        tatweel_delta_units,
        supports_jalt,
        supports_swsh,
        is_ligature_heavy,
        units_per_em,
        strategy,
    }
}

/// Convenience wrapper parsing raw TTF/OTF bytes and probing Kashida capability.
pub fn probe_font_capability_from_bytes(font_bytes: &[u8]) -> Option<FontKashidaCapability> {
    let face = Face::from_slice(font_bytes, 0)?;
    Some(probe_font_capability(&face))
}

/// Returns `true` when the font supports safe native `U+0640` tatweel elongation:
/// returns `true` when a font genuinely supports native `U+0640` elongation
/// (checking for missing glyph / `.notdef` tofu first!).
pub fn probe_kashida_capable(font_bytes: &[u8]) -> bool {
    probe_font_capability_from_bytes(font_bytes)
        .map(|c| c.supports_tatweel)
        .unwrap_or(false)
}
