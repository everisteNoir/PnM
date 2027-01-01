//! Spacetime with one space and one time dimension: `x` is space, `y` is time, and the interval is
//! `s² = Δx² − Δt²`.
//!
//! The plane is affine, so points, lines, segments, rays, midpoints, intersections, parallels and polygons are
//! those of the Euclidean plane. What differs is what needs a metric:
//!
//! * a line of direction `(x, t)` is perpendicular to the direction `(t, x)`;
//! * a "circle" is the set of events at one interval from its centre: a hyperbola;
//! * an angle is a rapidity, between two directions of one kind that lie on the same side;
//! * what turns the plane is a boost.
//!
//! On the light lines `|x| = |t|` much of this has no meaning (a light line is perpendicular to itself), and
//! what has none is undefined.

use crate::ck::{Ring, Signature};
use crate::conic::{Conic, ConicKind};
use crate::geometry::GeometryFamily;
use crate::measure::{Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::{
    Construction, Curve, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2,
    MAX_ABS_COORDINATE, RELATIVE_TOLERANCE,
};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// What is this close to a light line, relative to its own size, is on it.
const LIGHT: f64 = 1.0e3 * RELATIVE_TOLERANCE;
/// How far from its centre a hyperbola is drawn, in world units.
const REACH: f64 = 500.0;
const SAMPLES: usize = 400;
/// The plane as one of the nine Cayley–Klein ones, whose ellipses and hyperbolas it has.
const FLAT: Signature = Signature { k1: 0.0, k2: -1.0 };

/// The product of two displacements: `x·x' − t·t'`.
pub(crate) fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x - a.y * b.y
}

/// Which side of the light cone a displacement is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Causal {
    Space,
    Time,
}

/// The kind of a displacement; `None` for a light-like one (which includes no displacement at all).
pub(crate) fn causal(v: Vec2) -> Option<Causal> {
    let (x, t) = (v.x.abs(), v.y.abs());
    if (x - t).abs() <= LIGHT * (x + t) {
        None
    } else if x > t {
        Some(Causal::Space)
    } else {
        Some(Causal::Time)
    }
}

/// The interval between two events as one signed number: the proper distance of a space-like pair, minus the
/// proper time of a time-like pair, zero on a light line.
pub(crate) fn interval(a: Vec2, b: Vec2) -> f64 {
    let d = b - a;
    match causal(d) {
        Some(kind) => {
            // (x - t)(x + t) keeps its digits near the light lines, x² - t² does not.
            let size = ((d.x - d.y) * (d.x + d.y)).abs().sqrt();
            match kind {
                Causal::Space => size,
                Causal::Time => -size,
            }
        }
        None => 0.0,
    }
}

/// The direction perpendicular to `d`; `None` for a light-like one, whose perpendicular is itself.
pub(crate) fn perpendicular(d: Vec2) -> Option<Vec2> {
    causal(d).map(|_| Vec2::new(d.y, d.x))
}

/// Kind, side (+1 or −1) and rapidity of a direction, measured from the positive `t` or `x` axis.
fn rapidity(v: Vec2) -> Option<(Causal, f64, f64)> {
    match causal(v)? {
        Causal::Time => Some((Causal::Time, v.y.signum(), (v.x / v.y).atanh())),
        Causal::Space => Some((Causal::Space, v.x.signum(), (v.y / v.x).atanh())),
    }
}

/// The rapidity between two directions; `None` unless both are of one kind and on the same side.
pub(crate) fn angle(u: Vec2, v: Vec2) -> Option<f64> {
    let (a, b) = (rapidity(u)?, rapidity(v)?);
    (a.0 == b.0 && a.1 == b.1).then(|| (a.2 - b.2).abs())
}

/// The direction halfway, in rapidity, between two of one kind on the same side.
pub(crate) fn bisector(u: Vec2, v: Vec2) -> Option<Vec2> {
    angle(u, v)?;
    let unit = |d: Vec2| d * (1.0 / interval(Vec2::ZERO, d).abs());
    Some(unit(u) + unit(v))
}

