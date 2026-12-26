//! Pure-geometry 2D Bezier primitives, root finding, de Casteljau subdivision,
//! curved tapered span bridges, and exact vertical-cut horizontal stretching.

use ttf_parser::OutlineBuilder;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    #[inline]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }

    #[inline]
    pub fn shift_x(self, dx: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y,
        }
    }

    #[inline]
    pub fn dist_sq(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Line(Point, Point),
    Quad(Point, Point, Point),
    Cubic(Point, Point, Point, Point),
}

impl Segment {
    #[inline]
    pub fn start(&self) -> Point {
        match *self {
            Segment::Line(p0, _)
            | Segment::Quad(p0, _, _)
            | Segment::Cubic(p0, _, _, _) => p0,
        }
    }

    #[inline]
    pub fn end(&self) -> Point {
        match *self {
            Segment::Line(_, p1)
            | Segment::Quad(_, _, p1)
            | Segment::Cubic(_, _, _, p1) => p1,
        }
    }

    #[inline]
    pub fn shift_x(&self, dx: f64) -> Self {
        match *self {
            Segment::Line(p0, p1) => Segment::Line(p0.shift_x(dx), p1.shift_x(dx)),
            Segment::Quad(p0, p1, p2) => {
                Segment::Quad(p0.shift_x(dx), p1.shift_x(dx), p2.shift_x(dx))
            }
            Segment::Cubic(p0, p1, p2, p3) => Segment::Cubic(
                p0.shift_x(dx),
                p1.shift_x(dx),
                p2.shift_x(dx),
                p3.shift_x(dx),
            ),
        }
    }

    #[inline]
    pub fn eval(&self, t: f64) -> Point {
        let mt = 1.0 - t;
        match *self {
            Segment::Line(p0, p1) => p0.lerp(p1, t),
            Segment::Quad(p0, p1, p2) => Point::new(
                mt * mt * p0.x + 2.0 * mt * t * p1.x + t * t * p2.x,
                mt * mt * p0.y + 2.0 * mt * t * p1.y + t * t * p2.y,
            ),
            Segment::Cubic(p0, p1, p2, p3) => {
                let mt2 = mt * mt;
                let t2 = t * t;
                Point::new(
                    mt2 * mt * p0.x
                        + 3.0 * mt2 * t * p1.x
                        + 3.0 * mt * t2 * p2.x
                        + t2 * t * p3.x,
                    mt2 * mt * p0.y
                        + 3.0 * mt2 * t * p1.y
                        + 3.0 * mt * t2 * p2.y
                        + t2 * t * p3.y,
                )
            }
        }
    }

    #[inline]
    pub fn deriv(&self, t: f64) -> Point {
        let mt = 1.0 - t;
        match *self {
            Segment::Line(p0, p1) => Point::new(p1.x - p0.x, p1.y - p0.y),
            Segment::Quad(p0, p1, p2) => Point::new(
                2.0 * mt * (p1.x - p0.x) + 2.0 * t * (p2.x - p1.x),
                2.0 * mt * (p1.y - p0.y) + 2.0 * t * (p2.y - p1.y),
            ),
            Segment::Cubic(p0, p1, p2, p3) => Point::new(
                3.0 * mt * mt * (p1.x - p0.x)
                    + 6.0 * mt * t * (p2.x - p1.x)
                    + 3.0 * t * t * (p3.x - p2.x),
                3.0 * mt * mt * (p1.y - p0.y)
                    + 6.0 * mt * t * (p2.y - p1.y)
                    + 3.0 * t * t * (p3.y - p2.y),
            ),
        }
    }

