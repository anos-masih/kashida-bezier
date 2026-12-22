use kashida_bezier::geometry::{
    bridge_curved_span, contour_bbox, stretch_contours_curved, Point, Segment,
};
use kashida_bezier::kashida::{
    build_kashida_curve, char_at_cluster, compute_joining_forms, find_best_cut, JoiningForm,
    KashidaConfig,
};

fn rect_contour(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Segment> {
    vec![
        Segment::Line(Point::new(x0, y0), Point::new(x1, y0)),
        Segment::Line(Point::new(x1, y0), Point::new(x1, y1)),
        Segment::Line(Point::new(x1, y1), Point::new(x0, y1)),
        Segment::Line(Point::new(x0, y1), Point::new(x0, y0)),
    ]
}

#[test]
fn joining_forms_classify_urdu_words_accurately() {
    let shukr = compute_joining_forms("شکر");
    assert_eq!(shukr.get(&0).map(|v| (v.0, v.1)), Some(('ش', JoiningForm::Initial)));
    assert_eq!(shukr.get(&2).map(|v| (v.0, v.1)), Some(('ک', JoiningForm::Medial)));
    assert_eq!(shukr.get(&4).map(|v| (v.0, v.1)), Some(('ر', JoiningForm::Final)));

    let parastish = compute_joining_forms("پرستش");
    assert_eq!(parastish.get(&0).map(|v| v.1), Some(JoiningForm::Initial)); // پ
    assert_eq!(parastish.get(&2).map(|v| v.1), Some(JoiningForm::Final));   // ر (right-joining)
    assert_eq!(parastish.get(&4).map(|v| v.1), Some(JoiningForm::Initial)); // س (after ر)
    assert_eq!(parastish.get(&6).map(|v| v.1), Some(JoiningForm::Medial));  // ت
    assert_eq!(parastish.get(&8).map(|v| v.1), Some(JoiningForm::Final));   // ش

    let insaf = compute_joining_forms("انصاف");
    assert_eq!(insaf.get(&8).map(|v| (v.0, v.1)), Some(('ف', JoiningForm::Isolated)));
}

#[test]
fn build_kashida_curve_replaces_teeth_with_single_tapered_contour() {
    let simulated_seen = rect_contour(-30.0, 0.0, 560.0, 380.0);
    let curve = build_kashida_curve(&[simulated_seen], JoiningForm::Initial, 500.0, 1000.0)
        .expect("should build smooth kashida-e-seen curve");
    assert_eq!(curve.contours.len(), 1);
    let bb = contour_bbox(&curve.contours[0]).unwrap();
    assert!((bb.min_x - (-30.0)).abs() < 1e-3);
    assert!(bb.max_x >= 1050.0);
    assert!(curve.center_x > 400.0 && curve.center_x < 700.0);
}

#[test]
fn curved_bridge_dips_below_straight_chord() {
    let p0 = Point::new(200.0, 50.0);
    let p1 = Point::new(700.0, 50.0);
    let top = bridge_curved_span(p0, p1, 1000.0, true);
    let bot = bridge_curved_span(p0, p1, 1000.0, false);

    assert!(top.eval(0.5).y < 50.0, "top bridge should have a gentle calligraphic dip");
    assert!(bot.eval(0.5).y < top.eval(0.5).y, "bottom bridge should swell slightly below top dip");
}

#[test]
fn flat_bowl_curved_stretch_preserves_bounds_and_inner_eye() {
    let outer = rect_contour(0.0, 0.0, 1000.0, 120.0);
    let inner_eye = rect_contour(750.0, 30.0, 900.0, 90.0);
    let contours = vec![outer, inner_eye];
    let config = KashidaConfig::default();
    assert_eq!(config.max_stretches_per_word, 1);

    let cut = find_best_cut(&contours, 1000.0, &config).expect("should avoid inner eye");
    assert!(cut.cut_x < 750.0);

    let stretched = stretch_contours_curved(
        &contours,
        cut.main_idx,
        &cut.bbs,
        cut.cut_x,
        300.0,
        cut.bowl_left,
        0.5 * (cut.y_bottom + cut.y_top),
        1000.0,
    );
    let eye_bb = contour_bbox(&stretched[1]).unwrap();
    assert!((eye_bb.width() - 150.0).abs() < 1e-4);
    assert!((eye_bb.min_x - 1050.0).abs() < 1e-4);
}

#[test]
fn utf8_cluster_lookup_handles_urdu() {
    let word = "کوائف";
    assert_eq!(char_at_cluster(word, 0), Some('ک'));
    assert_eq!(char_at_cluster(word, 2), Some('و'));
    assert_eq!(char_at_cluster(word, 4), Some('ا'));
    assert_eq!(char_at_cluster(word, 6), Some('ئ'));
    assert_eq!(char_at_cluster(word, 8), Some('ف'));
}