/// `p` reflected in the line through `origin` along `direction`; `None` for a light line.
pub(crate) fn reflect(p: Vec2, origin: Vec2, direction: Vec2) -> Option<Vec2> {
    causal(direction)?;
    let v = p - origin;
    let along = direction * (2.0 * dot(v, direction) / dot(direction, direction));
    Some(origin + along - v)
}

/// `p` boosted about `center` by `rapidity`.
pub(crate) fn boost(p: Vec2, center: Vec2, rapidity: f64) -> Vec2 {
    let v = p - center;
    let (cosh, sinh) = (rapidity.cosh(), rapidity.sinh());
    center + Vec2::new(cosh * v.x + sinh * v.y, sinh * v.x + cosh * v.y)
}

/// The events at the interval of `through` from `center`: a hyperbola opening along `x` when that interval
/// is space-like and along `t` when it is time-like. `None` on the light cone, where it is a pair of lines.
fn circle(center: Vec2, through: Vec2) -> Option<Conic> {
    let s = interval(center, through);
    let a = s.abs();
    if !(a > 0.0 && a <= MAX_ABS_COORDINATE) {
        return None;
    }
    let u = if s > 0.0 {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(0.0, 1.0)
    };
    let toward = through - center;
    Some(Conic {
        kind: ConicKind::Hyperbola,
        center,
        u,
        a,
        b: a,
        side: if toward.x * u.x + toward.y * u.y < 0.0 {
            -1.0
        } else {
            1.0
        },
    })
}

/// The centre of the hyperbola through three events; `None` when they are on one line.
fn centre_of_three(a: Vec2, b: Vec2, c: Vec2) -> Option<Vec2> {
    let (b, c) = (b - a, c - a);
    let det = b.y * c.x - b.x * c.y;
    let scale = b.x.abs().max(b.y.abs()).max(c.x.abs()).max(c.y.abs());
    if det.abs() <= LIGHT * scale * scale {
        return None;
    }
    // 2 <centre, p> = <p, p> for p = b and p = c, both taken from a.
    let (p, q) = (dot(b, b) / 2.0, dot(c, c) / 2.0);
    let centre = a + Vec2::new(b.y * q - c.y * p, b.x * q - c.x * p) * (1.0 / det);
    centre.is_valid().then_some(centre)
}

/// Both branches of a hyperbola out to [`REACH`], separated by a NaN point; any other conic as it is.
fn trace(conic: &Conic) -> Vec<Vec2> {
    if conic.kind != ConicKind::Hyperbola {
        return conic.samples();
    }
    let last = (REACH / conic.a).asinh().max(1.0);
    let mut out = Vec::with_capacity(2 * SAMPLES + 3);
    for side in [1.0, -1.0] {
        for i in 0..=SAMPLES {
            let t = -last + 2.0 * last * i as f64 / SAMPLES as f64;
            out.push(conic.world(Vec2::new(side * conic.a * t.cosh(), conic.b * t.sinh())));
        }
        if side > 0.0 {
            out.push(Vec2::new(f64::NAN, f64::NAN));
        }
    }
    out
}

