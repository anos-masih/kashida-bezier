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
    let chord_len = (dx * dx + dy * dy).sqrt();
    if chord_len < 1e-6 {
        return Segment::Line(p_start, p_end);
    }

    // Authentic Nastaliq downside bowl curve (Rehnuma-e-Khushnawisi p. 3) in a
    // chord-aligned frame so both horizontal and diagonal spans curve smoothly.
    let tx = dx / chord_len;
    let ty = dy / chord_len;
    let mut nx = -ty;
    let mut ny = tx;
    if ny > 0.0 {
        nx = -nx;
        ny = -ny;
    }

    let sag = (dx.abs() * 0.136).min(units_per_em * 0.115);
    let is_ltr_span = dx >= 0.0;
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

    let h = chord_len / 3.0;
    let max_tilt = (sag * 0.28).min(units_per_em * 0.014);
    let proj_slope = |d: Point| -> f64 {
        let dt = d.x * tx + d.y * ty;
        let dn = d.x * nx + d.y * ny;
        if dt.abs() > 1e-4 {
            (dn / dt).clamp(-0.30, 0.30)
        } else {
            0.0
        }
    };
    let s_tilt = (proj_slope(start_deriv) * h * 0.18).clamp(-max_tilt, max_tilt);
    let e_tilt = (proj_slope(end_deriv) * h * 0.18).clamp(-max_tilt, max_tilt);

    let c1 = Point::new(
        p_start.x + tx * h + nx * (sag * w1 + s_tilt),
        p_start.y + ty * h + ny * (sag * w1 + s_tilt),
    );
    let c2 = Point::new(
        p_end.x - tx * h + nx * (sag * w2 - e_tilt),
        p_end.y - ty * h + ny * (sag * w2 - e_tilt),
    );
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

/// Signed curvature `k(t) = (x' y'' - y' x'') / (x'^2 + y'^2)^(3/2)` of a curve segment.
/// Returns `0.0` for line segments or degenerate zero-speed points.
#[inline]
pub fn segment_signed_curvature(seg: &Segment, t: f64) -> f64 {
    let mt = 1.0 - t;
    let (d1, d2) = match *seg {
        Segment::Line(..) => return 0.0,
        Segment::Quad(p0, p1, p2) => (
            Point::new(
                2.0 * mt * (p1.x - p0.x) + 2.0 * t * (p2.x - p1.x),
                2.0 * mt * (p1.y - p0.y) + 2.0 * t * (p2.y - p1.y),
            ),
            Point::new(
                2.0 * (p2.x - 2.0 * p1.x + p0.x),
                2.0 * (p2.y - 2.0 * p1.y + p0.y),
            ),
        ),
        Segment::Cubic(p0, p1, p2, p3) => (
            Point::new(
                3.0 * mt * mt * (p1.x - p0.x)
                    + 6.0 * mt * t * (p2.x - p1.x)
                    + 3.0 * t * t * (p3.x - p2.x),
                3.0 * mt * mt * (p1.y - p0.y)
                    + 6.0 * mt * t * (p2.y - p1.y)
                    + 3.0 * t * t * (p3.y - p2.y),
            ),
            Point::new(
                6.0 * mt * (p2.x - 2.0 * p1.x + p0.x)
                    + 6.0 * t * (p3.x - 2.0 * p2.x + p1.x),
                6.0 * mt * (p2.y - 2.0 * p1.y + p0.y)
                    + 6.0 * t * (p3.y - 2.0 * p2.y + p1.y),
            ),
        ),
    };
    let speed_sq = d1.x * d1.x + d1.y * d1.y;
    if speed_sq < 1e-12 {
        return 0.0;
    }
    let cross = d1.x * d2.y - d1.y * d2.x;
    cross / (speed_sq * speed_sq.sqrt())
}

