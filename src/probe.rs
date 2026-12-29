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

/// Per-font scalar calibration profile for clean-room synthetic Bezier Kashida (`v3.0.0`).
///
/// Measures ONLY scalar geometric metrics (stroke thickness, baseline slope, nib angle,
/// swell gain, max-stretch ratio) from standard open shaping — **zero** proprietary glyph
/// outlines or font tables are extracted or stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontKashidaProfile {
    /// Measured typical horizontal stroke thickness as a fraction of `units_per_em`.
    /// Default `1.0 / 28.0` yields `2 × stroke = upem / 14.0` (exact v2.3.0 parity).
    pub stroke_thickness_em: f64,
    /// Estimated baseline slope (`dy / dx`) for diagonal Nastaliq cascades (default `0.0`).
    pub baseline_slope: f64,
    /// Calligraphic *qalam* nib bevel angle in degrees (default `71.2°` ≈ `atan(1/0.34)`).
    pub nib_angle_deg: f64,
    /// Reed-pen belly swell gain relative to stroke thickness (default `0.16`).
    pub swell_gain: f64,
    /// Maximum allowed global stretch multiplier (default `1.35`).
    pub max_stretch_ratio: f64,
    /// Font's `units_per_em`.
    pub units_per_em: u16,
}

impl Default for FontKashidaProfile {
    fn default() -> Self {
        Self {
            stroke_thickness_em: 1.0 / 28.0,
            baseline_slope: 0.0,
            nib_angle_deg: crate::qat::DEFAULT_NIB_ANGLE_DEG,
            swell_gain: 0.16,
            max_stretch_ratio: 1.35,
            units_per_em: 1000,
        }
    }
}

impl FontKashidaProfile {
    /// Compute the font's calibrated *qat* unit in font units via [`crate::qat::measure_qat`].
    #[inline]
    pub fn qat_units(&self, units_per_em: f64) -> f64 {
        crate::qat::measure_qat(self.stroke_thickness_em * units_per_em, units_per_em)
    }

    /// Compute the explicit *qalam* bevel ratio (`x / y`) from `nib_angle_deg`.
    #[inline]
    pub fn nib_bevel_ratio(&self) -> f64 {
        crate::qat::nib_bevel_ratio_from_angle(self.nib_angle_deg)
    }

    /// Compute 1-*qat* eye-dot clearance clamped to `[0.055, 0.12] * units_per_em`.
    #[inline]
    pub fn eye_clearance(&self, units_per_em: f64) -> f64 {
        crate::qat::eye_dot_clearance(self.qat_units(units_per_em), units_per_em)
    }
}

/// Runtime clean-room calibration probe extracting scalar [`FontKashidaProfile`] metrics
/// directly from a parsed `rustybuzz::Face`.
///
/// Samples vertical stroke slices across a small set of standard Urdu/Arabic base letters
/// (`ب`, `ت`, `س`, `ا`, `ل`, `م`, `ن`). Never copies outlines or proprietary tables.
pub fn probe_profile(face: &Face) -> FontKashidaProfile {
    use crate::geometry::{contour_bbox, OutlineCollector};

    let upem = face.units_per_em().max(1) as f64;
    let mut profile = FontKashidaProfile {
        units_per_em: face.units_per_em() as u16,
        ..FontKashidaProfile::default()
    };

    const SAMPLE_CHARS: &[char] = &['ب', 'ت', 'س', 'ا', 'ل', 'م', 'ن'];
    let mut thick_samples: Vec<f64> = Vec::new();
    let mut slope_samples: Vec<f64> = Vec::new();

    for &ch in SAMPLE_CHARS {
        let Some(gid) = face.glyph_index(ch) else {
            continue;
        };
        let mut collector = OutlineCollector::new();
        if face.outline_glyph(gid, &mut collector).is_none() {
            continue;
        }
        let contours = collector.into_contours();
        let Some(main) = contours.iter().max_by(|a, b| {
            let aa = contour_bbox(a).map(|bb| bb.area()).unwrap_or(0.0);
            let ba = contour_bbox(b).map(|bb| bb.area()).unwrap_or(0.0);
            aa.partial_cmp(&ba).unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            continue;
        };
        let Some(bb) = contour_bbox(main) else {
            continue;
        };
        let w = bb.width();
        let h = bb.height();
        if w < upem * 0.12 || h <= 0.0 {
            continue;
        }
        // Sample vertical thickness at 40%, 50%, 60% of glyph width.
        for frac in [0.40_f64, 0.50, 0.60] {
            let x = bb.min_x + w * frac;
            let mut min_y = f64::INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            let mut count = 0usize;
            for seg in main {
                for t in seg.solve_x(x) {
                    let y = seg.eval(t).y;
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    count += 1;
                }
            }
            if count == 2 && min_y < max_y {
                let thick = (max_y - min_y) / upem;
                if (0.015..=0.14).contains(&thick) {
                    thick_samples.push(thick);
                }
            }
        }
        // Estimate gentle slope from left-to-right mid-heights.
        let mut ys = Vec::new();
        for frac in [0.25_f64, 0.75] {
            let x = bb.min_x + w * frac;
            let mut min_y = f64::INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            let mut count = 0usize;
            for seg in main {
                for t in seg.solve_x(x) {
                    let y = seg.eval(t).y;
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    count += 1;
                }
            }
            if count >= 2 && min_y <= max_y {
                ys.push(0.5 * (min_y + max_y));
            }
        }
        if ys.len() == 2 {
            let slope = ((ys[1] - ys[0]) / (w * 0.5)).clamp(-0.35, 0.35);
            if slope.is_finite() {
                slope_samples.push(slope);
            }
        }
    }

    if !thick_samples.is_empty() {
        thick_samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let med_thick = thick_samples[thick_samples.len() / 2];
        profile.stroke_thickness_em = med_thick.clamp(0.018, 0.11);
        // Slightly modulate swell gain for ultra-hairline vs heavy fonts while staying within <= 1.45x bound.
        let weight_norm = ((profile.stroke_thickness_em - 0.025) / 0.065).clamp(0.0, 1.0);
        profile.swell_gain = 0.12 + 0.08 * weight_norm;
    }
    if !slope_samples.is_empty() {
        slope_samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        profile.baseline_slope = slope_samples[slope_samples.len() / 2];
    }

    profile
}
