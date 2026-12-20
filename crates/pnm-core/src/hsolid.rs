//! The 3D side of a hyperbolic document: hyperbolic space in the Poincaré ball of radius 1. In the Klein
//! model of the same space lines and planes are flat, so they are sampled there and carried back. Spheres
//! of the space are Euclidean spheres in the ball, with their centres drawn towards the boundary.

use crate::hyperbolic::DISK_BOUNDARY_MARGIN;
use crate::solid::{Solid, SolidId, SolidKind, SolidQuantity};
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

/// The plane through three points of the ball as it is in the Klein model, `n · k = d` with `n` a unit
/// vector; `None` when the points lie on one line.
fn klein_plane(a: Vec3, b: Vec3, c: Vec3) -> Option<(Vec3, f64)> {
    let (a, b, c) = (to_klein(a), to_klein(b), to_klein(c));
    let normal = b.sub(a).cross(c.sub(a));
    let length = normal.length();
    if length <= RELATIVE_TOLERANCE.sqrt() {
        return None;
    }
    let normal = normal.scale(1.0 / length);
    Some((normal, normal.dot(a)))
}

/// The plane `normal · k = offset` of the Klein model as faces in the ball and its circle on the boundary.
fn plane_faces(normal: Vec3, offset: f64) -> (Vec<Vec<Vec3>>, Vec<Vec3>) {
    let foot = normal.scale(offset);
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
    (faces, rim)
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
        | SolidKind::Polygon { .. }
        | SolidKind::LinePlane { .. }
        | SolidKind::PlanePlane { .. }
        | SolidKind::LineSphere { .. }
        | SolidKind::PointOn { .. }
        | SolidKind::Reflect { .. }
        | SolidKind::Rotate { .. }
        | SolidKind::Translate { .. }
        | SolidKind::Measure { .. } => true,
        _ => false,
    }
}

/// Möbius addition in the ball, `a ⊕ x`: the isometry that takes the centre to `a` without turning
/// directions there. `(-a) ⊕ (a ⊕ x) = x`.
fn add(a: Vec3, x: Vec3) -> Vec3 {
    let (ax, aa, xx) = (a.dot(x), a.dot(a), x.dot(x));
    a.scale(1.0 + 2.0 * ax + xx)
        .add(x.scale(1.0 - aa))
        .scale(1.0 / (1.0 + 2.0 * ax + aa * xx))
}

/// The direction at `from` towards `to`, as a unit vector: the ball is conformal, so the angle between two
/// such directions is the angle of hyperbolic space.
fn heading(from: Vec3, to: Vec3) -> Option<Vec3> {
    add(from.scale(-1.0), to).normalized()
}

/// The point `p` reflected in the plane `normal · k = offset` of the Klein model, on the hyperboloid:
/// there the plane is the Minkowski orthogonal of `(normal, offset)` and the reflection is linear.
fn reflect(p: Vec3, normal: Vec3, offset: f64) -> Option<Vec3> {
    let gap = 1.0 - p.dot(p);
    let (space, time) = (p.scale(2.0 / gap), (1.0 + p.dot(p)) / gap);
    let size = normal.dot(normal) - offset * offset;
    if size <= RELATIVE_TOLERANCE {
        return None;
    }
    let along = (space.dot(normal) - time * offset) / size;
    let (space, time) = (
        space.sub(normal.scale(2.0 * along)),
        time - 2.0 * along * offset,
    );
    Some(space.scale(1.0 / (1.0 + time)))
}

/// `p` turned by `radians` about the unit vector `axis` through the centre, anticlockwise seen from its tip.
fn turn(p: Vec3, axis: Vec3, radians: f64) -> Vec3 {
    let (sin, cos) = radians.sin_cos();
    p.scale(cos)
        .add(axis.cross(p).scale(sin))
        .add(axis.scale(axis.dot(p) * (1.0 - cos)))
}