    #[inline]
    pub fn x_bounds(&self) -> (f64, f64) {
        match *self {
            Segment::Line(a, b) => (a.x.min(b.x), a.x.max(b.x)),
            Segment::Quad(a, b, c) => (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x)),
            Segment::Cubic(a, b, c, d) => (
                a.x.min(b.x).min(c.x).min(d.x),
                a.x.max(b.x).max(c.x).max(d.x),
            ),
        }
    }

    /// Solve `seg.eval(t).x == target_x` for all interior roots `t` in `(eps, 1 - eps)`.
    pub fn solve_x(&self, target_x: f64) -> Vec<f64> {
        let (min_x, max_x) = self.x_bounds();
        if target_x < min_x - 1e-6 || target_x > max_x + 1e-6 {
            return Vec::new();
        }
        const EPS: f64 = 1e-5;
        match *self {
            Segment::Line(p0, p1) => {
                let dx = p1.x - p0.x;
                if dx.abs() < 1e-9 {
                    return Vec::new();
                }
                let t = (target_x - p0.x) / dx;
                if t > EPS && t < 1.0 - EPS {
                    vec![t]
                } else {
                    Vec::new()
                }
            }
            Segment::Quad(p0, p1, p2) => {
                let a = p0.x - 2.0 * p1.x + p2.x;
                let b = 2.0 * (p1.x - p0.x);
                let c = p0.x - target_x;
                let mut roots = Vec::with_capacity(2);
                if a.abs() < 1e-9 {
                    if b.abs() > 1e-9 {
                        let t = -c / b;
                        if t > EPS && t < 1.0 - EPS {
                            roots.push(t);
                        }
                    }
                } else {
                    let disc = b * b - 4.0 * a * c;
                    if disc >= 0.0 {
                        let sqrt_d = disc.sqrt();
                        for t in [(-b - sqrt_d) / (2.0 * a), (-b + sqrt_d) / (2.0 * a)] {
                            if t > EPS
                                && t < 1.0 - EPS
                                && roots.iter().all(|&r: &f64| (r - t).abs() > 1e-4)
                            {
                                roots.push(t);
                            }
                        }
                    }
                }
                roots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                roots
            }
            Segment::Cubic(..) => {
                const STEPS: usize = 32;
                let mut roots = Vec::with_capacity(3);
                let mut f0 = self.eval(0.0).x - target_x;
                for i in 1..=STEPS {
                    let t0 = (i - 1) as f64 / STEPS as f64;
                    let t1 = i as f64 / STEPS as f64;
                    let f1 = self.eval(t1).x - target_x;
                    if (f0 <= 0.0 && f1 >= 0.0) || (f1 <= 0.0 && f0 >= 0.0) {
                        if (f1 - f0).abs() < 1e-12 {
                            f0 = f1;
                            continue;
                        }
                        let (mut a, mut b, mut fa) = (t0, t1, f0);
                        for _ in 0..28 {
                            let m = 0.5 * (a + b);
                            let fm = self.eval(m).x - target_x;
                            if (fa <= 0.0 && fm >= 0.0) || (fm <= 0.0 && fa >= 0.0) {
                                b = m;
                            } else {
                                a = m;
                                fa = fm;
                            }
                        }
                        let r = 0.5 * (a + b);
                        if r > EPS
                            && r < 1.0 - EPS
                            && roots.iter().all(|&pr: &f64| (pr - r).abs() > 1e-4)
                        {
                            roots.push(r);
                        }
                    }
                    f0 = f1;
                }
                roots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                roots
            }
        }
    }

    /// Subdivide the segment into two exact pieces at parameter `t` via de Casteljau.
    pub fn split_at(&self, t: f64) -> (Self, Self) {
        match *self {
            Segment::Line(p0, p1) => {
                let m = p0.lerp(p1, t);
                (Segment::Line(p0, m), Segment::Line(m, p1))
            }
            Segment::Quad(p0, p1, p2) => {
                let p01 = p0.lerp(p1, t);
                let p12 = p1.lerp(p2, t);
                let p012 = p01.lerp(p12, t);
                (
                    Segment::Quad(p0, p01, p012),
                    Segment::Quad(p012, p12, p2),
                )
            }
            Segment::Cubic(p0, p1, p2, p3) => {
                let p01 = p0.lerp(p1, t);
                let p12 = p1.lerp(p2, t);
                let p23 = p2.lerp(p3, t);
                let p012 = p01.lerp(p12, t);
                let p123 = p12.lerp(p23, t);
                let p0123 = p012.lerp(p123, t);
                (
                    Segment::Cubic(p0, p01, p012, p0123),
                    Segment::Cubic(p0123, p123, p23, p3),
                )
            }
        }
    }

    /// Subdivide at a sorted slice of interior parameters `ts`.
    pub fn split_multi(&self, ts: &[f64]) -> Vec<Self> {
        if ts.is_empty() {
            return vec![*self];
        }
        let mut out = Vec::with_capacity(ts.len() + 1);
        let mut rem = *self;
        let mut prev = 0.0;
        for &t in ts {
            let denom = 1.0 - prev;
            if denom <= 1e-9 {
                break;
            }
            let local = (t - prev) / denom;
            if local > 1e-6 && local < 1.0 - 1e-6 {
                let (left, right) = rem.split_at(local);
                out.push(left);
                rem = right;
                prev = t;
            }
        }
        out.push(rem);
        out
    }
}

