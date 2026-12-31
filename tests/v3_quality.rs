//! Clean-room v3.0.0 quality-assurance test battery.
//!
//! Verifies:
//! - Classical *Zamana-e-Tahriri* *qat* scaling and clamping (`[upem/24, upem/7]`)
//! - 6-*qat* sheen *kashish* constant and 1-*qat* eye-dot clearance (`[0.055, 0.12]em`)
//! - Urdu `ک` / Arabic `ك` parity in `CLASSICAL_DRILL_PAIRS` (raise-only bonus)
//! - `FontKashidaProfile` defaults match v2.3.0 constants (byte-identical opt-in)
//! - Explicit *qalam* nib angle (`atan(1/0.34) ≈ 71.2°`)
//! - Zero-inflection guarantee on `bridge_single_cubic_crescent`
//! - Reed-pen swell ratio `<= 1.45×`
//! - Strictly monotonic proportional dot reparametrization (`remap_dot_x_proportional`)
//! - Nuqta collision invariant (`bboxes_intersect`)
//! - G1 splice tangent continuity error (`<= 3.0°`)
//! - Unified `site_quality()` scoring and vertical-stack ban

use kashida_bezier::geometry::{
    bboxes_intersect, bridge_single_cubic_crescent, contour_has_inflection,
    remap_dot_x_proportional, tangent_angle_error_deg, BBox, Point, Segment,
};
use kashida_bezier::kashida::{site_quality, KashidaConfig};
use kashida_bezier::probe::FontKashidaProfile;
use kashida_bezier::qat::{
    eye_dot_clearance, measure_qat, nib_bevel_ratio_from_angle, DEFAULT_NIB_ANGLE_DEG,
    DEFAULT_NIB_BEVEL_RATIO, KASHISH_QAT,
};
use kashida_bezier::tables::{classical_drill_bonus, is_classical_drill_pair};

#[test]
fn test_qat_measurement_clamping_and_defaults() {
    let upem = 1000.0;
    // Default stroke = upem / 28 => 2 * stroke = upem / 14 (~71.43)
    let prof = FontKashidaProfile::default();
    let q_def = prof.qat_units(upem);
    assert!((q_def - upem / 14.0).abs() < 1e-6);

    // Hairline font clamps to upem / 24
    let q_thin = measure_qat(5.0, upem);
    assert!((q_thin - upem / 24.0).abs() < 1e-6);

    // Heavy font clamps to upem / 7
    let q_heavy = measure_qat(120.0, upem);
    assert!((q_heavy - upem / 7.0).abs() < 1e-6);

    // Invalid/zero stroke falls back cleanly to upem / 14
    assert!((measure_qat(0.0, upem) - upem / 14.0).abs() < 1e-6);
}

#[test]
fn test_kashish_six_qat_and_eye_clearance() {
    assert!((KASHISH_QAT - 6.0).abs() < 1e-9);
    let upem = 1000.0;
    assert!((eye_dot_clearance(20.0, upem) - 55.0).abs() < 1e-6);
    assert!((eye_dot_clearance(80.0, upem) - 80.0).abs() < 1e-6);
    assert!((eye_dot_clearance(200.0, upem) - 120.0).abs() < 1e-6);
}

#[test]
fn test_nib_angle_matches_legacy_bevel_ratio() {
    let ratio = nib_bevel_ratio_from_angle(DEFAULT_NIB_ANGLE_DEG);
    assert!((ratio - DEFAULT_NIB_BEVEL_RATIO).abs() < 0.005);
}

#[test]
fn test_classical_drill_pairs_urdu_arabic_parity() {
    // Urdu ک and Arabic ك must both be present and yield a raise-only bonus >= 0.0
    assert!(is_classical_drill_pair('ب', 'ک'));
    assert!(is_classical_drill_pair('ب', 'ك'));
    assert!(is_classical_drill_pair('ک', 'ا'));
    assert!(is_classical_drill_pair('ك', 'ا'));
    assert!(classical_drill_bonus('ف', 'ک') > 0.0);
    assert!(classical_drill_bonus('ف', 'ك') > 0.0);
    assert!(classical_drill_bonus('ا', 'ا') >= 0.0);
}

#[test]
fn test_zero_inflection_and_swell_ratio() {
    let upem = 1000.0;
    let p0 = Point::new(0.0, 0.0);
    let p3 = Point::new(420.0, 0.0);
    let dip = 18.0;
    let seg = bridge_single_cubic_crescent(p0, p3, dip, 0.44, Point::new(0.0, 0.0), Point::new(0.0, 0.0), upem);
    assert!(!contour_has_inflection(&[seg]), "Synthetic crescent must have zero inflections");

    let prof = FontKashidaProfile::default();
    let swell_ratio = 1.0 + prof.swell_gain;
    assert!(swell_ratio <= 1.45, "Swell ratio {} exceeds 1.45x bound", swell_ratio);
}

