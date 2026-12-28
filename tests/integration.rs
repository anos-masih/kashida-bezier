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

#[test]
fn tangent_bridge_is_c1_at_midpoint_and_avoids_pinching() {
    use kashida_bezier::geometry::bridge_double_cubic_tangent;
    let p0 = Point::new(100.0, 100.0);
    let p3 = Point::new(600.0, 100.0);
    let (top1, top2) = bridge_double_cubic_tangent(p0, p3, 28.0, 0.42, -0.18, 0.14, 1000.0);
    let (bot1, bot2) = bridge_double_cubic_tangent(p0, p3, 40.0, 0.42, -0.18, 0.14, 1000.0);

    // Midpoint continuity and parallel tangent across M.
    assert!(top1.end().dist_sq(top2.start()) < 1e-6);
    assert!(bot1.end().dist_sq(bot2.start()) < 1e-6);
    let d_in = top1.deriv(1.0);
    let d_out = top2.deriv(0.0);
    let cross = (d_in.x * d_out.y - d_in.y * d_out.x).abs();
    assert!(cross < 1e-4, "tangent kink at belly midpoint: {cross}");

    // Sloped entry/exit tangents stay gently tilted (no flat horizontal elbow).
    assert!(top1.deriv(0.0).y < -1.0, "entry tangent should follow downward slope");
    assert!(top2.deriv(1.0).y > 1.0, "exit tangent should follow upward slope");

    // Verify top/bottom stay separated without pinching across the span.
    let base_thick = 50.0;
    for t in [0.25, 0.5, 0.75] {
        let top_y = top1.eval(t).y + base_thick;
        let bot_y = bot1.eval(t).y;
        assert!(top_y - bot_y >= base_thick * 0.95, "pinched stroke at t={t}");
    }
}

#[test]
fn fine_nib_seen_curve_avoids_chunky_step_ledge() {
    // Thin stroke Nastaliq glyph (thickness ~34 on 1000 upem = 0.034 em, below old 0.055 floor).
    let thin_seen = vec![
        Segment::Line(Point::new(0.0, 0.0), Point::new(400.0, 0.0)),
        Segment::Line(Point::new(400.0, 0.0), Point::new(400.0, 34.0)),
        Segment::Line(Point::new(400.0, 34.0), Point::new(0.0, 34.0)),
        Segment::Line(Point::new(0.0, 34.0), Point::new(0.0, 0.0)),
    ];
    let curve = build_kashida_curve(&[thin_seen], JoiningForm::Medial, 450.0, 1000.0)
        .expect("should build thin seen curve");
    let bb = contour_bbox(&curve.contours[0]).unwrap();
    // Curve thickness should track the font's ~34-unit nib instead of jumping above 120.
    assert!(bb.height() < 115.0, "unexpectedly thick curve bbox: {}", bb.height());
    let segs = &curve.contours[0];
    for i in 0..segs.len() {
        let a = segs[i].end();
        let b = segs[(i + 1) % segs.len()].start();
        assert!(a.dist_sq(b) < 1e-4, "gap at segment {i}");
    }
}

#[test]
fn arabic_letter_rules_enforce_non_joining_boundaries() {
    use kashida_bezier::kashida::{accepts_kashida_after, accepts_kashida_before};
    use kashida_bezier::{find_line_kashida_sites, KashidaScriptStyle};

    for right_only in ['آ', 'أ', 'ؤ', 'إ', 'ا', 'ة', 'د', 'ذ', 'ر', 'ز', 'و', 'ڈ', 'ڑ', 'ژ'] {
        assert!(!accepts_kashida_after(right_only), "{right_only} must block after-kashida");
        assert!(accepts_kashida_before(right_only), "{right_only} accepts before-kashida");
    }
    for dual in ['ه', 'ى', 'ب', 'ت', 'س', 'ش', 'ص', 'ع', 'ف', 'ق', 'ك', 'ک', 'ل', 'م', 'ن', 'ی'] {
        assert!(accepts_kashida_after(dual), "{dual} should allow after-kashida");
        assert!(accepts_kashida_before(dual), "{dual} should allow before-kashida");
    }

    let sample = "اردو زبان کی خطاطی اور نستعلیق کا حسن صدیوں کی محنت کا نتیجہ ہے";
    for s in find_line_kashida_sites(sample, KashidaScriptStyle::Nastaliq) {
        assert!(accepts_kashida_after(s.ch), "invalid split after {}", s.ch);
        if let Some(n) = s.next_ch {
            assert!(accepts_kashida_before(n), "invalid split before {n}");
        }
    }
}

