//! Conics of the sphere and of the elliptic plane: the points with a constant sum or difference of distances to
//! two foci, and the points as far from a focus as from a line. As in the hyperbolic plane, each is found along the
//! great circles out of a focus: a distance changes no faster than one moves, so the defining quantity never
//! turns back along such a way and one bisection finds the point. On the sphere every way out of a focus meets
//! the curve, which therefore is a closed oval about the focus (a hyperbola has one about each); in the elliptic
//! plane the ways are no longer than a right angle, and a curve that leaves over the rim comes back opposite.

use crate::sconstruct::{angle_between, basis_of, scurve, unit, vec as vector_of};
use crate::space::Vec3;
use crate::{GeometryObject, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;
type Positions = HashMap<ObjectId, Vec2>;

/// How many directions are tried to find where the curve is defined and where it is not.
const DIRECTIONS: usize = 360;

#[derive(Clone, Copy)]
enum Rule {
    /// The distance from the focus plus the distance from `other` is `value`.
    Sum { other: Vec3, value: f64 },
    /// The distance from `other` is the distance from the focus plus `value`.
    Gap { other: Vec3, value: f64 },
    /// The distance from the focus is the distance from the great circle with this normal.
    Line { normal: Vec3 },
}

/// One closed curve of a conic, found along the ways out of `base`.
#[derive(Clone, Copy)]
pub(crate) struct Oval {
    elliptic: bool,
    base: Vec3,
    u: Vec3,
    v: Vec3,
    rule: Rule,
}

/// The distance between two points, never more than a right angle in the elliptic plane.
fn distance(elliptic: bool, a: Vec3, b: Vec3) -> f64 {
    let d = angle_between(a, b);
    if elliptic {
        d.min(PI - d)
    } else {
        d
    }
}

/// The distance from `p` to the great circle with normal `n`.
fn to_circle(p: Vec3, n: Vec3) -> f64 {
    p.dot(n).abs().clamp(0.0, 1.0).asin()
}

impl Oval {
    fn new(elliptic: bool, base: Vec3, rule: Rule) -> Self {
        let (u, v) = basis_of(base);
        Self {
            elliptic,
            base,
            u,
            v,
            rule,
        }
    }

    /// How far the ways out of the focus go.
    fn reach(&self) -> f64 {
        if self.elliptic {
            FRAC_PI_2
        } else {
            PI
        }
    }

    /// Never decreasing along a way out, `r` from the focus: below zero before the curve and above it after.
    fn value(&self, p: Vec3, r: f64) -> f64 {
        match self.rule {
            Rule::Sum { other, value } => r + distance(self.elliptic, p, other) - value,
            Rule::Gap { other, value } => r + value - distance(self.elliptic, p, other),
            Rule::Line { normal } => r - to_circle(p, normal),
        }
    }

    fn at(&self, theta: f64, r: f64) -> Vec3 {
        let way = self.u.scale(theta.cos()).add(self.v.scale(theta.sin()));
        self.base.scale(r.cos()).add(way.scale(r.sin()))
    }

    /// The point of the curve in the direction `theta`; `None` where the way out ends before it meets the curve.
    pub(crate) fn point(&self, theta: f64) -> Option<Vec3> {
        let reach = self.reach();
        if self.value(self.at(theta, reach), reach) < 0.0 || self.value(self.base, 0.0) >= 0.0 {
            return None;
        }
        let (mut low, mut high) = (0.0, reach);
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            if self.value(self.at(theta, middle), middle) < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(self.at(theta, high))
    }

    /// The point of the curve, or where the way out ends when it does not meet it: for drawing between the
    /// ends of what is defined.
    pub(crate) fn point_or_end(&self, theta: f64) -> Vec3 {
        self.point(theta)
            .unwrap_or_else(|| self.at(theta, self.reach()))
    }

    /// The runs `(from, to)` of directions, `to` beyond `from` and at most a turn on, in which the curve is defined.
    pub(crate) fn runs(&self) -> Vec<(f64, f64)> {
        let theta = |i: usize| TAU * i as f64 / DIRECTIONS as f64;
        let defined: Vec<bool> = (0..DIRECTIONS)
            .map(|i| self.point(theta(i)).is_some())
            .collect();
        let Some(gap) = defined.iter().position(|d| !d) else {
            return vec![(0.0, TAU)];
        };
        // Where, between a direction with the curve and one without, it stops.
        let edge = |with: f64, without: f64| {
            let (mut with, mut without) = (with, without);
            for _ in 0..40 {
                let middle = (with + without) / 2.0;
                if self.point(middle).is_some() {
                    with = middle;
                } else {
                    without = middle;
                }
            }
            with
        };
        let mut out = Vec::new();
        let mut start: Option<usize> = None;
        for k in 1..=DIRECTIONS {
            let i = (gap + k) % DIRECTIONS;
            let here = defined[i];
            match (start, here) {
                (None, true) => start = Some(k),
                (Some(first), false) => {
                    let (a, b) = (gap + first, gap + k - 1);
                    let from = edge(theta(a), theta(a) - TAU / DIRECTIONS as f64);
                    let to = edge(theta(b), theta(b) + TAU / DIRECTIONS as f64);
                    out.push((from, to));
                    start = None;
                }
                _ => {}
            }
        }
        out
    }
}

/// The closed curves of the conic `id`, or `None` when it is not one or is degenerate: an ellipse whose sum is
/// no more than the distance between the foci, a hyperbola through a point as far from one focus as from the
/// other or on the line of the foci beyond them, a parabola whose focus is on its line.
pub(crate) fn ovals(
    index: &Index,
    id: ObjectId,
    positions: &Positions,
    elliptic: bool,
) -> Option<Vec<Oval>> {
    let tolerance = RELATIVE_TOLERANCE.sqrt();
    let found = match &index.get(&id)?.kind {
        ObjectKind::Ellipse { f1, f2, through } => {
            let (a, b, t) = (
                vector_of(positions, f1)?,
                vector_of(positions, f2)?,
                vector_of(positions, through)?,
            );
            let sum = distance(elliptic, t, a) + distance(elliptic, t, b);
            let apart = distance(elliptic, a, b);
            if sum - apart <= tolerance {
                return None;
            }
            // On the sphere the sum is at most a whole turn less the distance between the foci; at that, the oval is a point.
            if !elliptic && TAU - apart - sum <= tolerance {
                return None;
            }
            let oval = Oval::new(
                elliptic,
                a,
                Rule::Sum {
                    other: b,
                    value: sum,
                },
            );
            vec![oval]
        }
        ObjectKind::Hyperbola { f1, f2, through } => {
            let (a, b, t) = (
                vector_of(positions, f1)?,
                vector_of(positions, f2)?,
                vector_of(positions, through)?,
            );
            let gap = (distance(elliptic, t, a) - distance(elliptic, t, b)).abs();
            let apart = distance(elliptic, a, b);
            if gap <= tolerance || apart - gap <= tolerance {
                return None;
            }
            vec![
                Oval::new(
                    elliptic,
                    a,
                    Rule::Gap {
                        other: b,
                        value: gap,
                    },
                ),
                Oval::new(
                    elliptic,
                    b,
                    Rule::Gap {
                        other: a,
                        value: gap,
                    },
                ),
            ]
        }
        ObjectKind::Parabola { focus, directrix } => {
            let f = vector_of(positions, focus)?;
            let normal = unit(scurve(index, *directrix, positions)?.n)?;
            if to_circle(f, normal) <= tolerance {
                return None;
            }
            vec![Oval::new(elliptic, f, Rule::Line { normal })]
        }
        _ => return None,
    };
    found
        .iter()
        .any(|oval| !oval.runs().is_empty())
        .then_some(found)
}

/// Where the curve crosses the equator `z = 0`, between the directions `from` and `to`: for cutting it where the
/// elliptic disk shows what is south of it as its antipodes.
pub(crate) fn equator_cuts(oval: &Oval, from: f64, to: f64) -> Vec<f64> {
    const STEPS: usize = 240;
    let z = |t: f64| oval.point_or_end(t).z;
    let mut cuts = Vec::new();
    let mut last = (from, z(from));
    for i in 1..=STEPS {
        let t = from + (to - from) * i as f64 / STEPS as f64;
        let here = z(t);
        if (last.1 > 0.0) != (here > 0.0) {
            let (mut a, mut b) = (last.0, t);
            let a_north = last.1 > 0.0;
            for _ in 0..40 {
                let m = (a + b) / 2.0;
                if (z(m) > 0.0) == a_north {
                    a = m;
                } else {
                    b = m;
                }
            }
            let cut = (a + b) / 2.0;
            if cut > from + PARAMETER_TOLERANCE && cut < to - PARAMETER_TOLERANCE {
                cuts.push(cut);
            }
        }
        last = (t, here);
    }
    cuts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Construction;

    fn world(c: &Construction, elliptic: bool) -> (Positions, Vec<(ObjectId, GeometryObject)>) {
        let positions = if elliptic {
            c.elliptic_positions()
        } else {
            c.spherical_positions()
        };
        (
            positions,
            c.objects.iter().map(|o| (o.id, o.clone())).collect(),
        )
    }

    /// The largest amount by which a point of the oval's curve breaks its rule, over every direction it is defined in.
    fn slack(
        c: &Construction,
        id: ObjectId,
        elliptic: bool,
        rule: &dyn Fn(Vec3) -> f64,
    ) -> (f64, usize) {
        let (positions, objects) = world(c, elliptic);
        let index: Index = objects.iter().map(|(id, o)| (*id, o)).collect();
        let (mut worst, mut count) = (0.0f64, 0);
        for oval in ovals(&index, id, &positions, elliptic).unwrap() {
            for (from, to) in oval.runs() {
                for i in 0..=50 {
                    let t = from + (to - from) * f64::from(i) / 50.0;
                    if let Some(p) = oval.point(t) {
                        worst = worst.max(rule(p).abs());
                        count += 1;
                    }
                }
            }
        }
        (worst, count)
    }

    fn foci(c: &mut Construction) -> [ObjectId; 3] {
        [(-0.3, 0.1), (0.35, -0.1), (0.1, 0.5)].map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap())
    }

    #[test]
    fn an_ellipse_keeps_the_sum_of_distances_on_the_sphere_and_in_the_elliptic_plane() {
        for elliptic in [false, true] {
            let mut c = if elliptic {
                Construction::new_elliptic()
            } else {
                Construction::new_spherical()
            };
            let [f1, f2, t] = foci(&mut c);
            let ellipse = c.add_ellipse(f1, f2, t).unwrap();
            let (positions, _) = world(&c, elliptic);
            let v = |id: ObjectId| vector_of(&positions, &id).unwrap();
            let sum = distance(elliptic, v(t), v(f1)) + distance(elliptic, v(t), v(f2));
            let (worst, count) = slack(&c, ellipse, elliptic, &|p| {
                distance(elliptic, p, v(f1)) + distance(elliptic, p, v(f2)) - sum
            });
            assert!(
                count > 40 && worst < 1e-9,
                "elliptic {elliptic}: {count} points, off by {worst}"
            );
            // It is drawn, and a point between the foci gives no ellipse.
            let drawn = if elliptic {
                c.elliptic_curves(300.0, 0.25)
            } else {
                c.spherical_curves(300.0, 0.25)
            };
            assert!(drawn
                .iter()
                .any(|(id, run)| *id == ellipse && run.len() > 40));
            let middle = c.add_midpoint(f1, f2).unwrap();
            assert!(c.add_ellipse(f1, f2, middle).is_err());
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        }
    }

    #[test]
    fn a_hyperbola_keeps_the_difference_and_a_parabola_the_distance_to_its_line() {
        for elliptic in [false, true] {
            let mut c = if elliptic {
                Construction::new_elliptic()
            } else {
                Construction::new_spherical()
            };
            let [f1, f2, t] = foci(&mut c);
            let hyperbola = c.add_hyperbola(f1, f2, t).unwrap();
            let (positions, _) = world(&c, elliptic);
            let v = |id: ObjectId| vector_of(&positions, &id).unwrap();
            let gap = (distance(elliptic, v(t), v(f1)) - distance(elliptic, v(t), v(f2))).abs();
            let (worst, count) = slack(&c, hyperbola, elliptic, &|p| {
                (distance(elliptic, p, v(f1)) - distance(elliptic, p, v(f2))).abs() - gap
            });
            assert!(
                count > 40 && worst < 1e-9,
                "elliptic {elliptic}: {count} points, off by {worst}"
            );

            let (a, b) = (
                c.add_point(Vec2::new(-0.2, -0.3)).unwrap(),
                c.add_point(Vec2::new(0.3, -0.35)).unwrap(),
            );
            let line = c.add_line(a, b).unwrap();
            let parabola = c.add_parabola(f1, line).unwrap();
            let (positions, objects) = world(&c, elliptic);
            let index: Index = objects.iter().map(|(id, o)| (*id, o)).collect();
            let normal = scurve(&index, line, &positions).unwrap().n;
            let focus = vector_of(&positions, &f1).unwrap();
            let (worst, count) = slack(&c, parabola, elliptic, &|p| {
                distance(elliptic, p, focus) - to_circle(p, normal)
            });
            assert!(
                count > 40 && worst < 1e-9,
                "elliptic {elliptic}: {count} points, off by {worst}"
            );
            // A focus on its line has no parabola.
            assert!(c.add_parabola(a, line).is_err());
        }
    }
}
