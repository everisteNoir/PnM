//! What always holds in a figure, as far as trying it out can tell: points on one line, lines through one point and points
//! on one circle that were not put there.
//!
//! The figure is drawn again with its free points elsewhere, many times over. What holds every time is reported, except
//! what holds by how the objects are made. It is a trial and not a proof.

use crate::geometry::GeometryFamily;
use crate::space::Vec3;
use crate::{Construction, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// How often the figure is drawn elsewhere, and how many of these have to show something for it to count.
const TRIES: usize = 24;
const ENOUGH: usize = 12;
/// The most points, and the most lines, that are looked at.
const MOST: usize = 40;
/// What is this close to zero, of figures as large as 1, is zero.
const ZERO: f64 = 1.0e2 * PARAMETER_TOLERANCE;
/// Places this close to each other say nothing about a third one.
const APART: f64 = 1.0e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Points on one line.
    Line,
    /// Lines through one point.
    Point,
    /// Points on one circle.
    Circle,
}

/// Something that held in every position that was tried.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Always {
    pub relation: Relation,
    pub objects: Vec<ObjectId>,
}

/// One position of the figure. Lines are the planes through the middle that cut them out.
struct Try {
    places: Vec<Option<(Vec2, Vec3)>>,
    lines: Vec<Option<Vec3>>,
}

fn unit(v: Vec3) -> Option<Vec3> {
    let length = v.length();
    (length.is_finite() && length > ZERO).then(|| v.scale(1.0 / length))
}

/// Whether what is in some tries a number that should be zero is so in all of them, and in enough.
fn holds(tries: &[Try], of: impl Fn(&Try) -> Option<f64>) -> bool {
    let mut seen = 0;
    for value in tries.iter().filter_map(of) {
        if value.abs() > ZERO {
            return false;
        }
        seen += 1;
    }
    seen >= ENOUGH
}

impl Try {
    fn apart(&self, all: &[usize]) -> bool {
        let at = |k: usize| self.places[k].map(|(p, _)| p);
        all.iter().enumerate().all(|(n, a)| {
            let rest = all[n + 1..].iter();
            rest.clone()
                .all(|b| matches!((at(*a), at(*b)), (Some(p), Some(q)) if p.distance(q) > APART))
        })
    }

    fn in_line(&self, [a, b, c]: [usize; 3]) -> Option<f64> {
        let way = |k: usize| self.places[k].map(|(_, v)| v);
        self.apart(&[a, b, c])
            .then(|| Some(way(a)?.cross(way(b)?).dot(way(c)?)))?
    }

    fn on_circle(&self, all: [usize; 4]) -> Option<f64> {
        if !self.apart(&all) {
            return None;
        }
        let [a, b, c, d] = all.map(|k| self.places[k].map(|(p, _)| p));
        let (d, row) = (d?, |p: Vec2, d: Vec2| {
            let p = p - d;
            Vec3::new(p.x, p.y, p.x * p.x + p.y * p.y)
        });
        Some(row(a?, d).cross(row(b?, d)).dot(row(c?, d)))
    }

    fn through_one(&self, [a, b, c]: [usize; 3]) -> Option<f64> {
        let (a, b, c) = (self.lines[a]?, self.lines[b]?, self.lines[c]?);
        let meet = |p: Vec3, q: Vec3| p.cross(q).length() > APART;
        (meet(a, b) && meet(b, c) && meet(a, c)).then(|| a.cross(b).dot(c))
    }

    fn lies_on(&self, point: usize, line: usize) -> Option<f64> {
        Some(self.places[point]?.1.dot(self.lines[line]?))
    }
}

/// Sets of things of which every one goes with the first ones, each set once and none within another.
fn largest(mut sets: Vec<BTreeSet<usize>>) -> Vec<BTreeSet<usize>> {
    sets.sort_by_key(|set| std::cmp::Reverse(set.len()));
    let mut out: Vec<BTreeSet<usize>> = Vec::new();
    for set in sets {
        if !out.iter().any(|larger| set.is_subset(larger)) {
            out.push(set);
        }
    }
    out
}