pub type Contour = Vec<Segment>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BBox {
    #[inline]
    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    #[inline]
    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    #[inline]
    pub fn area(&self) -> f64 {
        self.width() * self.height()
    }

    #[inline]
    pub fn center_x(&self) -> f64 {
        0.5 * (self.min_x + self.max_x)
    }

    #[inline]
    pub fn contains(&self, inner: &BBox, tol: f64) -> bool {
        inner.min_x >= self.min_x - tol
            && inner.max_x <= self.max_x + tol
            && inner.min_y >= self.min_y - tol
            && inner.max_y <= self.max_y + tol
    }
}

pub fn contour_bbox(contour: &[Segment]) -> Option<BBox> {
    let first = contour.first()?.start();
    let mut bb = BBox {
        min_x: first.x,
        min_y: first.y,
        max_x: first.x,
        max_y: first.y,
    };
    let mut include = |p: Point| {
        bb.min_x = bb.min_x.min(p.x);
        bb.min_y = bb.min_y.min(p.y);
        bb.max_x = bb.max_x.max(p.x);
        bb.max_y = bb.max_y.max(p.y);
    };
    for seg in contour {
        match *seg {
            Segment::Line(a, b) => {
                include(a);
                include(b);
            }
            Segment::Quad(a, b, c) => {
                include(a);
                include(b);
                include(c);
            }
            Segment::Cubic(a, b, c, d) => {
                include(a);
                include(b);
                include(c);
                include(d);
            }
        }
    }
    Some(bb)
}

/// Collects closed contours directly from `ttf_parser::Face::outline_glyph`.
#[derive(Default)]
pub struct OutlineCollector {
    pub contours: Vec<Contour>,
    current: Contour,
    cur_pt: Option<Point>,
    start_pt: Option<Point>,
}

impl OutlineCollector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn into_contours(mut self) -> Vec<Contour> {
        if !self.current.is_empty() {
            self.contours.push(self.current);
        }
        self.contours
    }
}

impl OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        if !self.current.is_empty() {
            let done = std::mem::take(&mut self.current);
            self.contours.push(done);
        }
        let p = Point::new(x as f64, y as f64);
        self.cur_pt = Some(p);
        self.start_pt = Some(p);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = Point::new(x as f64, y as f64);
        if let Some(cur) = self.cur_pt {
            if cur.dist_sq(p) > 1e-10 {
                self.current.push(Segment::Line(cur, p));
            }
        }
        self.cur_pt = Some(p);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let p1 = Point::new(x1 as f64, y1 as f64);
        let p2 = Point::new(x as f64, y as f64);
        if let Some(cur) = self.cur_pt {
            self.current.push(Segment::Quad(cur, p1, p2));
        }
        self.cur_pt = Some(p2);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p1 = Point::new(x1 as f64, y1 as f64);
        let p2 = Point::new(x2 as f64, y2 as f64);
        let p3 = Point::new(x as f64, y as f64);
        if let Some(cur) = self.cur_pt {
            self.current.push(Segment::Cubic(cur, p1, p2, p3));
        }
        self.cur_pt = Some(p3);
    }

    fn close(&mut self) {
        if let (Some(cur), Some(start)) = (self.cur_pt, self.start_pt) {
            if cur.dist_sq(start) > 1e-8 {
                self.current.push(Segment::Line(cur, start));
            }
        }
        if !self.current.is_empty() {
            let done = std::mem::take(&mut self.current);
            self.contours.push(done);
        }
        self.cur_pt = None;
        self.start_pt = None;
    }
}

