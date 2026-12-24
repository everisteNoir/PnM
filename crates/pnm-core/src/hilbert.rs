//! Hilbert and Funk geometry: the inside of a convex domain, measured by cross-ratios.
//!
//! Lines are the chords of the domain. For two points `a`, `b` inside, let the line through them leave the
//! domain at `a⁻` behind `a` and at `b⁺` beyond `b`. The Hilbert distance is `½ ln((|a b⁺|·|b a⁻|) / (|a a⁻|·|b b⁺|))`;
//! the Funk distance, which is not symmetric, is `ln(|a b⁺| / |b b⁺|)`. In a disk the Hilbert distance is the
//! distance of the Klein model of the hyperbolic plane (curvature −1); in a triangle or a polygon it is a
//! geometry of its own, flat in places and with circles that are polygons.

use crate::norm::{between, centroid};
use crate::{Vec2, PARAMETER_TOLERANCE};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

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

/// How much of a distance is Funk's from the first point to the second; the rest is Funk's the other way. Hilbert's
/// distance is the mean of both.
pub const HILBERT: f64 = 0.5;
pub const FUNK: f64 = 1.0;
/// Most lines of a net on either side of the middle.
const MOST_LINES: i32 = 200;

/// The circle of radius `r` about `c` as a closed polyline, from the rays of [`Domain::rays`]; `None` where it is too near to
/// the edge to be told from it.
pub fn ring(c: Vec2, rays: &[(Vec2, f64, f64)], r: f64, forward: f64) -> Option<Vec<Vec2>> {
    let mut out = Vec::with_capacity(rays.len() + 1);
    for &(u, behind, ahead) in rays {
        let t = reach(behind, ahead, r, forward);
        if t.is_nan() || t >= ahead {
            return None;
        }
        out.push(c + u * t);
    }
    out.push(*out.first()?);
    Some(out)
}

/// The distance to the point `t` along a line that leaves the domain `behind` and `ahead` of its start.
fn span(behind: f64, ahead: f64, t: f64, forward: f64) -> f64 {
    forward * (ahead / (ahead - t)).ln() + (1.0 - forward) * ((t + behind) / behind).ln()
}

