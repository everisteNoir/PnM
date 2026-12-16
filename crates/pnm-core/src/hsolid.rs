//! The 3D side of a hyperbolic document: hyperbolic space in the Poincaré ball of radius 1. In the Klein
//! model of the same space lines and planes are flat, so they are sampled there and carried back. Spheres
//! of the space are Euclidean spheres in the ball, with their centres drawn towards the boundary.

use crate::hyperbolic::DISK_BOUNDARY_MARGIN;
use crate::solid::{Solid, SolidId, SolidKind};
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, GeometryError, RELATIVE_TOLERANCE};
use std::collections::HashMap;

/// Samples along a line, rings and sectors of a plane, and divisions of a triangle's side.
const RUN: usize = 64;
const RINGS: usize = 8;
const SECTORS: usize = 36;
const DIVISIONS: usize = 8;

const PLANE_OPACITY: f64 = 0.16;
const FACE_OPACITY: f64 = 0.28;
const SPHERE_OPACITY: f64 = 0.12;

fn inside(p: Vec3) -> bool {
    p.is_valid() && 1.0 - p.dot(p) >= DISK_BOUNDARY_MARGIN
}

fn to_klein(u: Vec3) -> Vec3 {
    u.scale(2.0 / (1.0 + u.dot(u)))
}

fn from_klein(k: Vec3) -> Vec3 {
    k.scale(1.0 / (1.0 + (1.0 - k.dot(k)).max(0.0).sqrt()))
}

pub(crate) fn distance(a: Vec3, b: Vec3) -> f64 {
    let gap = |p: Vec3| 1.0 - p.dot(p);
    2.0 * (a.sub(b).length() / (gap(a) * gap(b)).sqrt()).asinh()
}

/// The middle of the segment, found on the hyperboloid: the sum of the two points, scaled back onto it.
fn midpoint(a: Vec3, b: Vec3) -> Vec3 {
    let lift = |p: Vec3| {
        let gap = 1.0 - p.dot(p);
        (p.scale(2.0 / gap), (1.0 + p.dot(p)) / gap)
    };
    let ((pa, ta), (pb, tb)) = (lift(a), lift(b));
    let (p, t) = (pa.add(pb), ta + tb);
    let norm = (t * t - p.dot(p)).sqrt();
    p.scale(1.0 / (norm + t))
}

/// The Klein chord `a + s (b - a)` for `s` from `from` to `to`, carried into the ball. The samples crowd
/// towards both ends, where the ball squeezes the most.
fn chord(a: Vec3, b: Vec3, from: f64, to: f64) -> Vec<Vec3> {
    (0..=RUN)
        .map(|i| {
            let t = (1.0 - (std::f64::consts::PI * i as f64 / RUN as f64).cos()) / 2.0;
            from_klein(a.add(b.sub(a).scale(from + (to - from) * t)))
        })
        .collect()
}

/// Where the line `a + s (b - a)` meets the unit sphere.
fn ends(a: Vec3, b: Vec3) -> Option<(f64, f64)> {
    let d = b.sub(a);
    let (qa, qb, qc) = (d.dot(d), a.dot(d), a.dot(a) - 1.0);
    if qa <= RELATIVE_TOLERANCE {
        return None;
    }
    let root = (qb * qb - qa * qc).max(0.0).sqrt();
    Some(((-qb - root) / qa, (-qb + root) / qa))
}