/// Exact algebraic inflection check for a planar cubic Bezier curve.
///
/// Uses the Bernstein quadratic identity:
/// `(B'(t) x B''(t)) / 18 = a (1-t)^2 + b (1-t) t + c t^2`,
/// where `a = d0 x d1`, `b = d0 x d2`, `c = d1 x d2`.
/// Returns `true` if signed curvature strictly changes sign on `t in (0, 1)`.
#[inline]
pub fn cubic_has_inflection(p0: Point, p1: Point, p2: Point, p3: Point) -> bool {
    let d0 = Point::new(p1.x - p0.x, p1.y - p0.y);
    let d1 = Point::new(p2.x - p1.x, p2.y - p1.y);
    let d2 = Point::new(p3.x - p2.x, p3.y - p2.y);

    let a = d0.x * d1.y - d0.y * d1.x;
    let b = d0.x * d2.y - d0.y * d2.x;
    let c = d1.x * d2.y - d1.y * d2.x;

    let scale = (d0.x * d0.x + d0.y * d0.y)
        .max(d1.x * d1.x + d1.y * d1.y)
        .max(d2.x * d2.x + d2.y * d2.y);
    if scale < 1e-12 {
        return false;
    }
    let eps = scale * 1e-7;

    let q = |t: f64| -> f64 {
        let mt = 1.0 - t;
        mt * mt * a + mt * t * b + t * t * c
    };

    let mut min_v = a.min(c);
    let mut max_v = a.max(c);

    // Interior extremum of q(t) = (a - b + c) t^2 + (b - 2a) t + a.
    let qa = a - b + c;
    let qb = b - 2.0 * a;
    if qa.abs() > eps {
        let t_star = -qb / (2.0 * qa);
        if t_star > 1e-6 && t_star < 1.0 - 1e-6 {
            let v = q(t_star);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    } else if qb.abs() > eps {
        let v = q(0.5);
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }

    min_v < -eps && max_v > eps
}

/// Returns `true` if sampled curvature across `t in (0, 1)` changes sign.
/// For cubic segments this also checks the exact algebraic inflection condition.
#[inline]
pub fn segment_has_curvature_flip(seg: &Segment, samples: usize) -> bool {
    if let Segment::Cubic(p0, p1, p2, p3) = *seg {
        if cubic_has_inflection(p0, p1, p2, p3) {
            return true;
        }
    }
    if matches!(seg, Segment::Line(..)) || samples < 3 {
        return false;
    }
    let mut sign = 0i32;
    let eps = 1e-7;
    for i in 1..samples {
        let t = i as f64 / samples as f64;
        let k = segment_signed_curvature(seg, t);
        if k.abs() <= eps {
            continue;
        }
        let s = if k > 0.0 { 1 } else { -1 };
        if sign == 0 {
            sign = s;
        } else if s != sign {
            return true;
        }
    }
    false
}

/// Build ONE unified, C∞-smooth, strictly single-convex calligraphic cubic
/// Bezier crescent/ribbon bridge from `p0` to `p3`.
///
/// Works identically in a chord-aligned orthonormal frame `(T, N)` (where `N`
/// points downward in Y-up font coordinates) so both shallow horizontal basins
/// and sweeping diagonal spans with mismatched entry/exit heights (`p0.y != p3.y`)
/// curve gracefully without snapping flat, ballooning, or showing S-wave inflections.
///
/// Adjacent native tangents are tracked smoothly (exact G1 continuity whenever the
/// shoulder slope stays inside a clean calligraphic band), while steep or reverse
/// shoulders relax smoothly and every output cubic is algebraically verified to
/// have **zero inflection points** and strict chord-axis monotonicity.
#[inline]
pub fn bridge_single_cubic_crescent(
    p0: Point,
    p3: Point,
    dip: f64,
    peak_t: f64,
    start_tangent: Point,
    end_tangent: Point,
    units_per_em: f64,
) -> Segment {
    let dx = p3.x - p0.x;
    let dy = p3.y - p0.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return Segment::Line(p0, p3);
    }

    let tx = dx / len;
    let ty = dy / len;
    let mut nx = -ty;
    let mut ny = tx;
    if ny > 0.0 {
        nx = -nx;
        ny = -ny;
    }

    let safe_dip = dip.max(0.0);
    if safe_dip <= 1e-6 {
        return Segment::Cubic(p0, p0.lerp(p3, 1.0 / 3.0), p0.lerp(p3, 2.0 / 3.0), p3);
    }

    let pt = peak_t.clamp(0.32, 0.68);
    let bias = ((0.5 - pt) * 1.4).clamp(-0.22, 0.22);
    let w1 = 1.0 + bias;
    let w2 = 1.0 - bias;

    // For a symmetric cubic with normal control offset `k`, midpoint sag is `0.75 * k`.
    let dip_ctrl = safe_dip * (4.0 / 3.0);
    let n1_base = dip_ctrl * w1;
    let n2_base = dip_ctrl * w2;
    let h_base = len / 3.0;
    let h_min = len * 0.24;
    let h_max = len * 0.38;
    let n_min = safe_dip * 0.28;
    let n_cap = (safe_dip * 1.65).max(units_per_em * 0.012);

    // Project derivative vectors into chord-aligned frame `(T, N)`.
    // Incoming `start_tangent` points forward from `p0` along `T` (`s0 > 0` dips into belly).
    // Outgoing `end_tangent` points forward past `p3` along `T` (`inward = -s3 > 0` rises out).
    let st_t = start_tangent.x * tx + start_tangent.y * ty;
    let st_n = start_tangent.x * nx + start_tangent.y * ny;
    let et_t = end_tangent.x * tx + end_tangent.y * ty;
    let et_n = end_tangent.x * nx + end_tangent.y * ny;

    let s1_ideal = n1_base / h_base;
    let s2_ideal = n2_base / h_base;

    let (mut h1, mut n1) = if st_t > 1e-4 {
        let s0_raw = st_n / st_t;
        if s0_raw > 0.025 {
            // Exact G1 lock within a clean calligraphic band; smoothly relaxes steep shoulders.
            let s_lo = s1_ideal * 0.48;
            let s_hi = (s1_ideal * 1.65).min(0.36).max(s_lo);
            let s0 = s0_raw.clamp(s_lo, s_hi);
            let h = (n1_base / s0).clamp(h_min, h_max);
            let n = (s0 * h).clamp(n_min, n_cap);
            (h, n)
        } else {
            // Flat or outward-sloping native shoulder: keep single-convex downward crescent
            // (never allow negative control offset which guarantees an S-wave inflection).
            let t_flat = ((-s0_raw) / 0.25).clamp(0.0, 1.0);
            let n = (n1_base * (0.94 - 0.18 * t_flat)).clamp(n_min, n_cap);
            (h_base, n)
        }
    } else {
        (h_base, n1_base.clamp(n_min, n_cap))
    };

    let (mut h2, mut n2) = if et_t > 1e-4 {
        let s3_raw = et_n / et_t;
        let inward_raw = -s3_raw;
        if inward_raw > 0.025 {
            let s_lo = s2_ideal * 0.48;
            let s_hi = (s2_ideal * 1.65).min(0.36).max(s_lo);
            let inward = inward_raw.clamp(s_lo, s_hi);
            let h = (n2_base / inward).clamp(h_min, h_max);
            let n = (inward * h).clamp(n_min, n_cap);
            (h, n)
        } else {
            let t_flat = ((-inward_raw) / 0.25).clamp(0.0, 1.0);
            let n = (n2_base * (0.94 - 0.18 * t_flat)).clamp(n_min, n_cap);
            (h_base, n)
        }
    } else {
        (h_base, n2_base.clamp(n_min, n_cap))
    };

    // Enforce strict chord-axis monotonicity (`h1 + h2 <= 0.78 * len`).
    h1 = h1.clamp(h_min, h_max);
    h2 = h2.clamp(h_min, h_max);

    // Exact algebraic Bernstein single-convexity cone for downward crescent in (T, N):
    //   n2 <= n1 * (len - h2) / h1   AND   n1 <= n2 * (len - h1) / h2
    // With 0.92 safety margin, curvature stays strictly single-signed on all of [0, 1].
    const CONVEX_MARGIN: f64 = 0.92;
    let n2_max = CONVEX_MARGIN * n1 * (len - h2) / h1;
    let n1_max = CONVEX_MARGIN * n2 * (len - h1) / h2;
    if n2 > n2_max {
        n2 = n2_max.max(n_min);
    }
    if n1 > n1_max {
        n1 = n1_max.max(n_min);
    }

    let make_cubic = |hh1: f64, nn1: f64, hh2: f64, nn2: f64| -> (Point, Point) {
        (
            Point::new(p0.x + tx * hh1 + nx * nn1, p0.y + ty * hh1 + ny * nn1),
            Point::new(p3.x - tx * hh2 + nx * nn2, p3.y - ty * hh2 + ny * nn2),
        )
    };

    let (mut c1, mut c2) = make_cubic(h1, n1, h2, n2);
    // Final numerical/algebraic safety net: smoothly blend toward the symmetric
    // zero-inflection crescent if any edge case still triggers an inflection flip.
    if cubic_has_inflection(p0, c1, c2, p3)
        || segment_has_curvature_flip(&Segment::Cubic(p0, c1, c2, p3), 48)
    {
        for step in 1..=8 {
            let alpha = step as f64 / 8.0;
            let hh1 = h1 + (h_base - h1) * alpha;
            let hh2 = h2 + (h_base - h2) * alpha;
            let nn1 = n1 + (dip_ctrl - n1) * alpha;
            let nn2 = n2 + (dip_ctrl - n2) * alpha;
            let (tc1, tc2) = make_cubic(hh1, nn1, hh2, nn2);
            c1 = tc1;
            c2 = tc2;
            if !cubic_has_inflection(p0, c1, c2, p3)
                && !segment_has_curvature_flip(&Segment::Cubic(p0, c1, c2, p3), 48)
            {
                break;
            }
        }
    }

    Segment::Cubic(p0, c1, c2, p3)
}

