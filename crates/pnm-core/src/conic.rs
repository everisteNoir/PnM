//! Conic sections defined by points: ellipses and hyperbolas by two foci and a point on the curve,
//! parabolas by a focus and a directrix. A conic is stored in its own frame: `local = (x, y)` with
//! `x` along `u` and `y` along its perpendicular `v` (for a parabola `x` runs along `v` and `y`
//! along the axis `u`, so the curve is `y = x² / 4p`).

use crate::Vec2;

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

    /// Local coordinates of a world point.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.center;
        match self.kind {
            ConicKind::Parabola => Vec2::new(dot(d, self.v()), dot(d, self.u)),
            _ => Vec2::new(dot(d, self.u), dot(d, self.v())),
        }
    }

    fn world(&self, l: Vec2) -> Vec2 {
        match self.kind {
            ConicKind::Parabola => self.center + self.v() * l.x + self.u * l.y,
            _ => self.center + self.u * l.x + self.v() * l.y,
        }
    }

    /// `(cxx, cyy, cy, k)` of the implicit form `cxx·x² + cyy·y² + cy·y + k = 0`.
    fn implicit(&self) -> (f64, f64, f64, f64) {
        match self.kind {
            ConicKind::Ellipse => (1.0 / (self.a * self.a), 1.0 / (self.b * self.b), 0.0, -1.0),
            ConicKind::Hyperbola => (1.0 / (self.a * self.a), -1.0 / (self.b * self.b), 0.0, -1.0),
            ConicKind::Parabola => (1.0, 0.0, -4.0 * self.a, 0.0),
        }
    }

    /// The point at parameter `t`.
    pub fn point(&self, t: f64) -> Vec2 {
        let l = match self.kind {
            ConicKind::Ellipse => Vec2::new(self.a * t.cos(), self.b * t.sin()),
            ConicKind::Hyperbola => Vec2::new(self.side * self.a * t.cosh(), self.b * t.sinh()),
            ConicKind::Parabola => Vec2::new(t, t * t / (4.0 * self.a)),
        };
        self.world(l)
    }

    /// Parameter of the point of the curve that is angularly or orthogonally closest to `near`.
    pub fn param_of(&self, near: Vec2) -> f64 {
        let l = self.local(near);
        match self.kind {
            ConicKind::Ellipse => (l.y / self.b).atan2(l.x / self.a),
            ConicKind::Hyperbola => (l.y / self.b).asinh(),
            ConicKind::Parabola => l.x,
        }
    }

    /// Parameter range used for drawing and nearest-point searches.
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
        let guess = self.param_of(near);
        let (lo, hi) = self.range(if self.kind == ConicKind::Parabola {
            self.local(near).x.abs() * 1.2
        } else {
            0.0
        });
        let dist = |t: f64| self.point(t).distance(near);
        let mut best = guess.clamp(lo, hi);
        let mut best_d = dist(best);
        for i in 0..=SAMPLES {
            let t = lo + (hi - lo) * i as f64 / SAMPLES as f64;
            let d = dist(t);
            if d < best_d {
                best = t;
                best_d = d;
            }
        }
        let step0 = (hi - lo) / SAMPLES as f64;
        let (mut left, mut right) = (best - step0, best + step0);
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
        (left + right) / 2.0
    }

    /// Direction of the tangent at parameter `t` (not normalised).
    pub fn tangent(&self, t: f64) -> Vec2 {
        let l = match self.kind {
            ConicKind::Ellipse => Vec2::new(-self.a * t.sin(), self.b * t.cos()),
            ConicKind::Hyperbola => Vec2::new(self.side * self.a * t.sinh(), self.b * t.cosh()),
            ConicKind::Parabola => Vec2::new(1.0, t / (2.0 * self.a)),
        };
        match self.kind {
            ConicKind::Parabola => self.v() * l.x + self.u * l.y,
            _ => self.u * l.x + self.v() * l.y,
        }
    }

    /// The curve as a polyline (a closed loop for an ellipse, the drawn branch otherwise).
    pub fn samples(&self) -> Vec<Vec2> {
        let (lo, hi) = self.range(0.0);
        (0..=SAMPLES)
            .map(|i| {
                let s = 2.0 * i as f64 / SAMPLES as f64 - 1.0;
                // Denser near the vertex for the open conics.
                let t = match self.kind {
                    ConicKind::Ellipse => lo + (hi - lo) * (i as f64 / SAMPLES as f64),
                    _ => hi * s * s.abs(),
                };
                self.point(t)
            })
            .collect()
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
        if self.kind == ConicKind::Hyperbola {
            roots.retain(|t| self.side * (o.x + t * d.x) > 0.0);
        }
        roots.sort_by(f64::total_cmp);
        roots
    }

    /// True when `p` is on the drawn part (always, except for the far branch of a hyperbola).
    pub fn on_branch(&self, p: Vec2) -> bool {
        self.kind != ConicKind::Hyperbola || self.side * self.local(p).x > 0.0
    }

    /// Points where this conic meets the zero set of `other` (a continuous implicit function),
    /// ordered along this conic. Crossings are found by sign changes along a fine sampling and
    /// refined by bisection, so a curve that only touches this one is not detected.
    pub fn cross(&self, other: &dyn Fn(Vec2) -> f64, accept: &dyn Fn(Vec2) -> bool) -> Vec<Vec2> {
        const STEPS: usize = 2000;
        let (lo, hi) = self.range(0.0);
        let at = |i: usize| lo + (hi - lo) * i as f64 / STEPS as f64;
        let mut out = Vec::new();
        let mut prev = other(self.point(lo));
        for i in 1..=STEPS {
            let next = other(self.point(at(i)));
            if prev == 0.0 && i == 1 || (prev < 0.0) != (next < 0.0) && prev != 0.0 {
                let (mut a, mut b) = (at(i - 1), at(i));
                let sign = prev < 0.0;
                for _ in 0..80 {
                    let m = (a + b) / 2.0;
                    if (other(self.point(m)) < 0.0) == sign {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                let p = self.point((a + b) / 2.0);
                if accept(p) && out.last().is_none_or(|q: &Vec2| q.distance(p) > 1e-9) {
                    out.push(p);
                }
            }
            prev = next;
        }
        // A closed curve's seam would report its start twice.
        if self.kind == ConicKind::Ellipse
            && out.len() > 1
            && out[0].distance(out[out.len() - 1]) < 1e-9
        {
            out.pop();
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
        for p in h.samples() {
            assert!(((p.distance(f1) - p.distance(f2)).abs() - 8.0).abs() < 1e-6);
            assert!(p.x > 0.0);
        }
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
        let hits = e.cross(&|p| h.value(p), &|p| h.on_branch(p));
        assert_eq!(hits.len(), 2, "{hits:?}");
        for p in &hits {
            assert!(p.x > 0.0 && e.value(*p).abs() < 1e-9 && h.value(*p).abs() < 1e-9);
        }
        let circle = |p: Vec2| p.distance(Vec2::new(0.0, 0.0)) - 4.5;
        assert_eq!(e.cross(&circle, &|_| true).len(), 4);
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
            1
        );
    }
}