/// What an object is, with everything worked out: points in the ball, straight objects and planes in the
/// Klein model, where they are flat.
#[derive(Clone)]
enum HValue {
    Point(Vec3),
    /// The chord `a + s (b - a)` of the Klein model for `s` from `from` to `to`.
    Straight {
        a: Vec3,
        b: Vec3,
        from: f64,
        to: f64,
    },
    /// `normal · k = offset` in the Klein model, with the middle of the points that made it.
    Plane {
        normal: Vec3,
        offset: f64,
        middle: Vec3,
    },
    Sphere {
        center: Vec3,
        radius: f64,
    },
    Polygon(Vec<Vec3>),
    Number {
        value: f64,
        anchor: Vec3,
        degrees: bool,
    },
}

impl HValue {
    /// The ends of a straight object in the ball, when it has them (a segment).
    fn ends(&self) -> Option<(Vec3, Vec3)> {
        let HValue::Straight { a, b, from, to } = self else {
            return None;
        };
        let at = |s: f64| from_klein(a.add(b.sub(*a).scale(s)));
        let (p, q) = (at(*from), at(*to));
        (inside(p) && inside(q)).then_some((p, q))
    }
}

/// The parameters of the chord `a + s (b - a)` just inside the boundary, `None` when it misses the ball.
fn inner_ends(a: Vec3, b: Vec3) -> Option<(f64, f64)> {
    let d = b.sub(a);
    let (qa, qb, qc) = (d.dot(d), a.dot(d), a.dot(a) - 1.0);
    if qa <= RELATIVE_TOLERANCE || qb * qb - qa * qc <= 0.0 {
        return None;
    }
    let (low, high) = ends(a, b)?;
    let margin = (high - low) * 1.0e-9;
    Some((low + margin, high - margin))
}

/// The angle at `v` between the directions to `a` and `b`, in radians.
fn angle(a: Vec3, v: Vec3, b: Vec3) -> Option<f64> {
    let (u, w) = (heading(v, a)?, heading(v, b)?);
    Some(u.cross(w).length().atan2(u.dot(w)))
}

/// The area of the flat polygon with these corners: what its angles fall short of a flat one's, summed
/// over the triangles of a fan.
fn polygon_area(corners: &[Vec3]) -> Option<f64> {
    let mut area = 0.0;
    for i in 1..corners.len() - 1 {
        let (a, b, c) = (corners[0], corners[i], corners[i + 1]);
        area += std::f64::consts::PI - angle(b, a, c)? - angle(a, b, c)? - angle(a, c, b)?;
    }
    Some(area)
}

/// The value of a measurement in the units of the document (`scale` per unit of the engine), its label's
/// place and whether it is in degrees.
fn measure(
    quantity: SolidQuantity,
    targets: &[SolidId],
    at: &HashMap<SolidId, HValue>,
    scale: f64,
) -> Option<(f64, Vec3, bool)> {
    use std::f64::consts::PI;
    let point = |i: usize| match at.get(targets.get(i)?)? {
        HValue::Point(p) => Some(*p),
        _ => None,
    };
    let one = || at.get(targets.first()?);
    let needed = match quantity {
        SolidQuantity::Distance => 2,
        SolidQuantity::Angle => 3,
        _ => 1,
    };
    if targets.len() != needed {
        return None;
    }
    let sphere = || match one()? {
        HValue::Sphere { center, radius } => Some((*center, *radius)),
        _ => None,
    };
    let polygon = || match one()? {
        HValue::Polygon(corners) => Some(corners.clone()),
        _ => None,
    };
    let middle = |corners: &[Vec3]| {
        let sum = corners
            .iter()
            .fold(Vec3::new(0.0, 0.0, 0.0), |s, p| s.add(to_klein(*p)));
        from_klein(sum.scale(1.0 / corners.len() as f64))
    };
    Some(match quantity {
        SolidQuantity::Distance => {
            let (a, b) = (point(0)?, point(1)?);
            (distance(a, b) * scale, midpoint(a, b), false)
        }
        SolidQuantity::Angle => {
            let (a, v, b) = (point(0)?, point(1)?, point(2)?);
            let toward = heading(v, a)?.add(heading(v, b)?).normalized()?;
            let near = a.sub(v).length().min(b.sub(v).length()) * 0.35;
            (
                angle(a, v, b)?.to_degrees(),
                v.add(toward.scale(near)),
                true,
            )
        }
        SolidQuantity::Length => {
            let (p, q) = one()?.ends()?;
            (distance(p, q) * scale, midpoint(p, q), false)
        }
        SolidQuantity::Radius => {
            let (center, radius) = sphere()?;
            (radius * scale, center, false)
        }
        SolidQuantity::Area => match one()? {
            HValue::Sphere { center, radius } => (
                4.0 * PI * radius.sinh().powi(2) * scale * scale,
                *center,
                false,
            ),
            _ => {
                let corners = polygon()?;
                (
                    polygon_area(&corners)? * scale * scale,
                    middle(&corners),
                    false,
                )
            }
        },
        SolidQuantity::Perimeter => {
            let corners = polygon()?;
            let sum: f64 = (0..corners.len())
                .map(|i| distance(corners[i], corners[(i + 1) % corners.len()]))
                .sum();
            (sum * scale, middle(&corners), false)
        }
        SolidQuantity::Volume => {
            let (center, r) = sphere()?;
            (
                PI * ((2.0 * r).sinh() - 2.0 * r) * scale.powi(3),
                center,
                false,
            )
        }
    })
}