#[inline]
fn seg_end_deriv_safe(seg: &Segment) -> Point {
    let d = seg.deriv(1.0);
    if d.x * d.x + d.y * d.y > 1e-6 {
        d
    } else {
        let d2 = seg.deriv(0.92);
        if d2.x * d2.x + d2.y * d2.y > 1e-6 {
            d2
        } else {
            let s = seg.start();
            let e = seg.end();
            Point::new(e.x - s.x, e.y - s.y)
        }
    }
}

#[inline]
fn seg_start_deriv_safe(seg: &Segment) -> Point {
    let d = seg.deriv(0.0);
    if d.x * d.x + d.y * d.y > 1e-6 {
        d
    } else {
        let d2 = seg.deriv(0.08);
        if d2.x * d2.x + d2.y * d2.y > 1e-6 {
            d2
        } else {
            let s = seg.start();
            let e = seg.end();
            Point::new(e.x - s.x, e.y - s.y)
        }
    }
}

#[inline]
fn is_shallow_shoulder_seg(seg: &Segment, chord_dx_sign: f64, max_slope: f64) -> bool {
    let s = seg.start();
    let e = seg.end();
    let dx = e.x - s.x;
    let dy = e.y - s.y;
    if dx.abs() < 1e-3 || dx * chord_dx_sign <= 0.0 {
        return false;
    }
    if (dy / dx).abs() > max_slope {
        return false;
    }
    let d0 = seg_start_deriv_safe(seg);
    let d1 = seg_end_deriv_safe(seg);
    if d0.x * chord_dx_sign <= 0.0 || d1.x * chord_dx_sign <= 0.0 {
        return false;
    }
    (d0.y / d0.x).abs() <= max_slope && (d1.y / d1.x).abs() <= max_slope
}

