//! Conic sections defined by points: ellipses and hyperbolas by two foci and a point on the curve,
//! parabolas by a focus and a directrix. A conic is stored in its own frame: `local = (x, y)` with
//! `x` along `u` and `y` along its perpendicular `v` (for a parabola `x` runs along `v` and `y`
//! along the axis `u`, so the curve is `y = x² / 4p`).

use crate::Vec2;
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConicKind {
    Ellipse,
    Hyperbola,
    Parabola,
}

#[derive(Debug, Clone, Copy)]
pub struct Conic {
    pub kind: ConicKind,
    /// Centre (ellipse, hyperbola) or vertex (parabola).
    pub center: Vec2,
    /// Unit direction of the major axis (or the parabola's axis, towards its focus).
    pub u: Vec2,
    /// Semi-axes; for a parabola `a` is the focal distance `p`.
    pub a: f64,
    pub b: f64,
    /// Which hyperbola branch the defining point is on (+1 or -1).
    pub side: f64,
}

const SAMPLES: usize = 400;
/// The fewest samples [`Conic::samples_at`] gives an ellipse, however small it is drawn.
const MIN_SAMPLES: usize = 24;

fn perp(u: Vec2) -> Vec2 {
    Vec2::new(-u.y, u.x)
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

impl Conic {
    fn v(&self) -> Vec2 {
        perp(self.u)
    }

    /// Ellipse with foci `f1`, `f2` through `through`; `None` when it would be degenerate.
    pub fn ellipse(f1: Vec2, f2: Vec2, through: Vec2) -> Option<Self> {
        let sum = through.distance(f1) + through.distance(f2);
        let c = f1.distance(f2) / 2.0;
        let a = sum / 2.0;
        if a <= c * (1.0 + 1e-12) || a <= 0.0 {
            return None;
        }
        let u = if c > 0.0 {
            (f2 - f1) * (1.0 / (2.0 * c))
        } else {
            Vec2::new(1.0, 0.0)
        };
        Some(Self {
            kind: ConicKind::Ellipse,
            center: (f1 + f2) * 0.5,
            u,
            a,
            b: (a * a - c * c).sqrt(),
            side: 1.0,
        })
    }

    /// Hyperbola with foci `f1`, `f2` through `through` (the branch that point is on).
    pub fn hyperbola(f1: Vec2, f2: Vec2, through: Vec2) -> Option<Self> {
        let c = f1.distance(f2) / 2.0;
        let a = (through.distance(f1) - through.distance(f2)).abs() / 2.0;
        if c <= 0.0 || a <= 1e-12 * c || a >= c * (1.0 - 1e-12) {
            return None;
        }
        let u = (f2 - f1) * (1.0 / (2.0 * c));
        let center = (f1 + f2) * 0.5;
        let side = if dot(through - center, u) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        Some(Self {
            kind: ConicKind::Hyperbola,
            center,
            u,
            a,
            b: (c * c - a * a).sqrt(),
            side,
        })
    }

    /// Parabola with the given focus and directrix (the line through `d1`, `d2`).
    pub fn parabola(focus: Vec2, d1: Vec2, d2: Vec2) -> Option<Self> {
        let along = d2 - d1;
        let length = along.length();
        if length <= 0.0 {
            return None;
        }
        let direction = along * (1.0 / length);
        let foot = d1 + direction * dot(focus - d1, direction);
        let gap = focus.distance(foot);
        if gap <= 1e-12 * length.max(1.0) {
            return None;
        }
        Some(Self {
            kind: ConicKind::Parabola,
            center: (focus + foot) * 0.5,
            u: (focus - foot) * (1.0 / gap),
            a: gap / 2.0,
            b: 0.0,
            side: 1.0,
        })
    }

    /// The conic `A x² + B xy + C y² + D x + E y + F = 0`; `None` for degenerate or empty ones
    /// (line pairs, single points, no real points).
    pub fn from_coefficients(co: [f64; 6]) -> Option<Self> {
        let [a, b, c, d, e, f] = co;
        if !co.iter().all(|v| v.is_finite()) {
            return None;
        }
        let big = co.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if big == 0.0 {
            return None;
        }
        let (a, b, c, d, e, f) = (a / big, b / big, c / big, d / big, e / big, f / big);
        let delta = a * c - b * b / 4.0;
        let det = a * (c * f - e * e / 4.0) - (b / 2.0) * (b / 2.0 * f - e * d / 4.0)
            + (d / 2.0) * (b * e / 4.0 - c * d / 2.0);
        if det.abs() <= 1e-12 {
            return None;
        }
        // Principal axes of the quadratic part: l1 >= l2 along u1, u2.
        let mean = (a + c) / 2.0;
        let spread = (((a - c) / 2.0).powi(2) + (b / 2.0).powi(2)).sqrt();
        let (l1, l2) = (mean + spread, mean - spread);
        let theta = 0.5 * b.atan2(a - c);
        let u1 = Vec2::new(theta.cos(), theta.sin());
        let u2 = perp(u1);
        if delta.abs() <= 1e-12 {
            // Parabola: the quadratic part has rank one.
            let (lam, w, axis) = if l1.abs() >= l2.abs() {
                (l1, u1, u2)
            } else {
                (l2, u2, u1)
            };
            let (dw, dv) = (d * w.x + e * w.y, d * axis.x + e * axis.y);
            if dv.abs() <= 1e-12 {
                return None;
            }
            let w0 = -dw / (2.0 * lam);
            let v0 = (dw * dw / (4.0 * lam) - f) / dv;
            let k = -dv / lam;
            let opens = if k > 0.0 { axis } else { axis * -1.0 };
            return Some(Self {
                kind: ConicKind::Parabola,
                center: w * w0 + axis * v0,
                u: opens,
                a: k.abs() / 4.0,
                b: 0.0,
                side: 1.0,
            });
        }
        // Central conic: move to the centre, where it reads l1 X² + l2 Y² + F' = 0.
        let center = Vec2::new(
            (-d * c + e * b / 2.0) / (2.0 * delta),
            (-e * a + d * b / 2.0) / (2.0 * delta),
        );
        let f0 = f + (d * center.x + e * center.y) / 2.0;
        let (n1, n2) = (-f0 / l1, -f0 / l2); // X²/n1 + Y²/n2 = 1
        if n1 > 0.0 && n2 > 0.0 {
            let (major, minor, u) = if n1 >= n2 { (n1, n2, u1) } else { (n2, n1, u2) };
            return Some(Self {
                kind: ConicKind::Ellipse,
                center,
                u,
                a: major.sqrt(),
                b: minor.sqrt(),
                side: 1.0,
            });
        }
        if n1 > 0.0 && n2 < 0.0 || n1 < 0.0 && n2 > 0.0 {
            let (pos, neg, u) = if n1 > 0.0 { (n1, n2, u1) } else { (n2, n1, u2) };
            return Some(Self {
                kind: ConicKind::Hyperbola,
                center,
                u,
                a: pos.sqrt(),
                b: (-neg).sqrt(),
                side: 1.0,
            });
        }
        None
    }

    /// The conic through five points (no three in line, so it is not degenerate).
    pub fn through_points(points: &[Vec2]) -> Option<Self> {
        let places: Vec<(f64, Vec2)> = points.iter().map(|p| (1.0, *p)).collect();
        Self::through_places(&places)
    }

    /// [`Self::through_points`] for points `(w, (x, y))` in homogeneous coordinates, `w = 1` or at infinity 0.
    pub(crate) fn through_places(points: &[(f64, Vec2)]) -> Option<Self> {
        if points.len() != 5 {
            return None;
        }
        // Scale the coordinates so the equations are well conditioned.
        let scale = points
            .iter()
            .filter(|(w, _)| *w != 0.0)
            .fold(0.0f64, |m, (_, p)| m.max(p.x.abs()).max(p.y.abs()));
        if scale == 0.0 {
            return None;
        }
        let mut rows: Vec<[f64; 6]> = points
            .iter()
            .map(|(w, p)| {
                let by = if *w == 0.0 { 1.0 } else { 1.0 / scale };
                let (x, y) = (p.x * by, p.y * by);
                [x * x, x * y, y * y, x * w, y * w, w * w]
            })
            .collect();
        // Gauss–Jordan with partial pivoting; five independent rows leave one free column.
        let mut pivots = Vec::new();
        let mut row = 0;
        for col in 0..6 {
            if row == 5 {
                break;
            }
            let best =
                (row..5).max_by(|&i, &j| rows[i][col].abs().total_cmp(&rows[j][col].abs()))?;
            if rows[best][col].abs() < 1e-10 {
                continue;
            }
            rows.swap(row, best);
            let pivot = rows[row][col];
            for v in rows[row].iter_mut() {
                *v /= pivot;
            }
            for other in 0..5 {
                if other != row {
                    let factor = rows[other][col];
                    for k in 0..6 {
                        let delta = factor * rows[row][k];
                        rows[other][k] -= delta;
                    }
                }
            }
            pivots.push(col);
            row += 1;
        }
        if pivots.len() != 5 {
            return None;
        }
        let free = (0..6).find(|c| !pivots.contains(c))?;
        let mut co = [0.0; 6];
        co[free] = 1.0;
        for (r, &col) in pivots.iter().enumerate() {
            co[col] = -rows[r][free];
        }
        // Undo the scaling: x -> x / scale.
        let [a, b, c, d, e, f] = co;
        Self::from_coefficients([
            a / (scale * scale),
            b / (scale * scale),
            c / (scale * scale),
            d / scale,
            e / scale,
            f,
        ])
    }

    /// Local coordinates of a world point.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.center;
        match self.kind {
            ConicKind::Parabola => Vec2::new(dot(d, self.v()), dot(d, self.u)),
            _ => Vec2::new(dot(d, self.u), dot(d, self.v())),
        }
    }

    pub(crate) fn world(&self, l: Vec2) -> Vec2 {
        match self.kind {
            ConicKind::Parabola => self.center + self.v() * l.x + self.u * l.y,
            _ => self.center + self.u * l.x + self.v() * l.y,
        }
    }

    /// `(cxx, cyy, cy, k)` of the implicit form `cxx·x² + cyy·y² + cy·y + k = 0`.
    /// The equation in the conic's own frame (the one of [`Self::local`]) as a symmetric matrix.
    pub(crate) fn quadric(&self) -> [[f64; 3]; 3] {
        let (cxx, cyy, cy, k) = self.implicit();
        [[cxx, 0.0, 0.0], [0.0, cyy, cy / 2.0], [0.0, cy / 2.0, k]]
    }

    fn implicit(&self) -> (f64, f64, f64, f64) {
        match self.kind {
            ConicKind::Ellipse => (1.0 / (self.a * self.a), 1.0 / (self.b * self.b), 0.0, -1.0),
            ConicKind::Hyperbola => (1.0 / (self.a * self.a), -1.0 / (self.b * self.b), 0.0, -1.0),
            ConicKind::Parabola => (1.0, 0.0, -4.0 * self.a, 0.0),
        }
    }

    /// Hyperbola parameters beyond this refer to the other branch (`t + OTHER_BRANCH`).
    const OTHER_BRANCH: f64 = 100.0;

    fn branch(&self, p: f64) -> (f64, f64) {
        if self.kind == ConicKind::Hyperbola && p > Self::OTHER_BRANCH / 2.0 {
            (p - Self::OTHER_BRANCH, -self.side)
        } else {
            (p, self.side)
        }
    }

    /// Parameter offsets of the separate pieces of the curve.
    fn offsets(&self) -> &'static [f64] {
        if self.kind == ConicKind::Hyperbola {
            &[0.0, Self::OTHER_BRANCH]
        } else {
            &[0.0]
        }
    }

    /// The directions in which the curve runs to infinity: those of the asymptotes, or of the axis.
    pub(crate) fn endless(&self) -> Vec<Vec2> {
        let (along, across) = (self.u * self.a, self.v() * self.b);
        match self.kind {
            ConicKind::Ellipse => Vec::new(),
            ConicKind::Hyperbola => vec![along + across, along - across],
            ConicKind::Parabola => vec![self.u],
        }
    }

    /// The point at parameter `t`.
    pub fn point(&self, t: f64) -> Vec2 {
        let l = match self.kind {
            ConicKind::Ellipse => Vec2::new(self.a * t.cos(), self.b * t.sin()),
            ConicKind::Hyperbola => {
                let (t, side) = self.branch(t);
                Vec2::new(side * self.a * t.cosh(), self.b * t.sinh())
            }
            ConicKind::Parabola => Vec2::new(t, t * t / (4.0 * self.a)),
        };
        self.world(l)
    }

    /// Parameter of the point of the curve that is angularly or orthogonally closest to `near`.
    pub fn param_of(&self, near: Vec2) -> f64 {
        let l = self.local(near);
        match self.kind {
            ConicKind::Ellipse => (l.y / self.b).atan2(l.x / self.a),
            ConicKind::Hyperbola => {
                let t = (l.y / self.b).asinh();
                if self.side * l.x < 0.0 {
                    t + Self::OTHER_BRANCH
                } else {
                    t
                }
            }
            ConicKind::Parabola => l.x,
        }
    }

    /// Parameter range of one piece of the curve, used for drawing and searches.
    fn range(&self, extra: f64) -> (f64, f64) {
        match self.kind {
            ConicKind::Ellipse => (-std::f64::consts::PI, std::f64::consts::PI),
            ConicKind::Hyperbola => (-6.0f64.max(extra), 6.0f64.max(extra)),
            ConicKind::Parabola => {
                let r = (100.0 * self.a).max(extra);
                (-r, r)
            }
        }
    }

    /// The closest point on the curve to `near`: a coarse search then local refinement.
    pub fn nearest_param(&self, near: Vec2) -> f64 {
        let (lo, hi) = self.range(if self.kind == ConicKind::Parabola {
            self.local(near).x.abs() * 1.2
        } else {
            0.0
        });
        let mut best = (f64::INFINITY, 0.0);
        for offset in self.offsets() {
            let dist = |t: f64| self.point(t + offset).distance(near);
            let mut at = lo;
            let mut at_d = f64::INFINITY;
            for i in 0..=SAMPLES {
                let t = lo + (hi - lo) * i as f64 / SAMPLES as f64;
                let d = dist(t);
                if d < at_d {
                    at = t;
                    at_d = d;
                }
            }
            let step0 = (hi - lo) / SAMPLES as f64;
            let (mut left, mut right) = (at - step0, at + step0);
            if self.kind != ConicKind::Ellipse {
                left = left.max(lo);
                right = right.min(hi);
            }
            for _ in 0..60 {
                let m1 = left + (right - left) / 3.0;
                let m2 = right - (right - left) / 3.0;
                if dist(m1) < dist(m2) {
                    right = m2;
                } else {
                    left = m1;
                }
            }
            let t = (left + right) / 2.0;
            if dist(t) < best.0 {
                best = (dist(t), t + offset);
            }
        }
        best.1
    }

    /// Direction of the tangent at parameter `t` (not normalised).
    pub fn tangent(&self, t: f64) -> Vec2 {
        let l = match self.kind {
            ConicKind::Ellipse => Vec2::new(-self.a * t.sin(), self.b * t.cos()),
            ConicKind::Hyperbola => {
                let (t, side) = self.branch(t);
                Vec2::new(side * self.a * t.sinh(), self.b * t.cosh())
            }
            ConicKind::Parabola => Vec2::new(1.0, t / (2.0 * self.a)),
        };
        match self.kind {
            ConicKind::Parabola => self.v() * l.x + self.u * l.y,
            _ => self.u * l.x + self.v() * l.y,
        }
    }

    /// The curve as a polyline: a closed loop for an ellipse, one open run for a parabola and two
    /// runs for a hyperbola, separated by a NaN point.
    pub fn samples(&self) -> Vec<Vec2> {
        let (lo, hi) = self.range(0.0);
        let mut out = Vec::new();
        for (piece, offset) in self.offsets().iter().enumerate() {
            if piece > 0 {
                out.push(Vec2::new(f64::NAN, f64::NAN));
            }
            for i in 0..=SAMPLES {
                let s = 2.0 * i as f64 / SAMPLES as f64 - 1.0;
                // Denser near the vertex for the open conics.
                let t = match self.kind {
                    ConicKind::Ellipse => lo + (hi - lo) * (i as f64 / SAMPLES as f64),
                    _ => hi * s * s.abs(),
                };
                out.push(self.point(t + offset));
            }
        }
        out
    }

    /// The whole curve as homogeneous points `(x0, x, y)`, once round over a turn: through infinity too, where
    /// `x0 = 0`, so an open conic closes up.
    pub(crate) fn homogeneous(&self, angle: f64) -> [f64; 3] {
        let (sin, cos) = angle.sin_cos();
        let (w, along, across) = match self.kind {
            ConicKind::Ellipse => (1.0, self.a * cos, self.b * sin),
            // (sec, tan) is on the unit hyperbola.
            ConicKind::Hyperbola => (cos, self.a, self.b * sin),
            // (p s², 2 p s) with s the tangent of half the angle.
            ConicKind::Parabola => (0.5 * (1.0 + cos), 0.5 * self.a * (1.0 - cos), self.a * sin),
        };
        let p = self.center * w + self.u * along + perp(self.u) * across;
        [w, p.x, p.y]
    }

    /// [`Conic::samples`] for a curve drawn at `pixels_per_unit`, with as few points as keep each chord within
    /// `tolerance_px` of the curve, and never more than [`Conic::samples`] gives. A chord of length `v·Δt` where
    /// the curve turns with radius `ρ` strays `(v·Δt)²/(8ρ)` from it: on an ellipse sampled evenly in its
    /// parameter that is at most `max(a, b)·Δt²/8`; along a hyperbola it is `a·b·Δt²/(8v)`, so the samples thin
    /// out towards the asymptotes, where it is nearly straight. A parabola keeps every sample.
    pub fn samples_at(&self, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Vec2> {
        let tolerance = tolerance_px / pixels_per_unit;
        if !(tolerance.is_finite() && tolerance > 0.0) {
            return self.samples();
        }
        match self.kind {
            ConicKind::Ellipse => {
                let count = (TAU * (self.a.max(self.b) / (8.0 * tolerance)).sqrt()).ceil();
                let count = (count as usize).clamp(MIN_SAMPLES, SAMPLES);
                (0..=count)
                    .map(|i| self.point(TAU * i as f64 / count as f64 - PI))
                    .collect()
            }
            ConicKind::Hyperbola => {
                let (_, end) = self.range(0.0);
                let mut ts = vec![0.0];
                let mut t = 0.0;
                while t < end && ts.len() <= SAMPLES / 2 {
                    let speed = (self.a * self.a * t.sinh().powi(2)
                        + self.b * self.b * t.cosh().powi(2))
                    .sqrt();
                    t = (t + (8.0 * speed * tolerance / (self.a * self.b)).sqrt()).min(end);
                    ts.push(t);
                }
                if ts.len() > SAMPLES / 2 {
                    return self.samples();
                }
                let mut out = Vec::new();
                for (piece, offset) in self.offsets().iter().enumerate() {
                    if piece > 0 {
                        out.push(Vec2::new(f64::NAN, f64::NAN));
                    }
                    let side = ts
                        .iter()
                        .rev()
                        .map(|t| -t)
                        .chain(ts.iter().skip(1).copied());
                    out.extend(side.map(|t| self.point(t + offset)));
                }
                out
            }
            ConicKind::Parabola => self.samples(),
        }
    }

    /// Intersections with the line `origin + t·direction`, sorted by `t`.
    pub fn line_hits(&self, origin: Vec2, direction: Vec2) -> Vec<f64> {
        let (cxx, cyy, cy, k) = self.implicit();
        let o = self.local(origin);
        let d = self.local(direction + self.center);
        let qa = cxx * d.x * d.x + cyy * d.y * d.y;
        let qb = 2.0 * (cxx * o.x * d.x + cyy * o.y * d.y) + cy * d.y;
        let qc = cxx * o.x * o.x + cyy * o.y * o.y + cy * o.y + k;
        let scale = qa.abs().max(qb.abs()).max(qc.abs()).max(1e-300);
        let mut roots = if qa.abs() <= 1e-12 * scale {
            if qb.abs() <= 1e-12 * scale {
                Vec::new()
            } else {
                vec![-qc / qb]
            }
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < -1e-12 * scale * scale {
                Vec::new()
            } else {
                let root = disc.max(0.0).sqrt();
                vec![(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)]
            }
        };
        roots.sort_by(f64::total_cmp);
        roots
    }

    /// Points where this conic meets the zero set of `other` (a continuous implicit function),
    /// ordered along this conic. Crossings are found by sign changes along a fine sampling and
    /// refined by bisection; places where `other` only touches this conic (a double root) are
    /// found as local minima of `|other|` that reach zero.
    pub fn cross(&self, other: &dyn Fn(Vec2) -> f64, accept: &dyn Fn(Vec2) -> bool) -> Vec<Vec2> {
        const STEPS: usize = 2000;
        let (lo, hi) = self.range(0.0);
        let at = |i: usize| lo + (hi - lo) * i as f64 / STEPS as f64;
        let mut out: Vec<Vec2> = Vec::new();
        let push = |p: Vec2, out: &mut Vec<Vec2>| {
            if accept(p) && out.iter().all(|q| q.distance(p) > 1e-7) {
                out.push(p);
            }
        };
        for offset in self.offsets() {
            let f = |t: f64| other(self.point(t + offset));
            let values: Vec<f64> = (0..=STEPS).map(|i| f(at(i))).collect();
            for i in 1..=STEPS {
                let (prev, next) = (values[i - 1], values[i]);
                if prev == 0.0 && i == 1 || (prev < 0.0) != (next < 0.0) && prev != 0.0 {
                    let (mut a, mut b) = (at(i - 1), at(i));
                    let sign = prev < 0.0;
                    for _ in 0..80 {
                        let m = (a + b) / 2.0;
                        if (f(m) < 0.0) == sign {
                            a = m;
                        } else {
                            b = m;
                        }
                    }
                    push(self.point((a + b) / 2.0 + offset), &mut out);
                }
            }
            // Touching points: no sign change, but |f| dips to zero.
            for i in 1..STEPS {
                let (p, c, n) = (values[i - 1], values[i], values[i + 1]);
                let same_sign = (p < 0.0) == (c < 0.0) && (c < 0.0) == (n < 0.0);
                if same_sign && c.abs() <= p.abs() && c.abs() <= n.abs() {
                    let (mut a, mut b) = (at(i - 1), at(i + 1));
                    for _ in 0..100 {
                        let m1 = a + (b - a) / 3.0;
                        let m2 = b - (b - a) / 3.0;
                        if f(m1).abs() < f(m2).abs() {
                            b = m2;
                        } else {
                            a = m1;
                        }
                    }
                    let t = (a + b) / 2.0;
                    if f(t).abs() < 1e-9 {
                        push(self.point(t + offset), &mut out);
                    }
                }
            }
        }
        out
    }

    /// Implicit-equation residual normalised by the curve's size: zero on the curve.
    pub fn value(&self, p: Vec2) -> f64 {
        let (cxx, cyy, cy, k) = self.implicit();
        let l = self.local(p);
        let v = cxx * l.x * l.x + cyy * l.y * l.y + cy * l.y + k;
        match self.kind {
            ConicKind::Parabola => v / (4.0 * self.a),
            _ => v * self.a.min(self.b),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homogeneous_points_are_on_the_whole_curve_through_infinity() {
        // An ellipse, a hyperbola and a parabola, all turned and off the origin.
        for (co, infinite) in [
            ([5.0, 4.0, 8.0, 3.0, -2.0, -9.0], 0),
            ([1.0, 6.0, -2.0, 1.0, 4.0, -7.0], 2),
            ([1.0, 2.0, 1.0, 3.0, -5.0, -2.0], 1),
        ] {
            let conic = Conic::from_coefficients(co).unwrap();
            let mut signs = 0;
            let mut last = conic.homogeneous(0.01)[0];
            for i in 1..=720 {
                let [w, x, y] = conic.homogeneous(0.01 + TAU * f64::from(i) / 720.0);
                let form = co[0] * x * x
                    + co[1] * x * y
                    + co[2] * y * y
                    + (co[3] * x + co[4] * y + co[5] * w) * w;
                assert!(form.abs() < 1e-9 * (1.0 + x * x + y * y), "{co:?}: {form}");
                signs += u32::from(
                    w * last < 0.0
                        || w.abs() < 1e-3
                            && conic.kind == ConicKind::Parabola
                            && last.abs() >= 1e-3,
                );
                last = w;
            }
            assert_eq!(signs, infinite, "{co:?}");
        }
    }

    #[test]
    fn samples_for_the_screen_stay_within_the_tolerance_with_fewer_points() {
        // An ellipse x²/25 + y²/16 = 1, and the hyperbola x²/4 − y² = 1.
        let ellipse = Conic::from_coefficients([16.0, 0.0, 25.0, 0.0, 0.0, -400.0]).unwrap();
        let hyperbola = Conic::from_coefficients([1.0, 0.0, -4.0, 0.0, 0.0, -4.0]).unwrap();
        // Drawn large, the ellipse needs as many samples as it ever gets.
        for (conic, ppu, fewer) in [
            (&ellipse, 50.0, true),
            (&ellipse, 400.0, false),
            (&hyperbola, 50.0, true),
        ] {
            let (tolerance_px, run) = (0.25, conic.samples_at(ppu, 0.25));
            assert!(
                !fewer || run.len() < conic.samples().len() / 2,
                "{} samples",
                run.len()
            );
            let worst = run
                .windows(2)
                .filter(|w| w[0].is_finite() && w[1].is_finite())
                .map(|w| {
                    let middle = (w[0] + w[1]) * 0.5;
                    middle.distance(conic.point(conic.nearest_param(middle)))
                })
                .fold(0.0, f64::max);
            assert!(
                worst * ppu <= tolerance_px * 1.05,
                "strays {} px",
                worst * ppu
            );
        }
        assert_eq!(
            hyperbola
                .samples_at(50.0, 0.25)
                .iter()
                .filter(|p| !p.is_finite())
                .count(),
            1
        );
    }

    #[test]
    fn ellipse_points_satisfy_the_focal_sum() {
        let (f1, f2, t) = (
            Vec2::new(-3.0, 0.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(0.0, 4.0),
        );
        let e = Conic::ellipse(f1, f2, t).unwrap();
        assert!((e.a - 5.0).abs() < 1e-12 && (e.b - 4.0).abs() < 1e-12);
        for p in e.samples() {
            assert!((p.distance(f1) + p.distance(f2) - 10.0).abs() < 1e-9);
        }
        assert!(Conic::ellipse(f1, f2, Vec2::new(0.0, 0.0)).is_none());
        assert!(Conic::ellipse(f1, f2, Vec2::new(1.0, 0.0)).is_none());
    }

    #[test]
    fn hyperbola_and_parabola_keep_their_defining_property() {
        let (f1, f2, t) = (
            Vec2::new(-5.0, 0.0),
            Vec2::new(5.0, 0.0),
            Vec2::new(4.0, 0.0),
        );
        let h = Conic::hyperbola(f1, f2, t).unwrap();
        let samples = h.samples();
        assert!(samples.iter().any(|p| p.x.is_nan()), "two branches");
        for p in samples.iter().filter(|p| p.x.is_finite()) {
            assert!(((p.distance(f1) - p.distance(f2)).abs() - 8.0).abs() < 1e-6);
        }
        // Points can be put on either branch.
        let far = h.nearest_param(Vec2::new(-4.5, 1.0));
        assert!(h.point(far).x < 0.0 && h.value(h.point(far)).abs() < 1e-9);
        let focus = Vec2::new(0.0, 1.0);
        let (d1, d2) = (Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0));
        let p = Conic::parabola(focus, d1, d2).unwrap();
        for q in p.samples() {
            assert!((q.distance(focus) - (q.y + 1.0).abs()).abs() < 1e-6);
        }
        assert!(Conic::parabola(Vec2::new(0.0, -1.0), d1, d2).is_none());
    }

    #[test]
    fn conics_cross_each_other_and_circles() {
        let e = Conic::ellipse(
            Vec2::new(-3.0, 0.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(0.0, 4.0),
        )
        .unwrap();
        let h = Conic::hyperbola(
            Vec2::new(-5.0, 0.0),
            Vec2::new(5.0, 0.0),
            Vec2::new(4.0, 0.0),
        )
        .unwrap();
        let hits = e.cross(&|p| h.value(p), &|_| true);
        assert_eq!(hits.len(), 4, "{hits:?}");
        for p in &hits {
            assert!(e.value(*p).abs() < 1e-9 && h.value(*p).abs() < 1e-9);
        }
        let circle = |p: Vec2| p.distance(Vec2::new(0.0, 0.0)) - 4.5;
        assert_eq!(e.cross(&circle, &|_| true).len(), 4);
    }

    #[test]
    fn general_conics_are_classified_and_fitted() {
        // x²/25 + y²/16 = 1, scaled by 400.
        let e = Conic::from_coefficients([16.0, 0.0, 25.0, 0.0, 0.0, -400.0]).unwrap();
        assert_eq!(e.kind, ConicKind::Ellipse);
        assert!((e.a - 5.0).abs() < 1e-9 && (e.b - 4.0).abs() < 1e-9);
        // x² − y² = 1 is a hyperbola; y = x² a parabola; x² + y² = −1 is empty; xy = 0 degenerate.
        assert_eq!(
            Conic::from_coefficients([1.0, 0.0, -1.0, 0.0, 0.0, -1.0])
                .unwrap()
                .kind,
            ConicKind::Hyperbola
        );
        let p = Conic::from_coefficients([1.0, 0.0, 0.0, 0.0, -1.0, 0.0]).unwrap();
        assert_eq!(p.kind, ConicKind::Parabola);
        assert!((p.a - 0.25).abs() < 1e-9 && p.u.y > 0.9);
        assert!(Conic::from_coefficients([1.0, 0.0, 1.0, 0.0, 0.0, 1.0]).is_none());
        assert!(Conic::from_coefficients([0.0, 1.0, 0.0, 0.0, 0.0, 0.0]).is_none());
        // Five points of a rotated ellipse are reproduced.
        let src = Conic::ellipse(
            Vec2::new(-1.0, -2.0),
            Vec2::new(3.0, 1.0),
            Vec2::new(0.0, 4.0),
        )
        .unwrap();
        let pts: Vec<Vec2> = [0.3, 1.4, 2.5, 3.9, 5.2]
            .iter()
            .map(|t| src.point(*t))
            .collect();
        let fit = Conic::through_points(&pts).unwrap();
        assert_eq!(fit.kind, ConicKind::Ellipse);
        assert!((fit.a - src.a).abs() < 1e-6 && (fit.b - src.b).abs() < 1e-6);
        for q in &pts {
            assert!(fit.value(*q).abs() < 1e-8);
        }
        // Three collinear points give no conic.
        let line = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 5.0),
        ];
        assert!(Conic::through_points(&line).is_none());
    }

    #[test]
    fn touching_curves_are_found_as_double_roots() {
        let e = Conic::ellipse(
            Vec2::new(-3.0, 0.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(0.0, 4.0),
        )
        .unwrap();
        // The circle of radius 4 touches the ellipse at its two co-vertices.
        let hits = e.cross(&|p| p.distance(Vec2::new(0.0, 0.0)) - 4.0, &|_| true);
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert!(hits
            .iter()
            .all(|p| p.x.abs() < 1e-3 && (p.y.abs() - 4.0).abs() < 1e-6));
    }

    #[test]
    fn nearest_point_line_hits_and_tangent() {
        let e = Conic::ellipse(
            Vec2::new(-3.0, 0.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(0.0, 4.0),
        )
        .unwrap();
        let t = e.nearest_param(Vec2::new(10.0, 0.1));
        assert!(e.point(t).distance(Vec2::new(5.0, 0.0)) < 0.05);
        let hits = e.line_hits(Vec2::new(-10.0, 0.0), Vec2::new(1.0, 0.0));
        assert_eq!(hits.len(), 2);
        assert!((hits[0] - 5.0).abs() < 1e-9 && (hits[1] - 15.0).abs() < 1e-9);
        let top = e.tangent(std::f64::consts::FRAC_PI_2);
        assert!(top.y.abs() < 1e-9 && top.x < 0.0);
        assert!(e.value(Vec2::new(5.0, 0.0)).abs() < 1e-12);
        let h = Conic::hyperbola(
            Vec2::new(-5.0, 0.0),
            Vec2::new(5.0, 0.0),
            Vec2::new(4.0, 0.0),
        )
        .unwrap();
        assert_eq!(
            h.line_hits(Vec2::new(-10.0, 0.0), Vec2::new(1.0, 0.0))
                .len(),
            2
        );
    }
}