/// Every object worked out, in order (objects only use earlier ones); `scale` is how much longer a length
/// measures than the engine counts it.
fn values(solids: &[Solid], scale: f64) -> HashMap<SolidId, HValue> {
    let mut at: HashMap<SolidId, HValue> = HashMap::new();
    for solid in solids {
        let point = |id: &SolidId| match at.get(id)? {
            HValue::Point(p) => Some(*p),
            _ => None,
        };
        let straight = |id: &SolidId| match at.get(id)? {
            HValue::Straight { a, b, from, to } => Some((*a, *b, *from, *to)),
            _ => None,
        };
        let plane = |id: &SolidId| match at.get(id)? {
            HValue::Plane { normal, offset, .. } => Some((*normal, *offset)),
            _ => None,
        };
        let sphere = |id: &SolidId| match at.get(id)? {
            HValue::Sphere { center, radius } => Some((*center, *radius)),
            _ => None,
        };
        let found = || -> Option<HValue> {
            Some(match &solid.kind {
                SolidKind::Point { position } => HValue::Point(*position),
                SolidKind::Midpoint { a, b } => HValue::Point(midpoint(point(a)?, point(b)?)),
                SolidKind::Segment { a, b }
                | SolidKind::Line { a, b }
                | SolidKind::Ray { a, b } => {
                    let (a, b) = (to_klein(point(a)?), to_klein(point(b)?));
                    let (low, high) = inner_ends(a, b)?;
                    let (from, to) = match solid.kind {
                        SolidKind::Line { .. } => (low, high),
                        SolidKind::Ray { .. } => (0.0, high),
                        _ => (0.0, 1.0),
                    };
                    HValue::Straight { a, b, from, to }
                }
                SolidKind::Plane { a, b, c } => {
                    let (a, b, c) = (point(a)?, point(b)?, point(c)?);
                    let (normal, offset) = klein_plane(a, b, c)?;
                    let middle = to_klein(a)
                        .add(to_klein(b))
                        .add(to_klein(c))
                        .scale(1.0 / 3.0);
                    HValue::Plane {
                        normal,
                        offset,
                        middle,
                    }
                }
                SolidKind::Sphere { center, through } => {
                    let center = point(center)?;
                    HValue::Sphere {
                        center,
                        radius: distance(center, point(through)?),
                    }
                }
                SolidKind::SphereRadius { center, radius } => HValue::Sphere {
                    center: point(center)?,
                    radius: *radius,
                },
                SolidKind::Polygon { vertices } => {
                    HValue::Polygon(vertices.iter().map(point).collect::<Option<_>>()?)
                }
                SolidKind::LinePlane { line, plane: p } => {
                    let (a, b, from, to) = straight(line)?;
                    let (normal, offset) = plane(p)?;
                    let along = normal.dot(b.sub(a));
                    if along.abs() <= RELATIVE_TOLERANCE {
                        return None;
                    }
                    let s = (offset - normal.dot(a)) / along;
                    let tolerance = crate::PARAMETER_TOLERANCE;
                    if s < from - tolerance || s > to + tolerance {
                        return None;
                    }
                    HValue::Point(from_klein(a.add(b.sub(a).scale(s))))
                }
                SolidKind::PlanePlane { a, b } => {
                    let ((n1, d1), (n2, d2)) = (plane(a)?, plane(b)?);
                    let u = n1.cross(n2);
                    let size = u.dot(u);
                    if size <= RELATIVE_TOLERANCE {
                        return None;
                    }
                    let on = n2
                        .cross(u)
                        .scale(d1)
                        .add(u.cross(n1).scale(d2))
                        .scale(1.0 / size);
                    // Start from the point of the line nearest the centre, which is inside when any is.
                    let u = u.scale(1.0 / size.sqrt());
                    let foot = on.sub(u.scale(on.dot(u)));
                    let (from, to) = inner_ends(foot, foot.add(u))?;
                    HValue::Straight {
                        a: foot,
                        b: foot.add(u),
                        from,
                        to,
                    }
                }
                SolidKind::LineSphere {
                    line,
                    sphere: s,
                    index,
                } => {
                    let (a, b, from, to) = straight(line)?;
                    let (center, radius) = sphere(s)?;
                    let (low, high) = inner_ends(a, b)?;
                    let (from, to) = (from.max(low), to.min(high));
                    let at = |s: f64| from_klein(a.add(b.sub(a).scale(s)));
                    let gap = |s: f64| distance(center, at(s)) - radius;
                    // Along a line the distance from a point falls and then rises.
                    let (mut lo, mut hi) = (from, to);
                    for _ in 0..100 {
                        let third = (hi - lo) / 3.0;
                        if gap(lo + third) < gap(hi - third) {
                            hi -= third;
                        } else {
                            lo += third;
                        }
                    }
                    let nearest = (lo + hi) / 2.0;
                    if gap(nearest) > 0.0 {
                        return None;
                    }
                    let outer = if *index == 0 { from } else { to };
                    if gap(outer) < 0.0 {
                        return None;
                    }
                    let (mut inner, mut outer) = (nearest, outer);
                    for _ in 0..80 {
                        let mid = (inner + outer) / 2.0;
                        if gap(mid) < 0.0 {
                            inner = mid;
                        } else {
                            outer = mid;
                        }
                    }
                    HValue::Point(at(outer))
                }
                SolidKind::PointOn { object, at: held } => HValue::Point(match at.get(object)? {
                    HValue::Straight { a, b, from, to } => {
                        let s = held.x.clamp(*from, *to);
                        from_klein(a.add(b.sub(*a).scale(s)))
                    }
                    HValue::Plane { normal, middle, .. } => {
                        let offset = held.sub(normal.scale(held.dot(*normal)));
                        let k = middle.add(offset);
                        if k.dot(k) >= 1.0 {
                            return None;
                        }
                        from_klein(k)
                    }
                    HValue::Sphere { center, radius } => {
                        add(*center, held.normalized()?.scale((radius / 2.0).tanh()))
                    }
                    _ => return None,
                }),
                SolidKind::Reflect { point: p, plane: q } => {
                    let (normal, offset) = plane(q)?;
                    HValue::Point(reflect(point(p)?, normal, offset)?)
                }
                SolidKind::Rotate {
                    point: p,
                    axis,
                    degrees,
                } => {
                    let (a, b, ..) = straight(axis)?;
                    // Move a point of the axis to the centre, turn about the diameter it has become, and back.
                    let m = from_klein(a);
                    let direction = add(m.scale(-1.0), from_klein(b)).normalized()?;
                    let moved = add(m.scale(-1.0), point(p)?);
                    HValue::Point(add(m, turn(moved, direction, degrees.to_radians())))
                }
                SolidKind::Translate { point: p, from, to } => {
                    // Along the line from `from` to `to`, as far as they are apart.
                    let (f, t) = (point(from)?, point(to)?);
                    let v = add(f.scale(-1.0), t);
                    HValue::Point(add(f, add(v, add(f.scale(-1.0), point(p)?))))
                }
                SolidKind::Measure { quantity, targets } => {
                    let (value, anchor, degrees) = measure(*quantity, targets, &at, scale)?;
                    HValue::Number {
                        value,
                        anchor,
                        degrees,
                    }
                }
                _ => return None,
            })
        };
        let valid = match found() {
            Some(HValue::Point(p)) if inside(p) => Some(HValue::Point(p)),
            Some(HValue::Point(_)) => None,
            Some(HValue::Number {
                value,
                anchor,
                degrees,
            }) if value.is_finite() && anchor.is_valid() => Some(HValue::Number {
                value,
                anchor,
                degrees,
            }),
            Some(HValue::Number { .. }) => None,
            other => other,
        };
        if let Some(value) = valid {
            at.insert(solid.id, value);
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
fn drawn(solid: &Solid, at: &HashMap<SolidId, HValue>) -> Vec<Item> {
    let run = |runs: Vec<Vec<Vec3>>| item(solid, ItemKind::Polyline { runs }, 1.0);
    let faces = |faces: Vec<Vec<Vec3>>, opacity: f64| {
        faces
            .into_iter()
            .map(|ring| item(solid, ItemKind::Polygon { ring }, opacity))
            .collect::<Vec<_>>()
    };
    let Some(value) = at.get(&solid.id) else {
        return Vec::new();
    };
    match value {
        HValue::Point(position) => {
            let mut point = item(
                solid,
                ItemKind::Point {
                    position: *position,
                },
                1.0,
            );
            if point.label.is_none() {
                point.label = Some(format!("P{}", solid.id));
            }
            vec![point]
        }
        HValue::Straight { a, b, from, to } => vec![run(vec![chord(*a, *b, *from, *to)])],
        HValue::Plane { normal, offset, .. } => {
            let (surface, rim) = plane_faces(*normal, *offset);
            let mut out = faces(surface, PLANE_OPACITY);
            out.push(run(vec![rim]));
            out
        }
        HValue::Sphere { center, radius } => {
            if !(*radius > RELATIVE_TOLERANCE && radius.is_finite()) {
                return Vec::new();
            }
            let (middle, size) = ball_sphere(*center, *radius);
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
        HValue::Polygon(corners) => {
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
        HValue::Number {
            value,
            anchor,
            degrees,
        } => {
            let mut text = item(solid, ItemKind::Label { position: *anchor }, 1.0);
            let unit = if *degrees { "°" } else { "" };
            text.label = Some(format!("{}{unit}", crate::solid::label_number(*value)));
            vec![text]
        }
    }
}

/// Where on the object a point held there goes, for the viewing ray from `eye` along `look`: what
/// [`SolidKind::PointOn`] keeps as `at`.
fn held(host: &HValue, eye: Vec3, look: Vec3) -> Option<Vec3> {
    let look = look.normalized()?;
    // Where the ray enters and leaves the ball.
    let (enter, leave) = inner_ends(eye, eye.add(look))?;
    let on_ray = |t: f64| eye.add(look.scale(t));
    match host {
        HValue::Straight { a, b, from, to } => {
            // The point of the chord, as drawn, nearest to the ray.
            let gap = |s: f64| {
                let p = from_klein(a.add(b.sub(*a).scale(s)));
                let q = p.sub(eye);
                q.sub(look.scale(q.dot(look))).length()
            };
            let steps = 200;
            let (best, _) = (0..=steps)
                .map(|i| from + (to - from) * i as f64 / steps as f64)
                .map(|s| (s, gap(s)))
                .min_by(|x, y| x.1.total_cmp(&y.1))?;
            let step = (to - from) / steps as f64;
            let (mut lo, mut hi) = ((best - step).max(*from), (best + step).min(*to));
            for _ in 0..80 {
                let third = (hi - lo) / 3.0;
                if gap(lo + third) < gap(hi - third) {
                    hi -= third;
                } else {
                    lo += third;
                }
            }
            Some(Vec3::new((lo + hi) / 2.0, 0.0, 0.0))
        }
        HValue::Plane {
            normal,
            offset,
            middle,
        } => {
            // The first place along the ray where it crosses the plane as drawn.
            let side = |t: f64| normal.dot(to_klein(on_ray(t))) - offset;
            let steps = 400;
            let start = enter.max(0.0);
            let step = (leave - start) / steps as f64;
            let mut last = (start, side(start));
            for i in 1..=steps {
                let t = start + step * i as f64;
                let here = side(t);
                if last.1 * here <= 0.0 {
                    let (mut lo, mut hi) = (last.0, t);
                    for _ in 0..60 {
                        let mid = (lo + hi) / 2.0;
                        if (side(mid) < 0.0) == (last.1 < 0.0) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let k = to_klein(on_ray((lo + hi) / 2.0));
                    return Some(k.sub(*middle));
                }
                last = (t, here);
            }
            None
        }
        HValue::Sphere { center, radius } => {
            let (middle, size) = ball_sphere(*center, *radius);
            let nearest = eye.add(look.scale(middle.sub(eye).dot(look)));
            let off = nearest.sub(middle).length();
            let hit = if off < size {
                nearest.sub(look.scale((size * size - off * off).sqrt()))
            } else {
                middle.add(nearest.sub(middle).normalized()?.scale(size))
            };
            heading(*center, hit)
        }
        _ => None,
    }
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
    fn hyperbolic_values(&self) -> HashMap<SolidId, HValue> {
        values(&self.solids, self.length_scale())
    }

    pub(crate) fn hyperbolic_solid_items(&self) -> Vec<Item> {
        let at = self.hyperbolic_values();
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
        if !self.hyperbolic_values().contains_key(&solid.id) {
            return Err(GeometryError::DegenerateDefinition);
        }
        Ok(())
    }

    pub(crate) fn hyperbolic_solid_point(&self, id: SolidId) -> Option<Vec3> {
        match self.hyperbolic_values().get(&id)? {
            HValue::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// Where on `object` a point held there goes for the viewing ray from `eye` along `look`.
    pub(crate) fn hyperbolic_held_at(
        &self,
        object: SolidId,
        eye: Vec3,
        look: Vec3,
    ) -> Option<Vec3> {
        held(self.hyperbolic_values().get(&object)?, eye, look).filter(|at| at.is_valid())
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
        let (normal, offset) = klein_plane(a, b, c).unwrap();
        let (faces, rim) = plane_faces(normal, offset);
        assert!(rim.iter().all(|p| (p.length() - 1.0).abs() < 1e-6));
        // Every vertex of the surface lies in the plane of the three points in the Klein model.
        assert!(faces
            .iter()
            .flatten()
            .all(|p| normal.dot(to_klein(*p).sub(ka)).abs() < 1e-9));
        assert!(klein_plane(a, b, midpoint(a, b)).is_none());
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

    #[test]
    fn hyperbolic_space_meets_measures_holds_and_moves() {
        let mut c = Construction::new_hyperbolic();
        let p = |c: &mut Construction, x, y, z| c.add_solid_point(v(x, y, z)).unwrap();
        let (a, b, d) = (
            p(&mut c, 0.1, 0.0, 0.0),
            p(&mut c, 0.0, 0.3, 0.0),
            p(&mut c, -0.2, -0.1, 0.0),
        );
        let (e, f) = (p(&mut c, 0.0, 0.0, -0.4), p(&mut c, 0.05, 0.05, 0.5));
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let line = c.add_solid(SolidKind::Line { a: e, b: f }).unwrap();
        let at = |c: &Construction, id| c.solid_point(id).unwrap();
        // A line through the plane z = 0 meets it there.
        let cross = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
        assert!(at(&c, cross).z.abs() < 1e-9);
        // Two planes meet in a line, on which a held point lies in both.
        let other = c.add_solid(SolidKind::Plane { a: e, b: f, c: a }).unwrap();
        let both = c
            .add_solid(SolidKind::PlanePlane { a: plane, b: other })
            .unwrap();
        let held = c
            .add_solid_point_on(both, v(0.0, -3.0, 0.2), v(0.0, 1.0, 0.0))
            .unwrap();
        assert!(at(&c, held).z.abs() < 1e-9);
        // A sphere about the centre is met by a line through it at its radius, on both sides.
        let o = p(&mut c, 0.0, 0.0, 0.0);
        let sphere = c
            .add_solid(SolidKind::SphereRadius {
                center: o,
                radius: 0.7,
            })
            .unwrap();
        for index in 0..2 {
            let hit = c
                .add_solid(SolidKind::LineSphere {
                    line,
                    sphere,
                    index,
                })
                .unwrap();
            assert!((distance(at(&c, o), at(&c, hit)) - 0.7).abs() < 1e-9);
        }
        let on = c
            .add_solid_point_on(sphere, v(0.0, -3.0, 0.0), v(0.0, 1.0, 0.0))
            .unwrap();
        assert!((distance(at(&c, o), at(&c, on)) - 0.7).abs() < 1e-9);
        // Reflection, rotation and translation keep distances.
        let mirrored = c.add_solid(SolidKind::Reflect { point: f, plane }).unwrap();
        assert!(
            (distance(at(&c, f), at(&c, a)) - distance(at(&c, mirrored), at(&c, a))).abs() < 1e-9
        );
        // The plane z = 0 passes through the centre, where a reflection is the Euclidean one.
        let (m, g) = (at(&c, mirrored), at(&c, f));
        assert!(m.sub(v(g.x, g.y, -g.z)).length() < 1e-9);
        let axis = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let turned = c
            .add_solid(SolidKind::Rotate {
                point: f,
                axis,
                degrees: 90.0,
            })
            .unwrap();
        for fixed in [a, b] {
            assert!(
                (distance(at(&c, f), at(&c, fixed)) - distance(at(&c, turned), at(&c, fixed)))
                    .abs()
                    < 1e-9
            );
        }
        let moved = c
            .add_solid(SolidKind::Translate {
                point: a,
                from: a,
                to: b,
            })
            .unwrap();
        assert!(distance(at(&c, moved), at(&c, b)) < 1e-9);
        let carried = c
            .add_solid(SolidKind::Translate {
                point: d,
                from: a,
                to: b,
            })
            .unwrap();
        assert!(
            (distance(at(&c, d), at(&c, a)) - distance(at(&c, carried), at(&c, b))).abs() < 1e-9
        );
        // Measurements count as the space does.
        let number = |c: &mut Construction, quantity, targets: Vec<SolidId>| {
            let id = c
                .add_solid(SolidKind::Measure { quantity, targets })
                .unwrap();
            let values = c.hyperbolic_values();
            match values.get(&id) {
                Some(HValue::Number { value, .. }) => *value,
                _ => panic!("no value"),
            }
        };
        let dist = number(&mut c, SolidQuantity::Distance, vec![a, b]);
        assert!((dist - distance(at(&c, a), at(&c, b))).abs() < 1e-12);
        let volume = number(&mut c, SolidQuantity::Volume, vec![sphere]);
        assert!((volume - std::f64::consts::PI * (1.4f64.sinh() - 1.4)).abs() < 1e-9);
        let triangle = c
            .add_solid(SolidKind::Polygon {
                vertices: vec![a, b, d],
            })
            .unwrap();
        let area = number(&mut c, SolidQuantity::Area, vec![triangle]);
        let angles = number(&mut c, SolidQuantity::Angle, vec![b, a, d])
            + number(&mut c, SolidQuantity::Angle, vec![a, b, d])
            + number(&mut c, SolidQuantity::Angle, vec![a, d, b]);
        assert!(area > 0.0 && (area - (180.0 - angles).to_radians()).abs() < 1e-9);
        // The whole document survives a round trip.
        let items = c.solid_items(1.0e5).len();
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.solid_items(1.0e5).len(), items);
    }
}