/// Build a shallow, calligraphic cubic Bezier dip/arc replacing a flat straight
/// horizontal bridge across a stretched bowl.
///
/// The bottom edge dips slightly more than the top edge to introduce a subtle,
/// authentic Nastaliq qalam thickness swell in the belly of the bowl.
/// Build a C1/G1 tangent-blended shallow cubic Bezier bridge across a stretched
/// bowl (`v0.5.3`), matching local entry/exit slopes for smooth, level Jameel Noori
/// Nastaleeq Kasheeda curvature without angular corners.
#[inline]
pub fn bridge_curved_span_tangent(
    p_start: Point,
    p_end: Point,
    start_deriv: Point,
    end_deriv: Point,
    units_per_em: f64,
    is_top_edge: bool,
) -> Segment {
    let dx = p_end.x - p_start.x;
    let dy = p_end.y - p_start.y;
    if dx.abs() < 1e-6 {
        return Segment::Line(p_start, p_end);
    }

    // Authentic Nastaliq downside bowl curve (`v1.1.1`, Rehnuma-e-Khushnawisi p. 3):
    // - Bottom edge bows deeply downward using the real 1.5/11 qat ratio (0.136 * span),
    //   producing an unmistakable calligraphic boat-belly (kashti) instead of a flat bar.
    // - Top edge dips only gently so the qalam swells thin -> thick -> thin toward the exit.
    // - Clamped G1 tangent blend eliminates S-wave wobble and entry/exit kinks.
    let _ = dy;
    let sag = (dx.abs() * 0.136).min(units_per_em * 0.115);
    let is_ltr_span = dx >= 0.0;
    // In font Y-up coords, left (exit) end is smaller x; right (entry) end is larger x.
    let (left_weight, right_weight) = if is_top_edge {
        // Top edge: subtle concave guide arc (keeps upper lip smooth and open).
        (0.28, 0.22)
    } else {
        // Bottom edge: deep downside belly peaking smoothly on the lower-left exit side.
        (1.52, 0.94)
    };
    let (w1, w2) = if is_ltr_span {
        (left_weight, right_weight)
    } else {
        (right_weight, left_weight)
    };

    let h = dx / 3.0;
    let max_tilt = (sag * 0.28).min(units_per_em * 0.014);
    let s_slope = if start_deriv.x.abs() > 1e-4 {
        (start_deriv.y / start_deriv.x).clamp(-0.30, 0.30)
    } else {
        0.0
    };
    let e_slope = if end_deriv.x.abs() > 1e-4 {
        (end_deriv.y / end_deriv.x).clamp(-0.30, 0.30)
    } else {
        0.0
    };
    let s_tilt = (s_slope * h.abs() * 0.18).clamp(-max_tilt, max_tilt);
    let e_tilt = (e_slope * h.abs() * 0.18).clamp(-max_tilt, max_tilt);

    let c1 = Point::new(p_start.x + h, p_start.y - sag * w1 + s_tilt);
    let c2 = Point::new(p_end.x - h, p_end.y - sag * w2 - e_tilt);
    Segment::Cubic(p_start, c1, c2, p_end)
}

#[inline]
pub fn bridge_curved_span(
    p_start: Point,
    p_end: Point,
    units_per_em: f64,
    is_top_edge: bool,
) -> Segment {
    bridge_curved_span_tangent(
        p_start,
        p_end,
        Point::new(1.0, 0.0),
        Point::new(1.0, 0.0),
        units_per_em,
        is_top_edge,
    )
}

