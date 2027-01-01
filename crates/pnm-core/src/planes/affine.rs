//! The affine plane: the plane of Euclid without its ruler and its angles. What is left is what every slanted view of a
//! figure keeps: which points lie on a line, which lines are parallel, and how lengths on parallel lines and areas compare.
//!
//! Its figures are those of the Euclidean plane and are computed there ([`Plane::flat`]). Of its own it has only the two
//! arrows that it is counted along, any two that are not parallel. Where they go, all of the figure follows.

use super::{Built, Plane};
use crate::euclid::CentreKind;
use crate::measure::Quantity;
use crate::{
    cross, Construction, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How short and how long an arrow can be, and how narrow the angle between the two, as its sine.
const LENGTHS: std::ops::RangeInclusive<f64> = 0.1..=10.0;
const NARROWEST: f64 = 0.05;
/// A grid with more lines than this is not worth drawing.
const MOST_LINES: f64 = 600.0;
/// Two curves meet in so many points at most.
const MEETINGS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Affine {
    /// The two arrows, as they are drawn from the origin.
    pub u: Vec2,
    pub v: Vec2,
}

impl Default for Affine {
    fn default() -> Self {
        Self {
            u: Vec2::new(1.0, 0.0),
            v: Vec2::new(0.0, 1.0),
        }
    }
}

/// What the affine map that takes the corners of `from` to those of `to` makes of `p`.
pub(crate) fn image(p: Vec2, from: [Vec2; 3], to: [Vec2; 3]) -> Option<Vec2> {
    let [(b, c), (to_b, to_c)] = [from, to].map(|[a, b, c]| (b - a, c - a));
    let whole = cross(b, c);
    if whole.abs() <= RELATIVE_TOLERANCE * b.length() * c.length() {
        return None;
    }
    let at = p - from[0];
    let out = to[0] + to_b * (cross(at, c) / whole) + to_c * (cross(b, at) / whole);
    Some(out).filter(|p| p.is_valid())
}

impl Affine {
    fn triangle(self) -> [Vec2; 3] {
        [Vec2::ZERO, self.u, self.v]
    }

    /// The two numbers of a place, counted along the arrows. A place on one axis has exactly 0 along the other.
    pub(crate) fn numbers(self, p: Vec2) -> Vec2 {
        let whole = cross(self.u, self.v);
        let part = |a: Vec2, b: Vec2| {
            let off = cross(a, b);
            let there = off.abs() > RELATIVE_TOLERANCE * a.length() * b.length();
            if there {
                off / whole
            } else {
                0.0
            }
        };
        Vec2::new(part(p, self.v), part(self.u, p))
    }

    fn place(self, numbers: Vec2) -> Vec2 {
        self.u * numbers.x + self.v * numbers.y
    }

    /// The lines of the grid in a part of the plane, each a run after `NaN` and 1 if it is one of those that go when they
    /// come too close together.
    fn grid(self, [x0, y0, x1, y1]: [f64; 4], step: f64) -> Vec<f64> {
        let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
            .map(|(x, y)| self.numbers(Vec2::new(x, y)) * (1.0 / step));
        let ends = |of: fn(&Vec2) -> f64| {
            let all = corners.iter().map(of);
            [
                all.clone().fold(f64::INFINITY, f64::min).floor(),
                all.fold(f64::NEG_INFINITY, f64::max).ceil(),
            ]
        };
        let (a, b) = (ends(|p| p.x), ends(|p| p.y));
        let count = a[1] - a[0] + b[1] - b[0];
        if !(count > 0.0 && count <= MOST_LINES) {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut line = |at: f64, from: Vec2, to: Vec2| {
            let between = f64::from(at.rem_euclid(2.0) != 0.0);
            let [p, q] = [from, to].map(|n| self.place(n * step));
            out.extend([f64::NAN, between, p.x, p.y, q.x, q.y]);
        };
        for i in a[0] as i64..=a[1] as i64 {
            let at = i as f64;
            line(at, Vec2::new(at, b[0]), Vec2::new(at, b[1]));
        }
        for i in b[0] as i64..=b[1] as i64 {
            let at = i as f64;
            line(at, Vec2::new(a[0], at), Vec2::new(a[1], at));
        }
        out
    }

    /// The lines of the grid that an export with these corners shows something of, from end to end.
    pub(crate) fn ruling(self, min: Vec2, max: Vec2, step: f64) -> Vec<[Vec2; 2]> {
        let lines = self.grid([min.x, min.y, max.x, max.y], step);
        lines
            .chunks(6)
            .map(|line| [Vec2::new(line[2], line[3]), Vec2::new(line[4], line[5])])
            .collect()
    }
}

impl Plane for Affine {
    fn flat(&self) -> bool {
        true
    }

    fn is_valid(&self) -> bool {
        let (u, v) = (self.u.length(), self.v.length());
        LENGTHS.contains(&u)
            && LENGTHS.contains(&v)
            && cross(self.u, self.v).abs() >= NARROWEST * u * v
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        match kind {
            ObjectKind::Point { .. }
            | ObjectKind::PointOn { .. }
            | ObjectKind::Intersection { .. }
            | ObjectKind::Midpoint { .. }
            | ObjectKind::Center { .. }
            | ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::Parallel { .. }
            | ObjectKind::Polygon { .. }
            | ObjectKind::ConicFive { .. }
            | ObjectKind::ConicPolar { .. }
            | ObjectKind::ConicPole { .. }
            | ObjectKind::TangentAt { .. }
            | ObjectKind::Locus { .. }
            | ObjectKind::Translate { .. }
            | ObjectKind::Dilate { .. }
            | ObjectKind::Text { .. } => true,
            ObjectKind::TriangleCentre { centre, .. } => *centre == CentreKind::Centroid,
            // A half turn needs no angle: the centre is the middle.
            ObjectKind::Rotate { degrees, .. } => degrees.abs() == 180.0,
            ObjectKind::Measure { quantity, .. } => self.measures(*quantity),
            ObjectKind::Built { what, .. } => *what == Built::AffineImage,
            _ => false,
        }
    }

    fn measures(&self, quantity: Quantity) -> bool {
        quantity == Quantity::Ratio
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        c.positions()
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        c.get(id).is_some()
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        c.get(id).is_some()
    }

    fn meetings(&self, _c: &Construction, _first: ObjectId, _second: ObjectId) -> Vec<Vec2> {
        Vec::new()
    }

    fn curves(
        &self,
        _c: &Construction,
        _pixels_per_unit: f64,
        _tolerance: f64,
    ) -> Vec<super::Drawn> {
        Vec::new()
    }

    /// The figure goes where the arrows take it.
    fn changed(&self, c: &mut Construction) {
        let Some(super::PlaneConfig::Affine(old)) = c.geometry.plane else {
            return;
        };
        let carried = |p: Vec2| image(p, old.triangle(), self.triangle());
        let before = c.positions();
        for object in &mut c.objects {
            if let ObjectKind::Point { position } | ObjectKind::Text { position, .. } =
                &mut object.kind
            {
                *position = carried(*position).unwrap_or(*position);
            }
        }
        // A place on a conic is counted from its axes, and those are not carried along; nor is the order in which two conics
        // meet.
        let mut ids: Vec<ObjectId> = c.objects.iter().map(|o| o.id).collect();
        ids.sort_unstable();
        let mut now = c.positions();
        for id in ids {
            let Some(wanted) = before.get(&id).and_then(|p| carried(*p)) else {
                continue;
            };
            let near = |p: Option<&Vec2>| {
                p.is_some_and(|p| {
                    p.distance(wanted) <= PARAMETER_TOLERANCE * (1.0 + wanted.length())
                })
            };
            if near(now.get(&id)) {
                continue;
            }
            let Some(at) = c.objects.iter().position(|o| o.id == id) else {
                continue;
            };
            match c.objects[at].kind {
                ObjectKind::PointOn { curve, .. } => {
                    if let Ok(to) = c.project_on(curve, wanted) {
                        if let ObjectKind::PointOn { parameter, .. } = &mut c.objects[at].kind {
                            *parameter = to;
                        }
                        now = c.positions();
                    }
                }
                ObjectKind::Intersection { index: was, .. } => {
                    for which in (0..MEETINGS).chain([was]) {
                        if let ObjectKind::Intersection { index, .. } = &mut c.objects[at].kind {
                            *index = which;
                        }
                        now = c.positions();
                        if near(now.get(&id)) {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn ask(&self, _c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        match (what, with) {
            ("grid", [x0, y0, x1, y1, step]) => self.grid([*x0, *y0, *x1, *y1], *step),
            // The numbers of each of some places, and the place of two numbers.
            ("numbers", places) => {
                let of = |p: &[f64; 2]| self.numbers(Vec2::new(p[0], p[1]));
                let all = places.as_chunks().0.iter().map(of);
                all.flat_map(|n| [n.x, n.y]).collect()
            }
            ("place", [a, b]) => {
                let p = self.place(Vec2::new(*a, *b));
                vec![p.x, p.y]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::PlaneConfig;
    use super::*;
    use crate::History;

    fn plane() -> Construction {
        Construction::new_plane(PlaneConfig::Affine(Affine::default()))
    }

    fn slanted() -> PlaneConfig {
        PlaneConfig::Affine(Affine {
            u: Vec2::new(1.5, 0.25),
            v: Vec2::new(-0.5, 0.75),
        })
    }

    fn points<const N: usize>(c: &mut Construction, at: [(f64, f64); N]) -> [ObjectId; N] {
        at.map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap())
    }

    fn value(c: &Construction, id: ObjectId) -> f64 {
        let all = c.measurements(1.0);
        all.iter().find(|m| m.id == id).unwrap().value.unwrap()
    }

    #[test]
    fn three_points_and_their_images_say_where_every_other_goes() {
        let from = [(0.0, 0.0), (2.0, 1.0), (-1.0, 3.0)].map(|(x, y)| Vec2::new(x, y));
        let to = [(1.0, 1.0), (4.0, -1.0), (0.0, 2.0)].map(|(x, y)| Vec2::new(x, y));
        for (p, q) in from.into_iter().zip(to) {
            assert!(image(p, from, to).unwrap().distance(q) < 1e-12);
        }
        let middle = |t: [Vec2; 3]| (t[0] + t[1] + t[2]) * (1.0 / 3.0);
        assert!(image(middle(from), from, to).unwrap().distance(middle(to)) < 1e-12);
        let flat = [Vec2::ZERO, Vec2::new(1.0, 1.0), Vec2::new(3.0, 3.0)];
        assert!(image(Vec2::ZERO, flat, to).is_none());
    }

    #[test]
    fn coordinates_go_by_the_arrows_and_stay_when_they_move() {
        let (mut history, mut c) = (History::default(), plane());
        let [a, b] = points(&mut c, [(2.0, -1.5), (0.0, 3.0)]);
        c.set_label(a, Some("A".into())).unwrap();
        let text = c.add_text("{x(A)}, {y(A)}", Vec2::ZERO, None).unwrap();
        let told = |c: &Construction| {
            let at = c.positions();
            let places = [at[&a], at[&b]].map(|p| [p.x, p.y]).concat();
            (
                c.ask_plane("numbers", &places),
                c.live_texts()[&text].shown.clone(),
            )
        };
        assert_eq!(
            told(&c),
            (vec![2.0, -1.5, 0.0, 3.0], "2, \u{2212}1.5".into())
        );
        history.set_plane(&mut c, slanted()).unwrap();
        assert!(c.positions()[&a].distance(Vec2::new(3.75, -0.625)) < 1e-12);
        let (numbers, words) = told(&c);
        assert_eq!(words, "2, \u{2212}1.5");
        // On an axis the other number is 0 and nothing else.
        assert!((numbers[0] - 2.0).abs() < 1e-12 && numbers[2] == 0.0);
        // A place of two numbers is read back as these two.
        let place = c.ask_plane("place", &[1.0, 2.0]);
        let back = c.ask_plane("numbers", &place);
        assert!((back[0] - 1.0).abs() < 1e-12 && (back[1] - 2.0).abs() < 1e-12);
    }

    #[test]
    fn ratios_stay_when_the_arrows_move() {
        let (mut history, mut c) = (History::default(), plane());
        let [a, b, p, q] = points(&mut c, [(-2.0, 0.0), (3.0, 1.0), (1.0, 4.0), (0.0, -2.0)]);
        let side = c.add_segment(a, b).unwrap();
        let on = c.add_point_on(side, Vec2::new(-0.5, 0.3)).unwrap();
        let ratio = c.add_measure(Quantity::Ratio, vec![a, b, on]).unwrap();
        let polygons = [vec![a, b, p], vec![a, b, q]].map(|v| c.add_polygon(&v).unwrap());
        let areas = c.add_measure(Quantity::Ratio, polygons.to_vec()).unwrap();
        // The number is below the point, not over it.
        let (at, written) = (c.positions()[&on], c.measurements(50.0)[0].anchor);
        assert!((written.x - at.x).abs() < 1e-12 && at.y - written.y > 0.3);
        let before = [value(&c, ratio), value(&c, areas)];
        assert!((before[0] - 0.3 / 0.7).abs() < 1e-12, "{before:?}");
        history.set_plane(&mut c, slanted()).unwrap();
        for (now, was) in [value(&c, ratio), value(&c, areas)].iter().zip(before) {
            assert!((now - was).abs() < 1e-12);
        }
        assert!(c.add_measure(Quantity::Distance, vec![a, b]).is_err());
        assert!(c.add_measure(Quantity::Ratio, vec![a, b, p]).is_err());
    }

    #[test]
    fn a_conic_and_what_is_on_it_follow_the_arrows() {
        let (mut history, mut c) = (History::default(), plane());
        let five = points(
            &mut c,
            [(3.0, 0.0), (0.0, 2.0), (-3.0, 0.0), (0.0, -2.0), (1.8, 1.6)],
        );
        let other = points(
            &mut c,
            [
                (2.0, 1.0),
                (1.0, 3.0),
                (-2.0, 1.0),
                (0.0, -3.0),
                (2.5, -1.0),
            ],
        );
        let conic = c.add_conic_through(&five).unwrap();
        let second = c.add_conic_through(&other).unwrap();
        let on = c.add_point_on(conic, Vec2::new(2.0, 1.5)).unwrap();
        let meetings: Vec<ObjectId> = (0..MEETINGS)
            .map_while(|i| c.add_intersection(conic, second, i).ok())
            .collect();
        assert!(meetings.len() >= 2);
        let before = c.positions();
        history.set_plane(&mut c, slanted()).unwrap();
        let (after, triangle) = (c.positions(), Affine::default().triangle());
        let PlaneConfig::Affine(now) = slanted() else {
            unreachable!()
        };
        for id in meetings.into_iter().chain([on]) {
            let wanted = image(before[&id], triangle, now.triangle()).unwrap();
            assert!(after[&id].distance(wanted) < 1e-6, "{id:?}");
        }
        assert!(history.undo(&mut c));
        assert_eq!(c.positions(), before);
    }

    #[test]
    fn the_slanted_grid_is_in_every_export_that_shows_one() {
        let mut c = Construction::new_plane(slanted());
        points(&mut c, [(-4.0, -3.0), (4.0, 3.0)]);
        let PlaneConfig::Affine(plane) = slanted() else {
            unreachable!()
        };
        let scene = crate::export::build_scene(&c).unwrap();
        let lines = plane.ruling(scene.min, scene.max, 2.0);
        // Each goes along one arrow, and where the other one counts it is a multiple of the step.
        for [from, to] in &lines {
            let (p, q) = (plane.numbers(*from), plane.numbers(*to));
            let at = if (p.x - q.x).abs() < 1e-9 { p.x } else { p.y };
            assert!((p.x - q.x).abs() < 1e-9 || (p.y - q.y).abs() < 1e-9);
            assert!((at / 2.0 - (at / 2.0).round()).abs() < 1e-9);
        }
        // The corners of the picture are between the outermost ones.
        let along = |p: Vec2| plane.numbers(p).x / 2.0;
        let (low, high) = (
            Vec2::new(scene.min.x, scene.min.y),
            Vec2::new(scene.max.x, scene.max.y),
        );
        let all: Vec<f64> = lines.iter().map(|[from, _]| along(*from)).collect();
        let least = all.iter().copied().fold(f64::INFINITY, f64::min);
        let most = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(least <= along(low).min(along(high)) && most >= along(low).max(along(high)));

        let with = |grid| crate::export::ExportOptions {
            grid,
            ..Default::default()
        };
        let svg = |grid| crate::export::to_svg(&c, &with(grid)).unwrap();
        assert!(svg(true).contains("#e4e4e4") && !svg(false).contains("#e4e4e4"));
        let tikz = |grid| crate::export::to_tikz(&c, &with(grid)).unwrap().len();
        assert!(tikz(true) > tikz(false));
        let pdf = |grid| crate::export::to_pdf(&c, &with(grid)).unwrap().len();
        assert!(pdf(true) > pdf(false));
    }

    #[test]
    fn what_needs_a_ruler_or_an_angle_is_refused() {
        let mut c = plane();
        let [a, b, p] = points(&mut c, [(0.0, 0.0), (2.0, 0.0), (1.0, 2.0)]);
        let line = c.add_line(a, b).unwrap();
        assert!(c.add_circle(a, b).is_err());
        assert!(c.add_perpendicular(p, line).is_err());
        assert!(c.add_rotation(p, a, 90.0).is_err());
        assert!(c.add_rotation(p, a, 180.0).is_ok());
        assert!(c
            .add_triangle_centre(a, b, p, CentreKind::Circumcentre)
            .is_err());
        assert!(c.add_triangle_centre(a, b, p, CentreKind::Centroid).is_ok());
        c.validate().unwrap();
    }

    #[test]
    fn arrows_that_are_nearly_parallel_are_refused() {
        let mut c = plane();
        let flat = PlaneConfig::Affine(Affine {
            u: Vec2::new(1.0, 0.0),
            v: Vec2::new(1.0, 0.01),
        });
        assert!(History::default().set_plane(&mut c, flat).is_err());
    }
}
