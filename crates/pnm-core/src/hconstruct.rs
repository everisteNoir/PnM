//! Constructions in a hyperbolic (Poincaré disk) document.
//!
//! A hyperbolic document reuses the object kinds `Point`, `Line`, `Segment`, `Midpoint`,
//! `Intersection` and `Perpendicular`, but gives them hyperbolic meaning: a line is a
//! geodesic, a midpoint is the hyperbolic midpoint, and "perpendicular" is orthogonal in
//! the conformal disk. Every other kind is refused (see [`Construction::kind_supported`]),
//! because its Euclidean meaning would silently be wrong here.

use crate::geometry::GeometryFamily;
use crate::hyperbolic::{DiskPoint, Geodesic, HPoint};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE,
};
use std::collections::HashMap;

/// A geodesic, optionally limited to the segment between two points.
#[derive(Clone, Copy)]
struct HCurve {
    geodesic: Geodesic,
    /// The end points of a segment; either may be ideal, which makes it a ray or a whole line.
    ends: Option<(HPoint, HPoint)>,
}

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;

/// A point of the closed disk (inside or ideal).
fn point(positions: &HashMap<ObjectId, Vec2>, id: &ObjectId) -> Option<HPoint> {
    HPoint::new(*positions.get(id)?).ok()
}

/// A point strictly inside the disk.
fn disk(positions: &HashMap<ObjectId, Vec2>, id: &ObjectId) -> Option<DiskPoint> {
    point(positions, id)?.inside()
}