/// The curves that are not their Euclidean selves here. The outer `None` leaves the kind to the Euclidean
/// evaluation; straight lines that only differ in direction go through `straight_direction`.
pub(crate) fn curve(
    kind: &ObjectKind,
    positions: &HashMap<ObjectId, Vec2>,
) -> Option<Option<Curve>> {
    let at = |id: &ObjectId| positions.get(id).copied();
    let line = |origin: Vec2, direction: Vec2| Curve::Straight {
        origin,
        direction,
        min: f64::NEG_INFINITY,
        max: f64::INFINITY,
    };
    let hyperbola = |center: Vec2, through: Vec2| circle(center, through).map(Curve::Conic);
    Some(match kind {
        ObjectKind::Circle { center, through } => at(center)
            .zip(at(through))
            .and_then(|(c, p)| hyperbola(c, p)),
        ObjectKind::CircleCompass { center, a, b } => match (at(center), at(a), at(b)) {
            (Some(c), Some(a), Some(b)) => hyperbola(c, c + (b - a)),
            _ => None,
        },
        ObjectKind::CircleThroughThree { a, b, c } => match (at(a), at(b), at(c)) {
            (Some(a), Some(b), Some(c)) => {
                centre_of_three(a, b, c).and_then(|centre| hyperbola(centre, a))
            }
            _ => None,
        },
        ObjectKind::Ellipse { f1, f2, through } | ObjectKind::Hyperbola { f1, f2, through } => {
            let sum = matches!(kind, ObjectKind::Ellipse { .. });
            match (at(f1), at(f2), at(through)) {
                (Some(f1), Some(f2), Some(p)) => match FLAT.focal(f1, f2, p, sum) {
                    Some(Ring::Conic(co)) => Conic::from_coefficients(co).map(Curve::Conic),
                    _ => None,
                },
                _ => None,
            }
        }
        ObjectKind::PerpendicularBisector { a, b } => at(a)
            .zip(at(b))
            .and_then(|(a, b)| Some(line((a + b) * 0.5, perpendicular(b - a)?))),
        ObjectKind::AngleBisector { a, vertex, b } => match (at(a), at(vertex), at(b)) {
            (Some(a), Some(v), Some(b)) => bisector(a - v, b - v).map(|d| line(v, d)),
            _ => None,
        },
        _ => return None,
    })
}

/// The arc drawn for an angle: where it starts, how far it opens anticlockwise (less than a half turn), and
/// the rapidity it stands for.
fn arc(u: Vec2, v: Vec2) -> Option<(f64, f64, f64)> {
    let value = angle(u, v)?;
    let (from, to) = (u.y.atan2(u.x), v.y.atan2(v.x));
    let sweep = (to - from).rem_euclid(TAU);
    Some(if sweep > PI {
        (to, TAU - sweep, value)
    } else {
        (from, sweep, value)
    })
}

impl Construction {
    pub(crate) fn is_minkowski(&self) -> bool {
        self.geometry.family == GeometryFamily::Minkowski
    }

    /// An empty document of spacetime.
    pub fn new_minkowski() -> Self {
        let mut construction = Self::new();
        construction.geometry = crate::geometry::GeometryConfig::new(GeometryFamily::Minkowski);
        construction
    }

    pub(crate) fn minkowski_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::NullLine { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. }
                | ObjectKind::Ellipse { .. }
                | ObjectKind::Hyperbola { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::Boost { .. }
                | ObjectKind::Translate { .. }
                | ObjectKind::Dilate { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        )
    }

