//! Conics of the hyperbolic plane, in the Poincaré disk: the points with a constant sum or difference of
//! distances to two foci, and the points as far from a focus as from a line. Each is found along the rays
//! from a focus. A distance changes no faster than one moves, so the defining quantity never turns back
//! along such a ray and one bisection finds the point.
//!
//! A conic is one oval for each focus it goes round, with the direction from that focus as its parameter
//! (branch `k` over `k·2π .. (k+1)·2π`). Where something meets it is found where the quantity that defines it,
//! which is zero on the curve, changes sign along the other thing: along a line or circle, which are quick to
//! follow, or along the first conic when both are conics.
//!
//! The conic through five points is that of the Klein model, where lines are straight: what the disk holds of
//! the one conic of the projective plane through them, as on the sphere and in the Cayley–Klein planes.

use crate::hyperbolic::{DiskPoint, Geodesic};
use crate::projective::{self, HPoint};
use crate::{Vec2, RELATIVE_TOLERANCE};
use std::f64::consts::TAU;

/// The most points a conic is looked for in common with a line, a circle or another conic.
pub(crate) const MOST_MEETINGS: usize = 8;
/// How many steps along a path are looked at for where something crosses the conic.
const STEPS: usize = 360;
/// How many along a branch, each of whose points takes a search to find.
const OVAL_STEPS: usize = 120;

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

#[derive(Clone, Copy)]
enum Rule {
    /// The distance from the focus plus the distance from `other` is `value`.
    Sum { other: DiskPoint, value: f64 },
    /// The distance from `other` is the distance from the focus plus `value`.
    Gap { other: DiskPoint, value: f64 },
    /// The distance from the focus is the distance from this line.
    Line { directrix: Geodesic },
}

/// One branch of a conic.
#[derive(Clone, Copy)]
pub(crate) enum Oval {
    /// Found along the rays out of its focus.
    Focal(Focal),
    /// The whole conic through five points.
    Through(Through),
}

#[derive(Clone, Copy)]
pub(crate) struct Focal {
    focus: DiskPoint,
    rule: Rule,
}

/// A conic of the Klein model through `A`, `B` and `C`, as `s² a + s t b + t² c` in homogeneous coordinates,
/// where `a` and `c` stand for `A` and `C`, `b` for the point where the tangents there cross, and `(1, 1)` is `B`.
/// These three points are spread over half of the parameter, so it is even enough wherever the conic leaves the disk,
/// and it follows them when they move.
#[derive(Clone, Copy)]
pub(crate) struct Through {
    conic: projective::HConic,
    frame: [[f64; 3]; 3],
}

/// The homogeneous Klein coordinates of a point of the Poincaré disk or of its boundary.
fn klein(p: Vec2) -> Option<HPoint> {
    HPoint::new(2.0 * p.x, 2.0 * p.y, 1.0 + p.x * p.x + p.y * p.y).ok()
}

impl Through {
    /// `(s, t)` is the cosine and sine of half the angle, so a whole turn goes once round the conic.
    fn point(&self, angle: f64) -> Option<Vec2> {
        let (t, s) = (angle / 2.0).sin_cos();
        let [a, b, c] = self.frame;
        let [x, y, z]: [f64; 3] =
            std::array::from_fn(|i| s * s * a[i] + s * t * b[i] + t * t * c[i]);
        // Inside the disk of the Klein model, and from there to the Poincaré disk.
        let inside = z * z - x * x - y * y;
        if inside.is_nan() || inside <= 0.0 {
            return None;
        }
        let reach = z.signum() / (z.abs() + inside.sqrt());
        DiskPoint::new(Vec2::new(x, y) * reach)
            .ok()
            .map(DiskPoint::position)
    }

    fn level(&self, p: DiskPoint) -> Option<f64> {
        let p = klein(p.position())?;
        Some(self.conic.form(p, p))
    }
}

