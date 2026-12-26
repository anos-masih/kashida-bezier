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
