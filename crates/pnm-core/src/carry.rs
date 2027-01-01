//! An arrow carried round a polygon without ever being turned on the way.
//!
//! Every plane here is drawn so that angles are the true ones, and along a shortest line such an arrow keeps its angle
//! with the line. So on a side it turns by just as much as the side turns in the drawing, and at a corner not at all. What
//! it has turned by when it is back is the curvature inside: the curvature times the area where that is the same
//! everywhere.

use crate::geometry::GeometryFamily;
use crate::kappa::{times, Kappa};
use crate::measure::{Measurement, Quantity};
use crate::view::ViewMap;
use crate::{Construction, ObjectId, ObjectKind, Vec2};

/// A place on the way round and the direction of the way there, of length 1 in the drawing.
pub(crate) type Way = (Vec2, Vec2);
/// The places on each side of a polygon, one side after the other.
pub(crate) type Sides = Vec<Vec<Way>>;

/// How many places of the way round are given, as nearly as the sides allow.
const STEPS: f64 = 96.0;
/// How many of these are drawn.
pub(crate) const CARRIED: usize = 24;

/// What comes of carrying an arrow round a polygon, anticlockwise from its first corner.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Carried {
    /// By how much it has turned to the left when it is back, in radians.
    pub turn: f64,
    /// Where it is on the way, evenly spread on each side, and where it points.
    pub arrows: Vec<Way>,
    /// How long the way is.
    pub length: f64,
}

/// Those of `last + 1` places at which an arrow is drawn on its way.
pub(crate) fn between(last: usize) -> Vec<usize> {
    (1..CARRIED)
        .map(|i| (i * last + CARRIED / 2) / CARRIED)
        .collect()
}

/// Places evenly spread on sides of these lengths, one list for each side: `at` gives the one at a length along a side.
pub(crate) fn spread(lengths: &[f64], at: impl Fn(usize, f64) -> Way) -> Sides {
    let all: f64 = lengths.iter().sum();
    lengths
        .iter()
        .enumerate()
        .map(|(side, length)| {
            let steps = (STEPS * length / all).ceil().max(1.0);
            (0..=steps as usize)
                .map(|k| at(side, length * k as f64 / steps))
                .collect()
        })
        .collect()
}

/// The same way round in the other direction, from the same corner.
fn back(sides: Sides) -> Sides {
    let turned = |side: Vec<Way>| {
        side.into_iter()
            .rev()
            .map(|(at, way)| (at, way * -1.0))
            .collect()
    };
    sides.into_iter().rev().map(turned).collect()
}

/// Carries an arrow round `sides`, which it leaves along the first of them.
fn carry(sides: &[Vec<Way>]) -> Vec<Way> {
    let mut arrow = sides[0][0].1;
    let mut out = Vec::new();
    for side in sides {
        let (_, first) = side[0];
        let kept = times(arrow, Vec2::new(first.x, -first.y));
        out.extend(side.iter().map(|(at, way)| (*at, times(kept, *way))));
        arrow = out[out.len() - 1].1;
    }
    out
}

/// How far beside its corner the number is, across and up, in pixels.
const BESIDE_PX: [f64; 2] = [62.0, 30.0];
/// The longest an arrow is on the unit sphere.
pub(crate) const CARRIED_LENGTH: f64 = 0.16;

/// [`Construction::carried_strokes`] of a measurement, which are none when it is not of a carried arrow.
pub(crate) fn turned_arrows(
    c: &Construction,
    quantity: Quantity,
    targets: &[ObjectId],
    most: f64,
) -> Vec<(f64, Vec<Vec<Vec2>>)> {
    if quantity == Quantity::Turn {
        c.carried_strokes(targets[0], most)
    } else {
        Vec::new()
    }
}

