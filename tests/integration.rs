use kashida_bezier::geometry::{
    contour_bbox, stretch_contours, Point, Segment,
};
use kashida_bezier::kashida::{char_at_cluster, find_best_cut, KashidaConfig};

fn rect_contour(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Segment> {
    vec![
        Segment::Line(Point::new(x0, y0), Point::new(x1, y0)),
        Segment::Line(Point::new(x1, y0), Point::new(x1, y1)),
        Segment::Line(Point::new(x1, y1), Point::new(x0, y1)),
        Segment::Line(Point::new(x0, y1), Point::new(x0, y0)),
    ]
}

#[test]
fn quadratic_solve_and_de_casteljau_split_preserve_point() {
    let seg = Segment::Quad(
        Point::new(0.0, 0.0),
        Point::new(50.0, 100.0),
        Point::new(100.0, 0.0),
    );
    let roots = seg.solve_x(50.0);
    assert_eq!(roots.len(), 1);
    assert!((roots[0] - 0.5).abs() < 1e-4);

    let (left, right) = seg.split_at(roots[0]);
    assert!((left.end().x - 50.0).abs() < 1e-4);
    assert!((right.start().x - 50.0).abs() < 1e-4);
    assert!((left.end().y - right.start().y).abs() < 1e-6);
}

#[test]
fn flat_bowl_cut_detection_and_stretch_preserve_bounds() {
    // Simulated flat bowl stroke of width 800, thickness 100
    let bowl = rect_contour(50.0, 0.0, 850.0, 100.0);
    let contours = vec![bowl];
    let config = KashidaConfig::default();

    let cut = find_best_cut(&contours, 1000.0, &config).expect("should find safe cut");
    assert!(cut.cut_x > 50.0 && cut.cut_x < 850.0);

    let stretched = stretch_contours(
        &contours,
        cut.main_idx,
        &cut.bbs,
        cut.cut_x,
        300.0,
        cut.bowl_left,
    );
    let bb = contour_bbox(&stretched[0]).unwrap();
    assert!((bb.min_x - 50.0).abs() < 1e-4);
    assert!((bb.max_x - 1150.0).abs() < 1e-4);
    assert!((bb.min_y - 0.0).abs() < 1e-4);
    assert!((bb.max_y - 100.0).abs() < 1e-4);
}

#[test]
fn floating_nuqta_centers_over_stretched_bowl() {
    let bowl = rect_contour(0.0, 0.0, 800.0, 100.0);
    let nuqta_over_bowl = rect_contour(200.0, 200.0, 260.0, 260.0);
    let nuqta_over_loop = rect_contour(650.0, 200.0, 710.0, 260.0);
    let contours = vec![bowl, nuqta_over_bowl, nuqta_over_loop];
    let bbs: Vec<_> = contours.iter().map(|c| contour_bbox(c).unwrap()).collect();

    let stretched = stretch_contours(&contours, 0, &bbs, 400.0, 200.0, 80.0);

    // Dot over stretched bowl shifts by +stretch_dx / 2 = +100
    let bowl_dot_bb = contour_bbox(&stretched[1]).unwrap();
    assert!((bowl_dot_bb.min_x - 300.0).abs() < 1e-4);

    // Dot anchored over right loop shifts by +stretch_dx = +200
    let loop_dot_bb = contour_bbox(&stretched[2]).unwrap();
    assert!((loop_dot_bb.min_x - 850.0).abs() < 1e-4);
}

#[test]
fn inner_eye_counter_stays_intact() {
    let outer = rect_contour(0.0, 0.0, 1000.0, 120.0);
    // Inner eye inside the right side of the outer bbox
    let inner_eye = rect_contour(750.0, 30.0, 900.0, 90.0);
    let contours = vec![outer, inner_eye];
    let config = KashidaConfig::default();

    let cut = find_best_cut(&contours, 1000.0, &config).expect("should avoid inner eye");
    assert!(cut.cut_x < 750.0, "cut_x {} sliced into inner eye", cut.cut_x);

    let stretched = stretch_contours(
        &contours,
        cut.main_idx,
        &cut.bbs,
        cut.cut_x,
        250.0,
        cut.bowl_left,
    );
    let eye_bb = contour_bbox(&stretched[1]).unwrap();
    assert!((eye_bb.width() - 150.0).abs() < 1e-4);
    assert!((eye_bb.min_x - 1000.0).abs() < 1e-4);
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