fn hcurve(index: &Index, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<HCurve> {
    match &index.get(&id)?.kind {
        ObjectKind::Line { start, end } => Some(HCurve {
            geodesic: point(positions, start)?
                .geodesic_to(point(positions, end)?)
                .ok()?,
            ends: None,
        }),
        ObjectKind::Segment { start, end } => {
            let (a, b) = (point(positions, start)?, point(positions, end)?);
            Some(HCurve {
                geodesic: a.geodesic_to(b).ok()?,
                ends: Some((a, b)),
            })
        }
        ObjectKind::Perpendicular { through, reference } => {
            let reference = hcurve(index, *reference, positions)?;
            Some(HCurve {
                geodesic: point(positions, through)?
                    .perpendicular_to(reference.geodesic)
                    .ok()?,
                ends: None,
            })
        }
        _ => None,
    }
}

/// Whether `p` (already on the geodesic) lies between the two end points, ideal ones included.
fn within(geodesic: Geodesic, ends: Option<(HPoint, HPoint)>, p: DiskPoint) -> bool {
    let Some((a, b)) = ends else { return true };
    let (ta, tb) = (
        geodesic.parameter(a.position()),
        geodesic.parameter(b.position()),
    );
    let t = geodesic.parameter(p.position());
    t >= ta.min(tb) - PARAMETER_TOLERANCE && t <= ta.max(tb) + PARAMETER_TOLERANCE
}

fn intersection(first: HCurve, second: HCurve) -> Option<DiskPoint> {
    let p = first.geodesic.intersect(second.geodesic).ok()?;
    (within(first.geodesic, first.ends, p) && within(second.geodesic, second.ends, p)).then_some(p)
}

impl Construction {
    pub(crate) fn is_hyperbolic(&self) -> bool {
        self.geometry.family == GeometryFamily::Hyperbolic
    }

    /// An empty hyperbolic document in the Poincaré disk.
    pub fn new_hyperbolic() -> Self {
        let mut c = Self::new();
        c.geometry = crate::geometry::GeometryConfig::new(GeometryFamily::Hyperbolic);
        c
    }

    /// Whether an object of this kind means something in this document's geometry.
    pub fn kind_supported(&self, kind: &ObjectKind) -> bool {
        match self.geometry.family {
            GeometryFamily::Euclidean => true,
            GeometryFamily::Hyperbolic => matches!(
                kind,
                ObjectKind::Point { .. }
                    | ObjectKind::Line { .. }
                    | ObjectKind::Segment { .. }
                    | ObjectKind::Midpoint { .. }
                    | ObjectKind::Intersection { .. }
                    | ObjectKind::Perpendicular { .. }
                    | ObjectKind::Measure { .. }
            ),
            GeometryFamily::Spherical | GeometryFamily::Projective => false,
        }
    }

    pub(crate) fn validate_hyperbolic(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in hyperbolic geometry"
            )))
        };
        if !self.constraints.is_empty() {
            return unsupported("constraints");
        }
        if !self.space.is_empty() || !self.solids.is_empty() {
            return unsupported("3D objects");
        }
        for object in &self.objects {
            if !self.kind_supported(&object.kind) {
                return unsupported("some of these objects");
            }
            if let ObjectKind::Point { position } = object.kind {
                HPoint::new(position).map_err(|_| {
                    GeometryError::InvalidProject(format!(
                        "point {} is not in the closed Poincaré disk",
                        object.id
                    ))
                })?;
            }
        }
        Ok(())
    }

    /// Positions of every defined point of a hyperbolic document, in ID order.
    pub(crate) fn hyperbolic_positions(&self) -> HashMap<ObjectId, Vec2> {
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut positions: HashMap<ObjectId, Vec2> = HashMap::new();
        for object in ordered {
            let position = match &object.kind {
                ObjectKind::Point { position } => Some(*position),
                // A midpoint needs both ends inside: an ideal end makes the segment infinite.
                ObjectKind::Midpoint { a, b } => match (disk(&positions, a), disk(&positions, b)) {
                    (Some(a), Some(b)) => Some(a.midpoint(b).position()),
                    _ => None,
                },
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                } if *which == 0 => {
                    match (
                        hcurve(&index, *first, &positions),
                        hcurve(&index, *second, &positions),
                    ) {
                        (Some(a), Some(b)) => intersection(a, b).map(DiskPoint::position),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(p) = position.filter(|p| HPoint::new(*p).is_ok()) {
                positions.insert(object.id, p);
            }
        }
        positions
    }

    /// Where a point asked for at `position` goes in this document's geometry, or `None` when it
    /// cannot go there. In the disk a point must be inside it or on its boundary circle; the
    /// boundary is at infinity, and a point there is made exactly unit.
    pub(crate) fn admit_position(&self, position: Vec2) -> Option<Vec2> {
        if !self.is_hyperbolic() {
            return Some(position);
        }
        HPoint::new(position).ok().map(HPoint::position)
    }

    /// Whether `id` is a line, segment or perpendicular with a defined geodesic.
    pub(crate) fn hyperbolic_curve_defined(&self, id: ObjectId) -> bool {
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        hcurve(&index, id, &positions).is_some()
    }

    /// Whether two hyperbolic lines or segments meet (used when creating an intersection).
    pub(crate) fn hyperbolic_curves_meet(&self, first: ObjectId, second: ObjectId) -> bool {
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        match (
            hcurve(&index, first, &positions),
            hcurve(&index, second, &positions),
        ) {
            (Some(a), Some(b)) => intersection(a, b).is_some(),
            _ => false,
        }
    }

    /// Polylines `(id, [x0, y0, x1, y1, ...])` of every defined line and segment, at most
    /// `tolerance_px` from the true geodesic on a screen of `pixels_per_unit` pixels per
    /// unit. Lines run to the boundary circle; segments between their end points.
    pub fn hyperbolic_curves(
        &self,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        if !self.is_hyperbolic() {
            return Vec::new();
        }
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut out = Vec::new();
        for object in &self.objects {
            if !matches!(
                object.kind,
                ObjectKind::Line { .. }
                    | ObjectKind::Segment { .. }
                    | ObjectKind::Perpendicular { .. }
            ) {
                continue;
            }
            let Some(curve) = hcurve(&index, object.id, &positions) else {
                continue;
            };
            let (from, to) = match curve.ends {
                Some((a, b)) => (a.position(), b.position()),
                None => {
                    let [e0, e1] = curve.geodesic.ideal_endpoints();
                    (e0, e1)
                }
            };
            let mut points = Vec::new();
            curve
                .geodesic
                .tessellate(from, to, pixels_per_unit, tolerance_px, &mut points);
            out.push((object.id, points));
        }
        out
    }

    /// Polyline of the geodesic through two loose points (a rubber band while a line or
    /// segment is being made). A line runs to the boundary; a segment stops at the points.
    /// Empty when either point is outside the disk or the points coincide.
    pub fn hyperbolic_preview(
        a: Vec2,
        b: Vec2,
        segment: bool,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<f64> {
        let (Ok(a), Ok(b)) = (HPoint::new(a), HPoint::new(b)) else {
            return Vec::new();
        };
        let Ok(geodesic) = a.geodesic_to(b) else {
            return Vec::new();
        };
        let (from, to) = if segment {
            (a.position(), b.position())
        } else {
            let [e0, e1] = geodesic.ideal_endpoints();
            (e0, e1)
        };
        let mut points = Vec::new();
        geodesic.tessellate(from, to, pixels_per_unit, tolerance_px, &mut points);
        points
    }

    /// Hyperbolic distance between two points of a hyperbolic document: infinite when either is ideal.
    pub fn hyperbolic_distance(&self, a: ObjectId, b: ObjectId) -> Option<f64> {
        let positions = self.hyperbolic_positions();
        Some(point(&positions, &a)?.distance(point(&positions, &b)?))
    }

    /// Hyperbolic angle in radians at `vertex` between the geodesics towards `a` and `b`.
    pub fn hyperbolic_angle(&self, a: ObjectId, vertex: ObjectId, b: ObjectId) -> Option<f64> {
        let positions = self.hyperbolic_positions();
        disk(&positions, &vertex)?
            .angle(disk(&positions, &a)?, disk(&positions, &b)?)
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> (Construction, ObjectId, ObjectId, ObjectId, ObjectId) {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(0.1, 0.5)).unwrap();
        let p = c.add_point(Vec2::new(-0.4, -0.3)).unwrap();
        let q = c.add_point(Vec2::new(0.3, -0.5)).unwrap();
        (c, a, b, p, q)
    }

    #[test]
    fn points_are_inside_the_disk_or_ideal_on_its_boundary() {
        let mut c = Construction::new_hyperbolic();
        assert!(c.add_point(Vec2::new(0.2, 0.3)).is_ok());
        // On the boundary circle: an ideal point, stored exactly on the unit circle.
        let rim = c.add_point(Vec2::new(0.6, 0.8 + 1e-14)).unwrap();
        let stored = c.positions()[&rim];
        assert!((stored.length() - 1.0).abs() < 1e-16);
        // Between the disk and its boundary circle, or outside it, there is nothing.
        assert!(c.add_point(Vec2::new(1.0 - 1e-10, 0.0)).is_err());
        assert!(c.add_point(Vec2::new(0.9, 0.9)).is_err());
        let id = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        assert!(c.move_point(id, Vec2::new(2.0, 0.0)).is_err());
        assert!(c.move_point(id, Vec2::new(0.5, 0.5)).is_ok());
        // A point can be dragged out to the rim and back in.
        c.move_point(id, Vec2::new(0.0, -1.0)).unwrap();
        assert!(c.positions()[&id].y == -1.0);
        c.move_point(id, Vec2::new(0.0, -0.5)).unwrap();
    }

    #[test]
    fn ideal_points_end_geodesics_and_have_no_midpoint() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.1)).unwrap();
        let rim = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let other = c.add_point(Vec2::new(-1.0, 0.0)).unwrap();
        let line = c.add_line(a, rim).unwrap();
        let ray = c.add_segment(a, rim).unwrap();
        let full = c.add_segment(rim, other).unwrap();
        // A midpoint of an infinite segment does not exist, and nothing is left behind.
        let before = c.objects().len();
        assert!(c.add_midpoint(a, rim).is_err());
        assert!(c.add_midpoint(rim, other).is_err());
        assert_eq!(c.objects().len(), before);
        // The ray from `a` towards the rim is drawn up to the boundary circle, not past it.
        let curves = c.hyperbolic_curves(300.0, 0.25);
        let polyline = |id| curves.iter().find(|(i, _)| *i == id).unwrap().1.clone();
        let end = |id| {
            let p = polyline(id);
            Vec2::new(p[p.len() - 2], p[p.len() - 1])
        };
        assert!((end(ray) - Vec2::new(1.0, 0.0)).length() < 1e-9);
        assert!((end(full) - Vec2::new(-1.0, 0.0)).length() < 1e-9);
        assert!(polyline(line).len() >= 4);
        // A line may cross the ray; it meets it only inside the ray's extent.
        let q = c.add_point(Vec2::new(0.6, 0.5)).unwrap();
        let r = c.add_point(Vec2::new(0.6, -0.5)).unwrap();
        let across = c.add_line(q, r).unwrap();
        assert!(c.add_intersection(across, ray, 0).is_ok());
        let behind = c.add_point(Vec2::new(-0.5, 0.5)).unwrap();
        let behind2 = c.add_point(Vec2::new(-0.5, -0.5)).unwrap();
        let cross_behind = c.add_line(behind, behind2).unwrap();
        // The ray starts at `a` and goes right: this line is on the other side of its start.
        assert!(c.add_intersection(cross_behind, ray, 0).is_err());
        assert!(c.add_intersection(cross_behind, line, 0).is_ok());
    }

    #[test]
    fn geodesics_sharing_an_ideal_end_do_not_meet_and_perpendiculars_reach_the_rim() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.4)).unwrap();
        let b = c.add_point(Vec2::new(0.2, -0.5)).unwrap();
        let rim = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let l1 = c.add_line(a, rim).unwrap();
        let l2 = c.add_line(b, rim).unwrap();
        // Limiting parallels: asymptotic, they never cross.
        assert!(c.add_intersection(l1, l2, 0).is_err());
        // The perpendicular to a line from an ideal point exists and meets the line.
        let far = c.add_point(Vec2::new(0.0, -1.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let p = c.add_perpendicular(far, line).unwrap();
        assert!(c.add_intersection(p, line, 0).is_ok());
        // ...but not from the line's own end point.
        let [e0, _] = {
            let positions = c.positions();
            let g = DiskPoint::new(positions[&a])
                .unwrap()
                .geodesic_to(DiskPoint::new(positions[&b]).unwrap())
                .unwrap();
            g.ideal_endpoints()
        };
        let end = c.add_point(e0).unwrap();
        assert!(c.add_perpendicular(end, line).is_err());
    }

    #[test]
    fn midpoint_and_distance_are_hyperbolic() {
        let (mut c, a, b, ..) = doc();
        let m = c.add_midpoint(a, b).unwrap();
        let (da, db) = (
            c.hyperbolic_distance(a, m).unwrap(),
            c.hyperbolic_distance(m, b).unwrap(),
        );
        assert!((da - db).abs() < 1e-12);
        // The Euclidean midpoint would be different.
        let euclid = (c.point_position(a).unwrap() + c.point_position(b).unwrap()) * 0.5;
        assert!((c.point_position(m).unwrap() - euclid).length() > 1e-3);
    }

    #[test]
    fn lines_intersect_and_the_point_follows_a_drag() {
        let (mut c, a, b, p, q) = doc();
        let l1 = c.add_line(a, p).unwrap();
        let l2 = c.add_line(b, q).unwrap();
        let x = c.add_intersection(l1, l2, 0).unwrap();
        let before = c.point_position(x).unwrap();
        c.move_point(a, Vec2::new(0.6, 0.0)).unwrap();
        assert_ne!(c.point_position(x).unwrap(), before);
        // The intersection lies on both geodesics.
        let curves = c.hyperbolic_curves(400.0, 0.25);
        assert_eq!(curves.len(), 2);
        assert!(c.add_intersection(l1, l2, 1).is_err());
    }

    #[test]
    fn segments_only_intersect_within_their_extent() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.5, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let u = c.add_point(Vec2::new(0.0, 0.2)).unwrap();
        let v = c.add_point(Vec2::new(0.0, 0.6)).unwrap();
        let long = c.add_segment(a, b).unwrap();
        let short = c.add_segment(u, v).unwrap();
        assert!(c.add_intersection(long, short, 0).is_err());
        let line = c.add_line(u, v).unwrap();
        assert!(c.add_intersection(long, line, 0).is_ok());
    }

    #[test]
    fn perpendicular_is_orthogonal_in_the_disk() {
        let (mut c, a, b, p, _) = doc();
        let line = c.add_line(a, b).unwrap();
        let perp = c.add_perpendicular(p, line).unwrap();
        let foot = c.add_intersection(line, perp, 0).unwrap();
        let angle = c.hyperbolic_angle(a, foot, p).unwrap();
        assert!((angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn unsupported_kinds_are_refused() {
        let (c, a, b, ..) = doc();
        for kind in [
            ObjectKind::Circle {
                center: a,
                through: b,
            },
            ObjectKind::Ray {
                start: a,
                through: b,
            },
            ObjectKind::Parallel {
                through: a,
                reference: b,
            },
        ] {
            assert!(!c.kind_supported(&kind));
        }
        assert!(Construction::new().kind_supported(&ObjectKind::Circle {
            center: a,
            through: b
        }));
    }

    #[test]
    fn hyperbolic_documents_round_trip_and_reject_foreign_content() {
        let (mut c, a, b, ..) = doc();
        c.add_segment(a, b).unwrap();
        let json = c.to_json().unwrap();
        assert!(json.contains("\"hyperbolic\""));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        // A circle smuggled into a hyperbolic file is rejected, not drawn as Euclidean.
        let bad = json.replace("\"type\": \"segment\"", "\"type\": \"circle\"");
        assert!(Construction::from_json(&bad).is_err());
        // A point outside the disk is rejected.
        let outside = json.replace("\"x\": 0.5", "\"x\": 5.0");
        assert!(Construction::from_json(&outside).is_err());
    }

    #[test]
    fn a_preview_is_a_curved_geodesic_and_rejects_points_outside_the_disk() {
        let line = Construction::hyperbolic_preview(
            Vec2::new(0.5, 0.1),
            Vec2::new(0.1, 0.5),
            false,
            400.0,
            0.25,
        );
        assert!(line.len() > 8, "an arc has many vertices, not two");
        let segment = Construction::hyperbolic_preview(
            Vec2::new(0.5, 0.1),
            Vec2::new(0.1, 0.5),
            true,
            400.0,
            0.25,
        );
        assert_eq!((segment[0], segment[1]), (0.5, 0.1));
        assert!(Construction::hyperbolic_preview(
            Vec2::new(2.0, 0.0),
            Vec2::ZERO,
            true,
            400.0,
            0.25
        )
        .is_empty());
        assert!(
            Construction::hyperbolic_preview(Vec2::ZERO, Vec2::ZERO, true, 400.0, 0.25).is_empty()
        );
    }

    #[test]
    fn euclidean_curve_queries_are_empty_in_a_hyperbolic_document() {
        let (mut c, a, b, ..) = doc();
        c.add_line(a, b).unwrap();
        assert!(c.straight_geometries().is_empty());
        assert!(Construction::new()
            .hyperbolic_curves(400.0, 0.25)
            .is_empty());
    }
}