/// The conic through five points of the disk or its boundary, or `None` when three of them are on a line.
pub(crate) fn conic_through(points: [Vec2; 5]) -> Option<HConic> {
    let mut on = [HPoint::at_infinity(1.0, 0.0).ok()?; 5];
    for (place, p) in on.iter_mut().zip(points) {
        *place = klein(p)?;
    }
    let conic = projective::HConic::through(on).ok()?;
    let [a, b, c, ..] = on;
    let corner = conic.pole(a.join(c).ok()?).ok()?;
    // The three as columns, scaled so that they add up to `B`.
    let columns = projective::Matrix3::from_standard_frame([a, corner, c, b]).ok()?;
    let frame = std::array::from_fn(|k| columns.rows().map(|row| row[k]));
    Some(HConic {
        ovals: vec![Oval::Through(Through { conic, frame })],
    })
}

impl Focal {
    /// Never decreasing along a ray, `r` from the focus: below zero before the curve and above it after.
    fn value(&self, p: DiskPoint, r: f64) -> Option<f64> {
        Some(match self.rule {
            Rule::Sum { other, value } => r + p.distance(other) - value,
            Rule::Gap { other, value } => r + value - p.distance(other),
            Rule::Line { directrix } => r - p.distance(directrix.foot_of(p.position()).ok()?),
        })
    }
}

impl Oval {
    /// Zero on the branch and of opposite signs on its two sides.
    fn level(&self, p: DiskPoint) -> Option<f64> {
        match self {
            Self::Focal(oval) => oval.value(p, p.distance(oval.focus)),
            Self::Through(oval) => oval.level(p),
        }
    }

    /// The point of the branch at `angle`, for a focal one the direction from the focus; `None` where that ray
    /// misses it, or where the conic is outside the disk.
    fn point(&self, angle: f64) -> Option<Vec2> {
        match self {
            Self::Focal(oval) => crossing(oval.focus, angle, |p, r| oval.value(p, r)),
            Self::Through(oval) => oval.point(angle),
        }
    }
}

/// A conic of the hyperbolic plane: an ellipse, a parabola or a conic through five points is one branch, a
/// hyperbola two.
pub(crate) struct HConic {
    ovals: Vec<Oval>,
}

/// The ellipse or hyperbola with foci `f1` and `f2` through `through`, or `None` when it is degenerate.
pub(crate) fn conic_by_foci(
    f1: DiskPoint,
    f2: DiskPoint,
    through: DiskPoint,
    hyperbola: bool,
) -> Option<HConic> {
    let apart = f1.distance(f2);
    let (d1, d2) = (through.distance(f1), through.distance(f2));
    let tolerance = RELATIVE_TOLERANCE * (1.0 + d1 + d2);
    if !hyperbola {
        let sum = d1 + d2;
        if sum - apart <= tolerance {
            return None;
        }
        let rule = Rule::Sum {
            other: f2,
            value: sum,
        };
        return Some(HConic {
            ovals: vec![Oval::Focal(Focal { focus: f1, rule })],
        });
    }
    let difference = (d1 - d2).abs();
    if difference <= tolerance || apart - difference <= tolerance {
        return None;
    }
    // One branch round each focus: the points `difference` farther from the other one.
    let ovals = [(f1, f2), (f2, f1)]
        .into_iter()
        .map(|(near, far)| {
            Oval::Focal(Focal {
                focus: near,
                rule: Rule::Gap {
                    other: far,
                    value: difference,
                },
            })
        })
        .collect();
    Some(HConic { ovals })
}

/// The points as far from `focus` as from `directrix`, or `None` when the focus is on the line.
pub(crate) fn parabola_of(focus: DiskPoint, directrix: Geodesic) -> Option<HConic> {
    let oval = Oval::Focal(Focal {
        focus,
        rule: Rule::Line { directrix },
    });
    if focus.distance(directrix.foot_of(focus.position()).ok()?) <= RELATIVE_TOLERANCE.sqrt() {
        return None;
    }
    Some(HConic { ovals: vec![oval] })
}

impl HConic {
    /// The curve as drawn, its branches apart; `None` when it has no point.
    pub(crate) fn outline(&self) -> Option<Vec<Vec2>> {
        let mut out = Vec::new();
        for oval in &self.ovals {
            let branch = trace(|angle| oval.point(angle));
            if !out.is_empty() {
                out.push(Vec2::new(f64::NAN, f64::NAN));
            }
            out.extend(branch);
        }
        (out.len() > 1).then_some(out)
    }

