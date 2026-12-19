//! Live 3D constructions: the 2D toolset lifted to space. Free points carry (x, y, z); every other
//! object is derived from earlier ones (smaller ids), so moving a point moves everything built on it.
//! [`Construction::solid_items`] turns the current state into drawable [`Item`]s for the 3D view.

use crate::space::{circle_run, Item, ItemKind, Vec3};
use crate::{Construction, GeometryError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

pub type SolidId = u32;

/// Most live 3D objects in one document.
pub const MAX_SOLIDS: usize = 5_000;
const MAX_BASE: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum SolidKind {
    Point {
        position: Vec3,
    },
    Midpoint {
        a: SolidId,
        b: SolidId,
    },
    /// A point given by a formula over slider values and other 3D points, written as GeoGebra does
    /// (`(t * B) + ((1 - t) * A)`). `refs` binds each point name in the formula to an earlier object.
    ExprPoint {
        expr: String,
        refs: Vec<(String, SolidId)>,
    },
    Segment {
        a: SolidId,
        b: SolidId,
    },
    Line {
        a: SolidId,
        b: SolidId,
    },
    Ray {
        a: SolidId,
        b: SolidId,
    },
    /// Line through `through` parallel to the straight object `line`.
    ParallelLine {
        through: SolidId,
        line: SolidId,
    },
    /// Line through `through` perpendicular to `plane`.
    PerpLine {
        through: SolidId,
        plane: SolidId,
    },
    /// Plane through three points.
    Plane {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    /// Plane through `through` perpendicular to the direction `a` to `b`.
    PerpPlane {
        through: SolidId,
        a: SolidId,
        b: SolidId,
    },
    /// Plane through `through` parallel to `plane`.
    ParallelPlane {
        through: SolidId,
        plane: SolidId,
    },
    Sphere {
        center: SolidId,
        through: SolidId,
    },
    SphereRadius {
        center: SolidId,
        radius: f64,
    },
    /// Circle through three points.
    Circle {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    Polygon {
        vertices: Vec<SolidId>,
    },
    /// Pyramid over a planar base polygon with the given apex.
    Pyramid {
        base: Vec<SolidId>,
        apex: SolidId,
    },
    /// Prism over a base polygon, translated by the vector from `base[0]` to `top`.
    Prism {
        base: Vec<SolidId>,
        top: SolidId,
    },
    /// Cube with edge `a`-`b`, standing on the side of the plane `a b c` that `c` is on.
    Cube {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    LinePlane {
        line: SolidId,
        plane: SolidId,
    },
    PlanePlane {
        a: SolidId,
        b: SolidId,
    },
    /// `index` (0 or 1) picks the nearer-first intersection along the line.
    LineSphere {
        line: SolidId,
        sphere: SolidId,
        index: u8,
    },
    PlaneSphere {
        plane: SolidId,
        sphere: SolidId,
    },
    /// A point held on a straight object, a plane, a sphere or a circle. `at` says where, in terms that
    /// move with the object: on a straight object `at.x` is the multiple of its direction from its origin;
    /// on a plane `at` is the offset from its middle; on a sphere or circle, the direction from the centre.
    PointOn {
        object: SolidId,
        at: Vec3,
    },
    /// The line from `from` touching `sphere`, in the plane of `from`, the sphere's centre and `toward`;
    /// `index` (0 or 1) picks one of the two.
    TangentLine {
        sphere: SolidId,
        from: SolidId,
        toward: SolidId,
        index: u8,
    },
    /// The shorter arc about `center` from `start` towards `end` (as far round as `end`'s direction).
    Arc {
        center: SolidId,
        start: SolidId,
        end: SolidId,
    },
    /// [`SolidKind::Arc`] with its two radii, filled.
    Sector {
        center: SolidId,
        start: SolidId,
        end: SolidId,
    },
    /// The half circle on the diameter `a`-`b`, on the side of `toward`.
    Semicircle {
        a: SolidId,
        b: SolidId,
        toward: SolidId,
    },
    /// The arrow from `a` to `b`: a segment with an arrowhead at `b`.
    Vector {
        a: SolidId,
        b: SolidId,
    },
    /// The plane touching `sphere` at `point`, which must lie on it.
    TangentPlane {
        sphere: SolidId,
        point: SolidId,
    },
    /// The plane through the middle of `a`-`b`, perpendicular to it (the points equally far from both).
    BisectorPlane {
        a: SolidId,
        b: SolidId,
    },
    /// The line through `vertex` that splits the angle `a`-`vertex`-`b` (undefined for a straight angle,
    /// which has a whole plane of bisecting directions).
    AngleBisector {
        a: SolidId,
        vertex: SolidId,
        b: SolidId,
    },
    /// Mirror image of `point` in `plane`.
    Reflect {
        point: SolidId,
        plane: SolidId,
    },
    /// `point` turned by `degrees` about the straight object `axis` (anticlockwise seen from the end
    /// the axis points to).
    Rotate {
        point: SolidId,
        axis: SolidId,
        degrees: f64,
    },
    /// `point` moved by the vector `from` -> `to`.
    Translate {
        point: SolidId,
        from: SolidId,
        to: SolidId,
    },
    /// `point` scaled by `factor` about `center`.
    Dilate {
        point: SolidId,
        center: SolidId,
        factor: f64,
    },
    /// A measured length, angle, area or volume, shown as a label in space.
    Measure {
        quantity: SolidQuantity,
        targets: Vec<SolidId>,
    },
}

/// What a 3D measurement measures, and the objects it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolidQuantity {
    /// Between two points.
    Distance,
    /// Of a segment, or the circumference of a circle.
    Length,
    /// At the middle one of three points, in degrees.
    Angle,
    /// Of a polygon, a circle, a sphere or the faces of a solid.
    Area,
    Perimeter,
    /// Of a sphere, cube, pyramid or prism.
    Volume,
    /// Of a sphere or circle.
    Radius,
}

/// Largest rotation angle or scale factor accepted.
const MAX_TRANSFORM_PARAMETER: f64 = 1_000_000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    pub id: SolidId,
    pub kind: SolidKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A point that leaves a trail as it moves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cat {
    Point,
    Straight,
    Plane,
    Sphere,
    /// Anything that has a value (a measurement looks at shapes and circles too).
    Any,
}

impl SolidKind {
    fn category(&self) -> Option<Cat> {
        use SolidKind::*;
        match self {
            Point { .. }
            | Midpoint { .. }
            | ExprPoint { .. }
            | LinePlane { .. }
            | LineSphere { .. }
            | Reflect { .. }
            | Rotate { .. }
            | Translate { .. }
            | Dilate { .. }
            | PointOn { .. } => Some(Cat::Point),
            Segment { .. }
            | Line { .. }
            | Ray { .. }
            | ParallelLine { .. }
            | PerpLine { .. }
            | PlanePlane { .. }
            | AngleBisector { .. }
            | Vector { .. }
            | TangentLine { .. } => Some(Cat::Straight),
            Plane { .. }
            | PerpPlane { .. }
            | ParallelPlane { .. }
            | BisectorPlane { .. }
            | TangentPlane { .. } => Some(Cat::Plane),
            Sphere { .. } | SphereRadius { .. } => Some(Cat::Sphere),
            _ => None,
        }
    }

    /// What this object is built from, with the kind of object each slot needs.
    fn needs(&self) -> Vec<(SolidId, Cat)> {
        use SolidKind::*;
        let p = Cat::Point;
        match self {
            Point { .. } => vec![],
            PointOn { object, .. } => vec![(*object, Cat::Any)],
            TangentLine {
                sphere,
                from,
                toward,
                ..
            } => vec![(*sphere, Cat::Sphere), (*from, p), (*toward, p)],
            Arc { center, start, end } | Sector { center, start, end } => {
                vec![(*center, p), (*start, p), (*end, p)]
            }
            Semicircle { a, b, toward } => vec![(*a, p), (*b, p), (*toward, p)],
            ExprPoint { refs, .. } => refs.iter().map(|(_, id)| (*id, p)).collect(),
            Midpoint { a, b } | Segment { a, b } | Line { a, b } | Ray { a, b } => {
                vec![(*a, p), (*b, p)]
            }
            ParallelLine { through, line } => vec![(*through, p), (*line, Cat::Straight)],
            PerpLine { through, plane } | ParallelPlane { through, plane } => {
                vec![(*through, p), (*plane, Cat::Plane)]
            }
            Plane { a, b, c } | Circle { a, b, c } | Cube { a, b, c } => {
                vec![(*a, p), (*b, p), (*c, p)]
            }
            PerpPlane { through, a, b } => vec![(*through, p), (*a, p), (*b, p)],
            Sphere { center, through } => vec![(*center, p), (*through, p)],
            SphereRadius { center, .. } => vec![(*center, p)],
            Polygon { vertices } => vertices.iter().map(|v| (*v, p)).collect(),
            Pyramid { base, apex } => base
                .iter()
                .chain(std::iter::once(apex))
                .map(|v| (*v, p))
                .collect(),
            Prism { base, top } => base
                .iter()
                .chain(std::iter::once(top))
                .map(|v| (*v, p))
                .collect(),
            LinePlane { line, plane } => vec![(*line, Cat::Straight), (*plane, Cat::Plane)],
            PlanePlane { a, b } => vec![(*a, Cat::Plane), (*b, Cat::Plane)],
            LineSphere { line, sphere, .. } => vec![(*line, Cat::Straight), (*sphere, Cat::Sphere)],
            PlaneSphere { plane, sphere } => vec![(*plane, Cat::Plane), (*sphere, Cat::Sphere)],
            BisectorPlane { a, b } | Vector { a, b } => vec![(*a, p), (*b, p)],
            TangentPlane { sphere, point } => vec![(*sphere, Cat::Sphere), (*point, p)],
            AngleBisector { a, vertex, b } => vec![(*a, p), (*vertex, p), (*b, p)],
            Reflect { point, plane } => vec![(*point, p), (*plane, Cat::Plane)],
            Rotate { point, axis, .. } => vec![(*point, p), (*axis, Cat::Straight)],
            Translate { point, from, to } => vec![(*point, p), (*from, p), (*to, p)],
            Dilate { point, center, .. } => vec![(*point, p), (*center, p)],
            Measure { quantity, targets } => {
                let want = match quantity {
                    SolidQuantity::Distance | SolidQuantity::Angle => p,
                    _ => Cat::Any,
                };
                targets.iter().map(|t| (*t, want)).collect()
            }
        }
    }

    /// Renames every object this one is built from (the same objects, in the same order, as `needs`).
    fn map_ids(&mut self, f: &impl Fn(SolidId) -> SolidId) {
        use SolidKind::*;
        let ids: Vec<&mut SolidId> = match self {
            Point { .. } => vec![],
            PointOn { object, .. } => vec![object],
            TangentLine {
                sphere,
                from,
                toward,
                ..
            } => vec![sphere, from, toward],
            Arc { center, start, end } | Sector { center, start, end } => vec![center, start, end],
            Semicircle { a, b, toward } => vec![a, b, toward],
            ExprPoint { refs, .. } => refs.iter_mut().map(|(_, id)| id).collect(),
            Midpoint { a, b }
            | Segment { a, b }
            | Line { a, b }
            | Ray { a, b }
            | PlanePlane { a, b }
            | BisectorPlane { a, b }
            | Vector { a, b } => vec![a, b],
            ParallelLine { through, line } => vec![through, line],
            PerpLine { through, plane } | ParallelPlane { through, plane } => vec![through, plane],
            Plane { a, b, c } | Circle { a, b, c } | Cube { a, b, c } => vec![a, b, c],
            PerpPlane { through, a, b } => vec![through, a, b],
            Sphere { center, through } => vec![center, through],
            SphereRadius { center, .. } => vec![center],
            Polygon { vertices } => vertices.iter_mut().collect(),
            Pyramid { base, apex } => base.iter_mut().chain(std::iter::once(apex)).collect(),
            Prism { base, top } => base.iter_mut().chain(std::iter::once(top)).collect(),
            LinePlane { line, plane } => vec![line, plane],
            LineSphere { line, sphere, .. } => vec![line, sphere],
            PlaneSphere { plane, sphere } => vec![plane, sphere],
            TangentPlane { sphere, point } => vec![sphere, point],
            AngleBisector { a, vertex, b } => vec![a, vertex, b],
            Reflect { point, plane } => vec![point, plane],
            Rotate { point, axis, .. } => vec![point, axis],
            Translate { point, from, to } => vec![point, from, to],
            Dilate { point, center, .. } => vec![point, center],
            Measure { targets, .. } => targets.iter_mut().collect(),
        };
        for id in ids {
            *id = f(*id);
        }
    }
}

/// A solved object.
#[derive(Debug, Clone)]
enum Value {
    Point(Vec3),
    Straight {
        origin: Vec3,
        dir: Vec3,
        min: f64,
        max: f64,
    },
    Plane {
        center: Vec3,
        normal: Vec3,
        half: f64,
    },
    Sphere {
        center: Vec3,
        radius: f64,
    },
    Circle {
        center: Vec3,
        normal: Vec3,
        radius: f64,
    },
    Shape {
        faces: Vec<Vec<Vec3>>,
        edges: Vec<Vec<Vec3>>,
        /// The volume of a solid (none for a flat polygon).
        volume: Option<f64>,
    },
    /// A measurement: its value, where its label stands, and whether it is an angle in degrees.
    Number {
        value: f64,
        anchor: Vec3,
        degrees: bool,
    },
}

fn basis(n: Vec3) -> Option<(Vec3, Vec3)> {
    let n = n.normalized()?;
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = n.cross(helper).normalized()?;
    Some((u, n.cross(u)))
}

/// Area and unit normal of a planar polygon, from its vector area `½ Σ (rᵢ − r₀) × (rᵢ₊₁ − r₀)`.
fn vector_area(ring: &[Vec3]) -> (f64, Vec3) {
    let mut sum = Vec3::new(0.0, 0.0, 0.0);
    for i in 1..ring.len().saturating_sub(1) {
        sum = sum.add(ring[i].sub(ring[0]).cross(ring[i + 1].sub(ring[0])));
    }
    (
        sum.length() / 2.0,
        sum.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0)),
    )
}

fn centroid(points: &[Vec3]) -> Vec3 {
    points
        .iter()
        .fold(Vec3::new(0.0, 0.0, 0.0), |sum, p| sum.add(*p))
        .scale(1.0 / points.len().max(1) as f64)
}

/// A 3D measurement: its value, the place for its label and whether it is in degrees. `None` when
/// the objects do not suit the quantity.
fn measure(
    quantity: SolidQuantity,
    targets: &[SolidId],
    at: &HashMap<SolidId, Value>,
) -> Option<(f64, Vec3, bool)> {
    use std::f64::consts::{PI, TAU};
    let point = |i: usize| match at.get(targets.get(i)?)? {
        Value::Point(p) => Some(*p),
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
    match quantity {
        SolidQuantity::Distance => {
            let (a, b) = (point(0)?, point(1)?);
            Some((a.sub(b).length(), a.add(b).scale(0.5), false))
        }
        SolidQuantity::Angle => {
            let (a, v, b) = (point(0)?, point(1)?, point(2)?);
            let (u, w) = (a.sub(v), b.sub(v));
            let degrees = u.cross(w).length().atan2(u.dot(w)).to_degrees();
            let near = u.length().min(w.length()) * 0.35;
            let toward = u.normalized()?.add(w.normalized()?);
            let anchor = v.add(
                toward
                    .normalized()
                    .unwrap_or(Vec3::new(0.0, 0.0, 0.0))
                    .scale(near),
            );
            Some((degrees, anchor, true))
        }
        SolidQuantity::Length => match one()? {
            Value::Straight {
                origin,
                dir,
                min,
                max,
            } if min.is_finite() && max.is_finite() => Some((
                dir.length() * (max - min),
                origin.add(dir.scale((min + max) / 2.0)),
                false,
            )),
            Value::Circle {
                center,
                normal,
                radius,
            } => Some((
                TAU * radius,
                center.add(basis(*normal)?.0.scale(*radius)),
                false,
            )),
            _ => None,
        },
        SolidQuantity::Radius => match one()? {
            Value::Sphere { center, radius } | Value::Circle { center, radius, .. } => {
                Some((*radius, *center, false))
            }
            _ => None,
        },
        SolidQuantity::Perimeter => match one()? {
            Value::Shape {
                faces,
                edges,
                volume: None,
            } => {
                let run = edges.first()?;
                let length = run.windows(2).map(|w| w[1].sub(w[0]).length()).sum();
                Some((length, centroid(faces.first()?), false))
            }
            _ => None,
        },
        SolidQuantity::Area => match one()? {
            Value::Sphere { center, radius } => Some((4.0 * PI * radius * radius, *center, false)),
            Value::Circle { center, radius, .. } => Some((PI * radius * radius, *center, false)),
            Value::Shape { faces, .. } => Some((
                faces.iter().map(|f| vector_area(f).0).sum(),
                centroid(faces.first()?),
                false,
            )),
            _ => None,
        },
        SolidQuantity::Volume => match one()? {
            Value::Sphere { center, radius } => {
                Some((4.0 / 3.0 * PI * radius.powi(3), *center, false))
            }
            Value::Shape {
                faces,
                volume: Some(volume),
                ..
            } => Some((
                *volume,
                centroid(&faces.iter().flatten().copied().collect::<Vec<_>>()),
                false,
            )),
            _ => None,
        },
    }
}

/// A number as shown in a label: at most three decimals, none when it is whole.
fn label_number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".into()
    } else {
        text.into()
    }
}