#[test]
fn test_proportional_dot_reparametrization_is_strictly_monotonic() {
    let min_x = 100.0;
    let max_x = 300.0;
    let stretch_dx = 160.0;
    let mut prev = f64::NEG_INFINITY;
    for i in 0..=40 {
        let x = min_x + (max_x - min_x) * (i as f64 / 40.0);
        let mapped = remap_dot_x_proportional(x, min_x, max_x, stretch_dx);
        assert!(mapped > prev, "Dot mapping must be strictly monotonic: {} <= {}", mapped, prev);
        assert!(mapped >= min_x && mapped <= max_x + stretch_dx + 1e-6);
        prev = mapped;
    }
}

#[test]
fn test_nuqta_collision_invariant() {
    let a = BBox { min_x: 10.0, min_y: 20.0, max_x: 40.0, max_y: 50.0 };
    let b = BBox { min_x: 35.0, min_y: 25.0, max_x: 65.0, max_y: 55.0 };
    let c = BBox { min_x: 80.0, min_y: 20.0, max_x: 110.0, max_y: 50.0 };
    assert!(bboxes_intersect(a, b, 0.0));
    assert!(!bboxes_intersect(a, c, 0.0));
    assert!(bboxes_intersect(a, c, 45.0));
}

#[test]
fn test_g1_splice_tangent_error_within_3_deg() {
    let d1 = Point::new(1.0, 0.0);
    // 2 degrees deviation passes G1 tolerance
    let rad = 2.0_f64.to_radians();
    let d2 = Point::new(rad.cos(), rad.sin());
    assert!(tangent_angle_error_deg(d1, d2) <= 3.0);

    // 5 degrees deviation exceeds G1 tolerance
    let rad5 = 5.0_f64.to_radians();
    let d5 = Point::new(rad5.cos(), rad5.sin());
    assert!(tangent_angle_error_deg(d1, d5) > 3.0);

    // Straight line segment check compiles cleanly
    let _ = Segment::Line(Point::new(0.0, 0.0), Point::new(10.0, 0.0));
}

#[test]
fn test_site_quality_and_vertical_stack_ban() {
    let normal = site_quality(100.0, 3.0, true, 2.5, 0.2, 1, false);
    let heavy_nuqta = site_quality(100.0, 3.0, true, 2.5, 0.2, 3, false);
    let stacked = site_quality(100.0, 3.0, true, 2.5, 0.2, 1, true);
    assert!(normal > heavy_nuqta, "Higher nuqta load must penalize site quality");
    assert!(stacked.is_infinite() && stacked.is_sign_negative(), "Vertical stacks must be banned");

    let cfg_v2 = KashidaConfig::legacy_v2();
    let cfg_v3 = KashidaConfig::default();
    assert!(!cfg_v2.v3_mode, "legacy_v2() must keep v3_mode disabled");
    assert!(cfg_v3.v3_mode, "v3_default() must enable v3_mode");
}

#[test]
fn test_v3_1_default_enables_v3_and_legacy_v2_disables() {
    let def = kashida_bezier::KashidaConfig::default();
    assert!(def.v3_mode, "v3.1.0 default should enable v3_mode");
    assert!(def.profile.is_some(), "v3.1.0 default should carry a FontKashidaProfile");

    let leg = kashida_bezier::KashidaConfig::legacy_v2();
    assert!(!leg.v3_mode, "legacy_v2() must keep v3_mode disabled");
    assert!(leg.profile.is_none(), "legacy_v2() must keep profile None");
}

#[test]
fn test_seen_curve_2048_upem_taut_and_zero_inflection() {
    use kashida_bezier::kashida::{build_kashida_curve_with_profile, JoiningForm};
    let upem = 2048.0;
    let prof = FontKashidaProfile::default();
    // Representative initial seen contour (width ~520, stroke ~110 units at 2048 upem)
    let sample = vec![vec![
        Segment::Line(Point::new(0.0, 120.0), Point::new(520.0, 260.0)),
        Segment::Line(Point::new(520.0, 260.0), Point::new(520.0, 170.0)),
        Segment::Line(Point::new(520.0, 170.0), Point::new(0.0, 10.0)),
        Segment::Line(Point::new(0.0, 10.0), Point::new(0.0, 120.0)),
    ]];
    for form in [JoiningForm::Initial, JoiningForm::Medial] {
        let curve = build_kashida_curve_with_profile(&sample, form, 600.0, upem, &prof)
            .expect("seen curve must build at 2048 upem");
        assert_eq!(curve.contours.len(), 1);
        let c = &curve.contours[0];
        assert_eq!(c.len(), 4, "seen curve must remain a 4-cubic contour");
        assert!(
            !contour_has_inflection(c),
            "seen curve ({form:?}) must have zero inflections at 2048 upem"
        );
        // Check tautness: top segment mid-y must NOT sag wildly below chord midpoint.
        let top = &c[0];
        let p0 = top.start();
        let p3 = top.end();
        let mid_y = top.eval(0.5).y;
        let chord_mid_y = 0.5 * (p0.y + p3.y);
        let sag = chord_mid_y - mid_y;
        assert!(
            sag <= upem * 0.055,
            "seen curve ({form:?}) over-bowed at 2048 upem: sag={sag:.1} > {:.1}",
            upem * 0.055
        );
    }
}