impl Construction {
    /// What comes of carrying an arrow round a polygon; `None` where the polygon is undefined, or has a corner at infinity.
    pub(crate) fn carried_round(&self, polygon: ObjectId) -> Option<Carried> {
        let ObjectKind::Polygon { vertices } = &self.get(polygon)?.kind else {
            return None;
        };
        if self.geometry.family == GeometryFamily::Riemannian {
            let (sides, turn) = self.riemann_ways(polygon)?;
            let (sides, turn) = if turn.1 {
                (back(sides), -turn.0)
            } else {
                (sides, turn.0)
            };
            let arrows = carry(&sides);
            let length = self.riemann_round(polygon)?;
            return Some(Carried {
                turn,
                arrows,
                length,
            });
        }
        // The disk and the sphere are drawn at half the size of the plane of constant curvature.
        let (plane, size) = match self.geometry.family {
            GeometryFamily::Euclidean => (Kappa(0.0), 1.0),
            GeometryFamily::Hyperbolic => (Kappa(-1.0), 2.0),
            GeometryFamily::Spherical => (Kappa(1.0), 2.0),
            GeometryFamily::Curvature => (self.kappa(), 1.0),
            _ => return None,
        };
        let positions = self.positions();
        let corners: Vec<Vec2> = vertices
            .iter()
            .map(|id| positions.get(id).map(|p| *p * size))
            .collect::<Option<_>>()?;
        let n = corners.len();
        let ways = (0..n)
            .map(|i| plane.way(corners[i], corners[(i + 1) % n]))
            .collect::<Option<Vec<_>>>()?;
        let lengths: Vec<f64> = ways.iter().map(|(_, length)| *length).collect();
        let sides = spread(&lengths, |side, t| {
            let (at, way) = plane.going(corners[side], ways[side].0, t);
            (at * (1.0 / size), way)
        });
        let area: f64 = (1..n - 1)
            .map(|i| plane.triangle(corners[0], corners[i], corners[i + 1]))
            .sum();
        let sides = if area < 0.0 { back(sides) } else { sides };
        Some(Carried {
            turn: plane.0 * area.abs(),
            arrows: carry(&sides),
            length: lengths.iter().sum(),
        })
    }

    /// Gives the measurements that are of a carried arrow their value, in degrees, and their place.
    pub(crate) fn with_turns(
        &self,
        mut measured: Vec<Measurement>,
        pixels_per_unit: f64,
    ) -> Vec<Measurement> {
        for m in &mut measured {
            let Some(ObjectKind::Measure {
                quantity: Quantity::Turn,
                targets,
            }) = self.get(m.id).map(|o| &o.kind)
            else {
                continue;
            };
            let carried = self.carried_round(targets[0]);
            m.value = carried.as_ref().map(|c| c.turn.to_degrees());
            if let Some(c) = &carried {
                m.anchor = self.turn_anchor(&c.arrows, pixels_per_unit);
            }
        }
        measured
    }

    /// An arrow carried round a polygon as lines of the drawing, for a picture on a surface: how strongly each list of them
    /// shows, first those on the way and then how it left and came back. No arrow is longer than `most` on the surface.
    pub(crate) fn carried_strokes(
        &self,
        polygon: ObjectId,
        most: f64,
    ) -> Vec<(f64, Vec<Vec<Vec2>>)> {
        let Some(carried) = self.carried_round(polygon) else {
            return Vec::new();
        };
        let size = most.min(carried.length / CARRIED as f64 * 1.1);
        let last = carried.arrows.len() - 1;
        let arrow = |k: &usize, size: f64| {
            let (at, way) = carried.arrows[*k];
            let stretched = match self.geometry.family {
                GeometryFamily::Riemannian => self.riemann_factor(at),
                GeometryFamily::Hyperbolic => 2.0 / (1.0 - at.x * at.x - at.y * at.y),
                _ => 2.0 / (1.0 + at.x * at.x + at.y * at.y),
            };
            let long = size / stretched;
            let to = |along: f64, aside: f64| {
                at + way * (along * long) + Vec2::new(-way.y, way.x) * (aside * long)
            };
            let tip = to(1.0, 0.0);
            let shaft = (0..4).map(|i| to(f64::from(i) / 4.0, 0.0));
            shaft
                .chain([tip, to(0.66, 0.17), tip, to(0.66, -0.17)])
                .collect()
        };
        let draw = |which: &[usize], size: f64| which.iter().map(|k| arrow(k, size)).collect();
        vec![
            (0.42, draw(&between(last), size)),
            (1.0, draw(&[0, last], most.min(size * 1.5))),
        ]
    }