/// Centre and radius of the Euclidean sphere that is the sphere of radius `radius` about `center`.
fn ball_sphere(center: Vec3, radius: f64) -> (Vec3, f64) {
    let rho = center.length();
    let out = if rho > 0.0 {
        center.scale(1.0 / rho)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let along = 2.0 * rho.atanh();
    let (near, far) = (
        ((along - radius) / 2.0).tanh(),
        ((along + radius) / 2.0).tanh(),
    );
    (out.scale((near + far) / 2.0), (far - near) / 2.0)
}

/// Two directions spanning the plane with unit normal `n`.
fn basis(n: Vec3) -> (Vec3, Vec3) {
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = n.cross(helper);
    let u = u.scale(1.0 / u.length());
    (u, n.cross(u))
}

/// The plane through three points as faces and its circle on the boundary sphere, or `None` when the
/// points lie on one line.
fn plane(a: Vec3, b: Vec3, c: Vec3) -> Option<(Vec<Vec<Vec3>>, Vec<Vec3>)> {
    let (a, b, c) = (to_klein(a), to_klein(b), to_klein(c));
    let normal = b.sub(a).cross(c.sub(a));
    let length = normal.length();
    if length <= RELATIVE_TOLERANCE.sqrt() {
        return None;
    }
    let normal = normal.scale(1.0 / length);
    let foot = normal.scale(normal.dot(a));
    let reach = (1.0 - foot.dot(foot)).max(0.0).sqrt();
    let (u, v) = basis(normal);
    let at = |ring: usize, sector: usize| {
        let rho = reach * (std::f64::consts::FRAC_PI_2 * ring as f64 / RINGS as f64).sin();
        let angle = std::f64::consts::TAU * (sector % SECTORS) as f64 / SECTORS as f64;
        from_klein(
            foot.add(u.scale(rho * angle.cos()))
                .add(v.scale(rho * angle.sin())),
        )
    };
    let mut faces = Vec::with_capacity(RINGS * SECTORS);
    for ring in 0..RINGS {
        for sector in 0..SECTORS {
            let mut face = vec![at(ring, sector), at(ring + 1, sector)];
            face.push(at(ring + 1, sector + 1));
            if ring > 0 {
                face.push(at(ring, sector + 1));
            }
            faces.push(face);
        }
    }
    let rim = (0..=SECTORS).map(|s| at(RINGS, s)).collect();
    Some((faces, rim))
}

/// The faces of the flat (totally geodesic) triangle with these corners.
fn triangle(a: Vec3, b: Vec3, c: Vec3) -> Vec<Vec<Vec3>> {
    let (a, b, c) = (to_klein(a), to_klein(b), to_klein(c));
    let at = |i: usize, j: usize| {
        let (s, t) = (i as f64 / DIVISIONS as f64, j as f64 / DIVISIONS as f64);
        from_klein(a.add(b.sub(a).scale(s)).add(c.sub(a).scale(t)))
    };
    let mut faces = Vec::with_capacity(DIVISIONS * DIVISIONS);
    for i in 0..DIVISIONS {
        for j in 0..DIVISIONS - i {
            faces.push(vec![at(i, j), at(i + 1, j), at(i, j + 1)]);
            if i + j + 1 < DIVISIONS {
                faces.push(vec![at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
            }
        }
    }
    faces
}

/// Whether the 3D object means something in hyperbolic space and has what it needs inside the ball.
pub(crate) fn supports(kind: &SolidKind) -> bool {
    match kind {
        SolidKind::Point { position } => inside(*position),
        SolidKind::Midpoint { .. }
        | SolidKind::Segment { .. }
        | SolidKind::Line { .. }
        | SolidKind::Ray { .. }
        | SolidKind::Plane { .. }
        | SolidKind::Sphere { .. }
        | SolidKind::SphereRadius { .. }
        | SolidKind::Polygon { .. } => true,
        _ => false,
    }
}

/// Positions of the points, free and derived; objects only use earlier ones.
fn points(solids: &[Solid]) -> HashMap<SolidId, Vec3> {
    let mut at = HashMap::new();
    for solid in solids {
        let found = match &solid.kind {
            SolidKind::Point { position } => Some(*position),
            SolidKind::Midpoint { a, b } => match (at.get(a), at.get(b)) {
                (Some(a), Some(b)) => Some(midpoint(*a, *b)),
                _ => None,
            },
            _ => None,
        };
        if let Some(p) = found.filter(|p| inside(*p)) {
            at.insert(solid.id, p);
        }
    }
    at
}

fn item(solid: &Solid, kind: ItemKind, opacity: f64) -> Item {
    Item {
        id: Some(solid.id),
        label: solid.label.clone(),
        hidden: solid.hidden,
        color: solid.color.clone(),
        opacity,
        detail: 0,
        kind,
    }
}

/// What one object is drawn as; empty when it is undefined.
fn drawn(solid: &Solid, at: &HashMap<SolidId, Vec3>) -> Vec<Item> {
    let get = |id: &SolidId| at.get(id).copied();
    let run = |runs: Vec<Vec<Vec3>>| item(solid, ItemKind::Polyline { runs }, 1.0);
    let faces = |faces: Vec<Vec<Vec3>>, opacity: f64| {
        faces
            .into_iter()
            .map(|ring| item(solid, ItemKind::Polygon { ring }, opacity))
            .collect::<Vec<_>>()
    };
    let made = || -> Option<Vec<Item>> {
        Some(match &solid.kind {
            SolidKind::Point { .. } | SolidKind::Midpoint { .. } => {
                let mut point = item(
                    solid,
                    ItemKind::Point {
                        position: get(&solid.id)?,
                    },
                    1.0,
                );
                if point.label.is_none() {
                    point.label = Some(format!("P{}", solid.id));
                }
                vec![point]
            }
            SolidKind::Segment { a, b } | SolidKind::Line { a, b } | SolidKind::Ray { a, b } => {
                let (a, b) = (to_klein(get(a)?), to_klein(get(b)?));
                let (low, high) = ends(a, b)?;
                let (from, to) = match solid.kind {
                    SolidKind::Line { .. } => (low, high),
                    SolidKind::Ray { .. } => (0.0, high),
                    _ => (0.0, 1.0),
                };
                vec![run(vec![chord(a, b, from, to)])]
            }
            SolidKind::Plane { a, b, c } => {
                let (surface, rim) = plane(get(a)?, get(b)?, get(c)?)?;
                let mut out = faces(surface, PLANE_OPACITY);
                out.push(run(vec![rim]));
                out
            }
            SolidKind::Sphere { center, .. } | SolidKind::SphereRadius { center, .. } => {
                let center = get(center)?;
                let radius = match &solid.kind {
                    SolidKind::Sphere { through, .. } => distance(center, get(through)?),
                    SolidKind::SphereRadius { radius, .. } => *radius,
                    _ => return None,
                };
                if !(radius > RELATIVE_TOLERANCE && radius.is_finite()) {
                    return None;
                }
                let (middle, size) = ball_sphere(center, radius);
                let mut out = faces(crate::solid::sphere_faces(middle, size), SPHERE_OPACITY);
                // Three great circles are enough to read the shape as a ball.
                let axes = [
                    Vec3::new(1.0, 0.0, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                    Vec3::new(0.0, 0.0, 1.0),
                ];
                let circles = axes
                    .iter()
                    .filter_map(|axis| crate::space::circle_run(middle, *axis, size, 64))
                    .collect();
                out.push(run(circles));
                out
            }
            SolidKind::Polygon { vertices } => {
                let corners: Vec<Vec3> = vertices.iter().map(get).collect::<Option<_>>()?;
                let mut out = Vec::new();
                for i in 1..corners.len() - 1 {
                    out.extend(faces(
                        triangle(corners[0], corners[i], corners[i + 1]),
                        FACE_OPACITY,
                    ));
                }
                let sides = (0..corners.len())
                    .map(|i| {
                        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                        chord(to_klein(a), to_klein(b), 0.0, 1.0)
                    })
                    .collect();
                out.push(run(sides));
                out
            }
            _ => return None,
        })
    };
    made().unwrap_or_default()
}

/// The boundary of hyperbolic space, as a faint graticule on the unit sphere.
pub fn boundary() -> Item {
    let mut runs = Vec::new();
    for k in 0..6 {
        let longitude = std::f64::consts::PI * f64::from(k) / 6.0;
        let normal = Vec3::new(-longitude.sin(), longitude.cos(), 0.0);
        runs.extend(crate::space::circle_run(
            Vec3::new(0.0, 0.0, 0.0),
            normal,
            1.0,
            96,
        ));
    }
    for k in 1..6 {
        let latitude = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / 6.0;
        runs.extend(crate::space::circle_run(
            Vec3::new(0.0, 0.0, latitude.sin()),
            Vec3::new(0.0, 0.0, 1.0),
            latitude.cos(),
            96,
        ));
    }
    let mut sphere = Item::polyline(None, runs);
    sphere.opacity = 0.2;
    sphere.color = Some("#8aa0b8".into());
    sphere
}

impl Construction {
    pub(crate) fn hyperbolic_solid_items(&self) -> Vec<Item> {
        let at = points(&self.solids);
        self.solids
            .iter()
            .flat_map(|solid| drawn(solid, &at))
            .collect()
    }

    /// Whether the newest 3D object is defined.
    pub(crate) fn check_newest_hyperbolic_solid(&self) -> Result<(), GeometryError> {
        let Some(solid) = self.solids.last() else {
            return Ok(());
        };
        if !supports(&solid.kind) {
            return Err(GeometryError::InvalidProject(
                if matches!(solid.kind, SolidKind::Point { .. }) {
                    "a point of hyperbolic space lies inside the ball".into()
                } else {
                    "this 3D object is not available in hyperbolic space".into()
                },
            ));
        }
        if drawn(solid, &points(&self.solids)).is_empty() {
            return Err(GeometryError::DegenerateDefinition);
        }
        Ok(())
    }

    pub(crate) fn hyperbolic_solid_point(&self, id: SolidId) -> Option<Vec3> {
        points(&self.solids).get(&id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn midpoints_and_spheres_use_hyperbolic_distance() {
        let (a, b) = (v(0.6, 0.1, -0.2), v(-0.3, 0.5, 0.4));
        let m = midpoint(a, b);
        assert!((distance(a, m) - distance(m, b)).abs() < 1e-9);
        assert!((distance(a, m) + distance(m, b) - distance(a, b)).abs() < 1e-9);
        let (middle, size) = ball_sphere(a, 0.8);
        for axis in [v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, -1.0)] {
            let on = middle.add(axis.scale(size));
            assert!((distance(a, on) - 0.8).abs() < 1e-9);
        }
    }

    #[test]
    fn lines_and_planes_reach_the_boundary_and_stay_geodesic() {
        let (a, b, c) = (v(0.2, 0.0, 0.1), v(0.0, 0.4, 0.1), v(-0.3, -0.1, 0.3));
        let (ka, kb) = (to_klein(a), to_klein(b));
        let (low, high) = ends(ka, kb).unwrap();
        let line = chord(ka, kb, low, high);
        assert!((line[0].length() - 1.0).abs() < 1e-6);
        assert!((line[RUN].length() - 1.0).abs() < 1e-6);
        // A point of the line between a and b adds up their distance.
        let between = from_klein(ka.add(kb.sub(ka).scale(0.3)));
        assert!((distance(a, between) + distance(between, b) - distance(a, b)).abs() < 1e-9);
        let (faces, rim) = plane(a, b, c).unwrap();
        assert!(rim.iter().all(|p| (p.length() - 1.0).abs() < 1e-6));
        // Every vertex of the surface lies in the plane of the three points in the Klein model.
        let normal = kb.sub(ka).cross(to_klein(c).sub(ka));
        assert!(faces
            .iter()
            .flatten()
            .all(|p| normal.dot(to_klein(*p).sub(ka)).abs() < 1e-9));
        assert!(plane(a, b, midpoint(a, b)).is_none());
    }

    #[test]
    fn a_hyperbolic_document_holds_live_3d_objects() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_solid_point(v(0.2, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(0.0, 0.5, 0.2)).unwrap();
        let d = c.add_solid_point(v(-0.3, 0.0, 0.4)).unwrap();
        assert!(c.add_solid_point(v(1.2, 0.0, 0.0)).is_err());
        for kind in [
            SolidKind::Line { a, b },
            SolidKind::Plane { a, b, c: d },
            SolidKind::Sphere {
                center: a,
                through: b,
            },
            SolidKind::Polygon {
                vertices: vec![a, b, d],
            },
            SolidKind::Midpoint { a, b },
        ] {
            c.add_solid(kind).unwrap();
        }
        assert!(c.add_solid(SolidKind::Cube { a, b, c: d }).is_err());
        assert!(c.move_solid_point(a, v(0.0, 0.0, 2.0)).is_err());
        c.move_solid_point(a, v(0.1, 0.1, 0.1)).unwrap();
        let items = c.solid_items(1.0e5);
        assert!(items.len() > 100);
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.solid_items(1.0e5).len(), items.len());
    }
}
