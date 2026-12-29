//! Traditional Urdu Nastaliq *Qat* (قط) calligraphic proportions and classic
//! 2-letter *murakkabat* tables.
//!
//! Sources (conceptual ratios only — zero font outlines bundled or copied):
//! - *Rehnuma-e-Khushnawisi* (M. M. Sabri, Lahore)
//! - *Fan-e-Khushnawisi* (Nasrullah Mehr)
//! - *Fan-e-Khushnawisi* (Mian Ismatullah Janjua)

/// Standard Urdu Nastaliq *qalam* nib angle in degrees (Arabic Naskh is 90°).
pub const NIB_ANGLE_DEG: f64 = 85.0;

/// Alif proportions in *qat* units.
pub const ALIF_HEIGHT_QAT: f64 = 3.5;
pub const ALIF_THICKNESS_QAT: f64 = 0.5;

/// `ب`/`پ`/`ت`/`ٹ`/`ث` short (*nakhuni*) bowl width in *qat*.
pub const BA_SHORT_QAT: f64 = 5.0;

/// `ب`/`پ`/`ت`/`ٹ`/`ث` long (*daraz* / Kashida) bowl tiers in *qat* (11 qat preferred).
pub const BA_DARAZ_QAT_TIERS: [f64; 3] = [9.0, 11.0, 13.0];
pub const BA_DARAZ_PREFERRED_QAT: f64 = 11.0;

/// Authentic belly dip of an 11-*qat* *daraz* bowl (`1.5 / 11 ≈ 0.136`).
pub const BA_BELLY_DIP_QAT: f64 = 1.5;
pub const BA_BELLY_DIP_RATIO: f64 = BA_BELLY_DIP_QAT / BA_DARAZ_PREFERRED_QAT;

/// Clearance of the left tip above baseline in *qat*.
pub const BA_LEFT_TIP_CLEARANCE_QAT: f64 = 0.5;

/// `س`/`ش` *Kashish-e-Seen*: 6 *qat* diagonal *markaz* + 5 *qat* `ب` sweep = 11 *qat*.
pub const SEEN_DIAGONAL_QAT: f64 = 6.0;
pub const SEEN_SWEEP_QAT: f64 = 5.0;
pub const SEEN_TOTAL_QAT: f64 = SEEN_DIAGONAL_QAT + SEEN_SWEEP_QAT;
pub const SEEN_DESCENT_DEPTH_QAT: f64 = 3.0;
pub const SEEN_DEPTH_RATIO: f64 = SEEN_DESCENT_DEPTH_QAT / SEEN_TOTAL_QAT;

/// `ف` loop-head clearance above the stretched bowl in *qat*.
pub const FEH_HEAD_CLEARANCE_QAT: f64 = 1.0;

/// `ک`/`گ` base stroke widths in *qat*.
pub const KAF_ISOLATED_BASE_QAT: f64 = 3.0;
pub const KAF_FINAL_BASE_QAT: f64 = 5.0;

/// `ے` (*Ya-e-Majhool*) Kashida tiers in *qat* (`7`, `9`, or `11`).
pub const YEH_BARREE_QAT_TIERS: [f64; 3] = [7.0, 9.0, 11.0];

/// Classic 2-letter Nastaliq *murakkabat* documented in *Rehnuma-e-Khushnawisi*
/// and *Fan-e-Khushnawisi*.
pub const CLASSIC_MURAKKABAT: &[(&str, &str)] = &[
    // Alif-ending sweeps
    ("ب", "ا"), ("ج", "ا"), ("س", "ا"), ("ص", "ا"), ("ط", "ا"),
    ("ع", "ا"), ("ف", "ا"), ("ک", "ا"), ("ل", "ا"), ("م", "ا"),
    ("ن", "ا"), ("ہ", "ا"), ("ی", "ا"),
    // 11-qat Ta-ending bowls
    ("ب", "ت"), ("ج", "ت"), ("س", "ت"), ("ص", "ت"), ("ط", "ت"),
    ("ع", "ت"), ("ف", "ت"), ("ق", "ت"), ("ک", "ت"), ("ل", "ت"),
    ("م", "ت"), ("ن", "ت"), ("ہ", "ت"), ("ی", "ت"),
    // Kaf/Gaf-ending
    ("ب", "ک"), ("ج", "ک"), ("ص", "ک"), ("ط", "ک"),
    ("ک", "ک"), ("ہ", "ک"), ("م", "ک"),
    // Feh-ending
    ("ص", "ف"), ("ط", "ف"), ("ک", "ف"), ("ہ", "ف"), ("م", "ف"),
    // Seen special forms
    ("س", "ر"), ("ش", "ر"),
    // Bari-Yeh-ending classic forms
    ("ب", "ے"), ("ج", "ے"), ("ص", "ے"), ("ط", "ے"),
    ("ع", "ے"), ("ف", "ے"), ("ک", "ے"), ("م", "ے"), ("ہ", "ے"),
];

