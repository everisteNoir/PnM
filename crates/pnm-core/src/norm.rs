//! Normed planes: the plane with a distance that is a norm, `d(a, b) = ‖b − a‖`, other than the Euclidean
//! one. Its unit ball (the circle of radius one) is any convex shape symmetric about its centre: a diamond for
//! the taxicab norm ℓ1, a square for the Chebyshev norm ℓ∞, a rounded square for ℓp in between, a regular
//! hexagon, or a polygon the person draws.
//!
//! Lines are the straight lines of the plane and translations are isometries, so a point keeps its place and
//! midpoints are the ordinary ones. What changes is the circle (a copy of the unit ball), the distance, and
//! perpendicularity, which is taken in the sense of Birkhoff: the foot of the perpendicular from a point to a
//! line is the nearest point of the line to it. A perpendicular bisector is in general not straight, and where
//! the unit ball has an edge it can be a whole region; the curve drawn then runs through the middle of it.

use crate::Vec2;
use std::f64::consts::{FRAC_PI_3, PI, TAU};

/// The most corners a polygonal unit ball keeps.
pub const MAX_CORNERS: usize = 16;

/// A norm of the plane.
#[derive(Debug, Clone, PartialEq)]
pub enum Gauge {
    /// `(|x|^p + |y|^p)^(1/p)`, held as `q = 1/p` in `[0, 1]`: `q = 1` is the taxicab norm, `q = ½` the
    /// Euclidean one, `q = 0` the Chebyshev norm (`p = ∞`).
    Lp(f64),
    /// The norm whose unit ball is this convex polygon, symmetric about the origin, anticlockwise.
    Polygon(Vec<Vec2>),
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

impl Gauge {
    /// The regular hexagon with a corner on the positive x axis: the norm of a hexagonal grid, a Radon plane.
    pub fn hexagon() -> Self {
        Self::Polygon(
            (0..6)
                .map(|i| {
                    let a = f64::from(i) * FRAC_PI_3;
                    Vec2::new(a.cos(), a.sin())
                })
                .collect(),
        )
    }

    /// The unit ball made from any polygon: moved so that its centre of area is the origin, joined with its
    /// mirror image through the origin (the convex hull of both), and scaled to the area of the Euclidean unit
    /// circle so that its lengths stay near the ones drawn. `None` when that leaves no area or more than
    /// [`MAX_CORNERS`] corners.
    pub fn from_polygon(corners: &[Vec2]) -> Option<Self> {
        let centre = centroid(corners)?;
        let mut all: Vec<Vec2> = corners.iter().map(|c| *c - centre).collect();
        all.extend(corners.iter().map(|c| centre - *c));
        let hull = convex_hull(&all);
        let area = polygon_area(&hull);
        if hull.len() < 4
            || hull.len() > MAX_CORNERS
            || (area.is_nan() || area <= 0.0)
            || !area.is_finite()
        {
            return None;
        }
        let scale = (PI / area).sqrt();
        Some(Self::Polygon(hull.into_iter().map(|c| c * scale).collect()))
    }

    /// The norm a share of the way from this one to another.
    pub fn towards(&self, other: &Self, share: f64) -> Self {
        if self == other {
            return self.clone();
        }
        let shape = |g: &Self| {
            let mut out = g.outline(400.0, 0.1);
            out.pop();
            out
        };
        Self::Polygon(between(&shape(self), &shape(other), share))
    }

    /// The length of `v`.
    pub fn norm(&self, v: Vec2) -> f64 {
        match self {
            Self::Lp(q) => {
                let (x, y) = (v.x.abs(), v.y.abs());
                let m = x.max(y);
                if m == 0.0 || !m.is_finite() {
                    return m;
                }
                if *q <= 0.0 {
                    return m;
                }
                let p = 1.0 / q;
                m * ((x / m).powf(p) + (y / m).powf(p)).powf(*q)
            }
            Self::Polygon(corners) => {
                // The gauge of a convex body containing the origin: the largest of the supporting functionals.
                let mut best = 0.0f64;
                for i in 0..corners.len() {
                    let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                    let edge = cross(a, b);
                    if edge > 0.0 {
                        best = best.max(cross(v, b - a) / edge);
                    }
                }
                best
            }
        }
    }

    /// The distance from `a` to `b`.
    pub fn distance(&self, a: Vec2, b: Vec2) -> f64 {
        self.norm(b - a)
    }

