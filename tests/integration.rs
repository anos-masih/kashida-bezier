use kashida_bezier::geometry::{
    bridge_curved_span, contour_bbox, stretch_contours_curved, Point, Segment,
};
use kashida_bezier::kashida::{
    build_kashida_curve, char_at_cluster, compute_joining_forms, find_best_cut,
    has_right_overhang, is_transparent_mark, is_word_break, JoiningForm, KashidaConfig,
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
fn max_stretches_per_word_splits_across_urdu_punctuation_and_spaces() {
    let phrase = "شکر، سلام۔ پاکستان";
    let forms = compute_joining_forms(phrase);

    let shukr_wid = forms
        .values()
        .find(|v| v.0 == 'ش')
        .map(|v| v.2)
        .expect("ش present");
    let salam_wid = forms
        .values()
        .find(|v| v.0 == 'ل')
        .map(|v| v.2)
        .expect("ل present");
    let pak_wid = forms
        .values()
        .find(|v| v.0 == 'پ')
        .map(|v| v.2)
        .expect("پ present");

    assert_ne!(shukr_wid, salam_wid, "، must split words");
    assert_ne!(salam_wid, pak_wid, "۔ must split words");
    assert!(is_word_break('،'));
    assert!(is_word_break('۔'));
    assert!(is_word_break('؟'));
    assert!(is_word_break('؛'));
    assert!(is_word_break('\n'));
}

#[test]
fn build_kashida_curve_preserves_endpoint_continuity_and_positive_width() {
    // Diagonal glyph matching Nastaliq top-right -> bottom-left sweep
    let simulated_seen = rect_contour(-30.0, 0.0, 560.0, 380.0);
    let curve = build_kashida_curve(&[simulated_seen], JoiningForm::Initial, 500.0, 1000.0)
        .expect("should build smooth kashida-e-seen curve");

    assert_eq!(curve.contours.len(), 1);
    let bb = contour_bbox(&curve.contours[0]).unwrap();
    assert!(bb.width() > 900.0, "expected positive stretched width");
    assert!((curve.left_anchor.x - (-30.0)).abs() < 1e-3);
    assert!((curve.right_anchor.x - 1060.0).abs() < 1e-3);

    // Closed loop endpoint continuity check
    let segs = &curve.contours[0];
    for i in 0..segs.len() {
        let a = segs[i].end();
        let b = segs[(i + 1) % segs.len()].start();
        assert!(a.dist_sq(b) < 1e-4, "gap at segment {i}: {a:?} vs {b:?}");
    }
}

#[test]
fn zero_advance_diacritics_are_recognized_and_never_stretched() {
    // zabar, zer/izafat, pesh, tashdeed, khada zabar
    for mark in ['\u{064E}', '\u{0650}', '\u{064F}', '\u{0651}', '\u{0670}'] {
        assert!(is_transparent_mark(mark), "expected transparent mark for U+{:04X}", mark as u32);
    }

    let izafat = "عزمِ صمیم";
    let forms = compute_joining_forms(izafat);
    assert!(
        forms.values().any(|v| v.0 == '\u{0650}'),
        "izafat zer should remain present in joining map"
    );
}

#[test]
fn curved_bridge_stays_subtle_even_at_high_strength() {
    let p0 = Point::new(200.0, 50.0);
    let p1 = Point::new(900.0, 50.0);
    let top = bridge_curved_span(p0, p1, 1000.0, true);
    let bot = bridge_curved_span(p0, p1, 1000.0, false);

    let top_dip = 50.0 - top.eval(0.5).y;
    let bot_dip = 50.0 - bot.eval(0.5).y;
    assert!(top_dip > 0.0 && top_dip < 30.0, "top dip should stay subtle: {top_dip}");
    assert!(bot_dip > top_dip && bot_dip < 35.0, "bottom dip should swell gently: {bot_dip}");
}

#[test]
fn flat_bowl_curved_stretch_preserves_inner_eye() {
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


#[test]
fn right_overhang_guard_detects_bari_yeh_final() {
    // Matches NotoNastaliqUrdu YehBarreeFin: bb.max_x=1321, x_advance=355
    let yeh_barree_fin = vec![rect_contour(27.0, -46.0, 1321.0, 436.0)];
    assert!(has_right_overhang(&yeh_barree_fin, 355, 1000.0));

    // Matches NotoNastaliqUrdu YehBarreeSep (میرے): bb.max_x=1321, x_advance=1409 (safe!)
    let yeh_barree_sep = vec![rect_contour(27.0, -46.0, 1321.0, 497.0)];
    assert!(!has_right_overhang(&yeh_barree_sep, 1409, 1000.0));
}