/// Approximate one calligraphic *qat* in font units for a given `units_per_em`.
#[inline]
pub fn qat_unit(units_per_em: f64) -> f64 {
    (units_per_em / 14.0).max(1.0)
}

/// Convert a *qat* measurement into font units.
#[inline]
pub fn qat_to_units(qat: f64, units_per_em: f64) -> f64 {
    qat * qat_unit(units_per_em)
}

/// Calibrated `kashida-e-seen` downward dip scaled to span and `units_per_em`.
///
/// Honors the smooth *qalam* arc of traditional `6 + 5 = 11 qat` *Kashish-e-Seen*
/// while staying strictly bounded so baselines never collide across multi-line text.
#[inline]
pub fn seen_curve_dip(span: f64, units_per_em: f64) -> f64 {
    // Real Rehnuma-e-Khushnawisi downside curve: 1.5 / 11 qat (0.136) belly dip.
    (span * BA_BELLY_DIP_RATIO).min(units_per_em * 0.115)
}

/// Returns `true` if `(a, b)` is one of the classic 2-letter *murakkabat* forms
/// taught in traditional Urdu Nastaliq calligraphy manuals.
#[inline]
pub fn is_classic_murakkab(a: char, b: char) -> bool {
    let mut ab = [0u8; 4];
    let mut bb = [0u8; 4];
    let a_s = a.encode_utf8(&mut ab);
    let b_s = b.encode_utf8(&mut bb);
    CLASSIC_MURAKKABAT
        .iter()
        .any(|&(pa, pb)| pa == a_s && pb == b_s)
}

/// Classical *Zamana-e-Tahriri* (M. M. Sabri, p. 14) *kashish* length in *qat*:
/// `س`/`ش` *kashish* spans 6 *qat* joining a 5-*qat* `ب` sweep.
pub const KASHISH_QAT: f64 = 6.0;

/// Default classical Nastaliq *qalam* bevel ratio (`x / y` on entry cap).
/// Note: `atan(1 / 0.34) ≈ 71.2°`, matching the classical 70°–75° *qalam* cut.
pub const DEFAULT_NIB_BEVEL_RATIO: f64 = 0.34;
pub const DEFAULT_NIB_ANGLE_DEG: f64 = 71.2159;

/// Convert a *qalam* nib cut angle (degrees from horizontal) into bevel ratio `x / y`.
#[inline]
pub fn nib_bevel_ratio_from_angle(angle_deg: f64) -> f64 {
    let rad = angle_deg.clamp(55.0, 89.0).to_radians();
    (1.0 / rad.tan()).clamp(0.0, 0.70)
}

/// Measure one calligraphic *qat* from the font's own stroke thickness
/// (*Zamana-e-Tahriri* rule: "nib = 1 qat, stroke = نصف قط", so `1 qat = 2 × stroke`).
/// Clamped to `[upem / 24, upem / 7]` so both hairline (Noto Nastaliq) and heavy
/// (Jameel Noori) fonts scale gracefully. Falls back to `qat_unit(units_per_em)`
/// when `stroke_thickness <= 0.0`.
#[inline]
pub fn measure_qat(stroke_thickness: f64, units_per_em: f64) -> f64 {
    if units_per_em <= 0.0 {
        return 1.0;
    }
    let min_q = units_per_em / 24.0;
    let max_q = units_per_em / 7.0;
    if !stroke_thickness.is_finite() || stroke_thickness <= 0.0 {
        return qat_unit(units_per_em).clamp(min_q, max_q);
    }
    (2.0 * stroke_thickness).clamp(min_q, max_q)
}

/// Eye-dot / mark clearance above the baseline curve (*Zamana-e-Tahriri*, p. 17:
/// 1 *qat* clearance between `ف` loop head and adjacent mark/kasra).
/// Clamped to `[0.055, 0.12] * units_per_em`.
#[inline]
pub fn eye_dot_clearance(qat: f64, units_per_em: f64) -> f64 {
    let upem = units_per_em.max(1.0);
    qat.clamp(upem * 0.055, upem * 0.12)
}