    /// The way of every arrow that is carried round a polygon, as the model shows it: for its measurement
    /// `[x, y, dx, dy]` at each place, with `(dx, dy)` of length 1. Places that are not shown are left out.
    pub fn carried_arrows(&self, map: ViewMap) -> Vec<(ObjectId, Vec<f64>)> {
        self.objects
            .iter()
            .filter_map(|object| {
                let ObjectKind::Measure {
                    quantity: Quantity::Turn,
                    targets,
                } = &object.kind
                else {
                    return None;
                };
                let arrows = self.carried_round(targets[0])?.arrows;
                let shown = arrows
                    .into_iter()
                    .filter_map(|(at, way)| map.arrow(at, way))
                    .flat_map(|(at, way)| [at.x, at.y, way.x, way.y])
                    .collect();
                Some((object.id, shown))
            })
            .collect()
    }

    /// Where the number of a carried arrow is written: outside, beside the corner it starts from, or inside where there is no
    /// room in the plane.
    fn turn_anchor(&self, arrows: &[Way], pixels_per_unit: f64) -> Vec2 {
        let sum = arrows.iter().fold(Vec2::ZERO, |sum, (at, _)| sum + *at);
        let (middle, corner) = (sum * (1.0 / arrows.len() as f64), arrows[0].0);
        let out = corner - middle;
        let out = out * (1.0 / (out.length() * pixels_per_unit).max(f64::MIN_POSITIVE));
        let beside = corner + Vec2::new(out.x * BESIDE_PX[0], out.y * BESIDE_PX[1]);
        let rim = match self.geometry.family {
            GeometryFamily::Hyperbolic => 1.0,
            GeometryFamily::Curvature => self.curvature_rim().unwrap_or(f64::INFINITY),
            _ => f64::INFINITY,
        };
        if beside.length() < rim {
            beside
        } else {
            middle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conformal::turn_between;

    #[test]
    fn on_the_globe_it_is_written_and_drawn_too() {
        use crate::space::ItemKind;
        let mut c = Construction::new_spherical();
        let (carried, ..) = measured(&mut c, &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
        assert!((carried.length - 1.5 * std::f64::consts::PI).abs() < 1e-9);
        let items = c.spherical_items();
        let said = |words: &str| items.iter().any(|i| i.label.as_deref() == Some(words));
        let words: Vec<_> = items.iter().filter_map(|i| i.label.as_deref()).collect();
        assert!(said("turn = 90°"), "{words:?}");
        let arrows = |i: &&crate::space::Item| match &i.kind {
            ItemKind::Polyline { runs, .. } => runs.len() == CARRIED - 1,
            _ => false,
        };
        assert_eq!(items.iter().filter(arrows).count(), 1);
    }

    /// The polygon of these corners with what carrying an arrow round it says, and its area.
    fn measured(c: &mut Construction, corners: &[(f64, f64)]) -> (Carried, f64, f64) {
        let ids: Vec<ObjectId> = corners
            .iter()
            .map(|(x, y)| c.add_point(Vec2::new(*x, *y)).unwrap())
            .collect();
        let polygon = c.add_polygon(&ids).unwrap();
        let [turn, area] = [Quantity::Turn, Quantity::Area].map(|q| {
            let id = c.add_measure(q, vec![polygon]).unwrap();
            let all = c.measurements(50.0);
            all.iter().find(|m| m.id == id).unwrap().value.unwrap()
        });
        (c.carried_round(polygon).unwrap(), turn, area)
    }

    /// By how much the last arrow is turned from the first, in degrees from -180 to 180.
    fn seen(carried: &Carried) -> f64 {
        let (first, last) = (carried.arrows[0], carried.arrows[carried.arrows.len() - 1]);
        assert!(first.0.distance(last.0) < 1e-9, "it comes back");
        turn_between(first.1, last.1).to_degrees()
    }

    #[test]
    fn an_arrow_comes_back_turned_by_the_curvature_times_the_area() {
        let corners = [(0.1, -0.3), (0.5, 0.2), (-0.1, 0.4), (-0.4, 0.0)];
        for (mut c, k) in [
            (Construction::new(), 0.0),
            (Construction::new_hyperbolic(), -1.0),
            (Construction::new_spherical(), 1.0),
            (Construction::new_curvature(0.4).unwrap(), 0.4),
            (Construction::new_curvature(-0.7).unwrap(), -0.7),
        ] {
            let (carried, turn, area) = measured(&mut c, &corners);
            assert!((turn - (k * area).to_degrees()).abs() < 1e-8, "{k}: {turn}");
            assert!((seen(&carried) - turn).abs() < 1e-8, "{k}: {turn}");
            // The other way round the figure is the same.
            let mut back = corners;
            back[1..].reverse();
            let (_, again, _) = measured(&mut c, &back);
            assert!((again - turn).abs() < 1e-8);
        }
    }

    #[test]
    fn round_an_octant_it_turns_by_a_right_angle() {
        let mut c = Construction::new_spherical();
        let (carried, turn, _) = measured(&mut c, &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
        assert!((turn - 90.0).abs() < 1e-8 && (seen(&carried) - 90.0).abs() < 1e-8);
    }

    #[test]
    fn a_corner_at_infinity_is_never_reached() {
        let mut c = Construction::new_hyperbolic();
        let ids = [(0.0, 0.0), (1.0, 0.0), (0.0, 0.5)]
            .map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let polygon = c.add_polygon(&ids).unwrap();
        c.add_measure(Quantity::Turn, vec![polygon]).unwrap();
        assert_eq!(c.measurements(50.0)[0].value, None);
        assert!(c.carried_arrows(c.view_map()).is_empty());
    }

    #[test]
    fn round_the_tip_of_a_cone_it_turns_by_the_angle_that_is_missing() {
        let round = [(1.0, -0.8), (0.9, 1.0), (-1.1, 0.7), (-0.8, -1.0)];
        let beside = round.map(|(x, y)| (x + 4.0, y));
        for (corners, expected) in [(round, 36.0), (beside, 0.0)] {
            let mut c = Construction::new_riemannian();
            c.geometry.strings = true;
            let tip = c.add_point(Vec2::ZERO).unwrap();
            c.add_hole(tip, 0.1).unwrap();
            let (carried, turn, _) = measured(&mut c, &corners);
            assert!((turn - expected).abs() < 1e-6, "{turn}");
            assert!((seen(&carried) - turn).abs() < 1e-6);
        }
    }

    #[test]
    fn beside_a_hole_it_turns_by_the_curvature_there() {
        let mut c = Construction::new_riemannian();
        let hole = c.add_point(Vec2::ZERO).unwrap();
        c.add_hole(hole, 0.5).unwrap();
        let at = Vec2::new(3.0, 1.0);
        let small = [(0.05, -0.05), (0.05, 0.05), (-0.05, 0.05), (-0.05, -0.05)];
        let (carried, turn, area) = measured(&mut c, &small.map(|(x, y)| (at.x + x, at.y + y)));
        let expected = (c.field().curvature(at) * area).to_degrees();
        assert!(
            (turn / expected - 1.0).abs() < 0.01,
            "{turn} and {expected}"
        );
        assert!((seen(&carried) - turn).abs() < 1e-6);
    }

    #[test]
    fn every_model_shows_the_arrows() {
        let mut c = Construction::new_hyperbolic();
        measured(&mut c, &[(0.1, 0.2), (0.6, -0.1), (-0.3, -0.5)]);
        let plain = c.carried_arrows(c.view_map());
        c.set_model(crate::geometry::GeometryModel::KleinDisk)
            .unwrap();
        let klein = c.carried_arrows(c.view_map());
        assert_eq!(plain[0].1.len(), klein[0].1.len());
        for arrow in klein[0].1.chunks(4) {
            assert!((arrow[2].hypot(arrow[3]) - 1.0).abs() < 1e-12);
        }
        // The first side is straight there, and the arrow lies along it.
        let (a, b) = (&klein[0].1[..4], &klein[0].1[4..8]);
        let way = Vec2::new(b[0] - a[0], b[1] - a[1]);
        assert!(turn_between(way, Vec2::new(a[2], a[3])).abs() < 1e-9);
    }
}