    /// The point of the unit ball in the direction of the angle `t` (radians from the x axis).
    pub fn ray(&self, t: f64) -> Vec2 {
        let u = Vec2::new(t.cos(), t.sin());
        u * (1.0 / self.norm(u))
    }

    /// The boundary of the unit ball, closed (the first point again at the end), anticlockwise, with as many
    /// points as keep it within `tolerance_px` when its radius is drawn `radius_px` long.
    pub fn outline(&self, radius_px: f64, tolerance_px: f64) -> Vec<Vec2> {
        match self {
            Self::Polygon(corners) => {
                let mut out = corners.clone();
                out.push(corners[0]);
                out
            }
            Self::Lp(q) => {
                // The superellipse `x = cos^(2q) t`, `y = sin^(2q) t` (with signs) lies exactly on the ball and
                // puts its points where it turns; a multiple of eight keeps the axes and diagonals.
                let wanted =
                    TAU * (radius_px.max(1.0) / (8.0 * tolerance_px.max(1e-3))).sqrt() * 2.0;
                let count = ((wanted / 8.0).ceil() as usize * 8).clamp(32, 512);
                let e = 2.0 * q;
                let lift = |c: f64| c.signum() * c.abs().powf(e);
                (0..=count)
                    .map(|i| {
                        let t = TAU * i as f64 / count as f64;
                        let (s, c) = t.sin_cos();
                        let p = Vec2::new(lift(c), lift(s));
                        // Rounding leaves the axes points a hair off the ball; set them back on it.
                        p * (1.0 / self.norm(p))
                    })
                    .collect()
            }
        }
    }

    /// The direction from a line of direction `d` to the point nearest to it on a parallel line, that is the
    /// point of the unit ball where the ball has a supporting line parallel to `d` (on the left of `d`). A line
    /// through a point in this direction is perpendicular to `d` in the sense of Birkhoff: its foot is the
    /// nearest point. Where the ball has an edge parallel to `d`, the middle of that edge.
    pub fn birkhoff_normal(&self, d: Vec2) -> Option<Vec2> {
        let nu = Vec2::new(-d.y, d.x);
        let size = nu.length();
        if (size.is_nan() || size <= 0.0) || !size.is_finite() {
            return None;
        }
        let nu = nu * (1.0 / size);
        let n = match self {
            Self::Lp(q) => {
                // The gradient of the dual norm: `x_i = sign(ν_i) |ν_i|^(1/(p−1))`, scaled so the largest is one.
                let m = nu.x.abs().max(nu.y.abs());
                let lift = |c: f64| {
                    if *q >= 1.0 {
                        // Taxicab: the corner on the larger axis, or the middle of the edge for a tie.
                        if (c.abs() - m).abs() <= 1e-12 * m {
                            c.signum()
                        } else {
                            0.0
                        }
                    } else if c == 0.0 {
                        0.0
                    } else {
                        c.signum() * (c.abs() / m).powf(q / (1.0 - q))
                    }
                };
                Vec2::new(lift(nu.x), lift(nu.y))
            }
            Self::Polygon(corners) => {
                let best = corners
                    .iter()
                    .map(|c| dot(*c, nu))
                    .fold(f64::NEG_INFINITY, f64::max);
                let ties: Vec<Vec2> = corners
                    .iter()
                    .copied()
                    .filter(|c| dot(*c, nu) >= best - 1e-12 * best.abs().max(1.0))
                    .collect();
                ties.iter().fold(Vec2::ZERO, |s, c| s + *c) * (1.0 / ties.len() as f64)
            }
        };
        let length = self.norm(n);
        (length > 0.0 && length.is_finite()).then(|| n * (1.0 / length))
    }