#[test]
fn single_cubic_crescent_is_g1_smooth_monotone_and_handles_diagonals() {
    use kashida_bezier::geometry::bridge_single_cubic_crescent;

    let angle_between = |a: Point, b: Point| -> f64 {
        let dot = a.x * b.x + a.y * b.y;
        let la = (a.x * a.x + a.y * a.y).sqrt();
        let lb = (b.x * b.x + b.y * b.y).sqrt();
        (dot / (la * lb)).clamp(-1.0, 1.0).acos().to_degrees()
    };

    // Case 1: horizontal bowl with inward-sloping native shoulders (exact G1 join).
    let p0 = Point::new(200.0, 150.0);
    let p3 = Point::new(1100.0, 150.0);
    let d_in = Point::new(1.0, -0.22);
    let d_out = Point::new(1.0, 0.18);
    let seg = bridge_single_cubic_crescent(p0, p3, 72.0, 0.43, d_in, d_out, 2048.0);
    assert!(matches!(seg, Segment::Cubic(..)));
    assert!(angle_between(d_in, seg.deriv(0.0)) < 0.25, "start tangent jump");
    assert!(angle_between(d_out, seg.deriv(1.0)) < 0.25, "end tangent jump");
    // Monotone progression along x (no loops or self-intersections).
    let mut prev_x = seg.eval(0.0).x;
    for k in 1..=64 {
        let x = seg.eval(k as f64 / 64.0).x;
        assert!(x > prev_x, "non-monotone x loop at step {k}: {x} <= {prev_x}");
        prev_x = x;
    }
    // Authentic downward belly sag below the chord line.
    assert!(150.0 - seg.eval(0.5).y > 45.0, "crescent sag too flat");

    // Case 2: mismatched entry/exit heights (diagonal Nastaliq sweep, descending & ascending).
    for (ya, yb) in [(260.0, 110.0), (110.0, 260.0)] {
        let a = Point::new(150.0, ya);
        let b = Point::new(950.0, yb);
        let chord = Point::new(b.x - a.x, b.y - a.y);
        let clen = (chord.x * chord.x + chord.y * chord.y).sqrt();
        let (tx, ty) = (chord.x / clen, chord.y / clen);
        let (nx, ny) = if tx >= 0.0 { (ty, -tx) } else { (-ty, tx) };
        let din = Point::new(tx + 0.18 * nx, ty + 0.18 * ny);
        let dout = Point::new(tx - 0.18 * nx, ty - 0.18 * ny);
        let diag = bridge_single_cubic_crescent(a, b, 64.0, 0.43, din, dout, 2048.0);
        assert!(angle_between(din, diag.deriv(0.0)) < 0.5, "diag start kink ({ya}->{yb})");
        assert!(angle_between(dout, diag.deriv(1.0)) < 0.5, "diag end kink ({ya}->{yb})");
        // Strictly monotone along chord tangent T.
        let mut prev_s = -1e9;
        for k in 0..=64 {
            let p = diag.eval(k as f64 / 64.0);
            let s = (p.x - a.x) * tx + (p.y - a.y) * ty;
            assert!(s > prev_s, "self-intersection / backtrack along diagonal at {k}");
            prev_s = s;
        }
        // Curves gracefully below the chord midpoint instead of snapping flat.
        let mid_chord = a.lerp(b, 0.5);
        let mid_pt = diag.eval(0.5);
        let below = (mid_pt.x - mid_chord.x) * nx + (mid_pt.y - mid_chord.y) * ny;
        assert!(below > 25.0, "diagonal bridge snapped flat: below={below}");
    }

    // Case 3: curved bowl contour relaxation + single-cubic stretch emits one cubic per edge.
    let curved_bowl = vec![
        // Bottom left shoulder curving down into flat bottom
        Segment::Quad(Point::new(0.0, 140.0), Point::new(180.0, 40.0), Point::new(400.0, 30.0)),
        // Flat middle bottom
        Segment::Line(Point::new(400.0, 30.0), Point::new(600.0, 30.0)),
        // Bottom right shoulder curving up
        Segment::Quad(Point::new(600.0, 30.0), Point::new(820.0, 40.0), Point::new(1000.0, 140.0)),
        // Right cap
        Segment::Line(Point::new(1000.0, 140.0), Point::new(1000.0, 210.0)),
        // Top right shoulder curving down into flat top
        Segment::Quad(Point::new(1000.0, 210.0), Point::new(820.0, 110.0), Point::new(600.0, 100.0)),
        // Flat middle top
        Segment::Line(Point::new(600.0, 100.0), Point::new(400.0, 100.0)),
        // Top left shoulder curving up
        Segment::Quad(Point::new(400.0, 100.0), Point::new(180.0, 110.0), Point::new(0.0, 210.0)),
        // Left cap
        Segment::Line(Point::new(0.0, 210.0), Point::new(0.0, 140.0)),
    ];
    let bb = contour_bbox(&curved_bowl).unwrap();
    let stretched = kashida_bezier::geometry::stretch_contours_curved_ex(
        &[curved_bowl],
        0,
        &[bb],
        500.0,
        600.0,
        120.0,
        65.0,
        2048.0,
        false,
    );
    let contour = &stretched[0];
    let cubic_count = contour
        .iter()
        .filter(|s| matches!(s, Segment::Cubic(..)))
        .count();
    assert_eq!(cubic_count, 2, "expected 1 unified cubic top + 1 unified cubic bottom");
    for i in 0..contour.len() {
        let a = contour[i].end();
        let b = contour[(i + 1) % contour.len()].start();
        assert!(a.dist_sq(b) < 1e-4, "contour gap at segment {i}");
    }

    // Case 4: build_kashida_curve emits 4 pure cubic segments (zero Catmull-Rom knots).
    let seen = rect_contour(-30.0, 0.0, 560.0, 120.0);
    let curve = build_kashida_curve(&[seen], JoiningForm::Initial, 500.0, 1000.0)
        .expect("seen curve");
    assert_eq!(curve.contours[0].len(), 4, "expected unified 4-cubic qalam ribbon");
    assert!(curve.contours[0].iter().all(|s| matches!(s, Segment::Cubic(..))));

    // Case 5: CFF/CFF2-style pure cubic contour with a degenerate zero-length stub.
    let cff_contour = vec![
        Segment::Cubic(
            Point::new(0.0, 130.0),
            Point::new(180.0, 35.0),
            Point::new(340.0, 30.0),
            Point::new(500.0, 30.0),
        ),
        // Degenerate stub sometimes emitted by CFF/CFF2 outlines
        Segment::Line(Point::new(500.0, 30.0), Point::new(500.0, 30.0)),
        Segment::Cubic(
            Point::new(500.0, 30.0),
            Point::new(660.0, 30.0),
            Point::new(820.0, 35.0),
            Point::new(1000.0, 130.0),
        ),
        Segment::Line(Point::new(1000.0, 130.0), Point::new(1000.0, 200.0)),
        Segment::Cubic(
            Point::new(1000.0, 200.0),
            Point::new(820.0, 105.0),
            Point::new(660.0, 100.0),
            Point::new(500.0, 100.0),
        ),
        Segment::Cubic(
            Point::new(500.0, 100.0),
            Point::new(340.0, 100.0),
            Point::new(180.0, 105.0),
            Point::new(0.0, 200.0),
        ),
        Segment::Line(Point::new(0.0, 200.0), Point::new(0.0, 130.0)),
    ];
    let cff_bb = contour_bbox(&cff_contour).unwrap();
    let cff_out = kashida_bezier::geometry::stretch_contours_curved_ex(
        &[cff_contour],
        0,
        &[cff_bb],
        500.0,
        550.0,
        120.0,
        65.0,
        2048.0,
        false,
    );
    let cc = &cff_out[0];
    for (i, seg) in cc.iter().enumerate() {
        for p in [seg.start(), seg.end()] {
            assert!(p.x.is_finite() && p.y.is_finite(), "non-finite coord in CFF contour seg {i}");
        }
        let next = cc[(i + 1) % cc.len()].start();
        assert!(seg.end().dist_sq(next) < 1e-4, "CFF contour gap at seg {i}");
    }
}