    pub(crate) fn validate_minkowski(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in spacetime"
            )))
        };
        if !self.constraints.is_empty() {
            return unsupported("constraints");
        }
        if !self.space.is_empty() || !self.solids.is_empty() {
            return unsupported("3D objects");
        }
        if !self
            .objects
            .iter()
            .all(|o| Self::minkowski_kind_supported(&o.kind))
        {
            return unsupported("some of these objects");
        }
        Ok(())
    }

    /// The light line through a point: rising to the right (`index` 0) or to the left (1).
    pub fn add_null_line(
        &mut self,
        through: ObjectId,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        let kind = ObjectKind::NullLine { through, index };
        let other = self.own_plane().is_some_and(|plane| plane.supports(&kind));
        if !self.is_minkowski() && !other {
            return Err(GeometryError::InvalidProject(
                "light lines belong to spacetime".into(),
            ));
        }
        self.defined_point(through)?;
        if index > 1 {
            return Err(GeometryError::InvalidIntersectionIndex);
        }
        self.push_object(kind)
    }

    /// `point` boosted about `center` by `rapidity`.
    pub fn add_boost(
        &mut self,
        point: ObjectId,
        center: ObjectId,
        rapidity: f64,
    ) -> Result<ObjectId, GeometryError> {
        if !self.is_minkowski() {
            return Err(GeometryError::InvalidProject(
                "boosts belong to spacetime".into(),
            ));
        }
        self.defined_point(point)?;
        self.defined_point(center)?;
        if !rapidity.is_finite() || rapidity.abs() > crate::MAX_TRANSFORM_PARAMETER {
            return Err(GeometryError::InvalidCoordinate);
        }
        self.push_derived_point(ObjectKind::Boost {
            point,
            center,
            rapidity,
        })
    }

    /// Whether the object just made has something to show.
    pub(crate) fn minkowski_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let positions = self.positions();
        match &object.kind {
            kind if kind.is_point() => positions.contains_key(&id),
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                self.minkowski_angles().iter().any(|a| a.0 == id)
            }
            ObjectKind::Polygon { vertices } => vertices.iter().all(|v| positions.contains_key(v)),
            ObjectKind::Measure { .. } | ObjectKind::Text { .. } => true,
            _ => self.curve(id, &positions).is_ok(),
        }
    }

    /// Every hyperbola of the document, drawn out as far as it is ever seen.
    pub(crate) fn minkowski_conics(&self) -> Vec<(ObjectId, Vec<Vec2>)> {
        let positions = self.positions();
        self.objects
            .iter()
            .filter_map(|object| match self.curve(object.id, &positions) {
                Ok(Curve::Conic(conic)) => Some((object.id, trace(&conic))),
                _ => None,
            })
            .collect()
    }

    /// The hyperbola a circle would be with its centre and a point on it where they are given.
    pub fn minkowski_circle_preview(&self, center: Vec2, through: Vec2) -> Vec<Vec2> {
        circle(center, through).map_or_else(Vec::new, |conic| trace(&conic))
    }

    /// Every angle as `(id, vertex, arc start, arc sweep, rapidity)`.
    pub(crate) fn minkowski_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let positions = self.positions();
        let straights = self.straight_geometries();
        self.objects
            .iter()
            .filter_map(|object| {
                let (vertex, u, v) = match &object.kind {
                    ObjectKind::Angle { a, vertex, b, .. } => {
                        let at = *positions.get(vertex)?;
                        (at, *positions.get(a)? - at, *positions.get(b)? - at)
                    }
                    ObjectKind::LineAngle { first, second } => {
                        let (f, g) = (straights.get(first)?, straights.get(second)?);
                        let det = f.direction.x * g.direction.y - f.direction.y * g.direction.x;
                        let t = ((g.origin.x - f.origin.x) * g.direction.y
                            - (g.origin.y - f.origin.y) * g.direction.x)
                            / det;
                        if !t.is_finite() {
                            return None;
                        }
                        // A line points both ways: take the end of the second on the side of the first.
                        let (u, mut v) = (f.direction, g.direction);
                        let side = |d: Vec2| rapidity(d).map(|r| (r.0, r.1));
                        if side(u).zip(side(v)).is_some_and(|(a, b)| a.1 != b.1) {
                            v = v * -1.0;
                        }
                        (f.origin + f.direction * t, u, v)
                    }
                    _ => return None,
                };
                let (first, sweep, value) = arc(u, v)?;
                Some((object.id, vertex, first, sweep, value))
            })
            .collect()
    }

    pub(crate) fn minkowski_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let positions = self.positions();
        let at = |id: &ObjectId| positions.get(id).copied();
        let index: HashMap<ObjectId, &GeometryObject> =
            self.objects.iter().map(|o| (o.id, o)).collect();
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let ends = match (quantity, kind) {
                (Quantity::Distance, _) => at(&targets[0]).zip(at(&targets[1])),
                (Quantity::Length, Some(ObjectKind::Segment { start, end })) => {
                    at(start).zip(at(end))
                }
                _ => None,
            };
            let mut dimension = None;
            let (value, anchor) = match (quantity, kind) {
                (Quantity::Distance | Quantity::Length, _) => match ends {
                    Some((a, b)) => {
                        dimension = self.flat_dimension(a, b, offset);
                        (Some(interval(a, b)), Some((a + b) * 0.5))
                    }
                    None => (None, None),
                },
                (Quantity::Area, Some(ObjectKind::Polygon { vertices })) => {
                    let corners: Option<Vec<Vec2>> = vertices.iter().map(at).collect();
                    match corners {
                        // The area of spacetime is that of the plane: a boost has determinant one.
                        Some(corners) => {
                            let twice: f64 = (0..corners.len())
                                .map(|i| {
                                    let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                                    a.x * b.y - b.x * a.y
                                })
                                .sum();
                            let sum = corners.iter().fold(Vec2::ZERO, |sum, c| sum + *c);
                            (
                                Some(twice.abs() / 2.0),
                                Some(sum * (1.0 / corners.len() as f64)),
                            )
                        }
                        None => (None, None),
                    }
                }
                (Quantity::Radius, _) => match self.curve(target, &positions) {
                    Ok(Curve::Conic(c)) => {
                        let vertex = c.center + c.u * (c.side * c.a);
                        (
                            Some(interval(c.center, vertex)),
                            Some((c.center + vertex) * 0.5),
                        )
                    }
                    _ => (None, None),
                },
                _ => (None, None),
            };
            let anchor = dimension
                .as_ref()
                .map(|d: &crate::measure::Dimension| d.middle)
                .or(anchor);
            out.push(Measurement {
                id: object.id,
                value,
                anchor: anchor.unwrap_or(Vec2::ZERO),
                dimension,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn close(a: Vec2, b: Vec2) {
        assert!(a.distance(b) < 1e-9, "{a:?} != {b:?}");
    }

    #[test]
    fn intervals_name_the_kind_of_a_pair() {
        let origin = Vec2::ZERO;
        assert!((interval(origin, Vec2::new(5.0, 3.0)) - 4.0).abs() < 1e-12);
        assert!((interval(origin, Vec2::new(3.0, 5.0)) + 4.0).abs() < 1e-12);
        assert_eq!(interval(origin, Vec2::new(2.0, 2.0)), 0.0);
        assert_eq!(interval(origin, Vec2::new(2.0, -2.0)), 0.0);
    }

    #[test]
    fn a_boost_keeps_intervals_areas_and_light_lines() {
        let (c, a, b) = (
            Vec2::new(1.0, -2.0),
            Vec2::new(4.0, 0.5),
            Vec2::new(-1.0, 3.0),
        );
        let turn = |p| boost(p, c, 1.3);
        assert!((interval(turn(a), turn(b)) - interval(a, b)).abs() < 1e-9);
        let area = |p: Vec2, q: Vec2, r: Vec2| {
            let (u, v) = (q - p, r - p);
            u.x * v.y - u.y * v.x
        };
        assert!((area(turn(a), turn(b), turn(c)) - area(a, b, c)).abs() < 1e-9);
        assert_eq!(causal(turn(c + Vec2::new(2.0, 2.0)) - c), None);
    }

    #[test]
    fn perpendiculars_have_no_product_and_light_lines_have_none() {
        let mut c = Construction::new_minkowski();
        let (a, b, p) = (
            point(&mut c, 0.0, 0.0),
            point(&mut c, 3.0, 1.0),
            point(&mut c, 1.0, 4.0),
        );
        let line = c.add_line(a, b).unwrap();
        let perp = c.add_perpendicular(p, line).unwrap();
        let straights = c.straight_geometries();
        assert!(dot(straights[&perp].direction, straights[&line].direction).abs() < 1e-12);
        // Perpendicular to the perpendicular is the direction it started from.
        let again = c.add_perpendicular(p, perp).unwrap();
        let d = c.straight_geometries()[&again].direction;
        assert!((d.x * 1.0 - d.y * 3.0).abs() < 1e-12);

        let light = c.add_null_line(a, 0).unwrap();
        assert!(c.add_perpendicular(p, light).is_err());
        let d = c.straight_geometries()[&light].direction;
        assert_eq!(d.x, d.y);
    }

    #[test]
    fn a_circle_is_a_hyperbola_of_one_interval() {
        let mut c = Construction::new_minkowski();
        let (o, p) = (point(&mut c, 1.0, 2.0), point(&mut c, 6.0, 5.0));
        let ring = c.add_circle(o, p).unwrap();
        let samples = c.conic_geometries()[&ring].clone();
        for q in samples.iter().filter(|q| q.x.is_finite()) {
            let relative = (interval(Vec2::new(1.0, 2.0), *q) - 4.0).abs();
            assert!(relative < 1e-6 * (1.0 + q.distance(Vec2::new(1.0, 2.0)).powi(2)));
        }
        assert!(c.circle_geometries().is_empty());
        // On the light cone there is no hyperbola.
        let lit = point(&mut c, 3.0, 4.0);
        assert!(c.add_circle(o, lit).is_err());
        // Three events give the centre back.
        let (q, r) = (
            c.add_point_on(ring, Vec2::new(-3.0, 2.0)).unwrap(),
            c.add_point_on(ring, Vec2::new(8.0, -3.0)).unwrap(),
        );
        let through = c.add_circle_three(p, q, r).unwrap();
        let centre = c.add_center(through).unwrap();
        close(c.positions()[&centre], Vec2::new(1.0, 2.0));
    }

    #[test]
    fn an_ellipse_and_a_hyperbola_are_measured_by_intervals() {
        let mut c = Construction::new_minkowski();
        let (f1, f2) = (point(&mut c, -0.5, -1.0), point(&mut c, 0.5, 1.0));
        let t = point(&mut c, 0.3, 4.0);
        let (a, b) = (Vec2::new(-0.5, -1.0), Vec2::new(0.5, 1.0));
        let total = |p: Vec2, way: f64| (interval(a, p) + way * interval(b, p)).abs();
        for (id, way) in [
            (c.add_ellipse(f1, f2, t).unwrap(), 1.0),
            (c.add_hyperbola(f1, f2, t).unwrap(), -1.0),
        ] {
            let wanted = total(Vec2::new(0.3, 4.0), way);
            let run = c
                .minkowski_conics()
                .into_iter()
                .find(|r| r.0 == id)
                .unwrap()
                .1;
            let near: Vec<Vec2> = run.into_iter().filter(|p| p.length() < 20.0).collect();
            assert!(near.len() > 20);
            for p in near {
                // Where the conic touches a light line of a focus, the sum turns into the difference.
                let off = [way, -way].map(|w| (total(p, w) - wanted).abs());
                assert!(off[0].min(off[1]) < 1e-6, "{p:?} {off:?}");
            }
        }
        // Space-like from one focus, time-like from the other: there is nothing to add up.
        let side = point(&mut c, 9.0, 0.0);
        assert!(matches!(
            c.add_ellipse(f1, side, t),
            Err(GeometryError::DegenerateDefinition)
        ));
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        let svg = to_svg(&c, &ExportOptions::default()).unwrap();
        assert!(svg.contains("<polyline"));
    }

    #[test]
    fn a_line_meets_the_hyperbola_at_one_interval() {
        let mut c = Construction::new_minkowski();
        let (o, p) = (point(&mut c, 0.0, 0.0), point(&mut c, 3.0, 0.0));
        let ring = c.add_circle(o, p).unwrap();
        let (a, b) = (point(&mut c, -1.0, 1.0), point(&mut c, 1.0, 1.0));
        let line = c.add_line(a, b).unwrap();
        for index in 0..2 {
            let meet = c.add_intersection(line, ring, index).unwrap();
            let q = c.positions()[&meet];
            assert!((interval(Vec2::ZERO, q) - 3.0).abs() < 1e-9);
        }
    }

    #[test]
    fn rapidity_only_between_directions_of_one_kind_and_side() {
        let up = Vec2::new(0.0, 1.0);
        let moving = Vec2::new(0.6, 1.0);
        assert!((angle(up, moving).unwrap() - 0.6f64.atanh()).abs() < 1e-12);
        assert!(angle(up, moving * -1.0).is_none());
        assert!(angle(up, Vec2::new(1.0, 0.0)).is_none());
        assert!(angle(up, Vec2::new(1.0, 1.0)).is_none());
        // Rapidities add: a boost moves both arms alike.
        let (u, v) = (boost(up, Vec2::ZERO, 0.8), boost(moving, Vec2::ZERO, 0.8));
        assert!((angle(u, v).unwrap() - 0.6f64.atanh()).abs() < 1e-12);
        let middle = bisector(up, moving).unwrap();
        assert!((angle(up, middle).unwrap() - angle(middle, moving).unwrap()).abs() < 1e-12);

        let mut c = Construction::new_minkowski();
        let o = point(&mut c, 0.0, 0.0);
        let (t, m) = (point(&mut c, 0.0, 2.0), point(&mut c, 1.2, 2.0));
        let x = point(&mut c, 2.0, 0.0);
        let at = c.add_angle(t, o, m).unwrap();
        let shown = c.minkowski_angles();
        assert_eq!(shown[0].0, at);
        assert!((shown[0].4 - 0.6f64.atanh()).abs() < 1e-12);
        assert!(shown[0].3 < PI);
        assert!(c.add_angle(t, o, x).is_err());
        assert!(c.add_angle_bisector(t, o, x).is_err());
    }

    #[test]
    fn reflections_and_boosts_keep_intervals_from_the_document() {
        let mut c = Construction::new_minkowski();
        let (o, a, p) = (
            point(&mut c, 0.0, 0.0),
            point(&mut c, 4.0, 1.0),
            point(&mut c, 2.0, 3.0),
        );
        let mirror = c.add_line(o, a).unwrap();
        let image = c.add_reflection(p, mirror).unwrap();
        let boosted = c.add_boost(p, o, 0.5).unwrap();
        let at = c.positions();
        for id in [image, boosted] {
            assert!((interval(at[&o], at[&id]) - interval(at[&o], at[&p])).abs() < 1e-9);
        }
        assert!((interval(at[&a], at[&image]) - interval(at[&a], at[&p])).abs() < 1e-9);
        let light = c.add_null_line(o, 1).unwrap();
        assert!(c.add_reflection(p, light).is_err());
        assert!(c.add_rotation(p, o, 30.0).is_err() || c.validate().is_err());
    }

    #[test]
    fn measures_say_which_kind_of_interval() {
        let mut c = Construction::new_minkowski();
        let (o, s, t) = (
            point(&mut c, 0.0, 0.0),
            point(&mut c, 5.0, 3.0),
            point(&mut c, 3.0, 5.0),
        );
        let space = c.add_measure(Quantity::Distance, vec![o, s]).unwrap();
        let time = c.add_measure(Quantity::Distance, vec![o, t]).unwrap();
        let triangle = c.add_polygon(&[o, s, t]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![triangle]).unwrap();
        assert!(c.add_measure(Quantity::Perimeter, vec![triangle]).is_err());
        let values: HashMap<ObjectId, Option<f64>> = c
            .measurements(50.0)
            .iter()
            .map(|m| (m.id, m.value))
            .collect();
        assert!((values[&space].unwrap() - 4.0).abs() < 1e-12);
        assert!((values[&time].unwrap() + 4.0).abs() < 1e-12);
        assert!((values[&area].unwrap() - 8.0).abs() < 1e-12);
        let svg = to_svg(&c, &ExportOptions::default()).unwrap();
        assert!(svg.contains("σ = 4") && svg.contains("τ = 4"), "{svg}");
    }

    #[test]
    fn a_saved_document_comes_back_and_exports() {
        let mut c = Construction::new_minkowski();
        let (o, p) = (point(&mut c, 0.0, 0.0), point(&mut c, 3.0, 1.0));
        c.add_circle(o, p).unwrap();
        c.add_null_line(o, 0).unwrap();
        c.add_boost(p, o, 0.4).unwrap();
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        let options = ExportOptions::default();
        assert!(to_svg(&c, &options).unwrap().contains("<polyline"));
        assert!(to_tikz(&c, &options).unwrap().contains("\\draw"));
        assert!(to_pdf(&c, &options).unwrap().starts_with(b"%PDF"));
        // Spacetime's own objects do not open as Euclidean ones.
        let flat = c
            .to_json()
            .unwrap()
            .replace("\"minkowski\"", "\"euclidean\"")
            .replace("\"minkowski_plane\"", "\"cartesian\"");
        assert!(Construction::from_json(&flat).is_err());
    }
}
