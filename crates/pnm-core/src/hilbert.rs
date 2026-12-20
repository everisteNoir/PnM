//! Hilbert and Funk geometry: the inside of a convex domain, measured by cross-ratios.
//!
//! Lines are the chords of the domain. For two points `a`, `b` inside, let the line through them leave the
//! domain at `a⁻` behind `a` and at `b⁺` beyond `b`. The Hilbert distance is `½ ln((|a b⁺|·|b a⁻|) / (|a a⁻|·|b b⁺|))`;
//! the Funk distance, which is not symmetric, is `ln(|a b⁺| / |b b⁺|)`. In a disk the Hilbert distance is the
//! distance of the Klein model of the hyperbolic plane (curvature −1); in a triangle or a polygon it is a
//! geometry of its own, flat in places and with circles that are polygons.

use crate::Vec2;
use std::f64::consts::{FRAC_PI_2, TAU};

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// The domain: a convex polygon (anticlockwise) or the unit disk.
#[derive(Debug, Clone, PartialEq)]
pub enum Domain {
    Polygon(Vec<Vec2>),
    Disk,
}

/// Bisection steps for the distances solved along a ray.
const STEPS: usize = 64;

impl Domain {
    /// The regular polygon with `n` corners on the unit circle, one of them at the top.
    pub fn regular(n: usize) -> Self {
        Self::Polygon(
            (0..n)
                .map(|i| {
                    let a = FRAC_PI_2 + TAU * i as f64 / n as f64;
                    Vec2::new(a.cos(), a.sin())
                })
                .collect(),
        )
    }

    /// Whether `p` is strictly inside.
    pub fn inside(&self, p: Vec2) -> bool {
        if !p.is_finite() {
            return false;
        }
        match self {
            Self::Disk => p.x * p.x + p.y * p.y < 1.0,
            Self::Polygon(c) => {
                (0..c.len()).all(|i| cross(c[(i + 1) % c.len()] - c[i], p - c[i]) > 0.0)
            }
        }
    }

    /// Where the line `p + t d` leaves the domain, `(t⁻, t⁺)` with `t⁻ < 0 < t⁺`, for `p` inside.
    pub fn exits(&self, p: Vec2, d: Vec2) -> Option<(f64, f64)> {
        if !self.inside(p) || (d.length().is_nan() || d.length() <= 0.0) {
            return None;
        }
        match self {
            Self::Disk => {
                let (a, b, c) = (
                    d.x * d.x + d.y * d.y,
                    2.0 * (p.x * d.x + p.y * d.y),
                    p.x * p.x + p.y * p.y - 1.0,
                );
                let root = (b * b - 4.0 * a * c).sqrt();
                Some(((-b - root) / (2.0 * a), (-b + root) / (2.0 * a)))
            }
            Self::Polygon(c) => {
                let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
                for i in 0..c.len() {
                    let (a, b) = (c[i], c[(i + 1) % c.len()]);
                    // Inside the edge's half-plane: cross(b − a, p + t d − a) > 0.
                    let (base, rate) = (cross(b - a, p - a), cross(b - a, d));
                    if rate.abs() <= 0.0 {
                        continue;
                    }
                    let t = -base / rate;
                    if rate > 0.0 {
                        lo = lo.max(t);
                    } else {
                        hi = hi.min(t);
                    }
                }
                (lo < 0.0 && hi > 0.0 && lo.is_finite() && hi.is_finite()).then_some((lo, hi))
            }
        }
    }

    /// The distance from `a` to `b`: Hilbert's, or Funk's when `funk`. `None` unless both are inside.
    pub fn distance(&self, a: Vec2, b: Vec2, funk: bool) -> Option<f64> {
        if !self.inside(b) {
            return None;
        }
        let d = b - a;
        if d.length() == 0.0 {
            return self.inside(a).then_some(0.0);
        }
        // `b` is at `t = 1` on the line from `a`.
        let (lo, hi) = self.exits(a, d)?;
        if hi <= 1.0 {
            return None;
        }
        let value = if funk {
            (hi / (hi - 1.0)).ln()
        } else {
            0.5 * ((hi * (1.0 - lo)) / (-lo * (hi - 1.0))).ln()
        };
        value.is_finite().then_some(value)
    }