impl Construction {
    /// Whether a figure can be tried out in this geometry.
    pub fn can_try(&self) -> bool {
        use GeometryFamily::{Euclidean, Hyperbolic, Spherical};
        matches!(self.geometry.family, Euclidean | Hyperbolic | Spherical)
    }

    /// Where the points and lines are, for a figure whose middle and size are given.
    fn tried(&self, points: &[ObjectId], lines: &[ObjectId], middle: Vec2, size: f64) -> Try {
        let family = self.geometry.family;
        let flat = family == GeometryFamily::Euclidean;
        let shown = |p: Vec2| if flat { (p - middle) * (1.0 / size) } else { p };
        let raised = |p: Vec2| {
            let square = p.x * p.x + p.y * p.y;
            match family {
                GeometryFamily::Hyperbolic => unit(Vec3::new(2.0 * p.x, 2.0 * p.y, 1.0 + square)),
                GeometryFamily::Spherical => unit(Vec3::new(2.0 * p.x, 2.0 * p.y, 1.0 - square)),
                _ => unit(Vec3::new(p.x, p.y, 1.0)),
            }
        };
        let positions = self.positions();
        let places = points.iter().map(|id| {
            let p = shown(*positions.get(id)?);
            Some((p, raised(p)?))
        });
        let ends: BTreeMap<ObjectId, (Vec2, Vec2)> = if flat {
            let straights = self.straight_geometries().into_iter();
            straights
                .map(|(id, s)| {
                    (
                        id,
                        (
                            s.origin,
                            s.origin + s.direction * (size / s.direction.length()),
                        ),
                    )
                })
                .collect()
        } else {
            let curves = match family {
                GeometryFamily::Hyperbolic => self.hyperbolic_curves(100.0, 0.25),
                _ => self.spherical_curves(100.0, 0.25),
            };
            let two = |flat: &[f64]| {
                let runs = flat
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| Vec2::new(p[0], p[1]));
                let run: Vec<Vec2> = runs.filter(|p| p.is_finite()).collect();
                let other = if run.len() > 3 {
                    run.len() / 3
                } else {
                    run.len().checked_sub(1)?
                };
                Some((run[0], run[other]))
            };
            curves
                .into_iter()
                .filter_map(|(id, flat)| Some((id, two(&flat)?)))
                .collect()
        };
        let lines = lines.iter().map(|id| {
            let (a, b) = ends.get(id)?;
            unit(raised(shown(*a))?.cross(raised(shown(*b))?))
        });
        Try {
            places: places.collect(),
            lines: lines.collect(),
        }
    }

    /// What held in every one of many positions of the figure and not by how it is made; `None` in a geometry where it
    /// cannot be tried.
    pub fn always_true(&self) -> Option<Vec<Always>> {
        if !self.can_try() {
            return None;
        }
        let shown = |is: fn(&ObjectKind) -> bool| -> Vec<ObjectId> {
            let all = self.objects().iter().filter(|o| !o.hidden && is(&o.kind));
            all.map(|o| o.id).take(MOST).collect()
        };
        let (points, lines) = (shown(ObjectKind::is_point), shown(ObjectKind::is_straight));
        let positions = self.positions();
        let at: Vec<Vec2> = points
            .iter()
            .filter_map(|id| positions.get(id).copied())
            .collect();
        if at.len() < 2 {
            return Some(Vec::new());
        }
        let middle = at.iter().fold(Vec2::ZERO, |sum, p| sum + *p) * (1.0 / at.len() as f64);
        let size = at.iter().map(|p| p.distance(middle)).fold(0.0, f64::max);
        let free: Vec<(ObjectId, Vec2)> = self
            .objects()
            .iter()
            .filter(|o| {
                matches!(
                    o.kind,
                    ObjectKind::Point { .. } | ObjectKind::PointOn { .. }
                )
            })
            .filter_map(|o| Some((o.id, *positions.get(&o.id)?)))
            .collect();
        // The same places every time, so that the answer is the same as well.
        let mut state = 0x9e37_79b9_u32;
        let mut dice = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0
        };
        let tries: Vec<Try> = (0..TRIES)
            .map(|_| {
                let mut figure = self.clone();
                for (id, p) in &free {
                    let mut to = *p + Vec2::new(dice(), dice()) * (size * 0.7);
                    if self.geometry.family == GeometryFamily::Hyperbolic && to.length() > 0.9 {
                        to = to * (0.9 / to.length());
                    }
                    // One that is held stays where it is.
                    let _ = figure.move_point(*id, to);
                }
                figure.tried(&points, &lines, middle, size.max(ZERO))
            })
            .collect();

        // Which points are on a line by how they are made: it goes through them, or they are of it, or only of such points.
        let of = |id: ObjectId| {
            self.get(id)
                .map(|o| o.kind.dependencies())
                .unwrap_or_default()
        };
        let made_of = |k: usize, known: &BTreeSet<usize>| {
            let all = of(points[k]);
            !all.is_empty()
                && all.iter().all(|id| {
                    points
                        .iter()
                        .position(|p| p == id)
                        .is_some_and(|p| known.contains(&p))
                })
        };
        let grown = |mut known: BTreeSet<usize>, among: &BTreeSet<usize>| {
            for k in among {
                if !known.contains(k) && made_of(*k, &known) {
                    known.insert(*k);
                }
            }
            known
        };
        let on: Vec<(BTreeSet<usize>, BTreeSet<usize>)> = (0..lines.len())
            .map(|l| {
                let all: BTreeSet<usize> = (0..points.len())
                    .filter(|p| holds(&tries, |t| t.lies_on(*p, l)))
                    .collect();
                let needs = of(lines[l]);
                let direct = |p: &&usize| {
                    needs.contains(&points[**p]) || of(points[**p]).contains(&lines[l])
                };
                let known = all.iter().filter(direct).copied().collect();
                (grown(known, &all), all)
            })
            .collect();
        let mut out = Vec::new();
        let mut say = |relation, objects| out.push(Always { relation, objects });
        let n = points.len();

        let mut sets = Vec::new();
        for a in 0..n {
            for b in a + 1..n {
                let rest = (b + 1..n).filter(|c| holds(&tries, |t| t.in_line([a, b, *c])));
                let set: BTreeSet<usize> = rest.chain([a, b]).collect();
                if set.len() > 2 {
                    sets.push(set);
                }
            }
        }
        let rows = largest(sets);
        for row in &rows {
            let drawn = on.iter().any(|(known, _)| row.is_subset(known));
            let pairs = row.iter().flat_map(|a| row.iter().map(move |b| [*a, *b]));
            let mut made = pairs.filter(|[a, b]| a < b);
            if !drawn && !made.any(|two| grown(two.into(), row) == *row) {
                say(Relation::Line, row.iter().map(|k| points[*k]).collect());
            }
        }

        let mut sets = Vec::new();
        for a in 0..lines.len() {
            for b in a + 1..lines.len() {
                let rest =
                    (b + 1..lines.len()).filter(|c| holds(&tries, |t| t.through_one([a, b, *c])));
                let set: BTreeSet<usize> = rest.chain([a, b]).collect();
                if set.len() > 2 {
                    sets.push(set);
                }
            }
        }
        for star in largest(sets) {
            let met = (0..n).find(|p| star.iter().all(|l| on[*l].1.contains(p)));
            if !(0..n).any(|p| star.iter().all(|l| on[*l].0.contains(&p))) {
                let all = star.iter().map(|l| lines[*l]);
                say(Relation::Point, all.chain(met.map(|p| points[p])).collect());
            }
        }

        let mut sets = Vec::new();
        for a in 0..n {
            for b in a + 1..n {
                for c in b + 1..n {
                    if rows
                        .iter()
                        .any(|row| [a, b, c].iter().all(|k| row.contains(k)))
                    {
                        continue;
                    }
                    let rest = (c + 1..n).filter(|d| holds(&tries, |t| t.on_circle([a, b, c, *d])));
                    let set: BTreeSet<usize> = rest.chain([a, b, c]).collect();
                    if set.len() > 3 {
                        sets.push(set);
                    }
                }
            }
        }
        let circles: Vec<ObjectId> = self
            .objects()
            .iter()
            .filter(|o| o.kind.is_circle())
            .map(|o| o.id)
            .collect();
        for ring in largest(sets) {
            let by = |circle: &ObjectId| {
                let needs = of(*circle);
                ring.iter()
                    .all(|k| needs.contains(&points[*k]) || of(points[*k]).contains(circle))
            };
            if !circles.iter().any(by) {
                say(Relation::Circle, ring.iter().map(|k| points[*k]).collect());
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::euclid::CentreKind;

    fn triangle(mut c: Construction) -> (Construction, [ObjectId; 3], [ObjectId; 3]) {
        let p = [(0.0, 0.0), (0.5, 0.05), (0.15, 0.4)]
            .map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let sides = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| c.add_line(p[a], p[b]).unwrap());
        (c, p, sides)
    }

    fn found(c: &Construction) -> Vec<(Relation, Vec<u32>)> {
        let all = c.always_true().unwrap();
        all.into_iter()
            .map(|a| (a.relation, a.objects.iter().map(|o| o.0).collect()))
            .collect()
    }

    #[test]
    fn the_heights_of_a_triangle_meet_in_every_geometry() {
        for c in [
            Construction::new(),
            Construction::new_hyperbolic(),
            Construction::new_spherical(),
        ] {
            let (mut c, p, sides) = triangle(c);
            assert!(
                found(&c).is_empty(),
                "{:?} {:?}",
                c.geometry.family,
                found(&c)
            );
            let heights = [0, 1, 2].map(|k| c.add_perpendicular(p[k], sides[k]).unwrap());
            let all = found(&c);
            assert_eq!(
                all,
                [(Relation::Point, heights.map(|h| h.0).to_vec())],
                "{:?}",
                c.geometry.family
            );
        }
    }

    #[test]
    fn three_centres_of_a_triangle_are_in_line() {
        let (mut c, p, _) = triangle(Construction::new());
        use CentreKind::{Centroid, Circumcentre, Orthocentre};
        let centres = [Centroid, Circumcentre, Orthocentre]
            .map(|kind| c.add_triangle_centre(p[0], p[1], p[2], kind).unwrap());
        assert!(found(&c).contains(&(Relation::Line, centres.map(|h| h.0).to_vec())));
    }

    #[test]
    fn nine_points_are_on_one_circle() {
        let (mut c, p, sides) = triangle(Construction::new());
        let middles = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| c.add_midpoint(p[a], p[b]).unwrap());
        let heights = [0, 1, 2].map(|k| c.add_perpendicular(p[k], sides[k]).unwrap());
        let feet = [0, 1, 2].map(|k| c.add_intersection(heights[k], sides[k], 0).unwrap());
        let six: Vec<u32> = middles.iter().chain(&feet).map(|o| o.0).collect();
        let all = found(&c);
        assert!(all.contains(&(Relation::Circle, six)), "{all:?}");
        // The middle of a side is in line with its ends by how it is made.
        assert!(
            all.iter().all(|(relation, _)| *relation != Relation::Line),
            "{all:?}"
        );
    }

    #[test]
    fn what_holds_only_now_is_not_reported() {
        let mut c = Construction::new();
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0), (1.0, -1.0)] {
            c.add_point(Vec2::new(x, y)).unwrap();
        }
        assert!(found(&c).is_empty());
        assert!(Construction::new_projective().always_true().is_none());
    }
}