    /// How many branches the parameter runs along: it goes from 0 to this many turns.
    pub(crate) fn branches(&self) -> usize {
        self.ovals.len()
    }

    /// The branch and the angle along it of the parameter `t`; the end of the last branch is its own.
    fn split(&self, t: f64) -> (usize, f64) {
        let k = ((t / TAU).floor().max(0.0) as usize).min(self.ovals.len() - 1);
        (k, t - k as f64 * TAU)
    }

    /// The point at the parameter `t`; `None` where the ray from the focus misses the branch.
    pub(crate) fn point(&self, t: f64) -> Option<Vec2> {
        let (k, angle) = self.split(t);
        self.ovals[k].point(angle)
    }

    /// Zero on the conic and of opposite signs on its two sides; `None` on the boundary.
    pub(crate) fn level(&self, p: Vec2) -> Option<f64> {
        let p = DiskPoint::new(p).ok()?;
        self.ovals
            .iter()
            .map(|oval| oval.level(p))
            .try_fold(1.0, |product, value| Some(product * value?))
    }

    /// The line that touches the conic at the parameter `t`.
    pub(crate) fn tangent(&self, t: f64) -> Option<Geodesic> {
        let (k, angle) = self.split(t);
        let oval = &self.ovals[k];
        let p = oval.point(angle)?;
        // Along the branch a little each way (or only one way at the end of what is defined).
        let h = 1.0e-5;
        let before = oval.point(angle - h).unwrap_or(p);
        let after = oval.point(angle + h).unwrap_or(p);
        let along = after - before;
        // The disk is conformal and a translation keeps the direction it leaves the centre in.
        let at = DiskPoint::new(p).ok()?;
        let ahead = walk(at, along.y.atan2(along.x), 1.0)?;
        at.geodesic_to(ahead).ok()
    }

    /// The parameter of the point of the conic nearest to `near`, as drawn in the disk.
    pub(crate) fn project(&self, near: Vec2) -> Option<f64> {
        let gap = |k: usize, angle: f64| {
            self.ovals[k]
                .point(angle)
                .map_or(f64::INFINITY, |p| p.distance(near))
        };
        let step = TAU / STEPS as f64;
        let mut best: Option<(usize, f64, f64)> = None;
        for k in 0..self.ovals.len() {
            for i in 0..STEPS {
                let angle = step * i as f64;
                let value = gap(k, angle);
                if value.is_finite() && best.is_none_or(|(_, _, b)| value < b) {
                    best = Some((k, angle, value));
                }
            }
        }
        let (k, angle, _) = best?;
        let (mut low, mut high) = (angle - step, angle + step);
        for _ in 0..80 {
            let third = (high - low) / 3.0;
            if gap(k, low + third) > gap(k, high - third) {
                low += third;
            } else {
                high -= third;
            }
        }
        Some(k as f64 * TAU + ((low + high) / 2.0).rem_euclid(TAU))
    }
}

/// The first `most` points between `from` and `to` along the path `f`, looked at in `steps` steps, at which
/// `g` changes sign, in order.
fn roots(
    f: &dyn Fn(f64) -> Option<Vec2>,
    (from, to, steps): (f64, f64, usize),
    g: &dyn Fn(Vec2) -> Option<f64>,
    most: usize,
) -> Vec<Vec2> {
    let at = |t: f64| f(t).and_then(g);
    let step = (to - from) / steps as f64;
    let mut out = Vec::new();
    let mut last = (from, at(from));
    for i in 1..=steps {
        if out.len() >= most {
            break;
        }
        let t = from + step * i as f64;
        let here = at(t);
        if let (Some(a), Some(b)) = (last.1, here) {
            if a == 0.0 {
                out.extend(f(last.0));
            } else if a * b < 0.0 {
                // A step is at most a 120th of a turn (or of a path): 42 halvings bring it near 1e-14.
                let (mut low, mut high) = (last.0, t);
                for _ in 0..42 {
                    let middle = (low + high) / 2.0;
                    match at(middle) {
                        Some(v) if (v < 0.0) == (a < 0.0) => low = middle,
                        Some(_) => high = middle,
                        None => break,
                    }
                }
                out.extend(f((low + high) / 2.0));
            }
        }
        last = (t, here);
    }
    out
}