    /// The point at distance `r` from `c` along the direction `u`: the distance only grows towards the edge.
    pub fn along(&self, c: Vec2, u: Vec2, r: f64, funk: bool) -> Option<Vec2> {
        let (_, hi) = self.exits(c, u)?;
        if (r.is_nan() || r < 0.0) || !r.is_finite() {
            return None;
        }
        let (mut lo, mut top) = (0.0, hi);
        for _ in 0..STEPS {
            let mid = (lo + top) * 0.5;
            match self.distance(c, c + u * mid, funk) {
                Some(d) if d < r => lo = mid,
                _ => top = mid,
            }
        }
        let p = c + u * ((lo + top) * 0.5);
        self.inside(p).then_some(p)
    }

    /// The point halfway from `a` to `b` along their chord.
    pub fn midpoint(&self, a: Vec2, b: Vec2, funk: bool) -> Option<Vec2> {
        let whole = self.distance(a, b, funk)?;
        self.along(a, b - a, whole / 2.0, funk)
    }

    /// The circle about `c` through `t` (for Funk, the points the distance from `c` reaches), as a closed
    /// polyline of `count` steps.
    pub fn circle(&self, c: Vec2, r: f64, count: usize) -> Option<Vec<Vec2>> {
        self.circle_funk(c, r, count, false)
    }

    pub fn circle_funk(&self, c: Vec2, r: f64, count: usize, funk: bool) -> Option<Vec<Vec2>> {
        if !self.inside(c) || (r.is_nan() || r <= 0.0) {
            return None;
        }
        let mut out = Vec::with_capacity(count + 1);
        for i in 0..count {
            let a = TAU * i as f64 / count as f64;
            out.push(self.along(c, Vec2::new(a.cos(), a.sin()), r, funk)?);
        }
        out.push(out[0]);
        Some(out)
    }

    /// The boundary as a closed polyline.
    pub fn outline(&self) -> Vec<Vec2> {
        match self {
            Self::Polygon(c) => {
                let mut out = c.clone();
                out.push(c[0]);
                out
            }
            Self::Disk => (0..=256)
                .map(|i| {
                    let a = TAU * f64::from(i) / 256.0;
                    Vec2::new(a.cos(), a.sin())
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyperbolic::DiskPoint;

    #[test]
    fn in_the_disk_hilbert_is_the_klein_model() {
        let (a, b) = (Vec2::new(0.2, -0.3), Vec2::new(-0.5, 0.6));
        let hilbert = Domain::Disk.distance(a, b, false).unwrap();
        // The Klein point p is the Poincaré point p / (1 + √(1 − |p|²)).
        let poincare = |p: Vec2| p * (1.0 / (1.0 + (1.0 - p.x * p.x - p.y * p.y).sqrt()));
        let hyperbolic = DiskPoint::new(poincare(a))
            .unwrap()
            .distance(DiskPoint::new(poincare(b)).unwrap());
        assert!(
            (hilbert - hyperbolic).abs() < 1e-9,
            "{hilbert} {hyperbolic}"
        );
    }

    #[test]
    fn hilbert_is_symmetric_and_funk_is_not() {
        let tri = Domain::regular(3);
        let (a, b) = (Vec2::new(0.0, 0.1), Vec2::new(0.3, -0.2));
        let (ab, ba) = (
            tri.distance(a, b, false).unwrap(),
            tri.distance(b, a, false).unwrap(),
        );
        assert!((ab - ba).abs() < 1e-12);
        let (fab, fba) = (
            tri.distance(a, b, true).unwrap(),
            tri.distance(b, a, true).unwrap(),
        );
        assert!((fab - fba).abs() > 1e-3);
        // Hilbert's distance is the mean of the two Funk distances.
        assert!((ab - (fab + fba) / 2.0).abs() < 1e-12);
        assert!(tri.distance(a, Vec2::new(3.0, 0.0), false).is_none());
    }

    #[test]
    fn circles_and_midpoints_keep_their_distances() {
        for domain in [
            Domain::Disk,
            Domain::regular(3),
            Domain::regular(4),
            Domain::regular(6),
        ] {
            let c = Vec2::new(0.1, 0.05);
            for p in domain.circle(c, 0.8, 48).unwrap() {
                assert!((domain.distance(c, p, false).unwrap() - 0.8).abs() < 1e-9);
            }
            let (a, b) = (Vec2::new(-0.3, 0.1), Vec2::new(0.35, -0.2));
            let m = domain.midpoint(a, b, false).unwrap();
            let (am, mb) = (
                domain.distance(a, m, false).unwrap(),
                domain.distance(m, b, false).unwrap(),
            );
            assert!((am - mb).abs() < 1e-9);
            assert!(cross(b - a, m - a).abs() < 1e-12);
        }
    }
}