#[test]
fn zero_inflection_and_controlled_swell_across_angles_and_seen() {
    use kashida_bezier::geometry::{
        bridge_single_cubic_crescent, cubic_has_inflection, segment_has_curvature_flip,
        stretch_contours_curved_ex,
    };

    // Sanity check: classic S-wave cubic MUST be flagged as having an inflection.
    assert!(cubic_has_inflection(
        Point::new(0.0, 0.0),
        Point::new(300.0, 90.0),
        Point::new(600.0, -90.0),
        Point::new(900.0, 0.0),
    ));
    // Symmetric single-convex crescent MUST have zero inflections.
    assert!(!cubic_has_inflection(
        Point::new(0.0, 0.0),
        Point::new(300.0, -50.0),
        Point::new(600.0, -50.0),
        Point::new(900.0, 0.0),
    ));

    // Stress-test bridge_single_cubic_crescent across slopes, peak offsets, and hostile native shoulders
    // (steep inward, flat, reverse outward, mismatched steep-vs-reverse).
    let tangents = [
        (Point::new(1.0, -0.78), Point::new(1.0, 0.78)),
        (Point::new(1.0, -0.78), Point::new(1.0, -0.35)),
        (Point::new(1.0, 0.35), Point::new(1.0, -0.78)),
        (Point::new(1.0, 0.0), Point::new(1.0, 0.0)),
        (Point::new(1.0, -0.55), Point::new(1.0, 0.04)),
        (Point::new(1.0, 0.25), Point::new(1.0, -0.25)),
        (Point::new(1.0, -0.18), Point::new(1.0, 0.42)),
    ];
    let endpoints = [
        (Point::new(0.0, 100.0), Point::new(900.0, 100.0)),   // horizontal LTR
        (Point::new(900.0, 100.0), Point::new(0.0, 100.0)),   // horizontal RTL
        (Point::new(0.0, 280.0), Point::new(900.0, 90.0)),    // descending diagonal
        (Point::new(0.0, 90.0), Point::new(900.0, 280.0)),    // ascending diagonal
        (Point::new(900.0, 280.0), Point::new(0.0, 90.0)),    // RTL ascending
    ];
    for &(p0, p3) in &endpoints {
        let dx = p3.x - p0.x;
        let dy = p3.y - p0.y;
        let len = (dx * dx + dy * dy).sqrt();
        let (tx, ty) = (dx / len, dy / len);
        let sign_x = if dx >= 0.0 { 1.0 } else { -1.0 };
        for &peak_t in &[0.32, 0.44, 0.50, 0.56, 0.68] {
            for &dip in &[12.0, 28.0, 48.0, 72.0] {
                for &(din, dout) in &tangents {
                    let din_o = Point::new(din.x * sign_x, din.y);
                    let dout_o = Point::new(dout.x * sign_x, dout.y);
                    let seg = bridge_single_cubic_crescent(p0, p3, dip, peak_t, din_o, dout_o, 2048.0);
                    assert!(
                        !segment_has_curvature_flip(&seg, 64),
                        "curvature flip for ({p0:?}->{p3:?}) dip={dip} peak={peak_t} din={din_o:?} dout={dout_o:?}"
                    );
                    let mut prev_s = -1e9;
                    for k in 0..=32 {
                        let p = seg.eval(k as f64 / 32.0);
                        let s = (p.x - p0.x) * tx + (p.y - p0.y) * ty;
                        assert!(s > prev_s, "non-monotone chord progress at {k}");
                        prev_s = s;
                    }
                }
            }
        }
    }

    // Verify stretch_contours_curved_ex emits zero-inflection bridges with controlled swell (<= 24%).
    let bowl = vec![
        Segment::Quad(Point::new(0.0, 140.0), Point::new(180.0, 40.0), Point::new(400.0, 30.0)),
        Segment::Line(Point::new(400.0, 30.0), Point::new(600.0, 30.0)),
        Segment::Quad(Point::new(600.0, 30.0), Point::new(820.0, 40.0), Point::new(1000.0, 140.0)),
        Segment::Line(Point::new(1000.0, 140.0), Point::new(1000.0, 210.0)),
        Segment::Quad(Point::new(1000.0, 210.0), Point::new(820.0, 110.0), Point::new(600.0, 100.0)),
        Segment::Line(Point::new(600.0, 100.0), Point::new(400.0, 100.0)),
        Segment::Quad(Point::new(400.0, 100.0), Point::new(180.0, 110.0), Point::new(0.0, 210.0)),
        Segment::Line(Point::new(0.0, 210.0), Point::new(0.0, 140.0)),
    ];
    let bb = contour_bbox(&bowl).unwrap();
    let stretched = stretch_contours_curved_ex(&[bowl], 0, &[bb], 500.0, 700.0, 120.0, 65.0, 2048.0, false);
    let cubics: Vec<Segment> = stretched[0]
        .iter()
        .copied()
        .filter(|s| matches!(s, Segment::Cubic(..)))
        .collect();
    assert_eq!(cubics.len(), 2);
    for (idx, seg) in cubics.iter().enumerate() {
        assert!(!segment_has_curvature_flip(seg, 64), "bowl cubic {idx} flipped curvature sign");
    }
    let c0 = cubics[0];
    let c1 = cubics[1];
    let end_h = (c1.eval(0.0).y - c0.eval(1.0).y).abs().max(1.0);
    let mut max_h = end_h;
    for k in 0..=32 {
        let t = k as f64 / 32.0;
        let x = c0.eval(t).x;
        let top_y = c1.solve_x(x).into_iter().next().map(|u| c1.eval(u).y);
        if let Some(ty) = top_y {
            max_h = max_h.max((ty - c0.eval(t).y).abs());
        }
    }
    assert!(
        max_h <= end_h * 1.24,
        "ballooning belly detected: max_h={max_h:.2} end_h={end_h:.2} ratio={:.3}",
        max_h / end_h
    );

    // Verify build_kashida_curve emits 4 pure cubics with zero-inflection top & bottom arcs
    // and crisp slanted qalam nib entry cap on Initial form.
    for (shape, form) in [
        (rect_contour(-30.0, 0.0, 560.0, 120.0), JoiningForm::Initial),
        (rect_contour(-30.0, 0.0, 560.0, 120.0), JoiningForm::Medial),
        (rect_contour(-30.0, 0.0, 400.0, 34.0), JoiningForm::Initial),
        (
            vec![
                Segment::Line(Point::new(0.0, 0.0), Point::new(400.0, 180.0)),
                Segment::Line(Point::new(400.0, 180.0), Point::new(400.0, 240.0)),
                Segment::Line(Point::new(400.0, 240.0), Point::new(0.0, 80.0)),
                Segment::Line(Point::new(0.0, 80.0), Point::new(0.0, 0.0)),
            ],
            JoiningForm::Initial,
        ),
    ] {
        let curve = build_kashida_curve(&[shape], form, 550.0, 1000.0).expect("seen curve");
        let segs = &curve.contours[0];
        assert_eq!(segs.len(), 4);
        assert!(!segment_has_curvature_flip(&segs[0], 64), "seen top_seg flipped curvature ({form:?})");
        assert!(!segment_has_curvature_flip(&segs[2], 64), "seen bot_seg flipped curvature ({form:?})");
        if form == JoiningForm::Initial {
            let right_cap = segs[1];
            assert!(
                right_cap.start().x > right_cap.end().x,
                "Initial seen right cap should have slanted qalam nib bevel"
            );
        }
    }
}