/// The first `most` points where the path `f` (a line, circle or cycle as drawn) crosses the conic between
/// `from` and `to`, in order along the path.
pub(crate) fn meet_path(
    f: &dyn Fn(f64) -> Option<Vec2>,
    from: f64,
    to: f64,
    conic: &HConic,
    most: usize,
) -> Vec<Vec2> {
    roots(f, (from, to, STEPS), &|p| conic.level(p), most)
}

/// The first `most` points where two conics cross, in order along the branches of the first.
pub(crate) fn meet_conics(first: &HConic, second: &HConic, most: usize) -> Vec<Vec2> {
    let mut out = Vec::new();
    for oval in &first.ovals {
        let left = most - out.len();
        if left == 0 {
            break;
        }
        let found = roots(
            &|angle| oval.point(angle),
            (0.0, TAU, OVAL_STEPS),
            &|p| second.level(p),
            left,
        );
        out.extend(found);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_foci(
        f1: DiskPoint,
        f2: DiskPoint,
        through: DiskPoint,
        hyperbola: bool,
    ) -> Option<Vec<Vec2>> {
        conic_by_foci(f1, f2, through, hyperbola)?.outline()
    }

    fn parabola(focus: DiskPoint, directrix: Geodesic) -> Option<Vec<Vec2>> {
        parabola_of(focus, directrix)?.outline()
    }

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
    fn five_points_of_a_conic_give_that_conic() {
        // Of a circle, an ellipse by its foci and a hyperbola, whose five points are on both branches.
        let circle: Vec<Vec2> = (0..5)
            .map(|i| walk(at(0.3, -0.2), 1.3 * f64::from(i), 1.1).unwrap())
            .map(DiskPoint::position)
            .collect();
        let round = conic_through(circle.clone().try_into().unwrap()).unwrap();
        for p in inner(&round.outline().unwrap()) {
            assert!((p.distance(at(0.3, -0.2)) - 1.1).abs() < 1e-7);
        }
        let (f1, f2) = (at(-0.4, 0.1), at(0.35, -0.2));
        for (through, hyperbola) in [(at(0.1, 0.6), false), (at(0.4, 0.3), true)] {
            let focal = conic_by_foci(f1, f2, through, hyperbola).unwrap();
            let turns = TAU * focal.branches() as f64;
            let on: Vec<Vec2> = (0..400)
                .filter_map(|i| focal.point(turns * f64::from(i) / 400.0))
                .filter(|p| p.length() < 0.95)
                .collect();
            let five: [Vec2; 5] = std::array::from_fn(|i| on[i * on.len() / 5]);
            let conic = conic_through(five).unwrap();
            let outline = conic.outline().unwrap();
            // The same curve both ways round, and the three first points where the parameter puts them.
            for p in inner(&outline) {
                assert!(focal.level(p.position()).unwrap().abs() < 1e-5);
            }
            for p in &on {
                assert!(nearest(&outline, DiskPoint::new(*p).unwrap()) < STEP);
            }
            for (i, turn) in [0.0, 0.25, 0.5].into_iter().enumerate() {
                assert!(conic.point(turn * TAU).unwrap().distance(five[i]) < 1e-9);
            }
        }
        // Points of the boundary count too, and three on a line leave nothing.
        let ideal = [0.3f64, 2.0, 4.1].map(|t| Vec2::new(t.cos(), t.sin()));
        let [a, b, c] = ideal;
        let (p, q) = (Vec2::new(0.2, 0.1), Vec2::new(-0.3, -0.1));
        assert!(conic_through([p, a, q, b, c]).unwrap().outline().is_some());
        let line = [-0.5, 0.0, 0.4].map(|x| Vec2::new(x, 0.0));
        assert!(conic_through([line[0], line[1], line[2], a, b]).is_none());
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