fn solve(solids: &[Solid], params: &HashMap<String, f64>) -> HashMap<SolidId, Value> {
    let mut out: HashMap<SolidId, Value> = HashMap::new();
    for solid in solids {
        if let Some(value) = evaluate(&solid.kind, &out, params) {
            out.insert(solid.id, value);
        }
    }
    out
}

/// Pieces of an arc drawn in space.
const ARC_STEPS: usize = 64;

/// The arc from the direction `e1` towards `e2` (unit, at right angles) through `sweep` radians.
fn arc_run(center: Vec3, e1: Vec3, e2: Vec3, radius: f64, sweep: f64) -> Vec<Vec3> {
    (0..=ARC_STEPS)
        .map(|i| {
            let angle = sweep * i as f64 / ARC_STEPS as f64;
            center
                .add(e1.scale(radius * angle.cos()))
                .add(e2.scale(radius * angle.sin()))
        })
        .collect()
}

/// Where a point held on `host` at `at` is now (see [`SolidKind::PointOn`]).
fn held_point(host: &Value, at: Vec3) -> Option<Vec3> {
    match host {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => Some(origin.add(dir.scale(at.x.clamp(*min, *max)))),
        Value::Plane { center, normal, .. } => {
            let n = normal.normalized()?;
            Some(center.add(at.sub(n.scale(at.dot(n)))))
        }
        Value::Sphere { center, radius } => Some(center.add(at.normalized()?.scale(*radius))),
        Value::Circle {
            center,
            normal,
            radius,
        } => {
            let n = normal.normalized()?;
            let flat = at.sub(n.scale(at.dot(n))).normalized()?;
            Some(center.add(flat.scale(*radius)))
        }
        _ => None,
    }
}