    /// The perpendicular bisector of `a` and `b`, the points as far from both, as a polyline: one point on each
    /// line parallel to `ab` that is `offsets` (in units of `|ab|`, signed, in order) to the side of the
    /// midpoint. Along every such line the difference of the two distances only grows, so each meets the
    /// bisector once, or along a stretch whose middle is taken.
    pub fn bisector(&self, a: Vec2, b: Vec2, offsets: &[f64]) -> Vec<Vec2> {
        let d = b - a;
        let length = d.length();
        if (length.is_nan() || length <= 0.0) || !length.is_finite() {
            return Vec::new();
        }
        let reach = offsets.iter().fold(1.0f64, |m, s| m.max(s.abs())) * length;
        let middle = (a + b) * 0.5;
        let unit = d * (1.0 / length);
        let side = Vec2::new(-unit.y, unit.x);
        let gap = |x: Vec2| self.distance(a, x) - self.distance(b, x);
        let (mut out, span) = (
            Vec::with_capacity(offsets.len()),
            reach * 4.0 * self.reach(),
        );
        for s in offsets {
            let base = middle + side * (s * length);
            let at = |u: f64| gap(base + unit * u);
            // The first and the last place where the difference reaches zero, then their middle.
            let root = |towards_zero_from_below: bool| {
                let (mut lo, mut hi) = (-span, span);
                for _ in 0..80 {
                    let mid = (lo + hi) * 0.5;
                    let v = at(mid);
                    let below = if towards_zero_from_below {
                        v < 0.0
                    } else {
                        v <= 0.0
                    };
                    if below {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                (lo + hi) * 0.5
            };
            let (first, last) = (root(true), root(false));
            let p = base + unit * ((first + last) * 0.5);
            if p.is_finite() {
                out.push(p);
            }
        }
        out
    }

    /// The length of the boundary of the unit ball, measured by the norm itself: from 6 to 8, 2π for the
    /// Euclidean norm.
    pub fn circumference(&self) -> f64 {
        let ring = self.outline(4096.0, 0.01);
        ring.windows(2).map(|w| self.distance(w[0], w[1])).sum()
    }

    /// The area of the unit ball in coordinate units.
    pub fn area(&self) -> f64 {
        polygon_area(&self.outline(4096.0, 0.01))
    }

    /// The largest Euclidean distance from the centre to the unit ball.
    pub fn reach(&self) -> f64 {
        match self {
            Self::Lp(q) => 2f64.powf(0.5 - q.min(0.5)).max(1.0),
            Self::Polygon(corners) => corners.iter().map(|c| c.length()).fold(0.0, f64::max),
        }
    }
}

/// The area enclosed by a polygon (open or closed), whatever its orientation.
pub fn polygon_area(corners: &[Vec2]) -> f64 {
    let n = corners.len();
    if n < 3 {
        return 0.0;
    }
    (0..n)
        .map(|i| cross(corners[i], corners[(i + 1) % n]))
        .sum::<f64>()
        .abs()
        / 2.0
}

pub(crate) fn centroid(corners: &[Vec2]) -> Option<Vec2> {
    let n = corners.len();
    if n < 3 {
        return None;
    }
    let (mut twice, mut sum) = (0.0, Vec2::ZERO);
    for i in 0..n {
        let (a, b) = (corners[i], corners[(i + 1) % n]);
        let w = cross(a, b);
        twice += w;
        sum = sum + (a + b) * w;
    }
    let c = sum * (1.0 / (3.0 * twice));
    (twice.abs() > 0.0 && c.is_finite()).then_some(c)
}

/// The convex shape a share of the way from one to another, both given by their corners anticlockwise: every point of it is
/// that share of the way from a point of the one to a point of the other (Minkowski's sum). Its sides are theirs, in order.
pub fn between(from: &[Vec2], to: &[Vec2], share: f64) -> Vec<Vec2> {
    let lowest = |c: &[Vec2]| {
        c.iter()
            .copied()
            .min_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
            .unwrap_or(Vec2::ZERO)
    };
    let mut sides: Vec<(f64, Vec2)> = Vec::new();
    for (corners, part) in [(from, 1.0 - share), (to, share)] {
        for i in 0..corners.len() {
            let side = (corners[(i + 1) % corners.len()] - corners[i]) * part;
            if side.length() > 0.0 {
                sides.push((side.y.atan2(side.x).rem_euclid(TAU), side));
            }
        }
    }
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut at = lowest(from) * (1.0 - share) + lowest(to) * share;
    let mut out = Vec::with_capacity(sides.len());
    for (_, side) in sides {
        out.push(at);
        at = at + side;
    }
    out
}

/// The convex hull, anticlockwise, without collinear points.
pub fn convex_hull(points: &[Vec2]) -> Vec<Vec2> {
    let mut sorted: Vec<Vec2> = points.iter().copied().filter(|p| p.is_finite()).collect();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut hull: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(sorted.iter())
        } else {
            Box::new(sorted.iter().rev())
        };
        for p in iter {
            while hull.len() >= start + 2 {
                let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                let size = (b - a).length() * (*p - a).length();
                if cross(b - a, *p - a) <= 1e-12 * size {
                    hull.pop();
                } else {
                    break;
                }
            }
            hull.push(*p);
        }
        hull.pop();
    }
    hull
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gauges() -> Vec<Gauge> {
        vec![
            Gauge::Lp(1.0),
            Gauge::Lp(0.5),
            Gauge::Lp(1.0 / 3.0),
            Gauge::Lp(0.0),
            Gauge::hexagon(),
            Gauge::from_polygon(&[
                Vec2::new(0.0, 0.0),
                Vec2::new(3.0, 0.2),
                Vec2::new(2.0, 1.5),
            ])
            .unwrap(),
        ]
    }