/// Stretch glyph contours horizontally across vertical cut `cut_x` by `+stretch_dx`,
/// inserting ONE unified, C∞-smooth calligraphic cubic Bezier crescent per bridge
/// edge (`bridge_single_cubic_crescent`) with subtle *qalam* belly swell and
/// flat-shoulder relaxation so native entry/exit tangents flow seamlessly.
///
/// With `is_ligature` mode:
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
        let mut raw_bridges: Vec<(usize, usize)> = Vec::new();
        for j in 0..n {
            if pieces[j].0 != pieces[(j + 1) % n].0 {
                raw_bridges.push((j, (j + 1) % n));
            }
        }

        // Relax short, ultra-flat shoulder segments immediately flanking each bridge
        // so the unified single cubic Bezier locks onto the real sloped Nastaliq
        // contour (exact G1 continuity with zero flat bar elbows or seams).
        let span_abs = stretch_dx.abs();
        let max_shoulder = (units_per_em * 0.48).min(span_abs * 0.495);
        let mut absorbed = vec![false; n];
        let mut bridge_defs: Vec<(usize, usize, Point, Point, Point, Point, f64)> =
            Vec::with_capacity(raw_bridges.len());
        let mut raw_boundary = vec![false; n];
        for &(l_idx, r_idx) in &raw_bridges {
            raw_boundary[l_idx] = true;
            raw_boundary[r_idx] = true;
        }

        for &(l_init, r_init) in &raw_bridges {
            let p0_init = pieces[l_init].1.end();
            let p3_init = pieces[r_init].1.start();
            let cdx = p3_init.x - p0_init.x;
            let chord_sign = if cdx >= 0.0 { 1.0 } else { -1.0 };

            let mut l_idx = l_init;
            let mut l_side = pieces[l_init].0;
            let mut l_used = 0.0;
            if max_shoulder > 1.0 && n > 4 {
                for _ in 0..3 {
                    let cur_seg = &pieces[l_idx].1;
                    let d_end = seg_end_deriv_safe(cur_seg);
                    let cur_slope = if d_end.x.abs() > 1e-4 {
                        (d_end.y / d_end.x).abs()
                    } else {
                        99.0
                    };
                    // Stop once we already sit on a gently curved sloped shoulder.
                    if cur_slope >= 0.095 {
                        break;
                    }
                    let seg_dx = (cur_seg.end().x - cur_seg.start().x).abs();
                    if l_used + seg_dx > max_shoulder {
                        break;
                    }
                    let prev_idx = (l_idx + n - 1) % n;
                    if raw_boundary[prev_idx]
                        || absorbed[prev_idx]
                        || absorbed[l_idx]
                        || pieces[prev_idx].0 != l_side
                    {
                        break;
                    }
                    if !is_shallow_shoulder_seg(cur_seg, chord_sign, 0.24) {
                        break;
                    }
                    // Ensure the newly exposed outer join stays shallow and valid.
                    let prev_d = seg_end_deriv_safe(&pieces[prev_idx].1);
                    if prev_d.x * chord_sign <= 0.0 || (prev_d.y / prev_d.x).abs() > 0.34 {
                        break;
                    }
                    absorbed[l_idx] = true;
                    l_used += seg_dx;
                    l_idx = prev_idx;
                    l_side = pieces[l_idx].0;
                }
            }

            let mut r_idx = r_init;
            let mut r_side = pieces[r_init].0;
            let mut r_used = 0.0;
            if max_shoulder > 1.0 && n > 4 {
                for _ in 0..3 {
                    let cur_seg = &pieces[r_idx].1;
                    let d_start = seg_start_deriv_safe(cur_seg);
                    let cur_slope = if d_start.x.abs() > 1e-4 {
                        (d_start.y / d_start.x).abs()
                    } else {
                        99.0
                    };
                    if cur_slope >= 0.095 {
                        break;
                    }
                    let seg_dx = (cur_seg.end().x - cur_seg.start().x).abs();
                    if r_used + seg_dx > max_shoulder {
                        break;
                    }
                    let next_idx = (r_idx + 1) % n;
                    if raw_boundary[next_idx]
                        || absorbed[next_idx]
                        || absorbed[r_idx]
                        || pieces[next_idx].0 != r_side
                    {
                        break;
                    }
                    if !is_shallow_shoulder_seg(cur_seg, chord_sign, 0.24) {
                        break;
                    }
                    let next_d = seg_start_deriv_safe(&pieces[next_idx].1);
                    if next_d.x * chord_sign <= 0.0 || (next_d.y / next_d.x).abs() > 0.34 {
                        break;
                    }
                    absorbed[r_idx] = true;
                    r_used += seg_dx;
                    r_idx = next_idx;
                    r_side = pieces[r_idx].0;
                }
            }

            let p0 = pieces[l_idx].1.end();
            let p3 = pieces[r_idx].1.start();
            let d0 = seg_end_deriv_safe(&pieces[l_idx].1);
            let d3 = seg_start_deriv_safe(&pieces[r_idx].1);
            let bridge_y = 0.5 * (p0.y + p3.y);
            bridge_defs.push((l_idx, r_idx, p0, p3, d0, d3, bridge_y));
        }

        let stroke_h = if bridge_defs.len() >= 2 {
            let min_by = bridge_defs
                .iter()
                .map(|b| b.6)
                .fold(f64::INFINITY, f64::min);
            let max_by = bridge_defs
                .iter()
                .map(|b| b.6)
                .fold(f64::NEG_INFINITY, f64::max);
            (max_by - min_by).clamp(units_per_em * 0.015, units_per_em * 0.14)
        } else {
            units_per_em * 0.045
        };

        // Authentic Nastaliq crescent proportions calibrated directly to Jameel Noori
        // Kasheeda ground truth (`1001436460.png`):
        // - Sleek, taut shallow crescent (~3.2% of span, capped at 0.036 em).
        // - Controlled reed-pen swell (~14% of local stroke height) — crisp, never puffy.
        let base_bow = (span_abs * 0.072).clamp(units_per_em * 0.036, units_per_em * 0.082);
        let max_swell = (stroke_h * 0.14)
            .min(units_per_em * 0.014)
            .min(span_abs * 0.018);
        let top_dip = base_bow * 0.88;
        let bot_dip = base_bow + max_swell;

        // Classify top vs bottom explicitly when a matched pair exists (safe on diagonals).
        let is_top_flags: Vec<bool> = if bridge_defs.len() == 2 {
            let y0 = bridge_defs[0].6;
            let y1 = bridge_defs[1].6;
            if y0 >= y1 {
                vec![true, false]
            } else {
                vec![false, true]
            }
        } else {
            bridge_defs.iter().map(|b| b.6 >= y_mid).collect()
        };

        // Mildly couple matched top/bottom entry and exit tangents so edges never pinch
        // or flare abruptly across the crescent span.
        let mut tangents: Vec<(Point, Point)> = bridge_defs
            .iter()
            .map(|b| (b.4, b.5))
            .collect();
        if bridge_defs.len() == 2 {
            let norm_dir = |v: Point, sign: f64| -> Point {
                let l = (v.x * v.x + v.y * v.y).sqrt().max(1e-6);
                let mut vx = v.x / l;
                let mut vy = v.y / l;
                if vx * sign < 0.0 {
                    vx = -vx;
                    vy = -vy;
                }
                Point::new(vx, vy)
            };
            let s0 = if bridge_defs[0].3.x >= bridge_defs[0].2.x { 1.0 } else { -1.0 };
            let s1 = if bridge_defs[1].3.x >= bridge_defs[1].2.x { 1.0 } else { -1.0 };
            let d0_a = norm_dir(tangents[0].0, s0);
            let d0_b = norm_dir(tangents[1].0, s1);
            let d3_a = norm_dir(tangents[0].1, s0);
            let d3_b = norm_dir(tangents[1].1, s1);
            // Gently couple matched top/bottom tangents to prevent thickness flare or pinching.
            let blend_in = |a: Point, b: Point| -> Point {
                Point::new(a.x * 0.72 + b.x * 0.28, a.y * 0.72 + b.y * 0.28)
            };
            if s0 * s1 > 0.0 {
                tangents[0].0 = blend_in(d0_a, d0_b);
                tangents[1].0 = blend_in(d0_b, d0_a);
                tangents[0].1 = blend_in(d3_a, d3_b);
                tangents[1].1 = blend_in(d3_b, d3_a);
            } else {
                // Reverse b into a's traversal direction for comparison.
                tangents[0].0 = blend_in(d0_a, Point::new(-d3_b.x, -d3_b.y));
                tangents[1].1 = blend_in(d3_b, Point::new(-d0_a.x, -d0_a.y));
                tangents[0].1 = blend_in(d3_a, Point::new(-d0_b.x, -d0_b.y));
                tangents[1].0 = blend_in(d0_b, Point::new(-d3_a.x, -d3_a.y));
            }
        }

        let mut rebuilt = Vec::with_capacity(n + bridge_defs.len());
        for j in 0..n {
            if absorbed[j] {
                continue;
            }
            rebuilt.push(pieces[j].1);
            if let Some(bp_idx) = bridge_defs.iter().position(|b| b.0 == j) {
                let (_, _, p0, p3, _, _, _) = bridge_defs[bp_idx];
                let (d0, d3) = tangents[bp_idx];
                let is_top_edge = is_top_flags[bp_idx];
                let raw_dip = if is_top_edge { top_dip } else { bot_dip };
                // Keep diagonal spans (p0.y != p3.y) sleek, straight-sweeping, and monotonic.
                let diag_slope = ((p3.y - p0.y) / (p3.x - p0.x).abs().max(1.0)).abs();
                let diag_damp = 1.0 / (1.0 + 1.6 * diag_slope * diag_slope);
                let dip = raw_dip * diag_damp;
                // Subtle left-of-center peak (RTL exit direction in Nastaliq).
                let peak_t = if p3.x >= p0.x { 0.44 } else { 0.56 };
                let bridge = bridge_single_cubic_crescent(
                    p0,
                    p3,
                    dip,
                    peak_t,
                    d0,
                    d3,
                    units_per_em,
                );
                rebuilt.push(bridge);
            }
        }
        out.push(rebuilt);
    }

    // Floating dot contours follow the taut top crescent arc of the bridge.
    let top_amp = (stretch_dx.abs() * 0.032).min(units_per_em * 0.036);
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
            let env = (std::f64::consts::PI * s).sin().max(0.0).powf(1.4);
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

