//! Conics of the hyperbolic plane, in the Poincaré disk: the points with a constant sum or difference of
//! distances to two foci, and the points as far from a focus as from a line. Each is found along the rays
//! from a focus. A distance changes no faster than one moves, so the defining quantity never turns back
//! along such a ray and one bisection finds the point.

use crate::hyperbolic::{DiskPoint, Geodesic};
use crate::{Vec2, RELATIVE_TOLERANCE};

/// Farther than this from a focus a point cannot be told apart from the boundary circle.
const REACH: f64 = 19.0;
/// Neighbouring samples are refined until they are this close in the disk.
const STEP: f64 = 0.01;
const DIRECTIONS: usize = 96;
/// The curve nears the boundary as the square root of the angle, so its ends take many halvings to follow.
const DEPTH: u32 = 30;

/// The point `distance` away from `from`, in the direction `angle`.
fn walk(from: DiskPoint, angle: f64, distance: f64) -> Option<DiskPoint> {
    let at = Vec2::new(angle.cos(), angle.sin()) * (distance / 2.0).tanh();
    let origin = DiskPoint::new(Vec2::ZERO).ok()?;
    DiskPoint::new(origin.translate(from, at)).ok()
}

/// Where `value`, which never decreases along the ray and starts below zero, reaches zero.
fn crossing(
    from: DiskPoint,
    angle: f64,
    value: impl Fn(DiskPoint, f64) -> Option<f64>,
) -> Option<Vec2> {
    // The farthest point of the ray that still is a point of the disk.
    let mut high = REACH;
    while walk(from, angle, high).is_none() {
        high -= 0.5;
        if high <= 0.0 {
            return None;
        }
    }
    if value(walk(from, angle, high)?, high)? < 0.0 {
        return None;
    }
    let mut low = 0.0;
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if value(walk(from, angle, middle)?, middle)? < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    walk(from, angle, high).map(DiskPoint::position)
}

/// The curve traced by `point` as the direction goes once round, refined where it moves fast; a gap
/// is marked by a point that is not a number.
fn trace(point: impl Fn(f64) -> Option<Vec2>) -> Vec<Vec2> {
    fn between(
        point: &impl Fn(f64) -> Option<Vec2>,
        (a, pa): (f64, Option<Vec2>),
        (b, pb): (f64, Option<Vec2>),
        depth: u32,
        out: &mut Vec<Vec2>,
    ) {
        let close = match (pa, pb) {
            (Some(p), Some(q)) => p.distance(q) <= STEP,
            (None, None) => true,
            _ => false,
        };
        if close || depth == DEPTH {
            match pb {
                Some(p) => out.push(p),
                None => {
                    if out.last().is_some_and(|p| p.is_finite()) {
                        out.push(Vec2::new(f64::NAN, f64::NAN));
                    }
                }
            }
            return;
        }
        let middle = (a + b) / 2.0;
        let pm = point(middle);
        between(point, (a, pa), (middle, pm), depth + 1, out);
        between(point, (middle, pm), (b, pb), depth + 1, out);
    }

    let turn = std::f64::consts::TAU / DIRECTIONS as f64;
    let mut out = Vec::new();
    let mut last = (0.0, point(0.0));
    out.extend(last.1);
    for i in 1..=DIRECTIONS {
        let next = (turn * i as f64, point(turn * i as f64));
        between(&point, last, next, 0, &mut out);
        last = next;
    }
    out
}

/// The ellipse or hyperbola with foci `f1` and `f2` through `through`, or `None` when it is degenerate.
pub(crate) fn two_foci(
    f1: DiskPoint,
    f2: DiskPoint,
    through: DiskPoint,
    hyperbola: bool,
) -> Option<Vec<Vec2>> {
    let apart = f1.distance(f2);
    let (d1, d2) = (through.distance(f1), through.distance(f2));
    let tolerance = RELATIVE_TOLERANCE * (1.0 + d1 + d2);
    if !hyperbola {
        let sum = d1 + d2;
        if sum - apart <= tolerance {
            return None;
        }
        let out = trace(|angle| crossing(f1, angle, |p, r| Some(r + p.distance(f2) - sum)));
        return (out.len() > 1).then_some(out);
    }
    let difference = (d1 - d2).abs();
    if difference <= tolerance || apart - difference <= tolerance {
        return None;
    }
    // One branch round each focus: the points `difference` farther from the other one.
    let mut out = Vec::new();
    for (near, far) in [(f1, f2), (f2, f1)] {
        let branch =
            trace(|angle| crossing(near, angle, |p, r| Some(r + difference - p.distance(far))));
        if !out.is_empty() {
            out.push(Vec2::new(f64::NAN, f64::NAN));
        }
        out.extend(branch);
    }
    (out.len() > 1).then_some(out)
}

