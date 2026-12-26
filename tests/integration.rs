use kashida_bezier::geometry::{
    bridge_curved_span_tangent, contour_bbox, stretch_contours_curved, Point, Segment,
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
fn embedded_nuqta_centers_on_bowls_and_follows_loop_eyes() {
    // Bowl with an inner eye on the right (like ف / ق / ض), a loop dot above the eye,
    // and a bowl dot above the stretched span (like ت / ب / پ / ث).
    let outer = rect_contour(0.0, 0.0, 1000.0, 120.0);
    let inner_eye = rect_contour(760.0, 30.0, 920.0, 90.0);
    let loop_dot = rect_contour(810.0, 220.0, 870.0, 280.0);
    let bowl_dot = rect_contour(420.0, 220.0, 480.0, 280.0);
    let contours = vec![outer, inner_eye, loop_dot, bowl_dot];
    let bbs: Vec<_> = contours.iter().map(|c| contour_bbox(c).unwrap()).collect();

    let stretched = stretch_contours_curved(&contours, 0, &bbs, 400.0, 300.0, 120.0, 60.0, 1000.0);

    // Loop dot over the eye shifts full +stretch_dx = +300
    let loop_bb = contour_bbox(&stretched[2]).unwrap();
    assert!((loop_bb.min_x - 1110.0).abs() < 1e-4);

    // Bowl dot truly re-centers over the stretched bowl midpoint (0..1300 -> center 650, min_x 620)
    let bowl_bb = contour_bbox(&stretched[3]).unwrap();
    assert!((bowl_bb.min_x - 620.0).abs() < 1e-4);
}

#[test]
fn tangent_blended_bridge_stays_smooth_and_level() {
    let p0 = Point::new(200.0, 50.0);
    let p1 = Point::new(900.0, 50.0);
    let top = bridge_curved_span_tangent(
        p0,
        p1,
        Point::new(1.0, 0.08),
        Point::new(1.0, -0.05),
        1000.0,
        true,
    );
    let bot = bridge_curved_span_tangent(
        p0,
        p1,
        Point::new(1.0, 0.08),
        Point::new(1.0, -0.05),
        1000.0,
        false,
    );

    let top_dip = 50.0 - top.eval(0.5).y;
    let bot_dip = 50.0 - bot.eval(0.5).y;
    assert!(top_dip > 12.0 && top_dip < 50.0, "unexpected top dip: {top_dip}");
    assert!(bot_dip > top_dip * 3.0 && bot_dip < 140.0, "unexpected bot dip: {bot_dip}");
}

#[test]
fn build_kashida_curve_preserves_continuity_and_level_sweep() {
    let simulated_seen = rect_contour(-30.0, 0.0, 560.0, 380.0);
    let curve = build_kashida_curve(&[simulated_seen], JoiningForm::Initial, 500.0, 1000.0)
        .expect("should build smooth kashida-e-seen curve");
    assert_eq!(curve.contours.len(), 1);
    let bb = contour_bbox(&curve.contours[0]).unwrap();
    assert!(bb.width() > 900.0);
    let segs = &curve.contours[0];
    for i in 0..segs.len() {
        let a = segs[i].end();
        let b = segs[(i + 1) % segs.len()].start();
        assert!(a.dist_sq(b) < 1e-4, "gap at segment {i}");
    }
}

#[test]
fn bari_yeh_final_guard_and_urdu_word_breaks() {
    let forms = compute_joining_forms("پرستش، بخدمت۔ ہے کے");
    let he_form = forms.values().find(|v| v.0 == 'ے').map(|v| v.1);
    assert_eq!(he_form, Some(JoiningForm::Final));

    let yeh_barree_fin = vec![rect_contour(27.0, -46.0, 1321.0, 436.0)];
    assert!(has_right_overhang(&yeh_barree_fin, 355, 1000.0));
    let yeh_barree_sep = vec![rect_contour(27.0, -46.0, 1321.0, 497.0)];
    assert!(!has_right_overhang(&yeh_barree_sep, 1409, 1000.0));

    assert!(is_word_break('،'));
    assert!(is_word_break('۔'));
    assert!(is_transparent_mark('\u{0650}'));
}

#[test]
fn flat_bowl_cut_avoids_inner_eye_and_caps_per_word() {
    let outer = rect_contour(0.0, 0.0, 1000.0, 120.0);
    let inner_eye = rect_contour(750.0, 30.0, 900.0, 90.0);
    let config = KashidaConfig::default();
    assert_eq!(config.max_stretches_per_word, 1);

    let cut = find_best_cut(&[outer, inner_eye], 1000.0, &config).expect("safe cut");
    assert!(cut.cut_x < 750.0);
    assert_eq!(char_at_cluster("کوائف", 8), Some('ف'));
}

#[test]
fn qat_proportions_and_classic_murakkabat() {
    use kashida_bezier::qat::{is_classic_murakkab, seen_curve_dip, BA_BELLY_DIP_RATIO, NIB_ANGLE_DEG};
    assert!((NIB_ANGLE_DEG - 85.0).abs() < 1e-6);
    assert!((BA_BELLY_DIP_RATIO - (1.5 / 11.0)).abs() < 1e-6);
    assert!(seen_curve_dip(800.0, 1000.0) > 35.0);
    assert!(is_classic_murakkab('س', 'ت'));
    assert!(is_classic_murakkab('ک', 'ف'));
    assert!(!is_classic_murakkab('ش', 'خ'));
}

#[test]
fn ibarat_seen_kashish_and_corpus_tables() {
    use kashida_bezier::tables::{
        bigram_corpus_bonus, is_invalid_seen_kashida_pair, is_tooth_letter,
        seen_kashish_priority_adj, CORPUS_TOKEN_COUNT,
    };
    assert_eq!(CORPUS_TOKEN_COUNT, 57_551);
    assert!(bigram_corpus_bonus('س', 'ا') > 4.0);
    assert!(is_tooth_letter('ت'));
    assert!(is_invalid_seen_kashida_pair('ش', Some('خ')));
    assert!(!is_invalid_seen_kashida_pair('ش', Some('ی')));

    // Both `س` and `ش` in word: prefer `ش` over `س`.
    let sheen_adj = seen_kashish_priority_adj("شمس", 'ش', None, Some('م'));
    let seen_adj = seen_kashish_priority_adj("شمس", 'س', Some('م'), None);
    assert!(sheen_adj > seen_adj);

    // Adjacent tooth letter boosts kashish priority (`سنتا`).
    let tooth_adj = seen_kashish_priority_adj("سنتا", 'س', None, Some('ن'));
    assert!(tooth_adj >= 10.0);
}