    #[test]
    fn every_gauge_is_a_norm() {
        let pts = [
            Vec2::new(0.3, -1.2),
            Vec2::new(-2.0, 0.7),
            Vec2::new(1.5, 1.5),
            Vec2::new(0.0, 2.0),
        ];
        for g in gauges() {
            for a in pts {
                assert!((g.norm(a * -2.5) - 2.5 * g.norm(a)).abs() < 1e-9, "{g:?}");
                for b in pts {
                    assert!(g.norm(a + b) <= g.norm(a) + g.norm(b) + 1e-9, "{g:?}");
                }
            }
            for p in g.outline(200.0, 0.25) {
                assert!((g.norm(p) - 1.0).abs() < 1e-9, "{g:?} {p:?}");
            }
        }
    }

    #[test]
    fn the_lp_norms_run_from_taxicab_through_euclid_to_chebyshev() {
        let v = Vec2::new(3.0, -4.0);
        assert!((Gauge::Lp(1.0).norm(v) - 7.0).abs() < 1e-12);
        assert!((Gauge::Lp(0.5).norm(v) - 5.0).abs() < 1e-12);
        assert!((Gauge::Lp(0.0).norm(v) - 4.0).abs() < 1e-12);
        assert!((Gauge::Lp(0.01).norm(v) - 4.0).abs() < 0.05);
        assert!((Gauge::Lp(0.5).circumference() - TAU).abs() < 1e-3);
        assert!((Gauge::Lp(1.0).circumference() - 8.0).abs() < 1e-6);
        assert!((Gauge::hexagon().circumference() - 6.0).abs() < 1e-6);
    }

    #[test]
    fn a_birkhoff_foot_is_the_nearest_point_of_the_line() {
        for g in gauges() {
            let (a, d) = (Vec2::new(-1.0, 0.4), Vec2::new(2.0, 0.7));
            let p = Vec2::new(0.6, 2.3);
            let n = g.birkhoff_normal(d).unwrap();
            // The foot where the line through p in direction n meets a + t d.
            let det = cross(d, n);
            let t = cross(p - a, n) / det;
            let foot = a + d * t;
            let best = (-400..=400)
                .map(|i| g.distance(p, a + d * (f64::from(i) / 100.0)))
                .fold(f64::INFINITY, f64::min);
            assert!(g.distance(p, foot) <= best + 1e-6, "{g:?}");
        }
    }

    #[test]
    fn bisector_points_are_as_far_from_both_ends() {
        for g in gauges() {
            let (a, b) = (Vec2::new(-1.0, -0.3), Vec2::new(1.2, 0.8));
            let offsets: Vec<f64> = (-20..=20).map(|i| f64::from(i) / 5.0).collect();
            let curve = g.bisector(a, b, &offsets);
            assert_eq!(curve.len(), 41);
            for p in curve {
                assert!((g.distance(a, p) - g.distance(b, p)).abs() < 1e-6, "{g:?}");
            }
        }
    }

    #[test]
    fn a_drawn_polygon_becomes_a_symmetric_unit_ball() {
        let Gauge::Polygon(c) = Gauge::from_polygon(&[
            Vec2::new(1.0, 1.0),
            Vec2::new(4.0, 1.0),
            Vec2::new(1.0, 3.0),
        ])
        .unwrap() else {
            panic!()
        };
        assert_eq!(c.len(), 6);
        assert!((polygon_area(&c) - PI).abs() < 1e-9);
        for p in &c {
            assert!(c.iter().any(|q| (*q + *p).length() < 1e-9));
        }
        assert!(Gauge::from_polygon(&[Vec2::ZERO, Vec2::new(1.0, 0.0)]).is_none());
    }
}