/// Stretch glyph contours horizontally across vertical cut `cut_x` by `+stretch_dx`,
/// inserting shallow curved, tapered cubic Bezier bridges (`bridge_curved_span`)
/// instead of rigid straight horizontal lines.
/// Stretch glyph contours across `cut_x` by `+stretch_dx` with optional
/// `is_ligature` mode:
/// - Single-char glyphs (`false`): bowl dots re-center over the stretched bowl midpoint.
/// - Multi-char ligatures (`true`, e.g. Jameel Noori Nastaleeq): dots strictly left of
///   the cut stay anchored (`+0`), dots strictly right move with the right half (`+stretch_dx`),
///   and only dots sitting over the stretched span itself shift by `+0.5 * stretch_dx`.
pub fn stretch_contours_curved_ex(
    contours: &[Contour],
    main_idx: usize,
    bbs: &[BBox],
    cut_x: f64,
    stretch_dx: f64,
    _bowl_left: f64,
    y_mid: f64,
    units_per_em: f64,
    is_ligature: bool,
) -> Vec<Contour> {
    let main_bb = bbs[main_idx];
    // Inner counters (eyes of ف، ق، ص، ض) so loop dots stay anchored over the loop head.
    let eye_bbs: Vec<BBox> = bbs
        .iter()
        .enumerate()
        .filter(|&(k, bb)| k != main_idx && main_bb.contains(bb, 1.0))
        .map(|(_, &bb)| bb)
        .collect();
    let eye_tol = units_per_em * 0.08;

    let mut out = Vec::with_capacity(contours.len());

    for (i, contour) in contours.iter().enumerate() {
        let bb = bbs[i];

        // Floating nuqta / dot contour detached from the main stroke:
        // loop-head dots follow the right eye (+stretch_dx); bowl dots truly re-center
        // over the stretched bowl midpoint (clamped to [0, stretch_dx] so they never overshoot).
        if i != main_idx && !main_bb.contains(&bb, 1.0) {
            let cx = bb.center_x();
            let over_eye = eye_bbs
                .iter()
                .any(|e| cx >= e.min_x - eye_tol && cx <= e.max_x + eye_tol);
            let shift = if over_eye {
                stretch_dx
            } else if is_ligature {
                let cut_band = units_per_em * 0.12;
                if cx > cut_x + cut_band {
                    stretch_dx
                } else if cx < cut_x - cut_band {
                    0.0
                } else {
                    stretch_dx * 0.5
                }
            } else if cx >= main_bb.min_x - eye_tol && cx <= main_bb.max_x + eye_tol {
                let target_cx = 0.5 * (main_bb.min_x + main_bb.max_x + stretch_dx);
                let lo = stretch_dx.min(0.0);
                let hi = stretch_dx.max(0.0);
                (target_cx - cx).clamp(lo, hi)
            } else {
                stretch_dx * 0.5
            };
            out.push(contour.iter().map(|s| s.shift_x(shift)).collect());
            continue;
        }

        if bb.max_x <= cut_x + 1e-4 {
            out.push(contour.clone());
            continue;
        }

        if bb.min_x >= cut_x - 1e-4 {
            out.push(contour.iter().map(|s| s.shift_x(stretch_dx)).collect());
            continue;
        }

        let mut pieces: Vec<(bool, Segment)> = Vec::with_capacity(contour.len() + 4);
        for seg in contour {
            let roots = seg.solve_x(cut_x);
            for piece in seg.split_multi(&roots) {
                let mid = piece.eval(0.5);
                let is_right = mid.x >= cut_x;
                let transformed = if is_right {
                    piece.shift_x(stretch_dx)
                } else {
                    piece
                };
                pieces.push((is_right, transformed));
            }
        }

        let n = pieces.len();
        // Collect bridge endpoint pairs first so we know exact local stroke thickness
        // and guarantee ZERO bloated blobs regardless of font weight or stretch length.
        let mut bridge_pairs: Vec<(usize, Point, Point, f64)> = Vec::new();
        for j in 0..n {
            let (is_r, seg) = pieces[j];
            let (next_r, next_seg) = pieces[(j + 1) % n];
            if is_r != next_r {
                let p0 = seg.end();
                let p3 = next_seg.start();
                let bridge_y = 0.5 * (p0.y + p3.y);
                bridge_pairs.push((j, p0, p3, bridge_y));
            }
        }
        let stroke_h = if bridge_pairs.len() >= 2 {
            let min_by = bridge_pairs.iter().map(|b| b.3).fold(f64::INFINITY, f64::min);
            let max_by = bridge_pairs.iter().map(|b| b.3).fold(f64::NEG_INFINITY, f64::max);
            (max_by - min_by).clamp(units_per_em * 0.015, units_per_em * 0.14)
        } else {
            units_per_em * 0.045
        };

        let span_abs = stretch_dx.abs();
        // Authentic Jameel Noori Kasheeda / Rehnuma-e-Khushnawisi gentle bow:
        // - Top edge follows a graceful shallow arc (~4.2% of span, capped gently).
        // - Bottom edge swells smoothly by at most ~20% of the font's own stroke thickness
        //   (ZERO black sausage blobs on thin or long Kashida strokes!).
        let base_bow = (span_abs * 0.042).min(units_per_em * 0.052);
        let max_swell = (stroke_h * 0.20)
            .min(units_per_em * 0.016)
            .min(span_abs * 0.018);
        let top_dip = base_bow;
        let bot_dip = base_bow + max_swell;

        let mut rebuilt = Vec::with_capacity(n + bridge_pairs.len() * 2);
        for j in 0..n {
            rebuilt.push(pieces[j].1);
            if let Some(&(_, p0, p3, bridge_y)) = bridge_pairs.iter().find(|b| b.0 == j) {
                let is_top_edge = bridge_y >= y_mid;
                let dip = if is_top_edge { top_dip } else { bot_dip };
                // Peak slightly left-of-center (RTL exit direction in Nastaliq).
                let peak_t = if p3.x >= p0.x { 0.42 } else { 0.58 };
                let (b1, b2) = bridge_double_cubic_asymmetric(p0, p3, dip, peak_t);
                rebuilt.push(b1);
                rebuilt.push(b2);
            }
        }
        out.push(rebuilt);
    }

    // Floating dot contours follow the gentle top arc of the bridge.
    let top_amp = (stretch_dx.abs() * 0.042).min(units_per_em * 0.052);
    if let Some(mb) = contour_bbox(&out[main_idx]) {
        for (i, contour) in out.iter_mut().enumerate() {
            if i == main_idx {
                continue;
            }
            let Some(bb) = contour_bbox(contour) else {
                continue;
            };
            if mb.contains(&bb, 1.0) {
                continue;
            }
            let cx = bb.center_x();
            let span = stretch_dx.abs().max(1e-3);
            let s = ((cx - cut_x) / span).clamp(0.0, 1.0);
            let env = (std::f64::consts::PI * s).sin().max(0.0).powf(1.6);
            let drop = top_amp * env;
            if drop <= 0.5 {
                continue;
            }
            for seg in contour.iter_mut() {
                *seg = match *seg {
                    Segment::Line(a, b) => Segment::Line(
                        Point::new(a.x, a.y - drop),
                        Point::new(b.x, b.y - drop),
                    ),
                    Segment::Quad(a, b, c) => Segment::Quad(
                        Point::new(a.x, a.y - drop),
                        Point::new(b.x, b.y - drop),
                        Point::new(c.x, c.y - drop),
                    ),
                    Segment::Cubic(a, b, c, d) => Segment::Cubic(
                        Point::new(a.x, a.y - drop),
                        Point::new(b.x, b.y - drop),
                        Point::new(c.x, c.y - drop),
                        Point::new(d.x, d.y - drop),
                    ),
                };
            }
        }
    }
    out
}