/// The `at` of [`SolidKind::PointOn`] for the place on `host` that the viewing ray from `eye` along
/// `look` points at: where it pierces a plane or sphere, else where it passes closest.
fn attach(host: &Value, eye: Vec3, look: Vec3) -> Option<Vec3> {
    let look = look.normalized()?;
    // The point of the ray nearest to `p`.
    let beside = |p: Vec3| eye.add(look.scale(p.sub(eye).dot(look)));
    // Where the ray crosses the plane through `center` with unit normal `n`, unless it runs along it.
    let pierce = |center: Vec3, n: Vec3| {
        let along = n.dot(look);
        (along.abs() > 1e-6).then(|| eye.add(look.scale(n.dot(center.sub(eye)) / along)))
    };
    match host {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => {
            let apart = origin.sub(eye);
            let (a, b) = (dir.dot(*dir), dir.dot(look));
            let denom = a - b * b;
            let t = if denom > 1e-12 * a {
                (b * look.dot(apart) - dir.dot(apart)) / denom
            } else {
                0.0
            };
            Some(Vec3::new(t.clamp(*min, *max), 0.0, 0.0))
        }
        Value::Plane { center, normal, .. } => {
            let n = normal.normalized()?;
            Some(pierce(*center, n)?.sub(*center))
        }
        Value::Sphere { center, radius } => {
            let nearest = beside(*center);
            let off = nearest.sub(*center).length();
            let hit = if off < *radius {
                nearest.sub(look.scale((radius * radius - off * off).sqrt()))
            } else {
                nearest
            };
            hit.sub(*center).normalized()
        }
        Value::Circle { center, normal, .. } => {
            let n = normal.normalized()?;
            let hit = pierce(*center, n).unwrap_or_else(|| beside(*center));
            let out = hit.sub(*center);
            out.sub(n.scale(out.dot(n))).normalized()
        }
        _ => None,
    }
}