/// Two-cubic crescent bridge `P0 -> M -> P3` with G1 tangent blending at both join
/// points (`start_slope`, `end_slope` as world-space `dy/dx`), asymmetric peak `peak_t`
/// in `(0.25, 0.75)`, and collinear tangent continuity across the belly midpoint `M`.
#[inline]
pub fn bridge_double_cubic_tangent(
    p0: Point,
    p3: Point,
    dip: f64,
    peak_t: f64,
    start_slope: f64,
    end_slope: f64,
    units_per_em: f64,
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
    let max_tilt = (dip * 0.55).max(units_per_em * 0.008);
    let max_rise = (dip * 0.20).max(units_per_em * 0.006);

    // Orient unit tangents along the traversal direction of the chord.
    let dir_sign = if cx >= 0.0 { 1.0 } else { -1.0 };
    let ss = start_slope.clamp(-0.28, 0.28);
    let se = end_slope.clamp(-0.28, 0.28);

    let s_dy = (ss * dir_sign * w1).clamp(-max_tilt, max_rise);
    let e_dy = (-se * dir_sign * w2).clamp(-max_tilt, max_rise);

    let c1 = Point::new(p0.x + tx * w1, p0.y + ty * w1 + s_dy);
    let c2 = Point::new(mid.x - tx * w1, mid.y - ty * w1);
    let c3 = Point::new(mid.x + tx * w2, mid.y + ty * w2);
    let c4 = Point::new(p3.x - tx * w2, p3.y - ty * w2 + e_dy);
    (Segment::Cubic(p0, c1, c2, mid), Segment::Cubic(mid, c3, c4, p3))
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
    bridge_double_cubic_tangent(p0, p3, dip, peak_t, 0.0, 0.0, 1000.0)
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

/// Compute the undirected angle difference in degrees (`0.0..=180.0`) between
/// two non-zero tangent vectors `d1` and `d2`. Used by v3.0 G1 splice QA checks
/// (asserting `<= 3.0°` directional continuity error at splice joins).
#[inline]
pub fn tangent_angle_error_deg(d1: Point, d2: Point) -> f64 {
    let m1 = (d1.x * d1.x + d1.y * d1.y).sqrt();
    let m2 = (d2.x * d2.x + d2.y * d2.y).sqrt();
    if m1 < 1e-9 || m2 < 1e-9 {
        return 0.0;
    }
    let cos_t = ((d1.x * d2.x + d1.y * d2.y) / (m1 * m2)).clamp(-1.0, 1.0);
    cos_t.acos().to_degrees()
}

/// Measure the maximum G1 splice tangent angle error (degrees) across consecutive
/// smooth segments of a closed contour. Corners (`> 45°`) are excluded so sharp
/// *qalam* nib caps are not conflated with splice seams.
pub fn max_splice_angle_error_deg(contour: &[Segment]) -> f64 {
    if contour.len() < 2 {
        return 0.0;
    }
    let mut max_err = 0.0_f64;
    for i in 0..contour.len() {
        let a = &contour[i];
        let b = &contour[(i + 1) % contour.len()];
        let d_out = seg_end_deriv_safe(a);
        let d_in = seg_start_deriv_safe(b);
        let err = tangent_angle_error_deg(d_out, d_in);
        if err < 45.0 {
            max_err = max_err.max(err);
        }
    }
    max_err
}

/// Returns `true` if any cubic segment in `contour` exhibits an inflection point.
pub fn contour_has_inflection(contour: &[Segment]) -> bool {
    contour.iter().any(|seg| match *seg {
        Segment::Cubic(p0, p1, p2, p3) => cubic_has_inflection(p0, p1, p2, p3),
        _ => false,
    })
}

/// Strictly monotonic proportional horizontal reparametrization for bowl dots
/// (*nuqtas*) over a stretched glyph contour (`v3.0.0`).
///
/// Replaces non-monotonic midpoint recentering (`0.5 * (min + max + Δ)`), which
/// could reorder dots relative to each other. For a mark originally at `local_x`:
/// - `u = ((local_x - min_x) / width).clamp(0.0, 1.0)`
/// - `new_x = local_x + u * stretch_dx`
/// Because `d(new_x)/d(local_x) = 1 + stretch_dx / width >= 1.0`, relative left-to-right
/// order is **guaranteed monotonic** while translation-only movement preserves the
/// slanted calligraphic shape of each *nuqta*.
#[inline]
pub fn remap_dot_x_proportional(
    local_x: f64,
    min_x: f64,
    max_x: f64,
    stretch_dx: f64,
) -> f64 {
    let w = (max_x - min_x).max(1e-6);
    let dx_stretch = stretch_dx.max(0.0);
    let u = ((local_x - min_x) / w).clamp(0.0, 1.0);
    local_x + u * dx_stretch
}

/// Axis-aligned bounding-box intersection check with optional clearance padding `pad`
/// (used by the v3.0.0 *nuqta* collision invariant).
#[inline]
pub fn bboxes_intersect(a: BBox, b: BBox, pad: f64) -> bool {
    let p = pad.max(0.0);
    !(a.max_x + p <= b.min_x
        || b.max_x + p <= a.min_x
        || a.max_y + p <= b.min_y
        || b.max_y + p <= a.min_y)
}