/// Two-cubic crescent bridge `P0 -> M -> P3` with asymmetric peak position `peak_t`
/// in `(0.25, 0.75)`. Chord-aligned tangents at both ends (zero kink with adjacent
/// strokes) and C1 continuity at the belly midpoint (no seam).
#[inline]
pub fn bridge_double_cubic_asymmetric(
    p0: Point,
    p3: Point,
    dip: f64,
    peak_t: f64,
) -> (Segment, Segment) {
    let cx = p3.x - p0.x;
    let cy = p3.y - p0.y;
    let len = (cx * cx + cy * cy).sqrt().max(1e-6);
    let tx = cx / len;
    let ty = cy / len;
    let mut nx = -ty;
    let mut ny = tx;
    if ny > 0.0 {
        nx = -nx;
        ny = -ny;
    } // normal points downward (y-up font space)
    let pt = peak_t.clamp(0.25, 0.75);
    let mid = Point::new(p0.x + cx * pt + nx * dip, p0.y + cy * pt + ny * dip);
    let w1 = (len * pt) * 0.42;
    let w2 = (len * (1.0 - pt)) * 0.42;
    let c1 = Point::new(p0.x + tx * w1, p0.y + ty * w1);
    let c2 = Point::new(mid.x - tx * w1, mid.y - ty * w1);
    let c3 = Point::new(mid.x + tx * w2, mid.y + ty * w2);
    let c4 = Point::new(p3.x - tx * w2, p3.y - ty * w2);
    (Segment::Cubic(p0, c1, c2, mid), Segment::Cubic(mid, c3, c4, p3))
}

/// Path C: symmetric two-cubic crescent bridge `P0 -> M -> P3`.
#[inline]
pub fn bridge_double_cubic(p0: Point, p3: Point, dip: f64) -> (Segment, Segment) {
    bridge_double_cubic_asymmetric(p0, p3, dip, 0.5)
}