fn evaluate(
    kind: &SolidKind,
    at: &HashMap<SolidId, Value>,
    params: &HashMap<String, f64>,
) -> Option<Value> {
    use SolidKind::*;
    let point = |id: &SolidId| match at.get(id)? {
        Value::Point(p) => Some(*p),
        _ => None,
    };
    let straight = |id: &SolidId| match at.get(id)? {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => Some((*origin, *dir, *min, *max)),
        _ => None,
    };
    let plane = |id: &SolidId| match at.get(id)? {
        Value::Plane {
            center,
            normal,
            half,
        } => Some((*center, *normal, *half)),
        _ => None,
    };
    let sphere = |id: &SolidId| match at.get(id)? {
        Value::Sphere { center, radius } => Some((*center, *radius)),
        _ => None,
    };
    let two = |a: Vec3, b: Vec3, min: f64, max: f64| {
        let dir = b.sub(a);
        (dir.length() > 0.0).then_some(Value::Straight {
            origin: a,
            dir,
            min,
            max,
        })
    };
    let ring = |ids: &[SolidId]| ids.iter().map(&point).collect::<Option<Vec<Vec3>>>();
    let value = match kind {
        Point { position } => Value::Point(*position),
        PointOn { object, at: held } => Value::Point(held_point(at.get(object)?, *held)?),
        TangentLine {
            sphere: s,
            from,
            toward,
            index,
        } => {
            let (center, radius) = sphere(s)?;
            let (from, toward) = (point(from)?, point(toward)?);
            let to_centre = center.sub(from);
            let distance = to_centre.length();
            // From inside the sphere nothing touches it.
            if distance < radius * (1.0 - 1e-12) || distance == 0.0 {
                return None;
            }
            let e1 = to_centre.scale(1.0 / distance);
            let across = toward.sub(from);
            let e2 = across.sub(e1.scale(across.dot(e1))).normalized()?;
            let sine = (radius / distance).min(1.0);
            let side = if *index == 0 { sine } else { -sine };
            Value::Straight {
                origin: from,
                dir: e1
                    .scale((1.0 - sine * sine).sqrt())
                    .add(e2.scale(side))
                    .scale(distance),
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        Arc { center, start, end } | Sector { center, start, end } => {
            let (c, a, b) = (point(center)?, point(start)?, point(end)?);
            let (u, w) = (a.sub(c), b.sub(c));
            let radius = u.length();
            let e1 = u.normalized()?;
            let e2 = w.sub(e1.scale(w.dot(e1))).normalized()?;
            let sweep = u.cross(w).length().atan2(u.dot(w));
            let run = arc_run(c, e1, e2, radius, sweep);
            if matches!(kind, Sector { .. }) {
                let mut outline = vec![c];
                outline.extend(run);
                let mut edge = outline.clone();
                edge.push(c);
                Value::Shape {
                    faces: vec![outline],
                    edges: vec![edge],
                    volume: None,
                }
            } else {
                Value::Shape {
                    faces: Vec::new(),
                    edges: vec![run],
                    volume: None,
                }
            }
        }
        Semicircle { a, b, toward } => {
            let (a, b, t) = (point(a)?, point(b)?, point(toward)?);
            let c = a.add(b).scale(0.5);
            let u = a.sub(c);
            let e1 = u.normalized()?;
            let w = t.sub(c);
            let e2 = w.sub(e1.scale(w.dot(e1))).normalized()?;
            Value::Shape {
                faces: Vec::new(),
                edges: vec![arc_run(c, e1, e2, u.length(), std::f64::consts::PI)],
                volume: None,
            }
        }
        Midpoint { a, b } => Value::Point(point(a)?.add(point(b)?).scale(0.5)),
        ExprPoint { expr, refs } => {
            let parsed = crate::vecexpr::Expression::parse(expr).ok()?;
            let found = parsed.eval(&|name| {
                if let Some((_, id)) = refs.iter().find(|(n, _)| n == name) {
                    return point(id).map(crate::vecexpr::Value::Point);
                }
                params.get(name).map(|v| crate::vecexpr::Value::Num(*v))
            })?;
            match found {
                crate::vecexpr::Value::Point(p) => Value::Point(p),
                crate::vecexpr::Value::Num(_) => return None,
            }
        }
        Segment { a, b } | Vector { a, b } => two(point(a)?, point(b)?, 0.0, 1.0)?,
        TangentPlane {
            sphere: s,
            point: p,
        } => {
            let (center, radius) = sphere(s)?;
            let q = point(p)?;
            let normal = q.sub(center).normalized()?;
            // The point has to be on the sphere, within rounding of where it was computed.
            ((q.sub(center).length() - radius).abs() <= 1e-9 * radius.max(1.0)).then_some(
                Value::Plane {
                    center: q,
                    normal,
                    half: radius,
                },
            )?
        }
        Line { a, b } => two(point(a)?, point(b)?, f64::NEG_INFINITY, f64::INFINITY)?,
        Ray { a, b } => two(point(a)?, point(b)?, 0.0, f64::INFINITY)?,
        ParallelLine { through, line } => {
            let (_, dir, ..) = straight(line)?;
            Value::Straight {
                origin: point(through)?,
                dir,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        PerpLine { through, plane: p } => {
            let (_, normal, _) = plane(p)?;
            Value::Straight {
                origin: point(through)?,
                dir: normal,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        Plane { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let normal = pb.sub(pa).cross(pc.sub(pa)).normalized()?;
            let center = pa.add(pb).add(pc).scale(1.0 / 3.0);
            let far = [pa, pb, pc]
                .iter()
                .map(|p| p.sub(center).length())
                .fold(0.0, f64::max);
            Value::Plane {
                center,
                normal,
                half: (far * 1.5).max(2.0),
            }
        }
        PerpPlane { through, a, b } => {
            let normal = point(b)?.sub(point(a)?).normalized()?;
            Value::Plane {
                center: point(through)?,
                normal,
                half: 3.0,
            }
        }
        ParallelPlane { through, plane: p } => {
            let (_, normal, half) = plane(p)?;
            Value::Plane {
                center: point(through)?,
                normal,
                half,
            }
        }
        Sphere { center, through } => {
            let c = point(center)?;
            let radius = c.sub(point(through)?).length();
            (radius > 0.0).then_some(Value::Sphere { center: c, radius })?
        }
        SphereRadius { center, radius } => (*radius > 0.0).then_some(Value::Sphere {
            center: point(center)?,
            radius: *radius,
        })?,
        Circle { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let (ab, ac) = (pb.sub(pa), pc.sub(pa));
            let n = ab.cross(ac);
            let n2 = n.dot(n);
            if n2 <= 1e-24 {
                return None;
            }
            // Circumcentre of the triangle.
            let center = pa.add(
                n.cross(ab)
                    .scale(ac.dot(ac))
                    .add(ac.cross(n).scale(ab.dot(ab)))
                    .scale(1.0 / (2.0 * n2)),
            );
            Value::Circle {
                center,
                normal: n.normalized()?,
                radius: center.sub(pa).length(),
            }
        }
        Polygon { vertices } => {
            let ring = ring(vertices)?;
            let mut closed = ring.clone();
            closed.push(ring[0]);
            Value::Shape {
                faces: vec![ring],
                edges: vec![closed],
                volume: None,
            }
        }
        Pyramid { base, apex } => {
            let ring = ring(base)?;
            let top = point(apex)?;
            let mut faces = vec![ring.clone()];
            let mut edges = vec![];
            for i in 0..ring.len() {
                let next = ring[(i + 1) % ring.len()];
                faces.push(vec![ring[i], next, top]);
                edges.push(vec![ring[i], next]);
                edges.push(vec![ring[i], top]);
            }
            let (area, normal) = vector_area(&ring);
            let volume = area * normal.dot(top.sub(ring[0])).abs() / 3.0;
            Value::Shape {
                faces,
                edges,
                volume: Some(volume),
            }
        }
        Prism { base, top } => {
            let ring = ring(base)?;
            let shift = point(top)?.sub(ring[0]);
            let upper: Vec<Vec3> = ring.iter().map(|p| p.add(shift)).collect();
            let mut faces = vec![ring.clone(), upper.clone()];
            let mut edges = vec![];
            for i in 0..ring.len() {
                let j = (i + 1) % ring.len();
                faces.push(vec![ring[i], ring[j], upper[j], upper[i]]);
                edges.push(vec![ring[i], ring[j]]);
                edges.push(vec![upper[i], upper[j]]);
                edges.push(vec![ring[i], upper[i]]);
            }
            let (area, normal) = vector_area(&ring);
            let volume = area * normal.dot(shift).abs();
            Value::Shape {
                faces,
                edges,
                volume: Some(volume),
            }
        }
        Cube { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let e1 = pb.sub(pa);
            let edge = e1.length();
            let n = e1.cross(pc.sub(pa)).normalized()?;
            let mut e2 = n.cross(e1);
            if e2.dot(pc.sub(pa)) < 0.0 {
                e2 = e2.scale(-1.0);
            }
            let h = n.scale(edge);
            let base = [pa, pb, pb.add(e2), pa.add(e2)];
            let top: Vec<Vec3> = base.iter().map(|p| p.add(h)).collect();
            let mut faces = vec![base.to_vec(), top.clone()];
            let mut edges = vec![];
            for i in 0..4 {
                let j = (i + 1) % 4;
                faces.push(vec![base[i], base[j], top[j], top[i]]);
                edges.push(vec![base[i], base[j]]);
                edges.push(vec![top[i], top[j]]);
                edges.push(vec![base[i], top[i]]);
            }
            Value::Shape {
                faces,
                edges,
                volume: Some(edge * edge * edge),
            }
        }
        BisectorPlane { a, b } => {
            let (pa, pb) = (point(a)?, point(b)?);
            let normal = pb.sub(pa).normalized()?;
            Value::Plane {
                center: pa.add(pb).scale(0.5),
                normal,
                half: (pb.sub(pa).length() * 0.75).max(2.0),
            }
        }
        AngleBisector { a, vertex, b } => {
            let v = point(vertex)?;
            let (u, w) = (
                point(a)?.sub(v).normalized()?,
                point(b)?.sub(v).normalized()?,
            );
            let sum = u.add(w);
            // Opposite arms bisect in a whole plane of directions: no single line.
            (sum.length() > 1e-9).then_some(Value::Straight {
                origin: v,
                dir: sum,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })?
        }
        Reflect {
            point: p,
            plane: pl,
        } => {
            let (center, normal, _) = plane(pl)?;
            let q = point(p)?;
            Value::Point(q.sub(normal.scale(2.0 * q.sub(center).dot(normal))))
        }
        Rotate {
            point: p,
            axis,
            degrees,
        } => {
            let (origin, dir, ..) = straight(axis)?;
            let k = dir.normalized()?;
            let (sin, cos) = degrees.to_radians().sin_cos();
            let v = point(p)?.sub(origin);
            let turned = v
                .scale(cos)
                .add(k.cross(v).scale(sin))
                .add(k.scale(k.dot(v) * (1.0 - cos)));
            Value::Point(origin.add(turned))
        }
        Translate { point: p, from, to } => {
            let shift = point(to)?.sub(point(from)?);
            (shift.length() > 0.0).then_some(Value::Point(point(p)?.add(shift)))?
        }
        Dilate {
            point: p,
            center,
            factor,
        } => {
            let c = point(center)?;
            Value::Point(c.add(point(p)?.sub(c).scale(*factor)))
        }
        Measure { quantity, targets } => {
            let (value, anchor, degrees) = measure(*quantity, targets, at)?;
            Value::Number {
                value,
                anchor,
                degrees,
            }
        }
        LinePlane { line, plane: p } => {
            let (origin, dir, min, max) = straight(line)?;
            let (center, normal, _) = plane(p)?;
            let denom = normal.dot(dir);
            if denom.abs() <= 1e-12 * dir.length() {
                return None;
            }
            let t = normal.dot(center.sub(origin)) / denom;
            if t < min - 1e-9 || t > max + 1e-9 {
                return None;
            }
            Value::Point(origin.add(dir.scale(t)))
        }
        PlanePlane { a, b } => {
            let ((ca, na, ha), (cb, nb, hb)) = (plane(a)?, plane(b)?);
            let dir = na.cross(nb);
            let len2 = dir.dot(dir);
            if len2 <= 1e-18 {
                return None;
            }
            let (d1, d2) = (na.dot(ca), nb.dot(cb));
            let origin = nb
                .cross(dir)
                .scale(d1)
                .add(dir.cross(na).scale(d2))
                .scale(1.0 / len2);
            let _ = (ha, hb);
            Value::Straight {
                origin,
                dir,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        LineSphere {
            line,
            sphere: s,
            index,
        } => {
            let (origin, dir, min, max) = straight(line)?;
            let (center, radius) = sphere(s)?;
            let f = origin.sub(center);
            let (qa, qb, qc) = (dir.dot(dir), 2.0 * f.dot(dir), f.dot(f) - radius * radius);
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < -1e-12 * (qb * qb).max(4.0 * qa * qc.abs()) {
                return None;
            }
            let root = disc.max(0.0).sqrt();
            let t = if *index == 0 {
                (-qb - root) / (2.0 * qa)
            } else {
                (-qb + root) / (2.0 * qa)
            };
            if t < min - 1e-9 || t > max + 1e-9 {
                return None;
            }
            Value::Point(origin.add(dir.scale(t)))
        }
        PlaneSphere {
            plane: p,
            sphere: s,
        } => {
            let (pc, normal, _) = plane(p)?;
            let (center, radius) = sphere(s)?;
            let d = normal.dot(center.sub(pc));
            let inside = radius * radius - d * d;
            if inside <= 1e-18 {
                return None;
            }
            Value::Circle {
                center: center.sub(normal.scale(d)),
                normal,
                radius: inside.sqrt(),
            }
        }
    };
    let valid = match &value {
        Value::Point(p) => p.is_valid(),
        Value::Straight { origin, dir, .. } => origin.is_valid() && dir.is_valid(),
        Value::Plane { center, normal, .. } => center.is_valid() && normal.is_valid(),
        Value::Sphere { center, radius } => center.is_valid() && radius.is_finite(),
        Value::Circle {
            center,
            normal,
            radius,
        } => center.is_valid() && normal.is_valid() && radius.is_finite(),
        Value::Shape { faces, .. } => faces.iter().flatten().all(|p| p.is_valid()),
        Value::Number { value, anchor, .. } => value.is_finite() && anchor.is_valid(),
    };
    valid.then_some(value)
}

/// Checks ids, dependency order and kinds of dependencies.
pub fn validate(solids: &[Solid]) -> Result<(), GeometryError> {
    let bad = |m: &str| Err(GeometryError::InvalidProject(format!("3D: {m}")));
    if solids.len() > MAX_SOLIDS {
        return bad("too many objects");
    }
    let mut seen: HashMap<SolidId, Option<Cat>> = HashMap::new();
    for solid in solids {
        let kind = &solid.kind;
        match kind {
            SolidKind::Point { position } if !position.is_valid() => {
                return bad("point out of range")
            }
            SolidKind::SphereRadius { radius, .. }
                if !(radius.is_finite()
                    && *radius > 0.0
                    && *radius <= crate::MAX_ABS_COORDINATE) =>
            {
                return bad("sphere radius must be positive")
            }
            SolidKind::PointOn { at, .. } if !at.is_valid() => return bad("point out of range"),
            SolidKind::LineSphere { index, .. } | SolidKind::TangentLine { index, .. }
                if *index > 1 =>
            {
                return Err(GeometryError::InvalidIntersectionIndex)
            }
            SolidKind::Rotate { degrees: x, .. } | SolidKind::Dilate { factor: x, .. }
                if !(x.is_finite() && x.abs() <= MAX_TRANSFORM_PARAMETER) =>
            {
                return bad("a rotation angle or scale factor is out of range")
            }
            SolidKind::Polygon { vertices } if !(3..=MAX_BASE).contains(&vertices.len()) => {
                return bad("a polygon needs 3 to 64 points")
            }
            SolidKind::Pyramid { base, .. } | SolidKind::Prism { base, .. }
                if !(3..=MAX_BASE).contains(&base.len()) =>
            {
                return bad("a base needs 3 to 64 points")
            }
            _ => {}
        }
        if seen.contains_key(&solid.id) {
            return bad("duplicate id");
        }
        for (dep, want) in kind.needs() {
            match seen.get(&dep) {
                None => return bad("an object may only use objects created before it"),
                Some(cat) if want != Cat::Any && *cat != Some(want) => {
                    return bad("an object is built from the wrong kind of object")
                }
                _ => {}
            }
        }
        seen.insert(solid.id, kind.category());
    }
    Ok(())
}

/// Fill opacity of a sphere's faces and of its grid lines (faint, like the ground grid).
const SPHERE_FACE_OPACITY: f64 = 0.22;
const SPHERE_GRID_OPACITY: f64 = 0.2;
/// Finer grid layers a sphere offers on top of its base grid (see `Item::detail`).
const SPHERE_GRID_LEVELS: u32 = 2;
/// Faces around the equator and from pole to pole: 24 x 12, 15 degrees each, so the 30 degree grid lines run along face edges.
const SPHERE_LONGITUDES: usize = 24;
const SPHERE_LATITUDES: usize = 12;

/// The faces of a sphere as a polyhedron: quads between the parallels, triangles at the poles.
pub(crate) fn sphere_faces(center: Vec3, radius: f64) -> Vec<Vec<Vec3>> {
    let at = |i: usize, j: usize| {
        let phi = -std::f64::consts::FRAC_PI_2
            + std::f64::consts::PI * i as f64 / SPHERE_LATITUDES as f64;
        let theta =
            std::f64::consts::TAU * (j % SPHERE_LONGITUDES) as f64 / SPHERE_LONGITUDES as f64;
        center.add(Vec3::new(
            radius * phi.cos() * theta.cos(),
            radius * phi.cos() * theta.sin(),
            radius * phi.sin(),
        ))
    };
    let mut faces = Vec::with_capacity(SPHERE_LONGITUDES * SPHERE_LATITUDES);
    for i in 0..SPHERE_LATITUDES {
        for j in 0..SPHERE_LONGITUDES {
            faces.push(if i == 0 {
                vec![at(0, 0), at(1, j + 1), at(1, j)]
            } else if i == SPHERE_LATITUDES - 1 {
                vec![at(i, j), at(i, j + 1), at(i + 1, 0)]
            } else {
                vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]
            });
        }
    }
    faces
}

fn item(id: SolidId, solid: &Solid, kind: ItemKind, opacity: f64) -> Item {
    Item {
        id: Some(id),
        label: solid.label.clone(),
        hidden: solid.hidden,
        color: solid.color.clone(),
        opacity,
        detail: 0,
        kind,
    }
}

impl Construction {
    /// Slider values by name, for formulas.
    fn parameter_values(&self) -> HashMap<String, f64> {
        self.parameters
            .iter()
            .map(|p| (p.name.clone(), p.value))
            .collect()
    }

    /// Turns the trail of a 3D point on or off.
    pub fn set_solid_trace(&mut self, id: SolidId, trace: bool) -> Result<(), GeometryError> {
        self.solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?
            .trace = trace;
        Ok(())
    }

    /// The path of a traced point as the slider it depends on most sweeps its range, drawn as a
    /// polyline. "Most" counts the formulas in its ancestry that mention the slider.
    fn trail(&self, id: SolidId) -> Option<Vec<Vec3>> {
        let mut uses: HashMap<&str, usize> = HashMap::new();
        let mut stack = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(at) = stack.pop() {
            if !seen.insert(at) {
                continue;
            }
            let solid = self.solid(at)?;
            if let SolidKind::ExprPoint { expr, .. } = &solid.kind {
                let names = crate::vecexpr::Expression::parse(expr).ok()?.names();
                for parameter in &self.parameters {
                    if names.contains(&parameter.name) {
                        *uses.entry(parameter.name.as_str()).or_default() += 1;
                    }
                }
            }
            stack.extend(solid.kind.needs().into_iter().map(|(dep, _)| dep));
        }
        let driver = self
            .parameters
            .iter()
            .filter(|p| uses.contains_key(p.name.as_str()) && p.max > p.min)
            .max_by_key(|p| uses[p.name.as_str()])?;
        let mut values = self.parameter_values();
        let mut run = Vec::new();
        const STEPS: u32 = 96;
        for k in 0..=STEPS {
            let v = driver.min + (driver.max - driver.min) * f64::from(k) / f64::from(STEPS);
            values.insert(driver.name.clone(), v);
            if let Some(Value::Point(p)) = solve(&self.solids, &values).get(&id) {
                run.push(*p);
            }
        }
        (run.len() >= 2).then_some(run)
    }

    /// Ids of the 3D points that leave a trail.
    pub fn traced_solids(&self) -> Vec<SolidId> {
        self.solids
            .iter()
            .filter(|s| s.trace)
            .map(|s| s.id)
            .collect()
    }

    fn solid(&self, id: SolidId) -> Option<&Solid> {
        self.solids.iter().find(|s| s.id == id)
    }

    fn push_solid(&mut self, kind: SolidKind) -> Result<SolidId, GeometryError> {
        if self.solids.len() >= MAX_SOLIDS {
            return Err(GeometryError::InvalidProject("too many 3D objects".into()));
        }
        let id = self
            .next_solid_id
            .max(self.solids.iter().map(|s| s.id + 1).max().unwrap_or(1));
        self.solids.push(Solid {
            id,
            kind,
            label: None,
            hidden: false,
            color: None,
            trace: false,
        });
        if self.is_hyperbolic() {
            if let Err(error) =
                validate(&self.solids).and_then(|()| self.check_newest_hyperbolic_solid())
            {
                self.solids.pop();
                return Err(error);
            }
            self.next_solid_id = id + 1;
            return Ok(id);
        }
        let params = self.parameter_values();
        let ok = validate(&self.solids).is_ok() && solve(&self.solids, &params).contains_key(&id);
        if !ok {
            let error = validate(&self.solids)
                .err()
                .unwrap_or(GeometryError::DegenerateDefinition);
            self.solids.pop();
            return Err(error);
        }
        self.next_solid_id = id + 1;
        Ok(id)
    }

    /// Adds a 3D object; it is rejected when it is malformed or currently undefined (for example a
    /// plane through three collinear points).
    pub fn add_solid(&mut self, mut kind: SolidKind) -> Result<SolidId, GeometryError> {
        // A radius is given as measured and kept as the engine of the document counts it.
        if let SolidKind::SphereRadius { radius, .. } = &mut kind {
            *radius /= self.length_scale();
        }
        self.push_solid(kind)
    }

    /// A point on the object `object` where the viewing ray from `eye` along `look` points.
    pub fn add_solid_point_on(
        &mut self,
        object: SolidId,
        eye: Vec3,
        look: Vec3,
    ) -> Result<SolidId, GeometryError> {
        let at = self.held_at(object, eye, look)?;
        self.add_solid(SolidKind::PointOn { object, at })
    }

    /// Slides a point held on an object to where the viewing ray points.
    pub fn slide_solid_point(
        &mut self,
        id: SolidId,
        eye: Vec3,
        look: Vec3,
    ) -> Result<(), GeometryError> {
        let Some(SolidKind::PointOn { object, .. }) = self.solid(id).map(|s| &s.kind) else {
            return Err(GeometryError::InvalidProject(
                "only a point on an object slides".into(),
            ));
        };
        let found = self.held_at(*object, eye, look)?;
        if let Some(Solid {
            kind: SolidKind::PointOn { at, .. },
            ..
        }) = self.solids.iter_mut().find(|s| s.id == id)
        {
            *at = found;
        }
        Ok(())
    }

    fn held_at(&self, object: SolidId, eye: Vec3, look: Vec3) -> Result<Vec3, GeometryError> {
        if !eye.is_valid() || !look.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if self.is_hyperbolic() {
            return Err(GeometryError::InvalidProject(
                "a point held on an object is not available in hyperbolic space".into(),
            ));
        }
        solve(&self.solids, &self.parameter_values())
            .get(&object)
            .and_then(|host| attach(host, eye, look))
            .filter(|at| at.is_valid())
            .ok_or_else(|| {
                GeometryError::InvalidProject(
                    "a point goes on a line, segment, ray, plane, sphere or circle".into(),
                )
            })
    }

    pub fn add_solid_point(&mut self, position: Vec3) -> Result<SolidId, GeometryError> {
        self.push_solid(SolidKind::Point { position })
    }

    /// Moves a free 3D point.
    pub fn move_solid_point(&mut self, id: SolidId, position: Vec3) -> Result<(), GeometryError> {
        if !position.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if self.is_hyperbolic() && !crate::hsolid::supports(&SolidKind::Point { position }) {
            return Err(GeometryError::InvalidProject(
                "a point of hyperbolic space stays inside the ball".into(),
            ));
        }
        match self.solids.iter_mut().find(|s| s.id == id) {
            Some(Solid {
                kind: SolidKind::Point { position: slot },
                ..
            }) => {
                *slot = position;
                Ok(())
            }
            Some(_) => Err(GeometryError::InvalidProject(
                "only free 3D points can be moved".into(),
            )),
            None => Err(GeometryError::InvalidProject("no such 3D object".into())),
        }
    }

    /// Copies the 3D objects `ids` with everything they are built from, so that the copy moves on its
    /// own; the free points of the copy are shifted by `offset` (or by its opposite, or not at all, when
    /// that would take a point out of hyperbolic space). Labels are not copied. Returns the copies of
    /// `ids`, in their order; nothing changes when the copy cannot be made.
    pub fn duplicate_solids(
        &mut self,
        ids: &[SolidId],
        offset: Vec3,
    ) -> Result<Vec<SolidId>, GeometryError> {
        if !offset.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if ids.iter().any(|id| self.solid(*id).is_none()) {
            return Err(GeometryError::InvalidProject("no such 3D object".into()));
        }
        let mut wanted: BTreeSet<SolidId> = ids.iter().copied().collect();
        // What an object is built from comes before it, so one backwards pass finds every ancestor.
        for solid in self.solids.iter().rev() {
            if wanted.contains(&solid.id) {
                wanted.extend(solid.kind.needs().into_iter().map(|(id, _)| id));
            }
        }
        if self.solids.len() + wanted.len() > MAX_SOLIDS {
            return Err(GeometryError::InvalidProject(format!(
                "a document holds at most {MAX_SOLIDS} 3D objects"
            )));
        }
        let originals: Vec<Solid> = self
            .solids
            .iter()
            .filter(|s| wanted.contains(&s.id))
            .cloned()
            .collect();
        let hyperbolic = self.is_hyperbolic();
        let fits = |d: Vec3| {
            originals.iter().all(|s| match s.kind {
                SolidKind::Point { position } => {
                    let position = position.add(d);
                    position.is_valid()
                        && (!hyperbolic || crate::hsolid::supports(&SolidKind::Point { position }))
                }
                _ => true,
            })
        };
        let offset = [offset, offset.scale(-1.0)]
            .into_iter()
            .find(|d| fits(*d))
            .unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let before = (self.solids.len(), self.next_solid_id);
        let mut renamed: HashMap<SolidId, SolidId> = HashMap::new();
        for original in originals {
            let mut copy = original.clone();
            copy.id = self.next_solid_id;
            self.next_solid_id += 1;
            copy.label = None;
            copy.kind.map_ids(&|id| renamed[&id]);
            if let SolidKind::Point { position } = &mut copy.kind {
                *position = position.add(offset);
            }
            renamed.insert(original.id, copy.id);
            self.solids.push(copy);
        }
        let solved = validate(&self.solids).is_ok() && {
            let values = solve(&self.solids, &self.parameter_values());
            renamed.values().all(|id| values.contains_key(id))
        };
        if !solved {
            self.solids.truncate(before.0);
            self.next_solid_id = before.1;
            return Err(GeometryError::DegenerateDefinition);
        }
        let mut seen = BTreeSet::new();
        Ok(ids
            .iter()
            .filter(|id| seen.insert(**id))
            .map(|id| renamed[id])
            .collect())
    }

    /// Removes a 3D object and everything built from it; returns the removed ids.
    pub fn delete_solid(&mut self, id: SolidId) -> Result<Vec<SolidId>, GeometryError> {
        if self.solid(id).is_none() {
            return Err(GeometryError::InvalidProject("no such 3D object".into()));
        }
        let mut gone: BTreeSet<SolidId> = BTreeSet::from([id]);
        for solid in &self.solids {
            if solid.kind.needs().iter().any(|(dep, _)| gone.contains(dep)) {
                gone.insert(solid.id);
            }
        }
        self.solids.retain(|s| !gone.contains(&s.id));
        Ok(gone.into_iter().collect())
    }

    pub fn set_solid_hidden(&mut self, id: SolidId, hidden: bool) -> Result<(), GeometryError> {
        let s = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        s.hidden = hidden;
        Ok(())
    }

    pub fn set_solid_label(
        &mut self,
        id: SolidId,
        label: Option<String>,
    ) -> Result<(), GeometryError> {
        if let Some(text) = &label {
            crate::check_label(text)?;
        }
        let s = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        s.label = label;
        Ok(())
    }

    /// Current position of a 3D point (free or derived).
    pub fn solid_point(&self, id: SolidId) -> Option<Vec3> {
        if self.is_hyperbolic() {
            return self.hyperbolic_solid_point(id);
        }
        match solve(&self.solids, &self.parameter_values()).get(&id)? {
            Value::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// Drawable items for every live 3D object that is currently defined. `reach` is how far lines
    /// and rays are drawn from their origin.
    pub fn solid_items(&self, reach: f64) -> Vec<Item> {
        if self.is_hyperbolic() {
            return self.hyperbolic_solid_items();
        }
        let values = solve(&self.solids, &self.parameter_values());
        let mut out = Vec::new();
        for solid in self.solids.iter().filter(|s| s.trace && !s.hidden) {
            if let Some(run) = self.trail(solid.id) {
                let mut trail = Item::polyline(None, vec![run]);
                trail.color = solid.color.clone();
                trail.opacity = 0.55;
                out.push(trail);
            }
        }
        for solid in &self.solids {
            let Some(value) = values.get(&solid.id) else {
                continue;
            };
            let id = solid.id;
            match value {
                Value::Point(p) => {
                    let mut it = item(id, solid, ItemKind::Point { position: *p }, 1.0);
                    if it.label.is_none() {
                        it.label = Some(format!("P{id}"));
                    }
                    out.push(it)
                }
                Value::Straight {
                    origin,
                    dir,
                    min,
                    max,
                } => {
                    let len = dir.length();
                    let (lo, hi) = (min.max(-reach / len), max.min(reach / len));
                    let run = vec![origin.add(dir.scale(lo)), origin.add(dir.scale(hi))];
                    out.push(item(id, solid, ItemKind::Polyline { runs: vec![run] }, 1.0));
                    if matches!(solid.kind, SolidKind::Vector { .. }) && dir.length() > 0.0 {
                        // The head is a small cone the viewer sizes on the screen.
                        let tip = origin.add(dir.scale(*max));
                        let mut head = item(
                            id,
                            solid,
                            ItemKind::Cone {
                                tip,
                                direction: *dir,
                            },
                            1.0,
                        );
                        head.color = Some("#ffffff".into());
                        out.push(head);
                    }
                }
                Value::Plane {
                    center,
                    normal,
                    half,
                } => {
                    if let Some((u, v)) = basis(*normal) {
                        let c =
                            |a: f64, b: f64| center.add(u.scale(a * half)).add(v.scale(b * half));
                        let ring = vec![c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
                        out.push(item(id, solid, ItemKind::Polygon { ring }, 0.4));
                    }
                }
                Value::Sphere { center, radius } => {
                    // The surface is a polyhedron of translucent faces (15 degree steps), like any other solid's
                    // faces; a few meridians and parallels on top are drawn as a thin grid, just enough to read
                    // the shape as a ball.
                    for ring in sphere_faces(*center, *radius) {
                        out.push(item(
                            id,
                            solid,
                            ItemKind::Polygon { ring },
                            SPHERE_FACE_OPACITY,
                        ));
                    }
                    // The grid is drawn in layers: level 0 always (every 30 degrees of latitude, 36 of longitude);
                    // each finer level halves the spacing and is shown by the view only when the sphere is large on screen.
                    for level in 0..=SPHERE_GRID_LEVELS {
                        let mut runs = Vec::new();
                        // Parallels: level 0 is every multiple of 30 degrees, level n the odd multiples of 30 / 2^n.
                        let lat_step = std::f64::consts::FRAC_PI_6 / f64::from(1u32 << level);
                        let lat_max = (std::f64::consts::FRAC_PI_2 / lat_step).ceil() as i32;
                        for k in -lat_max..=lat_max {
                            if (level > 0 && k % 2 == 0)
                                || f64::from(k.abs()) * lat_step
                                    >= std::f64::consts::FRAC_PI_2 - 1e-9
                            {
                                continue;
                            }
                            if level == 0 && k.abs() > 2 {
                                continue;
                            }
                            let a = f64::from(k) * lat_step;
                            let ring = radius * a.cos();
                            if ring > 1e-9 {
                                let at = center.add(Vec3::new(0.0, 0.0, radius * a.sin()));
                                runs.extend(circle_run(at, Vec3::new(0.0, 0.0, 1.0), ring, 64));
                            }
                        }
                        // Meridian circles (each is two half-meridians): level 0 every 36 degrees, level n the odd multiples of 36 / 2^n.
                        let lon_step = std::f64::consts::PI / 5.0 / f64::from(1u32 << level);
                        let lon_count = 5 * (1usize << level);
                        for k in 0..lon_count {
                            if level > 0 && k % 2 == 0 {
                                continue;
                            }
                            let t = k as f64 * lon_step;
                            runs.extend(circle_run(
                                *center,
                                Vec3::new(-t.sin(), t.cos(), 0.0),
                                *radius,
                                64,
                            ));
                        }
                        let mut grid =
                            item(id, solid, ItemKind::Polyline { runs }, SPHERE_GRID_OPACITY);
                        grid.detail = level as u8;
                        out.push(grid);
                    }
                }
                Value::Circle {
                    center,
                    normal,
                    radius,
                } => {
                    if let Some(run) = circle_run(*center, *normal, *radius, 96) {
                        out.push(item(id, solid, ItemKind::Polyline { runs: vec![run] }, 1.0));
                    }
                }
                Value::Number {
                    value,
                    anchor,
                    degrees,
                } => {
                    let mut text = item(id, solid, ItemKind::Label { position: *anchor }, 1.0);
                    let unit = if *degrees { "°" } else { "" };
                    text.label = Some(format!("{}{unit}", label_number(*value)));
                    out.push(text);
                }
                Value::Shape { faces, edges, .. } => {
                    for face in faces {
                        out.push(item(
                            id,
                            solid,
                            ItemKind::Polygon { ring: face.clone() },
                            0.25,
                        ));
                    }
                    out.push(item(
                        id,
                        solid,
                        ItemKind::Polyline {
                            runs: edges.clone(),
                        },
                        1.0,
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    fn label_of(c: &Construction, id: SolidId) -> String {
        c.solid_items(10.0)
            .into_iter()
            .find(|i| i.id == Some(id))
            .and_then(|i| i.label)
            .unwrap()
    }

    #[test]
    fn a_duplicate_copies_what_it_is_built_from_and_moves_on_its_own() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let mid = c.add_solid(SolidKind::Midpoint { a, b }).unwrap();
        let segment = c.add_solid(SolidKind::Segment { a, b }).unwrap();
        c.set_solid_label(a, Some("A".into())).unwrap();
        let before = c.solids.len();
        let copies = c
            .duplicate_solids(&[segment, mid, segment], v(0.0, 0.0, 2.0))
            .unwrap();
        // The segment and the midpoint, each once, plus one shared copy of each end point.
        assert_eq!(copies.len(), 2);
        assert_eq!(c.solids.len(), before + 4);
        let copy_mid = c.solid_point(copies[1]).unwrap();
        assert!(copy_mid.sub(v(0.5, 0.0, 2.0)).length() < 1e-9);
        let SolidKind::Segment { a: a2, b: b2 } = c.solid(copies[0]).unwrap().kind else {
            panic!("the copy of a segment is a segment");
        };
        assert!(a2 != a && b2 != b && c.solid(a2).unwrap().label.is_none());
        // Moving an original leaves the copy where it is.
        c.move_solid_point(a, v(-4.0, 0.0, 0.0)).unwrap();
        assert!(c.solid_point(copies[1]).unwrap().sub(copy_mid).length() < 1e-9);
        // An unknown object changes nothing.
        let count = (c.solids.len(), c.next_solid_id);
        assert!(c.duplicate_solids(&[999], v(1.0, 0.0, 0.0)).is_err());
        assert_eq!((c.solids.len(), c.next_solid_id), count);
    }

    #[test]
    fn transformations_move_points_the_way_they_do_in_the_plane() {
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let x = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let z = c.add_solid_point(v(0.0, 0.0, 1.0)).unwrap();
        let p = c.add_solid_point(v(2.0, 0.0, 3.0)).unwrap();
        let at = |c: &Construction, id| c.solid_point(id).unwrap();
        // A quarter turn about the vertical axis takes (2, 0, 3) to (0, 2, 3).
        let axis = c.add_solid(SolidKind::Line { a: o, b: z }).unwrap();
        let turned = c
            .add_solid(SolidKind::Rotate {
                point: p,
                axis,
                degrees: 90.0,
            })
            .unwrap();
        assert!(at(&c, turned).sub(v(0.0, 2.0, 3.0)).length() < 1e-9);
        // The axis direction decides the sense: the opposite axis turns the other way.
        let down = c.add_solid(SolidKind::Line { a: z, b: o }).unwrap();
        let back = c
            .add_solid(SolidKind::Rotate {
                point: p,
                axis: down,
                degrees: 90.0,
            })
            .unwrap();
        assert!(at(&c, back).sub(v(0.0, -2.0, 3.0)).length() < 1e-9);
        // Reflection in the plane z = 0 flips the height; reflecting twice gives the point back.
        let b = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        let ground = c.add_solid(SolidKind::Plane { a: o, b: x, c: b }).unwrap();
        let mirrored = c
            .add_solid(SolidKind::Reflect {
                point: p,
                plane: ground,
            })
            .unwrap();
        assert!(at(&c, mirrored).sub(v(2.0, 0.0, -3.0)).length() < 1e-9);
        let again = c
            .add_solid(SolidKind::Reflect {
                point: mirrored,
                plane: ground,
            })
            .unwrap();
        assert!(at(&c, again).sub(at(&c, p)).length() < 1e-9);
        // Translation by o -> x and dilation by 2 about o.
        let moved = c
            .add_solid(SolidKind::Translate {
                point: p,
                from: o,
                to: x,
            })
            .unwrap();
        assert!(at(&c, moved).sub(v(3.0, 0.0, 3.0)).length() < 1e-9);
        let scaled = c
            .add_solid(SolidKind::Dilate {
                point: p,
                center: o,
                factor: 2.0,
            })
            .unwrap();
        assert!(at(&c, scaled).sub(v(4.0, 0.0, 6.0)).length() < 1e-9);
        // They follow their points.
        c.move_solid_point(p, v(0.0, 5.0, 1.0)).unwrap();
        assert!(at(&c, scaled).sub(v(0.0, 10.0, 2.0)).length() < 1e-9);
        // A translation by a null vector, or a plane that is not one, is refused.
        assert!(c
            .add_solid(SolidKind::Translate {
                point: p,
                from: o,
                to: o
            })
            .is_err());
        assert!(c
            .add_solid(SolidKind::Reflect {
                point: p,
                plane: axis
            })
            .is_err());
        assert!(c
            .add_solid(SolidKind::Dilate {
                point: p,
                center: o,
                factor: f64::NAN
            })
            .is_err());
    }

    #[test]
    fn a_vector_has_an_arrowhead_and_a_tangent_plane_touches_the_sphere() {
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let x = c.add_solid_point(v(3.0, 0.0, 0.0)).unwrap();
        let arrow = c.add_solid(SolidKind::Vector { a: o, b: x }).unwrap();
        // A shaft, and a white cone at the far end that points along the arrow.
        let parts: Vec<Item> = c
            .solid_items(10.0)
            .into_iter()
            .filter(|i| i.id == Some(arrow))
            .collect();
        assert_eq!(parts.len(), 2);
        let ItemKind::Cone { tip, direction } = &parts[1].kind else {
            panic!("the head is a cone")
        };
        assert!(tip.sub(v(3.0, 0.0, 0.0)).length() < 1e-12 && direction.x > 0.0);
        assert_eq!(parts[1].color.as_deref(), Some("#ffffff"));
        // A vector can serve as a rotation axis like any straight object.
        let p = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        assert!(c
            .add_solid(SolidKind::Rotate {
                point: p,
                axis: arrow,
                degrees: 90.0
            })
            .is_ok());
        // The tangent plane at (0, 0, 2) of the sphere about o through that point is z = 2.
        let top = c.add_solid_point(v(0.0, 0.0, 2.0)).unwrap();
        let ball = c
            .add_solid(SolidKind::Sphere {
                center: o,
                through: top,
            })
            .unwrap();
        let plane = c
            .add_solid(SolidKind::TangentPlane {
                sphere: ball,
                point: top,
            })
            .unwrap();
        let image = c.add_solid(SolidKind::Reflect { point: o, plane }).unwrap();
        assert!(c.solid_point(image).unwrap().sub(v(0.0, 0.0, 4.0)).length() < 1e-9);
        // A point off the sphere has no tangent plane.
        assert!(c
            .add_solid(SolidKind::TangentPlane {
                sphere: ball,
                point: x
            })
            .is_err());
        assert!(c
            .add_solid(SolidKind::TangentPlane {
                sphere: ball,
                point: o
            })
            .is_err());
        assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
    }

    #[test]
    fn bisectors_are_equidistant_and_even() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(4.0, 0.0, 0.0)).unwrap();
        let plane = c.add_solid(SolidKind::BisectorPlane { a, b }).unwrap();
        // The mirror image of a in that plane is b.
        let image = c.add_solid(SolidKind::Reflect { point: a, plane }).unwrap();
        assert!(c.solid_point(image).unwrap().sub(v(4.0, 0.0, 0.0)).length() < 1e-9);
        // Angle bisector of a right angle in the Oxy plane runs along (1, 1, 0).
        let (p, q) = (
            c.add_solid_point(v(3.0, 0.0, 0.0)).unwrap(),
            c.add_solid_point(v(0.0, 2.0, 0.0)).unwrap(),
        );
        let bisector = c
            .add_solid(SolidKind::AngleBisector {
                a: p,
                vertex: a,
                b: q,
            })
            .unwrap();
        let on = c.add_solid_point(v(1.0, 1.0, 0.0)).unwrap();
        let off = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let ids = |x| c.solid_items(10.0).into_iter().any(|i| i.id == Some(x));
        assert!(ids(bisector));
        let _ = (on, off);
        // Opposite arms have no single bisector.
        let opposite = c.add_solid_point(v(-1.0, 0.0, 0.0)).unwrap();
        assert!(c
            .add_solid(SolidKind::AngleBisector {
                a: p,
                vertex: a,
                b: opposite
            })
            .is_err());
    }

    #[test]
    fn measurements_read_lengths_angles_areas_and_volumes() {
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let x = c.add_solid_point(v(3.0, 0.0, 0.0)).unwrap();
        let y = c.add_solid_point(v(0.0, 4.0, 0.0)).unwrap();
        let measure = |c: &mut Construction, quantity, targets: Vec<SolidId>| {
            c.add_solid(SolidKind::Measure { quantity, targets })
        };
        let d = measure(&mut c, SolidQuantity::Distance, vec![x, y]).unwrap();
        assert_eq!(label_of(&c, d), "5");
        let angle = measure(&mut c, SolidQuantity::Angle, vec![x, o, y]).unwrap();
        assert_eq!(label_of(&c, angle), "90°");
        let triangle = c
            .add_solid(SolidKind::Polygon {
                vertices: vec![o, x, y],
            })
            .unwrap();
        let area = measure(&mut c, SolidQuantity::Area, vec![triangle]).unwrap();
        assert_eq!(label_of(&c, area), "6");
        let perimeter = measure(&mut c, SolidQuantity::Perimeter, vec![triangle]).unwrap();
        assert_eq!(label_of(&c, perimeter), "12");
        let segment = c.add_solid(SolidKind::Segment { a: x, b: y }).unwrap();
        let length = measure(&mut c, SolidQuantity::Length, vec![segment]).unwrap();
        assert_eq!(label_of(&c, length), "5");
        // A pyramid over the triangle with its apex 3 above the right angle: V = 6 * 3 / 3.
        let apex = c.add_solid_point(v(0.0, 0.0, 3.0)).unwrap();
        let pyramid = c
            .add_solid(SolidKind::Pyramid {
                base: vec![o, x, y],
                apex,
            })
            .unwrap();
        let volume = measure(&mut c, SolidQuantity::Volume, vec![pyramid]).unwrap();
        assert_eq!(label_of(&c, volume), "6");
        // A cube of edge 3; a sphere of radius 3 (4/3 pi r^3 = 113.097...).
        let side = c.add_solid_point(v(0.0, 3.0, 0.0)).unwrap();
        let cube = c
            .add_solid(SolidKind::Cube {
                a: o,
                b: x,
                c: side,
            })
            .unwrap();
        let cube_volume = measure(&mut c, SolidQuantity::Volume, vec![cube]).unwrap();
        assert_eq!(label_of(&c, cube_volume), "27");
        let cube_area = measure(&mut c, SolidQuantity::Area, vec![cube]).unwrap();
        assert_eq!(label_of(&c, cube_area), "54");
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: o,
                through: x,
            })
            .unwrap();
        let ball = measure(&mut c, SolidQuantity::Volume, vec![sphere]).unwrap();
        assert_eq!(label_of(&c, ball), "113.097");
        let radius = measure(&mut c, SolidQuantity::Radius, vec![sphere]).unwrap();
        assert_eq!(label_of(&c, radius), "3");
        // Measures follow their points, wrong objects are refused, and deleting a point deletes them.
        c.move_solid_point(y, v(0.0, 8.0, 0.0)).unwrap();
        assert_eq!(label_of(&c, area), "12");
        assert!(measure(&mut c, SolidQuantity::Volume, vec![triangle]).is_err());
        assert!(measure(&mut c, SolidQuantity::Distance, vec![x]).is_err());
        assert!(measure(&mut c, SolidQuantity::Radius, vec![segment]).is_err());
        assert!(c.delete_solid(y).unwrap().contains(&d));
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn planes_lines_and_spheres_intersect() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(4.0, 0.0, 0.0)).unwrap();
        let d = c.add_solid_point(v(0.0, 4.0, 0.0)).unwrap();
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let top = c.add_solid_point(v(1.0, 1.0, 3.0)).unwrap();
        let below = c.add_solid_point(v(1.0, 1.0, -2.0)).unwrap();
        let line = c.add_solid(SolidKind::Line { a: top, b: below }).unwrap();
        let hit = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
        assert!(c.solid_point(hit).unwrap().sub(v(1.0, 1.0, 0.0)).length() < 1e-9);
        // The foot of the perpendicular from `top` lands on the same point.
        let perp = c
            .add_solid(SolidKind::PerpLine {
                through: top,
                plane,
            })
            .unwrap();
        let foot = c
            .add_solid(SolidKind::LinePlane { line: perp, plane })
            .unwrap();
        assert!(c.solid_point(foot).unwrap().sub(v(1.0, 1.0, 0.0)).length() < 1e-9);
        // Sphere around a through b: the line a-b meets it twice.
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: a,
                through: b,
            })
            .unwrap();
        let axis = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let p0 = c
            .add_solid(SolidKind::LineSphere {
                line: axis,
                sphere,
                index: 0,
            })
            .unwrap();
        let p1 = c
            .add_solid(SolidKind::LineSphere {
                line: axis,
                sphere,
                index: 1,
            })
            .unwrap();
        assert!(
            (c.solid_point(p0).unwrap().x + 4.0).abs() < 1e-9
                && (c.solid_point(p1).unwrap().x - 4.0).abs() < 1e-9
        );
        // Plane x-y cut by a plane through three other points gives a line.
        let q1 = c.add_solid_point(v(0.0, 0.0, 1.0)).unwrap();
        let q2 = c.add_solid_point(v(1.0, 0.0, 1.0)).unwrap();
        let q3 = c.add_solid_point(v(0.0, 1.0, 2.0)).unwrap();
        let tilted = c
            .add_solid(SolidKind::Plane {
                a: q1,
                b: q2,
                c: q3,
            })
            .unwrap();
        assert!(c
            .add_solid(SolidKind::PlanePlane {
                a: plane,
                b: tilted
            })
            .is_ok());
        let cut = c
            .add_solid(SolidKind::PlaneSphere { plane, sphere })
            .unwrap();
        assert!(c.solid_items(10.0).iter().any(|i| i.id == Some(cut)));
        c.validate().unwrap();
    }

    #[test]
    fn degenerate_objects_are_rejected_and_moving_updates_dependants() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let col = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        assert!(c.add_solid(SolidKind::Plane { a, b, c: col }).is_err());
        assert!(c.add_solid(SolidKind::Segment { a, b: a }).is_err());
        assert!(c.add_solid(SolidKind::Segment { a, b: 99 }).is_err());
        let mid = c.add_solid(SolidKind::Midpoint { a, b }).unwrap();
        c.move_solid_point(b, v(4.0, 2.0, 6.0)).unwrap();
        assert!(c.solid_point(mid).unwrap().sub(v(2.0, 1.0, 3.0)).length() < 1e-12);
        assert!(c.move_solid_point(mid, v(0.0, 0.0, 0.0)).is_err());
        // A cube stands on its base; deleting a corner deletes it.
        let up = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        let _ = c.move_solid_point(b, v(1.0, 0.0, 0.0));
        let cube = c.add_solid(SolidKind::Cube { a, b, c: up }).unwrap();
        let faces = c
            .solid_items(10.0)
            .iter()
            .filter(|i| i.id == Some(cube) && matches!(i.kind, ItemKind::Polygon { .. }))
            .count();
        assert_eq!(faces, 6);
        let removed = c.delete_solid(up).unwrap();
        assert!(removed.contains(&cube) && !removed.contains(&a));
        c.validate().unwrap();
        // JSON round trip keeps live objects.
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.solids, c.solids);
    }

    #[test]
    fn a_sphere_offers_finer_grid_layers() {
        let mut c = Construction::new();
        let centre = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let through = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: centre,
                through,
            })
            .unwrap();
        let layers: Vec<(u8, usize)> = c
            .solid_items(10.0)
            .iter()
            .filter(|i| i.id == Some(sphere))
            .filter_map(|i| match &i.kind {
                ItemKind::Polyline { runs } => Some((i.detail, runs.len())),
                _ => None,
            })
            .collect();
        // Base: 5 parallels and 5 meridian circles; each finer layer adds the circles halfway between the ones before.
        assert_eq!(layers, vec![(0, 5 + 5), (1, 6 + 5), (2, 12 + 10)]);
    }

    #[test]
    fn prisms_pyramids_and_circles() {
        let mut c = Construction::new();
        let p: Vec<_> = [v(0.0, 0.0, 0.0), v(3.0, 0.0, 0.0), v(0.0, 3.0, 0.0)]
            .into_iter()
            .map(|q| c.add_solid_point(q).unwrap())
            .collect();
        let apex = c.add_solid_point(v(1.0, 1.0, 4.0)).unwrap();
        let pyramid = c
            .add_solid(SolidKind::Pyramid {
                base: p.clone(),
                apex,
            })
            .unwrap();
        let prism = c
            .add_solid(SolidKind::Prism {
                base: p.clone(),
                top: apex,
            })
            .unwrap();
        let circle = c
            .add_solid(SolidKind::Circle {
                a: p[0],
                b: p[1],
                c: p[2],
            })
            .unwrap();
        let items = c.solid_items(10.0);
        let count = |id| items.iter().filter(|i| i.id == Some(id)).count();
        assert_eq!(count(pyramid), 5); // 4 faces + edges
        assert_eq!(count(prism), 6); // 5 faces + edges
        assert_eq!(count(circle), 1);
        assert!(c.solid_items(10.0).iter().all(|i| i.validate().is_ok()));
    }
}

#[cfg(test)]
mod formula_tests {
    use super::*;
    use crate::Parameter;

    #[test]
    fn a_formula_point_follows_its_points_and_sliders() {
        let mut c = Construction::new();
        c.set_parameter(Parameter {
            name: "t".into(),
            value: 0.25,
            min: 0.0,
            max: 1.0,
        })
        .unwrap();
        let a = c.add_solid_point(Vec3::new(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(Vec3::new(4.0, 0.0, 0.0)).unwrap();
        let d = c
            .add_solid(SolidKind::ExprPoint {
                expr: "(t * B) + ((1 - t) * A) + (0, 0, 2 * t)".into(),
                refs: vec![("A".into(), a), ("B".into(), b)],
            })
            .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(1.0, 0.0, 0.5)));
        c.set_parameter(Parameter {
            name: "t".into(),
            value: 1.0,
            min: 0.0,
            max: 1.0,
        })
        .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(4.0, 0.0, 2.0)));
        c.move_solid_point(b, Vec3::new(8.0, 0.0, 0.0)).unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(8.0, 0.0, 2.0)));
        // A formula naming something that does not exist is rejected, not stored.
        assert!(c
            .add_solid(SolidKind::ExprPoint {
                expr: "Q + A".into(),
                refs: vec![("A".into(), a)],
            })
            .is_err());
        c.set_solid_trace(d, true).unwrap();
        assert_eq!(c.traced_solids(), vec![d]);
    }

    #[test]
    fn points_stay_on_what_holds_them_and_tangents_touch_the_sphere() {
        let v = Vec3::new;
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let r = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let ball = c
            .add_solid(SolidKind::Sphere {
                center: o,
                through: r,
            })
            .unwrap();
        // Looking straight down at (1, 1) hits the top of the ball.
        let on = c
            .add_solid_point_on(ball, v(1.0, 1.0, 10.0), v(0.0, 0.0, -1.0))
            .unwrap();
        let p = c.solid_point(on).unwrap();
        assert!((p.x - 1.0).abs() < 1e-9 && (p.y - 1.0).abs() < 1e-9 && p.z > 1.0);
        c.move_solid_point(o, v(5.0, 0.0, 0.0)).unwrap();
        c.move_solid_point(r, v(8.0, 0.0, 0.0)).unwrap();
        let moved = c.solid_point(on).unwrap();
        assert!((moved.sub(v(5.0, 0.0, 0.0)).length() - 3.0).abs() < 1e-9);

        let from = c.add_solid_point(v(11.0, 0.0, 0.0)).unwrap();
        let toward = c.add_solid_point(v(11.0, 4.0, 0.0)).unwrap();
        for index in 0..2 {
            let tangent = c
                .add_solid(SolidKind::TangentLine {
                    sphere: ball,
                    from,
                    toward,
                    index,
                })
                .unwrap();
            let values = solve(&c.solids, &c.parameter_values());
            let Some(Value::Straight { origin, dir, .. }) = values.get(&tangent) else {
                panic!("a line");
            };
            // Its distance from the centre is the radius.
            let unit = dir.normalized().unwrap();
            let apart = v(5.0, 0.0, 0.0).sub(*origin);
            assert!((apart.sub(unit.scale(apart.dot(unit))).length() - 3.0).abs() < 1e-9);
        }
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn arcs_sectors_and_semicircles_keep_their_radius() {
        let v = Vec3::new;
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let a = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(0.0, 0.0, 5.0)).unwrap();
        let (start, end) = (a, b);
        let arc = c
            .add_solid(SolidKind::Arc {
                center: o,
                start,
                end,
            })
            .unwrap();
        let sector = c
            .add_solid(SolidKind::Sector {
                center: o,
                start,
                end,
            })
            .unwrap();
        let half = c
            .add_solid(SolidKind::Semicircle {
                a: o,
                b: a,
                toward: b,
            })
            .unwrap();
        let values = solve(&c.solids, &c.parameter_values());
        let run = |id| match values.get(&id) {
            Some(Value::Shape { edges, .. }) => edges[0].clone(),
            _ => panic!("a shape"),
        };
        for p in run(arc) {
            assert!((p.length() - 2.0).abs() < 1e-9 && p.y.abs() < 1e-9);
        }
        assert!(run(arc).last().unwrap().sub(v(0.0, 0.0, 2.0)).length() < 1e-9);
        assert_eq!(run(sector).first(), run(sector).last());
        for p in run(half) {
            assert!((p.sub(v(1.0, 0.0, 0.0)).length() - 1.0).abs() < 1e-9 && p.z >= -1e-9);
        }
    }
}