/// How far along such a line the point at distance `r` lies: the inverse of [`span`].
pub fn reach(behind: f64, ahead: f64, r: f64, forward: f64) -> f64 {
    if forward == FUNK {
        return -ahead * (-r).exp_m1();
    }
    if forward == HILBERT {
        return ahead * behind / ((ahead + behind) / (2.0 * r).exp_m1() + behind);
    }
    // Newton's steps, kept between the bounds found so far.
    let (mut low, mut high) = (0.0, ahead);
    let mut t = reach(behind, ahead, r, HILBERT);
    for _ in 0..STEPS {
        let d = span(behind, ahead, t, forward);
        if d < r {
            low = t;
        } else {
            high = t;
        }
        let steep = forward / (ahead - t) + (1.0 - forward) / (t + behind);
        let next = t - (d - r) / steep;
        if next > low && next < high {
            if (next - t).abs() <= f64::EPSILON * ahead {
                return next;
            }
            t = next;
        } else {
            t = (low + high) * 0.5;
            if t == low || t == high {
                // So far out that no number lies before the edge.
                return high;
            }
        }
    }
    t
}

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

    /// The distance from `a` to `b`, [`HILBERT`]'s or [`FUNK`]'s. `None` unless both are inside.
    pub fn distance(&self, a: Vec2, b: Vec2, forward: f64) -> Option<f64> {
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
        let value = forward * (hi / (hi - 1.0)).ln() + (1.0 - forward) * ((1.0 - lo) / -lo).ln();
        value.is_finite().then_some(value)
    }

    /// The point at distance `r` from `c` along the direction `u`: the distance only grows towards the edge.
    pub fn along(&self, c: Vec2, u: Vec2, r: f64, forward: f64) -> Option<Vec2> {
        let (lo, hi) = self.exits(c, u)?;
        if (r.is_nan() || r < 0.0) || !r.is_finite() {
            return None;
        }
        let t = reach(-lo, hi, r, forward);
        let p = c + u * t;
        (t < hi && self.inside(p)).then_some(p)
    }

    /// The point halfway from `a` to `b` along their chord.
    pub fn midpoint(&self, a: Vec2, b: Vec2, forward: f64) -> Option<Vec2> {
        let whole = self.distance(a, b, forward)?;
        self.along(a, b - a, whole / 2.0, forward)
    }

    /// The rays from `c` along which the circles about it are computed, as `(direction, how far to the edge behind, and
    /// ahead)`. `None` unless it is inside.
    pub fn rays(&self, c: Vec2, count: usize, forward: f64) -> Option<Vec<(Vec2, f64, f64)>> {
        self.directions(c, count, forward)
            .into_iter()
            .map(|a| self.ray(c, a))
            .collect()
    }

    /// One of them, in the direction of the angle `a`.
    pub fn ray(&self, c: Vec2, a: f64) -> Option<(Vec2, f64, f64)> {
        let u = Vec2::new(a.cos(), a.sin());
        self.exits(c, u).map(|(lo, hi)| (u, -lo, hi))
    }

    /// The directions of those rays: `count` of them, and those in which it may have a
    /// corner, which lie on the lines through the corners of the domain. Between those the circles of Hilbert and of Funk
    /// are straight, as each distance there is a ratio of two linear functions, so nothing else is needed.
    fn directions(&self, c: Vec2, count: usize, forward: f64) -> Vec<f64> {
        let even = (0..count).map(|i| TAU * i as f64 / count as f64);
        let Self::Polygon(corners) = self else {
            return even.collect();
        };
        if 2 * corners.len() >= count {
            return even.collect();
        }
        let mut out: Vec<f64> = corners
            .iter()
            .map(|p| (p.y - c.y).atan2(p.x - c.x).rem_euclid(TAU))
            .flat_map(|a| [a, (a + PI).rem_euclid(TAU)])
            .collect();
        if forward != HILBERT && forward != FUNK {
            out.extend(even);
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| *a - *b < PARAMETER_TOLERANCE);
        out
    }

    /// The circle about `c` of radius `r` (for Funk, the points at that distance from `c`), as a closed polyline of at
    /// most about `count` steps, exact where it has straight sides.
    pub fn circle(&self, c: Vec2, r: f64, count: usize, forward: f64) -> Option<Vec<Vec2>> {
        if !self.inside(c) || (r.is_nan() || r <= 0.0) {
            return None;
        }
        ring(c, &self.rays(c, count, forward)?, r, forward)
            .filter(|out| out.iter().all(|p| self.inside(*p)))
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

    /// The domain a share of the way from this one to another; convex, like both, and it holds what both hold.
    pub fn towards(&self, other: &Self, share: f64) -> Self {
        if self == other {
            return self.clone();
        }
        let shape = |d: &Self| {
            let mut out = d.outline();
            out.pop();
            out
        };
        Self::Polygon(between(&shape(self), &shape(other), share))
    }

    /// The middle of the domain, its centre of area.
    pub fn middle(&self) -> Vec2 {
        match self {
            Self::Disk => Vec2::ZERO,
            Self::Polygon(c) => centroid(c).unwrap_or(c[0]),
        }
    }

    /// The lines across the domain at right angles to the axis `n` (a unit vector) that follow one another at the distance
    /// `step`, from the one through its middle: those whose place on the axis lies between `low` and `high`, as `(order, gap
    /// to the one before, start, end)`. They crowd without end towards the edge, and stop where the gap is under `least`.
    pub fn net(
        &self,
        n: Vec2,
        (low, high): (f64, f64),
        step: f64,
        least: f64,
        forward: f64,
    ) -> Vec<(i32, f64, Vec2, Vec2)> {
        let along = |p: Vec2| p.x * n.x + p.y * n.y;
        let edge = self.outline();
        let far = |sign: f64| {
            edge.iter()
                .map(|p| sign * along(*p))
                .fold(f64::MIN, f64::max)
        };
        let middle = along(self.middle());
        let (behind, ahead) = (far(-1.0) + middle, far(1.0) - middle);
        let mut out = Vec::new();
        for (sign, behind, ahead, from, to) in [
            (1.0, behind, ahead, low - middle, high - middle),
            (-1.0, ahead, behind, middle - high, middle - low),
        ] {
            if to < 0.0 || from >= ahead {
                continue;
            }
            // The middle line belongs to the first side.
            let first = if from > 0.0 {
                (span(behind, ahead, from, forward) / step).ceil().max(1.0) as i32
            } else {
                i32::from(sign < 0.0)
            };
            let place = |k: i32| reach(behind, ahead, f64::from(k) * step, forward);
            let mut last = if first > 0 { place(first - 1) } else { 0.0 };
            for k in first..first.saturating_add(MOST_LINES) {
                let t = place(k);
                let gap = if k == 0 { f64::INFINITY } else { t - last };
                if t > to || gap.is_nan() || gap < least {
                    break;
                }
                last = t;
                let at = middle + sign * t;
                let ends: Vec<Vec2> = edge
                    .windows(2)
                    .filter_map(|w| {
                        let (a, b) = (along(w[0]) - at, along(w[1]) - at);
                        ((a < 0.0) != (b < 0.0)).then(|| w[0] + (w[1] - w[0]) * (a / (a - b)))
                    })
                    .collect();
                if let [a, b] = ends[..] {
                    out.push((k, gap, a, b));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyperbolic::DiskPoint;

    #[test]
    fn in_the_disk_hilbert_is_the_klein_model() {
        let (a, b) = (Vec2::new(0.2, -0.3), Vec2::new(-0.5, 0.6));
        let hilbert = Domain::Disk.distance(a, b, HILBERT).unwrap();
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
            tri.distance(a, b, HILBERT).unwrap(),
            tri.distance(b, a, HILBERT).unwrap(),
        );
        assert!((ab - ba).abs() < 1e-12);
        let (fab, fba) = (
            tri.distance(a, b, FUNK).unwrap(),
            tri.distance(b, a, FUNK).unwrap(),
        );
        assert!((fab - fba).abs() > 1e-3);
        // Hilbert's distance is the mean of the two Funk distances.
        assert!((ab - (fab + fba) / 2.0).abs() < 1e-12);
        assert!(tri.distance(a, Vec2::new(3.0, 0.0), HILBERT).is_none());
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
            for p in domain.circle(c, 0.8, 48, HILBERT).unwrap() {
                assert!((domain.distance(c, p, HILBERT).unwrap() - 0.8).abs() < 1e-9);
            }
            let (a, b) = (Vec2::new(-0.3, 0.1), Vec2::new(0.35, -0.2));
            let m = domain.midpoint(a, b, HILBERT).unwrap();
            let (am, mb) = (
                domain.distance(a, m, HILBERT).unwrap(),
                domain.distance(m, b, HILBERT).unwrap(),
            );
            assert!((am - mb).abs() < 1e-9);
            assert!(cross(b - a, m - a).abs() < 1e-12);
        }
    }

    #[test]
    fn a_place_along_a_line_is_at_its_distance() {
        let (c, u) = (Vec2::new(0.1, -0.15), Vec2::new(0.6, 0.8));
        for domain in [Domain::Disk, Domain::regular(3), Domain::regular(6)] {
            for forward in [HILBERT, FUNK, 0.7] {
                for r in [0.0, 0.01, 0.8, 5.0] {
                    let p = domain.along(c, u, r, forward).unwrap();
                    let d = domain.distance(c, p, forward).unwrap();
                    assert!((d - r).abs() < 1e-9 * (1.0 + r.exp()), "{d} {r}");
                }
                // So far that no number lies between it and the edge.
                assert!(domain.along(c, u, 900.0, forward).is_none());
            }
        }
    }

    #[test]
    fn a_circle_in_a_polygon_is_a_polygon() {
        let c = Vec2::new(0.1, -0.05);
        for (corners, forward) in [(3, HILBERT), (6, HILBERT), (3, FUNK), (4, FUNK)] {
            let domain = Domain::regular(corners);
            let ring = domain.circle(c, 0.9, 360, forward).unwrap();
            assert!(ring.len() <= 2 * corners + 1);
            for side in ring.windows(2) {
                for t in [0.25, 0.5, 0.9] {
                    let p = side[0] + (side[1] - side[0]) * t;
                    assert!((domain.distance(c, p, forward).unwrap() - 0.9).abs() < 1e-9);
                }
            }
        }
        // Half of each distance is neither: its sides are curved, and more places are needed.
        let ring = Domain::regular(3).circle(c, 0.9, 360, 0.7).unwrap();
        assert!(ring.len() > 360);
    }

    #[test]
    fn a_domain_on_its_way_to_another_is_convex_and_holds_what_both_hold() {
        let (from, to) = (Domain::regular(3), Domain::Disk);
        let (a, b) = (Vec2::new(0.1, 0.2), Vec2::new(-0.2, -0.3));
        for share in [0.0, 0.3, 1.0] {
            let Domain::Polygon(c) = from.towards(&to, share) else {
                panic!("not a polygon");
            };
            let n = c.len();
            assert!((0..n)
                .all(|i| cross(c[(i + 1) % n] - c[i], c[(i + 2) % n] - c[(i + 1) % n]) > -1e-12));
            assert!(Domain::Polygon(c).inside(a));
        }
        for (share, end) in [(0.0, &from), (1.0, &to)] {
            let there = from.towards(&to, share).distance(a, b, HILBERT).unwrap();
            assert!((there - end.distance(a, b, HILBERT).unwrap()).abs() < 1e-3);
        }
    }

    #[test]
    fn the_lines_of_a_net_follow_one_another_at_equal_distances() {
        for domain in [Domain::Disk, Domain::regular(3), Domain::regular(4)] {
            let across = Vec2::new(1.0, 0.0);
            let lines = domain.net(across, (-1.0, 1.0), 0.4, 1e-3, HILBERT);
            assert!(lines.len() > 9);
            // Those in a part of it are the same ones.
            let part = domain.net(across, (0.3, 0.6), 0.4, 1e-3, HILBERT);
            assert!(!part.is_empty());
            for (k, _, a, _) in &part {
                assert!((0.3..=0.6).contains(&a.x));
                assert!(lines.iter().any(|l| l.0 == *k && l.2.distance(*a) < 1e-12));
            }
            // From the middle to the right.
            let ahead: Vec<_> = lines
                .iter()
                .filter(|l| l.2.x > domain.middle().x - 1e-9)
                .collect();
            for pair in ahead[..4].windows(2) {
                let places = |l: &(i32, f64, Vec2, Vec2)| -> Vec<Vec2> {
                    let (a, b) = (l.2, l.3);
                    (1..200)
                        .map(|i| a + (b - a) * (f64::from(i) / 200.0))
                        .collect()
                };
                let (one, two) = (places(pair[0]), places(pair[1]));
                let least = one
                    .iter()
                    .flat_map(|p| two.iter().map(move |q| (*p, *q)))
                    .filter_map(|(p, q)| domain.distance(p, q, HILBERT))
                    .fold(f64::MAX, f64::min);
                assert!((0.4 - 1e-4..0.41).contains(&least), "{least}");
            }
        }
    }
}