pub fn bow_contour_smooth(
    contours: &mut [Contour],
    main_idx: usize,
    stretch_dx: f64,
    units_per_em: f64,
    cut_x: f64,
) {
    let Some(mb) = contours.get(main_idx).and_then(|c| contour_bbox(c)) else {
        return;
    };
    let x0 = mb.min_x;
    let total_w = (mb.max_x - x0).max(1.0);

    let amp_max = (stretch_dx.abs() * 0.065).min(units_per_em * 0.068);
    if amp_max <= 1e-4 {
        return;
    }

    let stretch_center = if cut_x > 0.0 {
        cut_x + stretch_dx * 0.5
    } else {
        x0 + total_w * 0.5
    };
    let half_span = stretch_dx.abs() * 0.5;

    let segments: Vec<Segment> = contours[main_idx].drain(..).collect();
    let bridge_thresh = units_per_em * 0.20;
    let mut bridge_data: Vec<(usize, f64)> = Vec::new();
    for (idx, seg) in segments.iter().enumerate() {
        if let Segment::Line(a, b) = seg {
            if (b.x - a.x).abs() > bridge_thresh {
                bridge_data.push((idx, 0.5 * (a.y + b.y)));
            }
        }
    }
    let top_y = bridge_data.iter().map(|(_, y)| *y).fold(f64::NEG_INFINITY, f64::max);
    let is_bridge_top: Vec<bool> = (0..segments.len())
        .map(|idx| bridge_data.iter().any(|(i, y)| *i == idx && *y >= top_y - 1e-3))
        .collect();

    let warp_pt = |p: Point, is_top: bool| -> Point {
        let s = ((p.x - (stretch_center - half_span)) / (2.0 * half_span)).clamp(0.0, 1.0);
        let env = (std::f64::consts::PI * s).sin().max(0.0).powf(1.6);
        // v1.7.0: TAPER — top edge dips full, bottom edge 35% → middle ~60% thickness
        let edge_mult = if is_top { 1.0 } else { 0.60 };
        Point::new(p.x, p.y - amp_max * env * edge_mult)
    };

    let mut rebuilt = Vec::with_capacity(segments.len() + 12);
    for (seg_idx, seg) in segments.into_iter().enumerate() {
        let is_top = is_bridge_top.get(seg_idx).copied().unwrap_or(true);
        match seg {
            Segment::Line(a, b) => {
                let dx = (b.x - a.x).abs();
                if dx > units_per_em * 0.10 {
                    let p0 = warp_pt(a, is_top);
                    let p3 = warp_pt(b, is_top);
                    let mid_orig = a.lerp(b, 0.5);
                    let mid_warped = warp_pt(mid_orig, is_top);
                    let ctrl_y = (8.0 * mid_warped.y - p0.y - p3.y) / 6.0;
                    let c1 = Point::new(p0.x + (p3.x - p0.x) / 3.0, ctrl_y);
                    let c2 = Point::new(p3.x - (p3.x - p0.x) / 3.0, ctrl_y);
                    rebuilt.push(Segment::Cubic(p0, c1, c2, p3));
                } else {
                    rebuilt.push(Segment::Line(warp_pt(a, is_top), warp_pt(b, is_top)));
                }
            }
            Segment::Quad(a, b, c) => {
                rebuilt.push(Segment::Quad(
                    warp_pt(a, is_top), warp_pt(b, is_top), warp_pt(c, is_top),
                ));
            }
            Segment::Cubic(a, b, c, d) => {
                rebuilt.push(Segment::Cubic(
                    warp_pt(a, is_top), warp_pt(b, is_top),
                    warp_pt(c, is_top), warp_pt(d, is_top),
                ));
            }
        }
    }
    contours[main_idx] = rebuilt;
}

/// Backwards-compatible wrapper for single-char glyph stretching.
pub fn stretch_contours_curved(
    contours: &[Contour],
    main_idx: usize,
    bbs: &[BBox],
    cut_x: f64,
    stretch_dx: f64,
    bowl_left: f64,
    y_mid: f64,
    units_per_em: f64,
) -> Vec<Contour> {
    stretch_contours_curved_ex(
        contours,
        main_idx,
        bbs,
        cut_x,
        stretch_dx,
        bowl_left,
        y_mid,
        units_per_em,
        false,
    )
}

/// Backwards-compatible alias for callers expecting the original `stretch_contours` helper.
pub fn stretch_contours(
    contours: &[Contour],
    main_idx: usize,
    bbs: &[BBox],
    cut_x: f64,
    stretch_dx: f64,
    bowl_left: f64,
) -> Vec<Contour> {
    let main_bb = bbs[main_idx];
    let y_mid = 0.5 * (main_bb.min_y + main_bb.max_y);
    stretch_contours_curved(
        contours,
        main_idx,
        bbs,
        cut_x,
        stretch_dx,
        bowl_left,
        y_mid,
        1000.0,
    )
}