/// The points as far from `focus` as from `directrix`, or `None` when the focus is on the line.
pub(crate) fn parabola(focus: DiskPoint, directrix: Geodesic) -> Option<Vec<Vec2>> {
    let to_line = |p: DiskPoint| {
        directrix
            .foot_of(p.position())
            .ok()
            .map(|foot| p.distance(foot))
    };
    if to_line(focus)? <= RELATIVE_TOLERANCE.sqrt() {
        return None;
    }
    let out = trace(|angle| crossing(focus, angle, |p, r| Some(r - to_line(p)?)));
    (out.len() > 1).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> DiskPoint {
        DiskPoint::new(Vec2::new(x, y)).unwrap()
    }

    /// The finite samples well inside the disk, where distances are accurate.
    fn inner(curve: &[Vec2]) -> Vec<DiskPoint> {
        curve
            .iter()
            .filter(|p| p.is_finite() && p.length() < 0.99)
            .map(|p| DiskPoint::new(*p).unwrap())
            .collect()
    }

    fn nearest(curve: &[Vec2], p: DiskPoint) -> f64 {
        curve
            .iter()
            .filter(|q| q.is_finite())
            .map(|q| q.distance(p.position()))
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn an_ellipse_keeps_the_sum_of_distances() {
        let (f1, f2, t) = (at(-0.4, 0.1), at(0.35, -0.2), at(0.1, 0.6));
        let curve = two_foci(f1, f2, t, false).unwrap();
        let sum = t.distance(f1) + t.distance(f2);
        assert!(curve.iter().all(|p| p.is_finite()), "an ellipse is closed");
        assert!(curve[0].distance(*curve.last().unwrap()) < 1e-6);
        for p in inner(&curve) {
            assert!((p.distance(f1) + p.distance(f2) - sum).abs() < 1e-6);
        }
        assert!(nearest(&curve, t) < STEP);
        assert!(two_foci(f1, f2, f1.midpoint(f2), false).is_none());
    }

    #[test]
    fn a_hyperbola_keeps_the_difference_of_distances_on_two_branches() {
        let (f1, f2, t) = (at(-0.5, 0.0), at(0.5, 0.0), at(0.4, 0.3));
        let curve = two_foci(f1, f2, t, true).unwrap();
        let difference = (t.distance(f1) - t.distance(f2)).abs();
        let mut sides = (false, false);
        for p in inner(&curve) {
            let signed = p.distance(f1) - p.distance(f2);
            assert!((signed.abs() - difference).abs() < 1e-6);
            sides = (sides.0 || signed > 0.0, sides.1 || signed < 0.0);
        }
        assert_eq!(sides, (true, true));
        assert!(curve.iter().any(|p| p.is_finite() && p.length() > 0.999));
        assert!(nearest(&curve, t) < STEP);
    }

    #[test]
    fn a_parabola_is_as_far_from_its_focus_as_from_its_line() {
        let line = at(-0.3, -0.5).geodesic_to(at(-0.3, 0.5)).unwrap();
        let focus = at(0.2, 0.1);
        let curve = parabola(focus, line).unwrap();
        let samples = inner(&curve);
        assert!(samples.len() > 40);
        for p in samples {
            let to_line = p.distance(line.foot_of(p.position()).unwrap());
            assert!((p.distance(focus) - to_line).abs() < 1e-5);
        }
        assert!(parabola(line.foot_of(focus.position()).unwrap(), line).is_none());
    }
}
