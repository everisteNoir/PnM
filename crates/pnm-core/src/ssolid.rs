//! The 3D side of a spherical document shown as space: the 3-sphere. Its points are the unit vectors of four
//! dimensions, so that the far half of it is like the near one. A line is a great circle and closes after `2π`, a plane is
//! a great sphere, and a sphere is what lies at one distance from a point; one of radius `π / 2` is a plane.
//!
//! The document keeps a point as its stereographic image, where the 2D figure is the plane `z = 0`, and it is that image
//! which is seen, so that angles and circles look right. What lies opposite the middle of the picture is infinitely far
//! out in it; [`turned`] brings it near. Four numbers `(x, y, z, w)` are also the quaternion `w + xi + yj + zk`, which gives
//! every point `c` directions of its own, `ci`, `cj` and `ck`, that change with it without a jump.

use crate::bend::Blockers;
use crate::geometry::GeometryFamily;
use crate::hsolid::{item, wedge, Part, CUBE_FACES};
use crate::sconstruct::basis_of;
use crate::solid::{Solid, SolidId, SolidKind, SolidQuantity};
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, GeometryError, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

/// Samples along a line or circle, and rings and sectors of a plane or sphere.
const RUN: usize = 96;
const RINGS: usize = 16;
const SECTORS: usize = 36;
/// Parts of a side of a flat face, or of the radius of a sector.
const DIVISIONS: usize = 8;

const PLANE_OPACITY: f64 = 0.16;
const FACE_OPACITY: f64 = 0.28;
const SPHERE_OPACITY: f64 = 0.22;
const GRID_OPACITY: f64 = 0.2;
const GRID_LEVELS: u32 = 2;

/// The distances from the middle of the picture between which it dissolves. Beyond the second nothing is drawn, so that
/// nothing drawn is ever near the place opposite the middle, which is at infinity.
pub(crate) const FADE: (f64, f64) = (2.5, 5.0);
/// The fourth coordinate of the points that far out; it is larger nearer the middle.
const LOWEST: f64 = (1.0 - FADE.1 * FADE.1) / (1.0 + FADE.1 * FADE.1);

/// What is added to the id of an object of the plane among the items of the space, whose own objects have ids too.
pub const PLANE_FIGURE: u32 = 1 << 31;

/// The lines on a sphere about the origin of radius 1, layer after layer. They are the same for every sphere.
static GRID: LazyLock<Vec<Vec<Vec<Vec3>>>> = LazyLock::new(|| {
    let layer = |level| crate::solid::sphere_grid(Vec3::new(0.0, 0.0, 0.0), 1.0, level);
    (0..=GRID_LEVELS).map(layer).collect()
});

type V4 = [f64; 4];

fn dot(a: V4, b: V4) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

/// `s a + t b`.
fn mix(s: f64, a: V4, t: f64, b: V4) -> V4 {
    [0, 1, 2, 3].map(|i| s * a[i] + t * b[i])
}

fn scale(a: V4, s: f64) -> V4 {
    a.map(|x| s * x)
}

fn length(a: V4) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V4) -> Option<V4> {
    let size = length(a);
    (size > RELATIVE_TOLERANCE).then(|| scale(a, 1.0 / size))
}

/// The unit vector along `a` less its part along the unit vector `n`.
fn beside(a: V4, n: V4) -> Option<V4> {
    unit(mix(1.0, a, -dot(a, n), n))
}

/// The vector perpendicular to three others, as long as the box they span is large.
fn cross(a: V4, b: V4, c: V4) -> V4 {
    let m = |i: usize, j: usize| b[i] * c[j] - b[j] * c[i];
    [
        a[1] * m(2, 3) - a[2] * m(1, 3) + a[3] * m(1, 2),
        -(a[0] * m(2, 3) - a[2] * m(0, 3) + a[3] * m(0, 2)),
        a[0] * m(1, 3) - a[1] * m(0, 3) + a[3] * m(0, 1),
        -(a[0] * m(1, 2) - a[1] * m(0, 2) + a[2] * m(0, 1)),
    ]
}

fn space_part(q: V4) -> Vec3 {
    Vec3::new(q[0], q[1], q[2])
}

/// The product of two quaternions.
fn times(p: V4, q: V4) -> V4 {
    let (u, v) = (space_part(p), space_part(q));
    let w = u.cross(v).add(u.scale(q[3])).add(v.scale(p[3]));
    [w.x, w.y, w.z, p[3] * q[3] - u.dot(v)]
}

/// The direction at the point `c` that `u` counts along `ci`, `cj` and `ck`.
fn at(c: V4, u: Vec3) -> V4 {
    times(c, [u.x, u.y, u.z, 0.0])
}

/// `x` as seen from the point `c`: its part along each of the directions there, and along `c` itself.
fn seen_from(c: V4, x: V4) -> V4 {
    times([-c[0], -c[1], -c[2], c[3]], x)
}

/// The point whose stereographic image is `p`.
fn lift(p: Vec3) -> V4 {
    let whole = 1.0 + p.dot(p);
    let s = 2.0 / whole;
    [s * p.x, s * p.y, s * p.z, (1.0 - p.dot(p)) / whole]
}

/// The stereographic image of the point along `x`. Opposite the origin there is none, and it is not a valid place.
fn chart(x: V4) -> Vec3 {
    let (p, size) = (space_part(x), length(x));
    if x[3] >= 0.0 {
        p.scale(1.0 / (size + x[3]))
    } else {
        // The sum loses its digits there.
        p.scale((size - x[3]) / p.dot(p))
    }
}

/// The space turned by the angle `turn`: the origin moves off along the `x` axis, and comes back after a whole turn. Half
/// a turn brings what was opposite it there. The plane `z = 0` of the 2D figure turns within itself.
fn turned(x: V4, turn: f64) -> V4 {
    let (sin, cos) = turn.sin_cos();
    [x[0] * cos + x[3] * sin, x[1], x[2], x[3] * cos - x[0] * sin]
}

/// The distance between two points, from 0 to `π`.
fn distance(a: V4, b: V4) -> f64 {
    2.0 * length(mix(1.0, a, -1.0, b)).atan2(length(mix(1.0, a, 1.0, b)))
}

/// The direction at the point `from` towards `to`; opposite points have none, nor has a point to itself.
fn heading(from: V4, to: V4) -> Option<V4> {
    beside(mix(1.0, to, -1.0, from), from)
}

fn midpoint(a: V4, b: V4) -> Option<V4> {
    unit(mix(1.0, a, 1.0, b))
}

/// The angle at `v` between the directions to `a` and `b`.
fn angle(a: V4, v: V4, b: V4) -> Option<f64> {
    Some(distance(heading(v, a)?, heading(v, b)?))
}

/// The pole of the plane through three points, when they are not on one line, however near they are to one another.
fn pole(a: V4, b: V4, c: V4) -> Option<V4> {
    let (u, v) = (unit(mix(1.0, b, -1.0, a))?, unit(mix(1.0, c, -1.0, a))?);
    let normal = cross(a, u, v);
    (length(normal) > RELATIVE_TOLERANCE.sqrt()).then(|| unit(normal))?
}

/// The flat triangles that make up a flat convex polygon.
fn fan(corners: &[V4]) -> impl Iterator<Item = [V4; 3]> + '_ {
    (1..corners.len() - 1).map(|i| [corners[0], corners[i], corners[i + 1]])
}

/// Where a point is seen from `middle` on the picture on which lines are straight; `None` when it is not in the half of the
/// space about it, which is all that picture has.
fn flat(middle: V4, x: V4) -> Option<Vec3> {
    let x = seen_from(middle, x);
    (x[3] > RELATIVE_TOLERANCE).then(|| space_part(x).scale(1.0 / x[3]))
}

/// A place among these points, which have to fit into the half of the space about it.
fn among(points: &[V4]) -> Option<V4> {
    let sum = |sum: V4, p: &V4| mix(1.0, sum, 1.0, *p);
    let middle = unit(points.iter().fold([0.0; 4], sum))?;
    let fit = points.iter().all(|p| flat(middle, *p).is_some());
    fit.then_some(middle)
}

/// The place above the middle of the corners of a flat polygon, as far from there as they are on the average. All of them are
/// given and found as seen.
pub(crate) fn above(ring: &[Vec3]) -> Option<Vec3> {
    let ring: Vec<V4> = ring.iter().map(|p| lift(*p)).collect();
    let middle = among(&ring)?;
    let up = (2..ring.len()).find_map(|i| pole(ring[0], ring[i - 1], ring[i]))?;
    let up = if up[2] < 0.0 { scale(up, -1.0) } else { up };
    let far = ring.iter().map(|p| distance(middle, *p)).sum::<f64>() / ring.len() as f64;
    Some(chart(mix(far.cos(), middle, far.sin(), up)))
}

/// The area of a flat polygon: what the angles of its triangles have more than flat ones.
fn polygon_area(corners: &[V4]) -> Option<f64> {
    fan(corners).try_fold(0.0, |sum, [a, b, c]| {
        Some(sum + angle(b, a, c)? + angle(a, b, c)? + angle(a, c, b)? - PI)
    })
}

/// The volume of a solid with these faces, whose corners go the same way round, counted from a place among them.
fn volume(faces: &[Vec<V4>], from: V4) -> Option<f64> {
    let sum = faces
        .iter()
        .flat_map(|f| fan(f))
        .try_fold(0.0, |sum, [a, b, c]| {
            let corners = [flat(from, a)?, flat(from, b)?, flat(from, c)?];
            Some(sum + wedge(corners, -1.0))
        });
    sum.map(f64::abs)
}

/// The volume inside a sphere of radius `r`; that of the whole space is `2π²`.
fn ball_volume(r: f64) -> f64 {
    PI * (2.0 * r - (2.0 * r).sin())
}

/// Whether the 3D object means something in this space.
pub(crate) fn supports(kind: &SolidKind) -> bool {
    match kind {
        SolidKind::SphereRadius { radius, .. } => *radius > 0.0 && *radius < PI,
        SolidKind::Point { .. }
        | SolidKind::Midpoint { .. }
        | SolidKind::Segment { .. }
        | SolidKind::Line { .. }
        | SolidKind::Plane { .. }
        | SolidKind::Sphere { .. }
        | SolidKind::PerpLine { .. }
        | SolidKind::PerpPlane { .. }
        | SolidKind::LinePlane { .. }
        | SolidKind::PlanePlane { .. }
        | SolidKind::LineSphere { .. }
        | SolidKind::PlaneSphere { .. }
        | SolidKind::PointOn { .. }
        | SolidKind::Circle { .. }
        | SolidKind::Arc { .. }
        | SolidKind::Sector { .. }
        | SolidKind::Semicircle { .. }
        | SolidKind::Polygon { .. }
        | SolidKind::Pyramid { .. }
        | SolidKind::Cube { .. }
        | SolidKind::BisectorPlane { .. }
        | SolidKind::AngleBisector { .. }
        | SolidKind::TangentPlane { .. }
        | SolidKind::TangentLine { .. }
        | SolidKind::Reflect { .. }
        | SolidKind::Rotate { .. }
        | SolidKind::Translate { .. }
        | SolidKind::Measure { .. } => true,
        _ => false,
    }
}

/// The image of `p` after the motion that takes the origin to `by`, all points by the same distance.
pub(crate) fn moved(p: Vec3, by: Vec3) -> Vec3 {
    chart(times(lift(by), lift(p)))
}

/// What an object is, with everything worked out.
#[derive(Clone)]
enum SValue {
    Point(V4),
    /// The places `a cos t + d sin t` for `t` from 0 to `span`. A point held on it keeps how many times `step` it is on.
    Straight {
        a: V4,
        d: V4,
        span: f64,
        step: f64,
    },
    /// What is a quarter of the way round from `normal`, with the middle of the points that made it.
    Plane {
        normal: V4,
        middle: V4,
    },
    Sphere {
        center: V4,
        radius: f64,
    },
    /// The circle about `center` from the direction `start` there towards the direction `side` at right angles to it, or an
    /// arc of it that ends after the angle `sweep`.
    Circle {
        center: V4,
        start: V4,
        side: V4,
        radius: f64,
        sweep: f64,
        /// How much of its plane goes with it.
        part: Part,
    },
    Polygon(Vec<V4>),
    /// A solid with flat faces, all of them anticlockwise seen from outside, and a place among its corners.
    Body {
        faces: Vec<Vec<V4>>,
        middle: V4,
    },
    Number {
        value: f64,
        anchor: V4,
        degrees: bool,
    },
}

/// The curve `base + u cos t + v sin t` for `t` from `from` to `to`.
#[derive(Clone, Copy)]
struct Curve {
    base: V4,
    u: V4,
    v: V4,
    from: f64,
    to: f64,
}

impl Curve {
    fn at(&self, t: f64) -> V4 {
        let (sin, cos) = t.sin_cos();
        mix(1.0, self.base, 1.0, mix(cos, self.u, sin, self.v))
    }

    fn turned(self, turn: f64) -> Self {
        Self {
            base: turned(self.base, turn),
            u: turned(self.u, turn),
            v: turned(self.v, turn),
            ..self
        }
    }
}

/// Two of the directions at `c`, at right angles to each other and to `normal`, which is one too.
fn axes(c: V4, normal: V4) -> (Vec3, Vec3) {
    basis_of(space_part(seen_from(c, normal)))
}

/// The segment from `a` to `b`.
fn side(a: V4, b: V4) -> Option<Curve> {
    Some(Curve {
        base: [0.0; 4],
        u: a,
        v: heading(a, b)?,
        from: 0.0,
        to: distance(a, b),
    })
}

/// The place as far from `center` as `radius` in the direction at the angle `t` from `start` towards `side`.
fn round(center: V4, radius: f64, [start, side]: [V4; 2], t: f64) -> V4 {
    let way = mix(t.cos(), start, t.sin(), side);
    mix(radius.cos(), center, radius.sin(), way)
}

/// The circle about `center` through `on`, from the direction to it towards that to `toward`: `sweep` radians of it, or as
/// far as `toward`.
fn arc(center: V4, on: V4, toward: V4, sweep: Option<f64>, part: Part) -> Option<SValue> {
    let (start, end) = (heading(center, on)?, heading(center, toward)?);
    let apart = mix(1.0, end, -dot(end, start), start);
    Some(SValue::Circle {
        center,
        start,
        side: (length(apart) > RELATIVE_TOLERANCE.sqrt()).then(|| unit(apart))??,
        radius: distance(center, on),
        sweep: sweep.unwrap_or_else(|| distance(start, end)),
        part,
    })
}

/// The solid with these faces, whose corners go the same way round, turned about so that they are anticlockwise.
fn body(mut faces: Vec<Vec<V4>>, middle: V4) -> Option<SValue> {
    let mut size = 0.0;
    for [a, b, c] in faces.iter().flat_map(|f| fan(f)) {
        size += flat(middle, a)?.dot(flat(middle, b)?.cross(flat(middle, c)?));
    }
    if size < 0.0 {
        faces.iter_mut().for_each(|f| f.reverse());
    }
    Some(SValue::Body { faces, middle })
}

/// The cube on the edge `a b` that stands on the plane `a b c`, on the side of `c`: all edges are as long and all angles
/// between faces are equal, and larger than 90°. With the cosine of the edge down at 1/3 it fills half of the space.
fn cube(a: V4, b: V4, c: V4) -> Option<SValue> {
    // Seen from its middle its corners are `s (±1, ±1, ±1)` where lines are straight.
    let cosine = distance(a, b).cos();
    let s = ((1.0 - cosine) / (3.0 * cosine - 1.0)).sqrt();
    if !s.is_finite() {
        return None;
    }
    // Its middle is half the angle between two faces up from the lower one.
    let edge = lift(Vec3::new(0.0, s, s).scale(1.0 / (1.0 + (1.0 + 2.0 * s * s).sqrt())));
    let face = unit([0.0, 0.0, s, 1.0])?;
    let half = angle([0.0, 0.0, 0.0, 1.0], edge, face)?;
    let m = midpoint(a, b)?;
    let along = heading(m, b)?;
    let floor = heading(m, c)?;
    let floor = mix(1.0, floor, -dot(floor, along), along);
    let floor = (length(floor) > RELATIVE_TOLERANCE.sqrt()).then(|| unit(floor))??;
    let up = cross(m, along, floor);
    let middle = round(m, (s * 2.0f64.sqrt()).atan(), [floor, up], half);
    // Its axes, from the directions to the edge and to one end of it.
    let g = heading(middle, m)?;
    let x = beside(heading(middle, b)?, g)?;
    let j = cross(middle, x, g);
    let turn = std::f64::consts::FRAC_1_SQRT_2;
    let (y, z) = (mix(turn, g, turn, j), mix(turn, g, -turn, j));
    let corner = |i: usize| {
        let sign = |bit: usize| if i >> bit & 1 == 0 { s } else { -s };
        let out = mix(1.0, mix(sign(0), x, sign(1), y), sign(2), z);
        scale(mix(1.0, middle, 1.0, out), 1.0 / (1.0 + 3.0 * s * s).sqrt())
    };
    body(
        CUBE_FACES.map(|face| face.map(corner).to_vec()).to_vec(),
        middle,
    )
}

impl SValue {
    fn curve(&self) -> Option<Curve> {
        match *self {
            Self::Straight { a, d, span, .. } => Some(Curve {
                base: [0.0; 4],
                u: a,
                v: d,
                from: 0.0,
                to: span,
            }),
            Self::Circle {
                center,
                start,
                side,
                radius,
                sweep,
                ..
            } => Some(Curve {
                base: scale(center, radius.cos()),
                u: scale(start, radius.sin()),
                v: scale(side, radius.sin()),
                from: 0.0,
                to: sweep,
            }),
            _ => None,
        }
    }
}

/// The value of a measurement in the units of the document (`scale` per unit of the engine), its label's place and whether
/// it is in degrees.
fn measure(
    quantity: SolidQuantity,
    targets: &[SolidId],
    values: &HashMap<SolidId, SValue>,
    scale: f64,
) -> Option<(f64, V4, bool)> {
    let value = |i: usize| values.get(targets.get(i)?);
    let point = |i: usize| match value(i)? {
        SValue::Point(p) => Some(*p),
        _ => None,
    };
    let needed = match quantity {
        SolidQuantity::Distance => 2,
        SolidQuantity::Angle => 3,
        _ => 1,
    };
    if targets.len() != needed {
        return None;
    }
    Some(match quantity {
        SolidQuantity::Distance => {
            let (a, b) = (point(0)?, point(1)?);
            (
                distance(a, b) * scale,
                midpoint(a, b).unwrap_or(a), // any place half-way is as good for opposite points
                false,
            )
        }
        SolidQuantity::Angle => {
            let (a, v, b) = (point(0)?, point(1)?, point(2)?);
            let near = distance(a, v).min(distance(b, v)) * 0.35;
            let toward = unit(mix(1.0, heading(v, a)?, 1.0, heading(v, b)?));
            let place = toward.map_or(v, |toward| mix(near.cos(), v, near.sin(), toward));
            (angle(a, v, b)?.to_degrees(), place, true)
        }
        SolidQuantity::Length => match *value(0)? {
            SValue::Straight { a, d, span, step } => {
                let (sin, cos) = (step / 2.0).sin_cos(); // of a line, between the points that made it
                (span * scale, mix(cos, a, sin, d), false)
            }
            SValue::Circle {
                center,
                start,
                side,
                radius,
                sweep,
                part,
            } => {
                let anchor = match part {
                    Part::Circle => center,
                    Part::Arc => round(center, radius, [start, side], sweep / 2.0),
                    Part::Sector => return None,
                };
                (sweep * radius.sin() * scale, anchor, false)
            }
            _ => return None,
        },
        SolidQuantity::Radius => match *value(0)? {
            SValue::Sphere { center, radius } | SValue::Circle { center, radius, .. } => {
                (radius * scale, center, false)
            }
            _ => return None,
        },
        SolidQuantity::Area => match *value(0)? {
            SValue::Sphere { center, radius } => (
                4.0 * PI * radius.sin().powi(2) * scale * scale,
                center,
                false,
            ),
            SValue::Circle {
                center,
                radius,
                sweep,
                part: Part::Circle | Part::Sector,
                ..
            } => (
                sweep * (1.0 - radius.cos()) * scale * scale, // the part of its plane about the centre
                center,
                false,
            ),
            SValue::Polygon(ref corners) => (
                polygon_area(corners)? * scale * scale,
                among(corners)?,
                false,
            ),
            SValue::Body { ref faces, middle } => {
                let sides: Option<Vec<f64>> = faces.iter().map(|f| polygon_area(f)).collect();
                (sides?.iter().sum::<f64>() * scale * scale, middle, false)
            }
            _ => return None,
        },
        SolidQuantity::Volume => match *value(0)? {
            SValue::Sphere { center, radius } => {
                (ball_volume(radius) * scale.powi(3), center, false)
            }
            SValue::Body { ref faces, middle } => {
                (volume(faces, middle)? * scale.powi(3), middle, false)
            }
            _ => return None,
        },
        SolidQuantity::Perimeter => match *value(0)? {
            SValue::Circle {
                center,
                radius,
                sweep,
                part: Part::Sector,
                ..
            } => ((sweep * radius.sin() + 2.0 * radius) * scale, center, false),
            SValue::Polygon(ref corners) => {
                let next = corners.iter().cycle().skip(1);
                let sum: f64 = corners
                    .iter()
                    .zip(next)
                    .map(|(a, b)| distance(*a, *b))
                    .sum();
                (sum * scale, among(corners)?, false)
            }
            _ => return None,
        },
    })
}

/// Every object worked out, in order (objects only use earlier ones); `scale` is how much longer a length measures than
/// the engine counts it.
fn values(solids: &[Solid], scale: f64) -> HashMap<SolidId, SValue> {
    let mut values: HashMap<SolidId, SValue> = HashMap::new();
    for solid in solids {
        if let Some(value) = worked_out(&solid.kind, &values, scale) {
            values.insert(solid.id, value);
        }
    }
    values
}

/// Everything worked out, to be asked for measures (see [`crate::solid::Solved`]).
pub(crate) struct Solved {
    values: HashMap<SolidId, SValue>,
    scale: f64,
}

impl Solved {
    pub fn defined(&self, id: SolidId) -> bool {
        self.values.contains_key(&id)
    }

    pub fn point(&self, id: SolidId) -> Option<Vec3> {
        match self.values.get(&id)? {
            SValue::Point(p) => Some(chart(*p)).filter(|p| p.is_valid()),
            _ => None,
        }
    }

    /// Puts an object that is not in the document at `id`.
    pub fn set(&mut self, id: SolidId, kind: SolidKind) {
        self.values.remove(&id);
        if let Some(value) = worked_out(&kind, &self.values, self.scale) {
            self.values.insert(id, value);
        }
    }

    pub fn measure(
        &self,
        quantity: SolidQuantity,
        targets: &[SolidId],
    ) -> Option<(f64, Vec3, bool)> {
        let (value, anchor, degrees) = measure(quantity, targets, &self.values, self.scale)?;
        Some((value, chart(anchor), degrees))
    }
}

/// The line through `a` in the direction `d`.
fn line(a: V4, d: V4) -> SValue {
    SValue::Straight {
        a,
        d,
        span: TAU,
        step: 1.0,
    }
}

/// `t` as a place on a straight object as long as `span`, where the same place comes back after a whole turn.
fn on_span(t: f64, span: f64) -> Option<f64> {
    let t = t.rem_euclid(TAU);
    if t <= span + PARAMETER_TOLERANCE {
        Some(t)
    } else {
        (t >= TAU - PARAMETER_TOLERANCE).then_some(0.0)
    }
}

/// One object worked out from those it is built on.
fn worked_out(kind: &SolidKind, values: &HashMap<SolidId, SValue>, scale: f64) -> Option<SValue> {
    let point = |id: &SolidId| match values.get(id)? {
        SValue::Point(p) => Some(*p),
        _ => None,
    };
    let straight = |id: &SolidId| match values.get(id)? {
        SValue::Straight { a, d, span, .. } => Some((*a, *d, *span)),
        _ => None,
    };
    let plane = |id: &SolidId| match values.get(id)? {
        SValue::Plane { normal, middle } => Some((*normal, *middle)),
        _ => None,
    };
    let sphere = |id: &SolidId| match values.get(id)? {
        SValue::Sphere { center, radius } => Some((*center, *radius)),
        _ => None,
    };
    let ball = |center: V4, radius: f64| {
        let there = radius > RELATIVE_TOLERANCE && radius < PI - RELATIVE_TOLERANCE;
        there.then_some(SValue::Sphere { center, radius })
    };
    Some(match kind {
        SolidKind::Point { position } => SValue::Point(lift(*position)),
        SolidKind::Midpoint { a, b } => SValue::Point(midpoint(point(a)?, point(b)?)?),
        SolidKind::Segment { a, b } | SolidKind::Line { a, b } => {
            let (a, b) = (point(a)?, point(b)?);
            let step = distance(a, b);
            let whole = matches!(kind, SolidKind::Line { .. });
            SValue::Straight {
                a,
                d: heading(a, b)?,
                span: if whole { TAU } else { step },
                step,
            }
        }
        SolidKind::Plane { a, b, c } => {
            let (a, b, c) = (point(a)?, point(b)?, point(c)?);
            SValue::Plane {
                normal: pole(a, b, c)?,
                middle: unit(mix(1.0, mix(1.0, a, 1.0, b), 1.0, c))?,
            }
        }
        SolidKind::Circle { a, b, c } => {
            let (a, b, c) = (point(a)?, point(b)?, point(c)?);
            let normal = pole(a, b, c)?;
            let (u, v) = (unit(mix(1.0, b, -1.0, a))?, unit(mix(1.0, c, -1.0, a))?);
            // It has two centres, opposite each other: this is the nearer one.
            let center = unit(cross(u, v, normal))?;
            let center = center.map(|x| x.copysign(x * dot(center, a)));
            let start = heading(center, a)?;
            SValue::Circle {
                center,
                start,
                side: unit(cross(center, normal, start))?,
                radius: distance(center, a),
                sweep: TAU,
                part: Part::Circle,
            }
        }
        SolidKind::Arc { center, start, end } => {
            arc(point(center)?, point(start)?, point(end)?, None, Part::Arc)?
        }
        SolidKind::Sector { center, start, end } => {
            let (center, start, end) = (point(center)?, point(start)?, point(end)?);
            arc(center, start, end, None, Part::Sector)?
        }
        SolidKind::Semicircle { a, b, toward } => {
            let (a, b) = (point(a)?, point(b)?);
            arc(midpoint(a, b)?, a, point(toward)?, Some(PI), Part::Arc)?
        }
        SolidKind::Polygon { vertices } => {
            let corners = vertices.iter().map(point).collect::<Option<Vec<V4>>>()?;
            among(&corners)?;
            SValue::Polygon(corners)
        }
        SolidKind::Pyramid { base, apex } => {
            let ring = base.iter().map(point).collect::<Option<Vec<V4>>>()?;
            let peak = point(apex)?;
            let mut faces = vec![ring.clone()];
            for (i, a) in ring.iter().enumerate() {
                faces.push(vec![ring[(i + 1) % ring.len()], *a, peak]);
            }
            let mut corners = ring;
            corners.push(peak);
            body(faces, among(&corners)?)?
        }
        SolidKind::Cube { a, b, c } => cube(point(a)?, point(b)?, point(c)?)?,
        SolidKind::BisectorPlane { a, b } => {
            let (a, b) = (point(a)?, point(b)?);
            let normal = unit(mix(1.0, b, -1.0, a))?;
            // Between opposite points no place of it is nearer than another.
            let middle = midpoint(a, b).unwrap_or_else(|| at(normal, Vec3::new(1.0, 0.0, 0.0)));
            SValue::Plane { normal, middle }
        }
        SolidKind::AngleBisector { a, vertex, b } => {
            let v = point(vertex)?;
            let sum = mix(1.0, heading(v, point(a)?)?, 1.0, heading(v, point(b)?)?);
            // Opposite arms bisect in a whole plane of directions: no single line.
            line(
                v,
                (length(sum) > RELATIVE_TOLERANCE.sqrt()).then(|| unit(sum))??,
            )
        }
        SolidKind::TangentPlane {
            sphere: s,
            point: p,
        } => {
            let ((center, radius), p) = (sphere(s)?, point(p)?);
            if (distance(center, p) - radius).abs() > PARAMETER_TOLERANCE * radius.max(1.0) {
                return None;
            }
            SValue::Plane {
                normal: heading(p, center)?,
                middle: p,
            }
        }
        SolidKind::TangentLine {
            sphere: s,
            from,
            toward,
            index,
        } => {
            let ((center, radius), from) = (sphere(s)?, point(from)?);
            let sine = radius.sin() / distance(from, center).sin();
            // From inside the sphere, or the one as large about the opposite point, nothing touches it.
            if sine.is_nan() || sine > 1.0 + PARAMETER_TOLERANCE {
                return None;
            }
            let sine = sine.min(1.0);
            let ahead = heading(from, center)?;
            let side = heading(from, point(toward)?)?;
            let side = mix(1.0, side, -dot(side, ahead), ahead);
            let side = (length(side) > RELATIVE_TOLERANCE.sqrt()).then(|| unit(side))??;
            let sine = if *index == 0 { sine } else { -sine };
            line(from, mix((1.0 - sine * sine).sqrt(), ahead, sine, side))
        }
        SolidKind::Reflect { point: p, plane: q } => {
            let (p, (normal, _)) = (point(p)?, plane(q)?);
            SValue::Point(mix(1.0, p, -2.0 * dot(p, normal), normal))
        }
        SolidKind::Rotate {
            point: p,
            axis,
            degrees,
        } => {
            let (p, (a, d, _)) = (point(p)?, straight(axis)?);
            let on = mix(dot(p, a), a, dot(p, d), d);
            let off = mix(1.0, p, -1.0, on);
            let (sin, cos) = degrees.to_radians().sin_cos();
            let turned = mix(cos, off, sin, cross(a, d, off));
            SValue::Point(mix(1.0, on, 1.0, turned))
        }
        SolidKind::Translate { point: p, from, to } => {
            // Along the line from `from` to `to`, as far as they are apart.
            let (p, a, b) = (point(p)?, point(from)?, point(to)?);
            let far = distance(a, b);
            if far <= RELATIVE_TOLERANCE {
                return Some(SValue::Point(p));
            }
            let d = heading(a, b)?;
            let (x, y) = (dot(p, a), dot(p, d));
            let (sin, cos) = far.sin_cos();
            let along = mix(x * (cos - 1.0) - y * sin, a, x * sin + y * (cos - 1.0), d);
            SValue::Point(mix(1.0, p, 1.0, along))
        }
        SolidKind::Sphere { center, through } => {
            let center = point(center)?;
            ball(center, distance(center, point(through)?))?
        }
        SolidKind::SphereRadius { center, radius } => ball(point(center)?, *radius)?,
        SolidKind::PerpLine { through, plane: p } => {
            // All perpendiculars to a plane go through its pole; there every line is one.
            let (p, (normal, _)) = (point(through)?, plane(p)?);
            line(p, beside(normal, p)?)
        }
        SolidKind::PerpPlane { through, a, b } => {
            let (p, a, b) = (point(through)?, point(a)?, point(b)?);
            heading(a, b)?;
            SValue::Plane {
                normal: unit(mix(dot(b, p), a, -dot(a, p), b))?,
                middle: p,
            }
        }
        SolidKind::LinePlane { line, plane: p } => {
            let ((a, d, span), (normal, _)) = (straight(line)?, plane(p)?);
            let (start, slope) = (dot(a, normal), dot(d, normal));
            if start.hypot(slope) <= RELATIVE_TOLERANCE {
                return None; // the line lies in the plane
            }
            // They meet in two opposite points: of a line it is the one nearer to its first point.
            let t = (-start).atan2(slope);
            let near = if t > FRAC_PI_2 {
                t - PI
            } else if t <= -FRAC_PI_2 {
                t + PI
            } else {
                t
            };
            let t = on_span(near, span).or_else(|| on_span(near + PI, span))?;
            SValue::Point(mix(t.cos(), a, t.sin(), d))
        }
        SolidKind::PlanePlane { a, b } => {
            let ((first, middle), (second, _)) = (plane(a)?, plane(b)?);
            let across = beside(second, first)?;
            // Counted from the place on it nearest to the middle of the first plane.
            let start = beside(middle, across).unwrap_or_else(|| at(first, axes(first, across).0));
            line(start, unit(cross(first, across, start))?)
        }
        SolidKind::LineSphere {
            line,
            sphere: s,
            index,
        } => {
            let ((a, d, span), (center, radius)) = (straight(line)?, sphere(s)?);
            // Along the line the cosine of the distance from the centre is `high cos(t - top)`.
            let (start, slope) = (dot(a, center), dot(d, center));
            let (high, top) = (start.hypot(slope), slope.atan2(start));
            let cosine = radius.cos() / high;
            if high <= RELATIVE_TOLERANCE || cosine.abs() > 1.0 + RELATIVE_TOLERANCE {
                return None;
            }
            let half = cosine.clamp(-1.0, 1.0).acos();
            let t = on_span(if *index == 0 { top - half } else { top + half }, span)?;
            SValue::Point(mix(t.cos(), a, t.sin(), d))
        }
        SolidKind::PlaneSphere {
            plane: p,
            sphere: s,
        } => {
            let ((normal, _), (from, radius)) = (plane(p)?, sphere(s)?);
            let foot = mix(1.0, from, -dot(from, normal), normal);
            let cosine = radius.cos() / length(foot);
            let center = unit(foot)?;
            if cosine.abs() >= 1.0 - RELATIVE_TOLERANCE {
                return None;
            }
            let (u, v) = axes(center, normal);
            SValue::Circle {
                center,
                start: at(center, u),
                side: at(center, v),
                radius: cosine.acos(),
                sweep: TAU,
                part: Part::Circle,
            }
        }
        SolidKind::PointOn { object, at: held } => SValue::Point(match *values.get(object)? {
            SValue::Straight { a, d, span, step } => {
                let t = held.x * step;
                let t = if span < TAU { t.clamp(0.0, span) } else { t };
                mix(t.cos(), a, t.sin(), d)
            }
            SValue::Plane { normal, middle } => {
                let up = space_part(seen_from(middle, normal));
                times(middle, lift(held.sub(up.scale(held.dot(up)))))
            }
            SValue::Sphere { center, radius } => {
                let way = at(center, held.normalized()?);
                mix(radius.cos(), center, radius.sin(), way)
            }
            SValue::Circle {
                center,
                start,
                side,
                radius,
                part: Part::Circle,
                ..
            } => {
                let normal = cross(center, start, side);
                let way = beside(at(center, held.normalized()?), normal)?;
                mix(radius.cos(), center, radius.sin(), way)
            }
            _ => return None,
        }),
        SolidKind::Measure { quantity, targets } => {
            let (value, anchor, degrees) = measure(*quantity, targets, values, scale)?;
            SValue::Number {
                value,
                anchor,
                degrees,
            }
        }
        _ => return None,
    })
}

/// How the places of a circle are spread, counted by the angle from the one nearest to the middle of the picture: evenly
/// in the picture, as far as it goes. So a circle needs the same number of samples however it lies.
struct Spread {
    /// How much slower its picture is gone round there than the circle itself.
    slow: f64,
    /// The angle in the picture at which it ends.
    end: f64,
    /// The angle on the circle at which it ends, `π` when all of it is seen.
    reach: f64,
}

impl Spread {
    /// For a circle whose fourth coordinate goes from `near` down to `far`; `None` when nothing of it is seen.
    fn new(near: f64, far: f64) -> Option<Self> {
        if near <= LOWEST {
            return None;
        }
        let reach = if far >= LOWEST {
            PI
        } else {
            let (middle, half) = ((near + far) / 2.0, (near - far) / 2.0);
            ((LOWEST - middle) / half).clamp(-1.0, 1.0).acos()
        };
        // A circle through the place at infinity is a straight line in the picture.
        let slow = ((1.0 + far).max(0.0) / (1.0 + near)).sqrt();
        let slow = slow.max(RELATIVE_TOLERANCE);
        Some(Self {
            slow,
            end: Self::pictured(slow, reach),
            reach,
        })
    }

    fn pictured(slow: f64, angle: f64) -> f64 {
        let (sin, cos) = (angle / 2.0).sin_cos();
        2.0 * (slow * sin).atan2(cos)
    }

    /// The angle on the circle at the share `t` of the way to where it ends.
    fn at(&self, t: f64) -> f64 {
        let (sin, cos) = (t * self.end / 2.0).sin_cos();
        2.0 * sin.atan2(self.slow * cos)
    }

    fn share(&self, angle: f64) -> f64 {
        Self::pictured(self.slow, angle) / self.end
    }
}

/// The parts of a curve that are seen, in the picture.
fn seen_curve(curve: &Curve) -> Vec<Vec<Vec3>> {
    let (size, top) = (curve.u[3].hypot(curve.v[3]), curve.v[3].atan2(curve.u[3]));
    let Some(spread) = Spread::new(curve.base[3] + size, curve.base[3] - size) else {
        return Vec::new();
    };
    // As close to each other on a piece as on the whole.
    let run = |from: f64, to: f64| -> Vec<Vec3> {
        let steps = (RUN as f64 * (to - from) / 2.0).ceil().max(1.0) as usize;
        (0..=steps)
            .map(|i| {
                let share = from + (to - from) * i as f64 / steps as f64;
                chart(curve.at(top + spread.at(share)))
            })
            .collect()
    };
    if curve.to - curve.from >= TAU {
        return vec![run(-1.0, 1.0)];
    }
    (-1..=1)
        .filter_map(|k| {
            let top = top + TAU * f64::from(k);
            let from = curve.from.max(top - spread.reach) - top;
            let to = curve.to.min(top + spread.reach) - top;
            (to > from).then(|| run(spread.share(from), spread.share(to)))
        })
        .collect()
}

/// The faces of what is seen of the sphere of radius `radius` about `center`: rings about the place on it nearest to the
/// middle of the picture.
fn seen_faces(center: V4, radius: f64) -> Vec<Vec<Vec3>> {
    let out = space_part(center);
    let (off, up) = (out.length(), center[3]);
    let m = out.normalized().unwrap_or(Vec3::new(1.0, 0.0, 0.0));
    let (sin, cos) = radius.sin_cos();
    let Some(spread) = Spread::new(up * cos + off * sin, up * cos - off * sin) else {
        return Vec::new();
    };
    // `m` stays in one plane with the `x` axis while the space turns, so the first of these stays where it is.
    let first = Vec3::new(0.0, -m.z, m.y)
        .normalized()
        .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    let second = m.cross(first);
    let around: Vec<Vec3> = (0..SECTORS)
        .map(|k| TAU * k as f64 / SECTORS as f64)
        .map(|angle| first.scale(angle.cos()).add(second.scale(angle.sin())))
        .collect();
    let rings: Vec<Vec<Vec3>> = (1..=RINGS)
        .map(|ring| {
            let (s, c) = spread.at(ring as f64 / RINGS as f64).sin_cos();
            let (along, w) = (cos * off - sin * c * up, cos * up + sin * c * off);
            let (along, out) = (m.scale(along / (1.0 + w)), sin * s / (1.0 + w));
            let place = |way: &Vec3| along.add(way.scale(out));
            around.iter().map(place).collect()
        })
        .collect();
    let tip = m.scale(cos * off - sin * up);
    let tip = chart([tip.x, tip.y, tip.z, cos * up + sin * off]);
    let whole = spread.reach == PI;
    let mut faces = Vec::with_capacity(RINGS * SECTORS);
    for (i, ring) in rings.iter().enumerate() {
        for k in 0..SECTORS {
            let next = (k + 1) % SECTORS;
            faces.push(if i == 0 {
                vec![tip, ring[k], ring[next]]
            } else if whole && i == RINGS - 1 {
                vec![rings[i - 1][k], ring[k], rings[i - 1][next]]
            } else {
                vec![rings[i - 1][k], ring[k], ring[next], rings[i - 1][next]]
            });
        }
    }
    faces
}

/// Where what is seen ends on the way between `p` and `x`, one of which is seen and the other not.
fn border(p: V4, x: V4) -> Vec3 {
    let (from, to) = if in_sight(p) { (p, x) } else { (x, p) };
    // Along it the fourth coordinate is `high cos(t - top)`.
    let way = beside(to, from).unwrap_or(from);
    let (high, top) = (from[3].hypot(way[3]), way[3].atan2(from[3]));
    let t = top + (LOWEST / high).clamp(-1.0, 1.0).acos();
    chart(mix(t.cos(), from, t.sin(), way))
}

fn in_sight(x: V4) -> bool {
    x[3] >= LOWEST
}

/// The place of a point in the picture, `None` beyond where that has dissolved.
fn seen(x: V4) -> Option<Vec3> {
    // Thousands of times on every frame, and nowhere near the place that [`chart`] takes care of.
    in_sight(x).then(|| space_part(x).scale(1.0 / (1.0 + x[3])))
}

/// The parts of a line through these places that are seen, in the picture.
fn seen_run(places: impl Iterator<Item = V4>) -> Vec<Vec<Vec3>> {
    let (mut runs, mut run) = (Vec::new(), Vec::new());
    let mut last: Option<V4> = None;
    for x in places {
        let place = seen(x);
        if let Some(p) = last.filter(|p| in_sight(*p) != place.is_some()) {
            run.push(border(p, x));
        }
        match place {
            Some(place) => run.push(place),
            None => runs.push(std::mem::take(&mut run)),
        }
        last = Some(x);
    }
    runs.push(run);
    runs.retain(|run| run.len() >= 2);
    runs
}

/// What is seen of a small flat face with these corners.
fn seen_ring(corners: &[V4]) -> Vec<Vec3> {
    let mut ring = Vec::with_capacity(corners.len() + 1);
    for (i, x) in corners.iter().enumerate() {
        let p = corners[(i + corners.len() - 1) % corners.len()];
        let place = seen(*x);
        if in_sight(p) != place.is_some() {
            ring.push(border(p, *x));
        }
        ring.extend(place);
    }
    ring
}

/// What is seen of a layer of the lines on the sphere of radius `radius` about `center`. They belong to it, so that they
/// show how it moves.
fn seen_grid(center: V4, radius: f64, turn: f64, level: u32) -> Vec<Vec<Vec3>> {
    let (sin, cos) = radius.sin_cos();
    let axis = |x, y, z| scale(turned(at(center, Vec3::new(x, y, z)), turn), sin);
    let (i, j, k) = (
        axis(1.0, 0.0, 0.0),
        axis(0.0, 1.0, 0.0),
        axis(0.0, 0.0, 1.0),
    );
    let middle = scale(turned(center, turn), cos);
    let place = |d: &Vec3| mix(1.0, mix(1.0, middle, d.x, i), 1.0, mix(d.y, j, d.z, k));
    let run = |run: &Vec<Vec3>| seen_run(run.iter().map(place));
    GRID[level as usize].iter().flat_map(run).collect()
}

/// The small faces that make up the flat triangle `a b c`.
fn triangle([a, b, c]: [V4; 3]) -> Vec<Vec<V4>> {
    let at = |i: usize, j: usize| {
        let share = |n: usize| n as f64 / DIVISIONS as f64;
        let near = mix(share(DIVISIONS - i - j), a, share(i), b);
        unit(mix(1.0, near, share(j), c)).unwrap_or(a)
    };
    let row = |i: usize| (0..=DIVISIONS - i).map(|j| at(i, j)).collect();
    let rows: Vec<Vec<V4>> = (0..=DIVISIONS).map(row).collect();
    let at = |i: usize, j: usize| rows[i][j];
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

/// The small faces between the places that `at` gives, of `DIVISIONS` by `steps`.
fn quilt(steps: usize, at: impl Fn(usize, usize) -> V4) -> Vec<Vec<V4>> {
    let row = |i: usize| (0..=steps).map(|j| at(i, j)).collect();
    let rows: Vec<Vec<V4>> = (0..=DIVISIONS).map(row).collect();
    let at = |i: usize, j: usize| rows[i][j];
    let cells = (0..DIVISIONS).flat_map(|i| (0..steps).map(move |j| (i, j)));
    cells
        .map(|(i, j)| vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)])
        .collect()
}

/// What one object is drawn as in the space turned by `turn`; empty when it is undefined or out of sight.
fn drawn(solid: &Solid, value: &SValue, turn: f64) -> Vec<Item> {
    let lines = |runs: Vec<Vec<Vec3>>, opacity: f64| {
        (!runs.is_empty()).then(|| item(solid, ItemKind::Polyline { runs }, opacity))
    };
    // Of a face only its corners are turned, before it is cut into these.
    let filled = |faces: Vec<Vec<V4>>| {
        let rings = faces.iter().map(|face| seen_ring(face));
        rings
            .filter(|ring| ring.len() >= 3)
            .map(|ring| item(solid, ItemKind::Polygon { ring }, FACE_OPACITY))
            .collect::<Vec<Item>>()
    };
    let outline = |curves: &mut dyn Iterator<Item = Curve>| {
        let runs = curves.flat_map(|curve| seen_curve(&curve.turned(turn)));
        lines(runs.collect(), 1.0)
    };
    let surface = |center: V4, radius: f64, opacity: f64, levels: u32| {
        let faces = seen_faces(turned(center, turn), radius);
        let faces = faces.into_iter();
        let mut out: Vec<Item> = faces
            .map(|ring| item(solid, ItemKind::Polygon { ring }, opacity))
            .collect();
        out.extend((0..=levels).filter_map(|level| {
            let grid = lines(seen_grid(center, radius, turn, level), GRID_OPACITY)?;
            Some(Item {
                detail: level as u8,
                ..grid
            })
        }));
        out
    };
    match *value {
        SValue::Point(p) => seen(turned(p, turn))
            .map(|position| {
                let mut point = item(solid, ItemKind::Point { position }, 1.0);
                if point.label.is_none() {
                    point.label = Some(format!("P{}", solid.id));
                }
                point
            })
            .into_iter()
            .collect(),
        SValue::Circle {
            center,
            start,
            side: beside,
            radius,
            sweep,
            part: Part::Sector,
        } => {
            let steps = (sweep / TAU * SECTORS as f64).ceil().max(8.0) as usize;
            let [middle, x, y] = [center, start, beside].map(|p| turned(p, turn));
            let mut out = filled(quilt(steps, |i, j| {
                let out = radius * i as f64 / DIVISIONS as f64;
                round(middle, out, [x, y], sweep * j as f64 / steps as f64)
            }));
            let arm = |t: f64| side(center, round(center, radius, [start, beside], t));
            let curves = [arm(0.0), value.curve(), arm(sweep)];
            out.extend(outline(&mut curves.into_iter().flatten()));
            out
        }
        SValue::Straight { .. } | SValue::Circle { .. } => outline(&mut value.curve().into_iter())
            .into_iter()
            .collect(),
        SValue::Polygon(ref corners) => {
            let seen: Vec<V4> = corners.iter().map(|p| turned(*p, turn)).collect();
            let mut out = filled(fan(&seen).flat_map(triangle).collect());
            let next = corners.iter().cycle().skip(1);
            let mut sides = corners.iter().zip(next).filter_map(|(a, b)| side(*a, *b));
            out.extend(outline(&mut sides));
            out
        }
        SValue::Body { ref faces, .. } => {
            let mut out = Vec::new();
            let mut edges: Vec<(V4, V4)> = Vec::new();
            for (number, face) in faces.iter().enumerate() {
                let seen: Vec<V4> = face.iter().map(|p| turned(*p, turn)).collect();
                // Four corners are those of a cube, or the base of a pyramid, which need not be flat nor convex.
                let mut pieces = filled(match (seen.as_slice(), faces.len()) {
                    (&[a, b, c, d], 6) => quilt(DIVISIONS, |i, j| {
                        let share = |n: usize| n as f64 / DIVISIONS as f64;
                        let across = |p: V4, q: V4| mix(1.0 - share(i), p, share(i), q);
                        let place = mix(1.0 - share(j), across(a, b), share(j), across(d, c));
                        unit(place).unwrap_or(a)
                    }),
                    _ => fan(&seen).flat_map(triangle).collect(),
                });
                // Each side is a sphere of its own, and is lit as one.
                pieces
                    .iter_mut()
                    .for_each(|piece| piece.label = Some(format!("side {number}")));
                out.extend(pieces);
                for (a, b) in face.iter().zip(face.iter().cycle().skip(1)) {
                    // An edge belongs to two faces.
                    if !edges.contains(&(*a, *b)) && !edges.contains(&(*b, *a)) {
                        edges.push((*a, *b));
                    }
                }
            }
            out.extend(outline(
                &mut edges.into_iter().filter_map(|(a, b)| side(a, b)),
            ));
            out
        }
        SValue::Plane { normal, .. } => surface(normal, FRAC_PI_2, PLANE_OPACITY, 0),
        SValue::Sphere { center, radius } => surface(center, radius, SPHERE_OPACITY, GRID_LEVELS),
        SValue::Number {
            value,
            anchor,
            degrees,
        } => seen(turned(anchor, turn))
            .map(|position| {
                let mut text = item(solid, ItemKind::Label { position }, 1.0);
                let unit = if degrees { "°" } else { "" };
                text.label = Some(format!("{}{unit}", crate::solid::label_number(value)));
                text
            })
            .into_iter()
            .collect(),
    }
}

/// Where the viewing ray meets the picture of the sphere of radius `radius` about `center`, or the place on it nearest to
/// a ray that passes by it.
fn hit(center: V4, radius: f64, eye: Vec3, look: Vec3) -> Option<V4> {
    // The picture is the sphere or plane `a |p|² - 2 n · p + c = 0`.
    let (n, cosine) = (space_part(center), radius.cos());
    let (a, c) = (cosine + center[3], cosine - center[3]);
    let half = a * eye.dot(look) - n.dot(look);
    let start = a * eye.dot(eye) - 2.0 * n.dot(eye) + c;
    let square = half * half - a * start;
    if square < 0.0 {
        let middle = n.scale(1.0 / a);
        let by = eye.sub(look.scale(half / a)).sub(middle).normalized()?;
        let p = lift(middle.add(by.scale(radius.sin() / a.abs())));
        return in_sight(p).then_some(p);
    }
    let q = -(half + square.sqrt().copysign(half));
    [q / a, start / q]
        .into_iter()
        .filter(|s| s.is_finite() && *s >= 0.0)
        .map(|s| (s, lift(eye.add(look.scale(s)))))
        .filter(|(_, p)| in_sight(*p))
        .min_by(|p, q| p.0.total_cmp(&q.0))
        .map(|(_, p)| p)
}

/// How far along the curve, as it is seen, the viewing ray comes nearest to it.
fn nearest(curve: &Curve, eye: Vec3, look: Vec3) -> Option<f64> {
    let gap = |t: f64| {
        seen(curve.at(t)).map_or(f64::INFINITY, |p| {
            let off = p.sub(eye);
            off.sub(look.scale(off.dot(look))).length()
        })
    };
    let steps = 400;
    let step = (curve.to - curve.from) / f64::from(steps);
    let best = (0..=steps)
        .map(|i| curve.from + step * f64::from(i))
        .map(|t| (t, gap(t)))
        .filter(|(_, gap)| gap.is_finite())
        .min_by(|x, y| x.1.total_cmp(&y.1))?
        .0;
    let (mut low, mut high) = ((best - step).max(curve.from), (best + step).min(curve.to));
    for _ in 0..80 {
        let third = (high - low) / 3.0;
        if gap(low + third) < gap(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    Some((low + high) / 2.0)
}

/// Where on the object a point held there goes, for the viewing ray from `eye` along `look` in the picture turned by
/// `turn`: what [`SolidKind::PointOn`] keeps as `at`.
fn held(host: &SValue, eye: Vec3, look: Vec3, turn: f64) -> Option<Vec3> {
    let look = look.normalized()?;
    let found = |center: V4, radius: f64| {
        hit(turned(center, turn), radius, eye, look).map(|x| turned(x, -turn))
    };
    match *host {
        SValue::Straight { step, .. } => {
            let t = nearest(&host.curve()?.turned(turn), eye, look)?;
            Some(Vec3::new(t / step, 0.0, 0.0))
        }
        SValue::Circle {
            center,
            start,
            side,
            part: Part::Circle,
            ..
        } => {
            let (sin, cos) = nearest(&host.curve()?.turned(turn), eye, look)?.sin_cos();
            Some(space_part(seen_from(center, mix(cos, start, sin, side))))
        }
        SValue::Plane { normal, middle } => {
            Some(chart(seen_from(middle, found(normal, FRAC_PI_2)?)))
        }
        SValue::Sphere { center, radius } => {
            space_part(seen_from(center, found(center, radius)?)).normalized()
        }
        _ => None,
    }
}

impl Construction {
    /// Whether this is a spherical document shown as space rather than as the globe.
    pub fn is_sphere_space(&self) -> bool {
        self.geometry.family == GeometryFamily::Spherical && self.geometry.space
    }

    /// The same spherical document as space, or as the globe. The 2D figure is on both; objects of the space are in the way
    /// of the globe, and with `remove` they are deleted instead.
    pub(crate) fn as_sphere_space(
        &self,
        space: bool,
        remove: bool,
    ) -> Result<Result<Self, Blockers>, GeometryError> {
        if self.geometry.family != GeometryFamily::Spherical {
            return Err(GeometryError::InvalidProject(
                "only a spherical document is a globe or a space".into(),
            ));
        }
        let mut out = self.clone();
        if space != self.geometry.space && !self.solids.is_empty() {
            if !remove {
                return Ok(Err(Blockers {
                    solids: self.solids.iter().map(|s| s.id).collect(),
                    ..Blockers::default()
                }));
            }
            out.solids.clear();
        }
        out.geometry.space = space;
        out.validate()?;
        Ok(Ok(out))
    }

    fn sphere_values(&self) -> HashMap<SolidId, SValue> {
        values(&self.solids, self.length_scale())
    }

    pub(crate) fn sphere_solved(&self) -> Solved {
        Solved {
            values: self.sphere_values(),
            scale: self.length_scale(),
        }
    }

    /// The 3D objects that are defined now.
    pub(crate) fn sphere_there(&self) -> BTreeSet<SolidId> {
        self.sphere_values().into_keys().collect()
    }

    /// The objects of the space turned by the angle `turn` about its middle, a rotation that brings the far half near.
    pub fn sphere_solid_items(&self, turn: f64) -> Vec<Item> {
        let values = self.sphere_values();
        self.solids
            .iter()
            .filter_map(|solid| Some((solid, values.get(&solid.id)?)))
            .flat_map(|(solid, value)| drawn(solid, value, turn))
            .collect()
    }

    /// The 2D figure and the net of the globe, which are the plane `z = 0` of the space, turned with it. The ids of the
    /// figure are [`PLANE_FIGURE`] more than those of its objects.
    pub fn sphere_plane_items(&self, turn: f64) -> Vec<Item> {
        // Not all of it lies quite on the globe: a chord goes through it.
        let place = |p: &Vec3| {
            let size = p.length();
            turned([p.x / size, p.y / size, 0.0, p.z / size], turn)
        };
        let shown = |kind: ItemKind| {
            Some(match kind {
                ItemKind::Point { position } => ItemKind::Point {
                    position: seen(place(&position))?,
                },
                ItemKind::Label { position } => ItemKind::Label {
                    position: seen(place(&position))?,
                },
                ItemKind::Polyline { runs } => {
                    let run = |run: &Vec<Vec3>| seen_run(run.iter().map(place));
                    let runs: Vec<_> = runs.iter().flat_map(run).collect();
                    (!runs.is_empty()).then_some(ItemKind::Polyline { runs })?
                }
                ItemKind::Polygon { ring } => {
                    let corners: Vec<V4> = ring.iter().map(place).collect();
                    let ring = seen_ring(&corners);
                    (ring.len() >= 3).then_some(ItemKind::Polygon { ring })?
                }
                ItemKind::Cone { .. } => return None,
            })
        };
        self.spherical_items()
            .into_iter()
            .filter_map(|item| {
                Some(Item {
                    id: item.id.map(|id| id.wrapping_add(PLANE_FIGURE)),
                    kind: shown(item.kind)?,
                    ..item
                })
            })
            .collect()
    }

    /// Where a point of the space turned by `turn` is seen; `None` when it is out of sight.
    pub fn sphere_point_seen(&self, id: SolidId, turn: f64) -> Option<Vec3> {
        match self.sphere_values().get(&id)? {
            SValue::Point(p) => seen(turned(*p, turn)),
            _ => None,
        }
    }

    /// The place the document keeps for what is seen at `p` in the space turned by `turn`.
    pub fn sphere_space_kept(p: Vec3, turn: f64) -> Vec3 {
        chart(turned(lift(p), -turn))
    }

    /// Where such a place is seen in the space turned by `turn`; `None` when it is out of sight.
    pub fn sphere_space_seen(p: Vec3, turn: f64) -> Option<Vec3> {
        seen(turned(lift(p), turn))
    }

    /// The distances from the middle of the picture between which the space dissolves, since it has no end.
    pub fn sphere_space_fade(&self) -> Option<(f64, f64)> {
        self.is_sphere_space().then_some(FADE)
    }

    /// Whether the newest 3D object is defined.
    pub(crate) fn check_newest_sphere_solid(&self) -> Result<(), GeometryError> {
        let refused = |message: &str| Err(GeometryError::Refused(message.into()));
        let Some(solid) = self.solids.last() else {
            return Ok(());
        };
        match &solid.kind {
            kind if supports(kind) => {}
            SolidKind::SphereRadius { .. } => {
                return refused(
                    "The radius of a sphere here is less than half the length of a line, which is the largest distance",
                )
            }
            _ => return refused("This 3D object is not available in spherical space"),
        }
        let values = self.sphere_values();
        if values.contains_key(&solid.id) {
            return Ok(());
        }
        match &solid.kind {
            SolidKind::Midpoint { a, b }
            | SolidKind::Segment { a, b }
            | SolidKind::Line { a, b } => match (values.get(a), values.get(b)) {
                (Some(SValue::Point(a)), Some(SValue::Point(b))) if dot(*a, *b) < 0.0 => {
                    refused("These points are opposite each other: many lines join them")
                }
                _ => Err(GeometryError::DegenerateDefinition),
            },
            SolidKind::PlanePlane { .. } => refused("These planes are the same"),
            SolidKind::Polygon { .. } | SolidKind::Pyramid { .. } => refused(
                "These corners are too far apart: a figure here has to fit into half of the space",
            ),
            SolidKind::Cube { a, b, .. } => match (values.get(a), values.get(b)) {
                (Some(SValue::Point(a)), Some(SValue::Point(b))) if 3.0 * dot(*a, *b) <= 1.0 => {
                    refused("This edge is too long: a cube here fills half of the space when its edges span 70.5°")
                }
                _ => Err(GeometryError::DegenerateDefinition),
            },
            _ => Err(GeometryError::DegenerateDefinition),
        }
    }

    pub(crate) fn sphere_solid_points(&self) -> HashMap<SolidId, Vec3> {
        let solved = self.sphere_solved();
        self.solids
            .iter()
            .filter_map(|s| Some((s.id, solved.point(s.id)?)))
            .collect()
    }

    /// Where on `object` a point held there goes for the viewing ray from `eye` along `look`, in the picture turned by
    /// `turn`.
    pub(crate) fn sphere_held_at(
        &self,
        object: SolidId,
        eye: Vec3,
        look: Vec3,
        turn: f64,
    ) -> Option<Vec3> {
        held(self.sphere_values().get(&object)?, eye, look, turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::GeometryFamily;
    use crate::History;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    /// A spherical document shown as space, with these points.
    fn with(points: &[Vec3]) -> (Construction, Vec<SolidId>) {
        let mut c = Construction::new_spherical();
        c.geometry.space = true;
        let ids = points.iter().map(|p| c.add_solid_point(*p).unwrap());
        let ids = ids.collect();
        (c, ids)
    }

    /// Places all over the space, the same every time.
    fn scattered(count: usize) -> Vec<V4> {
        let mut seed = 7_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as f64 / f64::from(1_u32 << 30) - 1.0
        };
        let mut out = Vec::new();
        while out.len() < count {
            let x = [next(), next(), next(), next()];
            if (0.1..1.0).contains(&length(x)) {
                out.push(unit(x).unwrap());
            }
        }
        out
    }

    fn number(c: &Construction, quantity: SolidQuantity, targets: &[SolidId]) -> f64 {
        c.sphere_solved().measure(quantity, targets).unwrap().0
    }

    fn value(c: &Construction, id: SolidId) -> SValue {
        c.sphere_values()[&id].clone()
    }

    fn place(c: &Construction, id: SolidId) -> V4 {
        match value(c, id) {
            SValue::Point(p) => p,
            _ => panic!("not a point"),
        }
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn close(a: V4, b: V4) -> bool {
        length(mix(1.0, a, -1.0, b)) < 1e-9
    }

    fn places(kind: &ItemKind) -> Vec<Vec3> {
        match kind {
            ItemKind::Point { position } | ItemKind::Label { position } => vec![*position],
            ItemKind::Polyline { runs } => runs.concat(),
            ItemKind::Polygon { ring } => ring.clone(),
            ItemKind::Cone { tip, .. } => vec![*tip],
        }
    }

    #[test]
    fn the_largest_distance_is_pi_and_distances_are_those_of_a_metric() {
        let points = scattered(24);
        for a in &points {
            assert!(near(distance(*a, scale(*a, -1.0)), PI));
            assert!(distance(*a, *a) == 0.0);
            for b in &points {
                let ab = distance(*a, *b);
                assert!((0.0..=PI).contains(&ab));
                assert!(near(ab, distance(*b, *a)));
                assert!(near(ab.cos(), dot(*a, *b)));
                for c in &points {
                    assert!(ab <= distance(*a, *c) + distance(*c, *b) + 1e-12);
                }
            }
        }
    }

    #[test]
    fn every_place_has_its_image_and_comes_back_from_it() {
        for x in scattered(50) {
            assert!(close(lift(chart(x)), x));
        }
        // The far half as well, as near to the place opposite the origin as the numbers go.
        for p in [
            v(1.0e3, 0.0, 0.0),
            v(-3.0e5, 2.0e5, 1.0),
            v(0.0, 1.0e8, -4.0e7),
        ] {
            assert!(chart(lift(p)).sub(p).length() <= 1e-9 * p.length());
        }
        assert!(!chart([0.0, 0.0, 0.0, -1.0]).is_valid());
    }

    #[test]
    fn planes_always_meet_in_a_line_and_lines_seldom_meet() {
        let points: Vec<Vec3> = scattered(12).into_iter().map(chart).collect();
        let (mut c, p) = with(&points);
        let mut plane = |i: usize| {
            let (a, b, c3) = (p[i], p[i + 1], p[i + 2]);
            c.add_solid(SolidKind::Plane { a, b, c: c3 }).unwrap()
        };
        let planes: Vec<SolidId> = [0, 3, 6, 9].map(&mut plane).to_vec();
        for (i, a) in planes.iter().enumerate() {
            for b in &planes[i + 1..] {
                let both = SolidKind::PlanePlane { a: *a, b: *b };
                let both = c.add_solid(both).unwrap();
                let line = value(&c, both).curve().unwrap();
                assert!(line.to == TAU);
                for id in [a, b] {
                    let SValue::Plane { normal, middle } = value(&c, *id) else {
                        panic!("a plane");
                    };
                    assert!(near(dot(normal, middle), 0.0));
                    for t in 0..12 {
                        let x = line.at(f64::from(t) * 0.55);
                        assert!(near(length(x), 1.0));
                        assert!(near(distance(x, normal), FRAC_PI_2));
                    }
                }
            }
        }
        // Two lines are apart by the same least distance on both sides, which is 0 only when their planes are one.
        let mut line = |i: usize| {
            let kind = SolidKind::Line {
                a: p[i],
                b: p[i + 1],
            };
            c.add_solid(kind).unwrap()
        };
        let lines = [line(0), line(2), line(4)].map(|id| value(&c, id).curve().unwrap());
        for (one, other) in [(0, 1), (0, 2), (1, 2)] {
            let (one, other) = (lines[one], lines[other]);
            let all = || (0..360).map(|i| TAU * f64::from(i) / 360.0);
            let least = all()
                .flat_map(|s| all().map(move |t| (s, t)))
                .map(|(s, t)| distance(one.at(s), other.at(t)))
                .fold(PI, f64::min);
            assert!(least > 0.02, "{least}");
        }
        let same = SolidKind::PlanePlane {
            a: planes[0],
            b: planes[0],
        };
        assert!(c.add_solid(same).is_err());
    }

    #[test]
    fn a_line_closes_after_a_whole_turn() {
        let (mut c, p) = with(&[v(0.3, 0.1, 0.0), v(-0.2, 0.9, 0.4)]);
        let (a, b) = (p[0], p[1]);
        let line = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let curve = value(&c, line).curve().unwrap();
        let start = place(&c, a);
        assert!(close(curve.at(0.0), start) && close(curve.at(TAU), start));
        assert!(close(curve.at(PI), scale(start, -1.0)));
        assert!(near(number(&c, SolidQuantity::Length, &[line]), TAU));
        // Its picture is one closed curve when all of it is in sight.
        let runs = seen_curve(&curve);
        assert_eq!(runs.len(), 1);
        assert!(runs[0][0].sub(runs[0][RUN]).length() < 1e-9);
        // A point held on it goes round it, once for every `2π` of its length.
        let step = distance(start, place(&c, b));
        let at = |turns: f64| v(0.3 + turns * TAU / step, 0.0, 0.0);
        let held = [0.0, 1.0, -2.0].map(|turns| {
            let kind = SolidKind::PointOn {
                object: line,
                at: at(turns),
            };
            let id = c.add_solid(kind).unwrap();
            place(&c, id)
        });
        assert!(close(held[0], held[1]) && close(held[0], held[2]));
    }

    #[test]
    fn a_turn_changes_no_distance_and_no_angle() {
        let points = scattered(12);
        for turn in [0.4, -1.3, PI, 5.0] {
            for w in points.windows(3) {
                let [a, b, c] = [w[0], w[1], w[2]].map(|x| turned(x, turn));
                assert!(near(length(a), 1.0));
                assert!(near(distance(a, b), distance(w[0], w[1])));
                let (now, was) = (angle(a, b, c).unwrap(), angle(w[0], w[1], w[2]).unwrap());
                assert!(near(now, was));
                assert!(close(turned(a, -turn), w[0]));
            }
        }
        for x in points {
            assert!(close(turned(x, TAU), x));
        }
        // Half a turn brings what is opposite the origin there.
        assert!(chart(turned([0.0, 0.0, 0.0, -1.0], PI)).length() < 1e-12);
        // The plane of the 2D figure turns within itself.
        assert!(turned(lift(v(0.7, -2.0, 0.0)), 1.1)[2] == 0.0);
    }

    #[test]
    fn angles_are_seen_as_they_are() {
        let points = scattered(30);
        for w in points.windows(3) {
            let (from, a, b) = (w[0], w[1], w[2]);
            let step = 1e-5;
            // The directions of two lines through `from` in the picture.
            let way = |to: V4| {
                let d = heading(from, to).unwrap();
                let there = |t: f64| chart(mix(t.cos(), from, t.sin(), d));
                there(step).sub(there(-step))
            };
            let (p, q) = (way(a), way(b));
            let seen = p.cross(q).length().atan2(p.dot(q));
            assert!((seen - angle(a, from, b).unwrap()).abs() < 1e-6);
            // Every direction is drawn as much larger as any other.
            assert!((p.length() / q.length() - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_very_small_figure_is_as_in_flat_space() {
        // The picture is half as large as the space at its middle.
        let small = 1e-4;
        let flat = [
            v(1.0, 2.0, 0.5),
            v(-1.5, 0.5, 1.0),
            v(0.3, -1.0, 2.0),
            v(0.5, 0.4, -1.2),
        ];
        let (mut c, p) = with(&flat.map(|q| q.scale(small / 2.0)));
        let mut e = Construction::new();
        let q = flat.map(|q| e.add_solid_point(q).unwrap());
        let same = |x: f64, y: f64| (x - y).abs() < 1e-6 * y.abs().max(1.0);
        for (i, j) in [(0, 1), (1, 2), (0, 3)] {
            let d = number(&c, SolidQuantity::Distance, &[p[i], p[j]]);
            assert!(same(d / small, flat[i].sub(flat[j]).length()));
        }
        let angle = number(&c, SolidQuantity::Angle, &[p[0], p[1], p[2]]);
        let (u, w) = (flat[0].sub(flat[1]), flat[2].sub(flat[1]));
        assert!(same(
            angle,
            u.cross(w).length().atan2(u.dot(w)).to_degrees()
        ));
        let build = |c: &mut Construction, p: &[SolidId]| {
            let plane = SolidKind::Plane {
                a: p[0],
                b: p[1],
                c: p[2],
            };
            let plane = c.add_solid(plane).unwrap();
            let (a, b, d) = (p[0], p[1], p[2]);
            let through = p[3];
            let line = c.add_solid(SolidKind::PerpLine { through, plane });
            let line = line.unwrap();
            let foot = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
            let (center, through) = (p[3], p[1]);
            let sphere = c.add_solid(SolidKind::Sphere { center, through });
            let sphere = sphere.unwrap();
            let circle = c.add_solid(SolidKind::PlaneSphere { plane, sphere });
            let across = SolidKind::Line { a: p[1], b: p[2] };
            let across = c.add_solid(across).unwrap();
            let hits = [0, 1].map(|index| {
                let kind = SolidKind::LineSphere {
                    line: across,
                    sphere,
                    index,
                };
                c.add_solid(kind).unwrap()
            });
            let circle = circle.unwrap();
            let base = p[..3].to_vec();
            let solids = [
                SolidKind::Circle { a, b, c: d },
                SolidKind::Polygon {
                    vertices: base.clone(),
                },
                SolidKind::Pyramid { base, apex: p[3] },
                SolidKind::Cube { a, b, c: d },
            ];
            let solids = solids.map(|kind| c.add_solid(kind).unwrap());
            (foot, circle, hits, sphere, solids)
        };
        let curved = build(&mut c, &p);
        let plain = build(&mut e, &q);
        let pairs = [
            (curved.0, plain.0),
            (curved.2[0], plain.2[0]),
            (curved.2[1], plain.2[1]),
        ];
        for (now, was) in pairs {
            let now = c.solid_point(now).unwrap().scale(2.0 / small);
            assert!(now.sub(e.solid_point(was).unwrap()).length() < 1e-5);
        }
        let of = |quantity: SolidQuantity, now: SolidId, was: SolidId, power: i32| {
            let flat = e.solved_solids().measure(quantity, &[was]).unwrap();
            same(number(&c, quantity, &[now]) / small.powi(power), flat)
        };
        assert!(of(SolidQuantity::Radius, curved.1, plain.1, 1));
        assert!(of(SolidQuantity::Length, curved.1, plain.1, 1));
        assert!(of(SolidQuantity::Area, curved.3, plain.3, 2));
        use SolidQuantity::{Area, Length, Perimeter, Volume};
        let check = |i: usize, quantity: SolidQuantity, power: i32| {
            let (now, was) = (curved.4[i], plain.4[i]);
            assert!(of(quantity, now, was, power), "{i} {quantity:?}");
        };
        check(0, Length, 1);
        check(1, Area, 2);
        check(1, Perimeter, 1);
        check(2, Area, 2);
        check(2, Volume, 3);
        check(3, Area, 2);
        check(3, Volume, 3);
    }

    #[test]
    fn nothing_drawn_is_ever_infinite() {
        // Lines, planes and spheres through the place opposite the origin, and points next to it.
        let (mut c, p) = with(&[
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
            v(0.0, 0.0, 1.0),
            v(0.0, 9.0e8, 0.0),
            v(-4.0, 0.0, 0.0),
        ]);
        let (o, a, b, d) = (p[0], p[1], p[2], p[3]);
        let kinds = [
            SolidKind::Line { a: o, b: a },
            SolidKind::Line { a: o, b },
            SolidKind::Segment { a: p[5], b: a },
            SolidKind::Segment { a: p[4], b: d },
            SolidKind::Plane { a: o, b: a, c: b },
            SolidKind::Plane { a: o, b, c: d },
            SolidKind::Plane { a, b, c: d },
            SolidKind::SphereRadius {
                center: a,
                radius: FRAC_PI_2,
            },
            SolidKind::SphereRadius {
                center: p[4],
                radius: 1e-3,
            },
            SolidKind::SphereRadius {
                center: o,
                radius: PI - 1e-6,
            },
            SolidKind::Pyramid {
                base: vec![p[5], a, b],
                apex: d,
            },
            SolidKind::Polygon {
                vertices: vec![p[4], b, d],
            },
            SolidKind::Sector {
                center: p[4],
                start: a,
                end: d,
            },
            SolidKind::Circle { a, b, c: p[5] },
            SolidKind::Measure {
                quantity: SolidQuantity::Distance,
                targets: vec![o, p[4]],
            },
        ];
        for kind in kinds {
            c.add_solid(kind).unwrap();
        }
        let plane = p[5] + 5;
        let sphere = p[5] + 8;
        c.add_solid(SolidKind::PlaneSphere { plane, sphere })
            .unwrap();
        c.add_point(crate::Vec2::new(0.3, 0.4)).unwrap();
        let far = c.add_point(crate::Vec2::new(-0.5, 0.0)).unwrap();
        c.add_line(crate::ObjectId(1), far).unwrap();
        let reach = FADE.1 * (1.0 + PARAMETER_TOLERANCE);
        // Every multiple of a quarter turn among them.
        for k in 0..=240 {
            let turn = TAU * f64::from(k) / 240.0;
            let mut items = c.sphere_solid_items(turn);
            items.extend(c.sphere_plane_items(turn));
            assert!(!items.is_empty());
            for item in &items {
                let drawn = places(&item.kind);
                assert!(drawn.iter().all(|p| p.length().is_finite()));
                let far = drawn.iter().map(|p| p.length()).fold(0.0, f64::max);
                assert!(far <= reach, "{far} {k} {:?}", item.id);
                if let ItemKind::Polyline { runs } = &item.kind {
                    // No line crosses the picture from one place far out to another. The longest step of a grid is 1.3.
                    let jump = |w: &[Vec3]| w[0].sub(w[1]).length() > 2.0;
                    assert!(!runs.iter().any(|run| run.windows(2).any(jump)));
                }
            }
        }
    }

    #[test]
    fn the_sides_of_a_solid_are_seen_from_outside_the_same_way_round() {
        let (mut c, p) = with(&[
            v(0.1, -0.3, 0.2),
            v(0.5, 0.1, -0.1),
            v(-0.3, 0.4, 0.0),
            v(0.1, 0.2, -0.7),
        ]);
        let [a, b, d] = [p[0], p[1], p[2]];
        let cube = SolidKind::Cube { a, b, c: d };
        for solid in [(cube, 6), (pyramid(&p), 4)] {
            // Not so far round that the place at infinity comes to lie in it: then it is all there is but the hole.
            let id = c.add_solid(solid.0).unwrap();
            for turn in [0.0, 0.4, 1.0, 5.0, 5.5] {
                let items = c.sphere_solid_items(turn);
                let mut size = 0.0;
                let mut sides = std::collections::HashSet::new();
                for item in items.iter().filter(|item| item.id == Some(id)) {
                    if let ItemKind::Polygon { ring } = &item.kind {
                        for i in 1..ring.len() - 1 {
                            size += ring[0].dot(ring[i].cross(ring[i + 1]));
                        }
                        sides.insert(item.label.clone());
                    }
                }
                assert!(size > 0.0 && sides.len() == solid.1, "{turn} {size}");
            }
        }
    }

    #[test]
    fn what_is_drawn_lies_on_what_it_shows() {
        let (mut c, p) = with(&[v(0.4, 0.2, -0.3), v(-0.6, 0.8, 0.1), v(0.2, -0.5, 1.4)]);
        let (a, b, d) = (p[0], p[1], p[2]);
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let spheres = [0.3, 1.0, 2.4].map(|radius| {
            let kind = SolidKind::SphereRadius { center: b, radius };
            c.add_solid(kind).unwrap()
        });
        let line = c.add_solid(SolidKind::Line { a, b: d }).unwrap();
        for turn in [0.0, 0.7, 2.0, PI, 4.4] {
            let items = c.sphere_solid_items(turn);
            let of = |id: SolidId| {
                let mine = items.iter().filter(move |item| item.id == Some(id));
                mine.flat_map(|item| places(&item.kind))
                    .filter(|p| p.length() < FADE.1 - 0.2)
                    .map(|p| lift(Construction::sphere_space_kept(p, turn)))
                    .collect::<Vec<_>>()
            };
            let SValue::Plane { normal, .. } = value(&c, plane) else {
                panic!("a plane");
            };
            let on_plane = |x: &V4| (distance(*x, normal) - FRAC_PI_2).abs() < 1e-3;
            assert!(of(plane).iter().all(on_plane));
            for id in spheres {
                let SValue::Sphere { center, radius } = value(&c, id) else {
                    panic!("a sphere");
                };
                let on = |x: &V4| (distance(*x, center) - radius).abs() < 1e-3;
                assert!(of(id).iter().all(on));
            }
            let SValue::Straight { a, d, .. } = value(&c, line) else {
                panic!("a line");
            };
            let on = |x: &V4| near(dot(*x, a).hypot(dot(*x, d)), 1.0);
            assert!(!of(line).is_empty() && of(line).iter().all(on));
        }
    }

    #[test]
    fn the_largest_sphere_is_a_plane() {
        let (mut c, p) = with(&[v(0.2, 0.5, -0.4), v(0.1, 0.0, 0.0)]);
        let center = p[0];
        let half = c
            .add_solid(SolidKind::SphereRadius {
                center,
                radius: FRAC_PI_2,
            })
            .unwrap();
        // Three points held on it make the plane it is.
        let on = [v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.3), v(-0.2, 0.4, 1.0)].map(|at| {
            c.add_solid(SolidKind::PointOn { object: half, at })
                .unwrap()
        });
        let [a, b, d] = on;
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let SValue::Plane { normal, .. } = value(&c, plane) else {
            panic!("a plane");
        };
        assert!(near(dot(normal, place(&c, center)).abs(), 1.0));
        // Of all spheres it has the largest area, and half of the space inside.
        let area = number(&c, SolidQuantity::Area, &[half]);
        assert!(near(area, 4.0 * PI));
        assert!(near(number(&c, SolidQuantity::Volume, &[half]), PI * PI));
        for radius in [1.2, 1.9] {
            let id = c.add_solid(SolidKind::SphereRadius { center, radius });
            assert!(number(&c, SolidQuantity::Area, &[id.unwrap()]) < area);
        }
        // So a plane and it meet in a line's length, wherever the plane is not the same.
        let across = SolidKind::Plane { a, b, c: p[1] };
        let across = c.add_solid(across).unwrap();
        let circle = c.add_solid(SolidKind::PlaneSphere {
            plane: across,
            sphere: half,
        });
        assert!(near(
            number(&c, SolidQuantity::Length, &[circle.unwrap()]),
            TAU
        ));
    }

    #[test]
    fn a_ball_holds_what_its_spheres_sweep() {
        // The volume grows by the area of the sphere, and that of the whole space is `2π²`.
        let steps = 2000;
        for r in [0.3, FRAC_PI_2, 2.5, PI] {
            let h = r / f64::from(steps);
            let area = |x: f64| 4.0 * PI * x.sin().powi(2);
            let sum: f64 = (0..steps).map(|i| h * area((f64::from(i) + 0.5) * h)).sum();
            assert!((ball_volume(r) - sum).abs() < 1e-5);
        }
        assert!(near(ball_volume(PI), 2.0 * PI * PI));
        // The sphere that is all but the point opposite its centre.
        let (c, p) = with(&[v(0.1, 0.2, 0.3)]);
        let mut c = c;
        for radius in [0.0, PI, 3.5, -1.0] {
            let kind = SolidKind::SphereRadius {
                center: p[0],
                radius,
            };
            assert!(c.add_solid(kind).is_err());
        }
    }

    #[test]
    fn perpendiculars_and_intersections_are_where_they_should_be() {
        let points: Vec<Vec3> = scattered(5).into_iter().map(chart).collect();
        let (mut c, p) = with(&points);
        let plane = SolidKind::Plane {
            a: p[0],
            b: p[1],
            c: p[2],
        };
        let plane = c.add_solid(plane).unwrap();
        let through = p[3];
        let line = c.add_solid(SolidKind::PerpLine { through, plane }).unwrap();
        let foot = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
        let there = place(&c, foot);
        let SValue::Plane { normal, .. } = value(&c, plane) else {
            panic!("a plane");
        };
        assert!(near(distance(there, normal), FRAC_PI_2));
        // The nearer of the two feet, and no place of the plane is nearer.
        let away = distance(there, place(&c, through));
        assert!(away <= FRAC_PI_2);
        assert!(near(away, (dot(place(&c, through), normal)).abs().asin()));
        // The right angle at the foot.
        for corner in [p[0], p[1], p[2]] {
            let right = number(&c, SolidQuantity::Angle, &[corner, foot, through]);
            assert!(near(right, 90.0));
        }
        let (a, b) = (p[0], p[1]);
        let upright = SolidKind::PerpPlane { through, a, b };
        let upright = c.add_solid(upright).unwrap();
        let along = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let cut = SolidKind::LinePlane {
            line: along,
            plane: upright,
        };
        let cut = c.add_solid(cut).unwrap();
        let right = number(&c, SolidQuantity::Angle, &[through, cut, a]);
        assert!(near(right, 90.0));
        // A segment meets a plane only between its ends.
        let segment = c.add_solid(SolidKind::Segment {
            a: through,
            b: foot,
        });
        let segment = segment.unwrap();
        let m = SolidKind::Midpoint {
            a: through,
            b: foot,
        };
        let m = c.add_solid(m).unwrap();
        let half = number(&c, SolidQuantity::Distance, &[m, foot]);
        assert!(near(
            half,
            number(&c, SolidQuantity::Length, &[segment]) / 2.0
        ));
        let short = c.add_solid(SolidKind::Segment { a: through, b: m });
        let line = short.unwrap();
        assert!(c.add_solid(SolidKind::LinePlane { line, plane }).is_err());
        // A line leaves a sphere where it enters it only when it touches it.
        let sphere = SolidKind::SphereRadius {
            center: m,
            radius: 1.1,
        };
        let sphere = c.add_solid(sphere).unwrap();
        let ends = [0, 1].map(|index| {
            let kind = SolidKind::LineSphere {
                line: along,
                sphere,
                index,
            };
            c.add_solid(kind).unwrap()
        });
        let [one, other] = ends.map(|id| place(&c, id));
        assert!(near(distance(one, place(&c, m)), 1.1));
        assert!(near(distance(other, place(&c, m)), 1.1));
        assert!(distance(one, other) > 0.1);
    }

    #[test]
    fn a_held_point_goes_where_the_ray_points_in_any_turn() {
        let (mut c, p) = with(&[v(0.4, 0.2, -0.3), v(-0.6, 0.8, 0.1), v(0.2, -0.5, 1.4)]);
        let (a, b, d) = (p[0], p[1], p[2]);
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let radius = 0.8;
        let sphere = SolidKind::SphereRadius { center: a, radius };
        let sphere = c.add_solid(sphere).unwrap();
        let line = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let segment = c.add_solid(SolidKind::Segment { a, b: d }).unwrap();
        let circle = c
            .add_solid(SolidKind::PlaneSphere { plane, sphere })
            .unwrap();
        let eye = v(1.0, -7.0, 3.0);
        for turn in [0.0, 0.9, -2.0] {
            for object in [plane, sphere, line, segment, circle] {
                // Towards a place where it is drawn.
                let items = c.sphere_solid_items(turn);
                let shown = items.iter().filter(|item| item.id == Some(object));
                let target = shown
                    .flat_map(|item| places(&item.kind))
                    .min_by(|p, q| p.length().total_cmp(&q.length()))
                    .unwrap();
                let look = target.sub(eye);
                let id = c.add_turned_point_on(object, eye, look, turn).unwrap();
                let drawn = chart(turned(place(&c, id), turn));
                let off = drawn.sub(eye);
                let look = look.normalized().unwrap();
                let miss = off.sub(look.scale(off.dot(look))).length();
                assert!(miss < 1e-2, "{object} {turn} {miss}");
                // It slides to where another ray points, and stays on.
                c.slide_turned_point(id, eye, look.add(v(0.02, 0.0, 0.01)), turn)
                    .unwrap();
                let x = place(&c, id);
                let on = match value(&c, object) {
                    SValue::Plane { normal, .. } => near(distance(x, normal), FRAC_PI_2),
                    SValue::Sphere { center, radius } => near(distance(x, center), radius),
                    host => {
                        let curve = host.curve().unwrap();
                        let gap = |i| distance(curve.at(curve.to * f64::from(i) / 4e3), x);
                        (0..=4000).map(gap).fold(PI, f64::min) < 1e-3
                    }
                };
                assert!(on, "{object} {turn}");
            }
        }
        // A click in empty space makes a point where it was made, whatever the turn.
        let p = v(0.5, -0.7, 0.2);
        let kept = Construction::sphere_space_kept(p, 2.2);
        let id = c.add_solid_point(kept).unwrap();
        assert!(c.sphere_point_seen(id, 2.2).unwrap().sub(p).length() < 1e-12);
        // Half a turn away it is on the far side, out of sight when it was near enough to the middle.
        c.move_solid_point(id, v(0.01, 0.0, 0.0)).unwrap();
        assert!(c.sphere_point_seen(id, 0.0).is_some() && c.sphere_point_seen(id, PI).is_none());
    }

    /// The corners of a regular tetrahedron as far from the origin as `radius`.
    fn tetrahedron(radius: f64) -> [Vec3; 4] {
        let corner = |x, y, z| v(x, y, z).scale((radius / 2.0).tan() / 3.0f64.sqrt());
        [
            corner(1.0, 1.0, 1.0),
            corner(1.0, -1.0, -1.0),
            corner(-1.0, 1.0, -1.0),
            corner(-1.0, -1.0, 1.0),
        ]
    }

    fn pyramid(p: &[SolidId]) -> SolidKind {
        SolidKind::Pyramid {
            base: p[..3].to_vec(),
            apex: p[3],
        }
    }

    #[test]
    fn solids_that_fill_the_space_have_their_share_of_it() {
        let whole = 2.0 * PI * PI;
        // Sixteen tetrahedra between the four axes, whose angles are all right ones.
        let (mut c, p) = with(&[
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
            v(0.0, 0.0, 1.0),
        ]);
        let corner = c.add_solid(pyramid(&p)).unwrap();
        assert!(near(
            number(&c, SolidQuantity::Volume, &[corner]),
            whole / 16.0
        ));
        assert!(near(number(&c, SolidQuantity::Area, &[corner]), 2.0 * PI));
        // Six hundred with edges of 36°.
        let sine = ((1.0 - 36.0f64.to_radians().cos()) * 0.75).sqrt();
        let (mut c, p) = with(&tetrahedron(sine.asin()));
        assert!(near(number(&c, SolidQuantity::Distance, &p[..2]), PI / 5.0));
        let small = c.add_solid(pyramid(&p)).unwrap();
        assert!(near(
            number(&c, SolidQuantity::Volume, &[small]),
            whole / 600.0
        ));
        // Eight cubes with edges of 60°, wherever they are.
        for by in [v(0.0, 0.0, 0.0), v(0.7, -0.4, 1.2), v(-30.0, 2.0, 5.0)] {
            let ends = [
                v(0.0, 0.0, 0.0),
                v((PI / 6.0).tan(), 0.0, 0.0),
                v(0.1, 0.9, 0.3),
            ];
            let (mut c, p) = with(&ends.map(|q| moved(q, by)));
            let [a, b, d] = [p[0], p[1], p[2]];
            let cube = c.add_solid(SolidKind::Cube { a, b, c: d }).unwrap();
            assert!(near(
                number(&c, SolidQuantity::Volume, &[cube]),
                whole / 8.0
            ));
            // Each of its faces is a square with four angles of 109.5°.
            let faces = 6.0 * (4.0 * (-1.0f64 / 3.0).acos() - TAU);
            assert!(near(number(&c, SolidQuantity::Area, &[cube]), faces));
        }
    }

    #[test]
    fn a_solid_is_the_sum_of_its_parts() {
        let (mut c, p) = with(&[
            v(0.5, 0.1, -0.2),
            v(-0.4, 0.6, -0.1),
            v(-0.1, -0.7, -0.3),
            v(0.1, 0.0, 0.8),
            v(0.0, 0.0, 0.1),
        ]);
        let mut size = |ids: [usize; 4]| {
            let solid = c.add_solid(pyramid(&ids.map(|i| p[i]))).unwrap();
            number(&c, SolidQuantity::Volume, &[solid])
        };
        let whole = size([0, 1, 2, 3]);
        assert!(near(whole, size([3, 1, 2, 0])));
        let parts = [[0, 1, 2, 4], [0, 1, 3, 4], [0, 2, 3, 4], [1, 2, 3, 4]];
        assert!(near(whole, parts.map(&mut size).iter().sum()));
        // So is a triangle, and its sides are as long as they are.
        let triangle = |ids: [usize; 3]| SolidKind::Polygon {
            vertices: ids.map(|i| p[i]).to_vec(),
        };
        let middle = SolidKind::Midpoint { a: p[0], b: p[1] };
        let middle = c.add_solid(middle).unwrap();
        let all = c.add_solid(triangle([0, 1, 2])).unwrap();
        let halves = [p[0], p[1]].map(|corner| {
            let vertices = vec![corner, middle, p[2]];
            c.add_solid(SolidKind::Polygon { vertices }).unwrap()
        });
        let area = |id| number(&c, SolidQuantity::Area, &[id]);
        assert!(near(area(all), area(halves[0]) + area(halves[1])));
        let far = |i: usize, j: usize| number(&c, SolidQuantity::Distance, &[p[i], p[j]]);
        let around = number(&c, SolidQuantity::Perimeter, &[all]);
        assert!(near(around, far(0, 1) + far(1, 2) + far(2, 0)));
    }

    #[test]
    fn the_cube_is_regular_and_grows_to_half_of_the_space() {
        let (a, b, d) = (v(0.1, 0.0, 0.1), v(0.4, 0.1, 0.0), v(0.0, 0.3, 0.2));
        let (mut c, p) = with(&[a, b, d]);
        let kind = SolidKind::Cube {
            a: p[0],
            b: p[1],
            c: p[2],
        };
        let cube = c.add_solid(kind.clone()).unwrap();
        let SValue::Body { faces, .. } = value(&c, cube) else {
            panic!("not a solid");
        };
        let [a, b, d] = [a, b, d].map(lift);
        // The given edge is one of its edges, all are as long, and every face is flat.
        for end in [a, b] {
            assert!(faces.iter().flatten().any(|q| close(*q, end)));
        }
        for face in &faces {
            for i in 0..4 {
                assert!(near(distance(face[i], face[(i + 1) % 4]), distance(a, b)));
            }
            let normal = pole(face[0], face[1], face[2]).unwrap();
            assert!(near(dot(normal, face[3]), 0.0));
        }
        // One face lies in the plane of the three points, on the side of the third.
        let normal = pole(a, b, d).unwrap();
        let lies = |f: &&Vec<V4>| f.iter().all(|q| near(dot(normal, *q), 0.0));
        let floor = faces.iter().find(lies).expect("a face in the plane");
        let toward = cross(normal, a, b);
        assert!(floor
            .iter()
            .all(|q| dot(*q, toward) * dot(d, toward) > -1e-12));
        // It stands up on the side it does in flat space.
        let mirror = |a: Vec3, b: Vec3, c: Vec3, x: Vec3| b.sub(a).cross(c.sub(a)).dot(x.sub(a));
        let [p0, p1, p2] = [a, b, d].map(chart);
        let SValue::Body { middle, .. } = value(&c, cube) else {
            panic!("not a solid");
        };
        assert!(mirror(p0, p1, p2, chart(middle)) > 0.0);
        // Near the longest edge it is nearly half of the space, and beyond it there is none.
        let long = (1.0f64 / 3.0).acos();
        let with_edge = |edge: f64| {
            let (mut c, p) = with(&[
                v(0.0, 0.0, 0.0),
                v((edge / 2.0).tan(), 0.0, 0.0),
                v(0.0, 1.0, 0.0),
            ]);
            let [a, b, d] = [p[0], p[1], p[2]];
            let cube = c.add_solid(SolidKind::Cube { a, b, c: d })?;
            Ok::<f64, GeometryError>(number(&c, SolidQuantity::Volume, &[cube]))
        };
        let most = with_edge(long - 1e-6).unwrap();
        assert!(most < PI * PI && most > PI * PI - 0.03, "{most}");
        assert!(
            matches!(with_edge(long + 1e-6), Err(GeometryError::Refused(m))
            if m.contains("too long"))
        );
    }

    #[test]
    fn circles_and_tangents_touch_what_they_should() {
        let (mut c, p) = with(&[
            v(0.4, 0.2, -0.3),
            v(-0.6, 0.8, 0.1),
            v(0.2, -0.5, 1.4),
            v(-3.0, 1.0, 2.0),
        ]);
        let [a, b, d, e] = [p[0], p[1], p[2], p[3]];
        let at = |c: &Construction, id| place(c, id);
        // A circle through three points is as far from its centre at each of them.
        let circle = c.add_solid(SolidKind::Circle { a, b, c: d }).unwrap();
        let SValue::Circle { center, radius, .. } = value(&c, circle) else {
            panic!("not a circle");
        };
        assert!(radius < FRAC_PI_2);
        assert!([a, b, d]
            .iter()
            .all(|q| near(distance(center, at(&c, *q)), radius)));
        let curve = value(&c, circle).curve().unwrap();
        let normal = pole(at(&c, a), at(&c, b), at(&c, d)).unwrap();
        for i in 0..12 {
            let q = curve.at(f64::from(i));
            assert!(near(distance(center, q), radius) && near(dot(q, normal), 0.0));
        }
        // An arc and its sector: a third of a circle, a third of its length and area.
        let turned_to = c
            .add_solid(SolidKind::Line { a, b })
            .and_then(|axis| {
                c.add_solid(SolidKind::PerpPlane { through: a, a, b })?;
                c.add_solid(SolidKind::Rotate {
                    point: d,
                    axis,
                    degrees: 120.0,
                })
            })
            .unwrap();
        // About the foot of the third point on the line both are as far.
        let foot = {
            let (x, y, z) = (at(&c, a), at(&c, b), at(&c, d));
            let along = heading(x, y).unwrap();
            chart(unit(mix(dot(z, x), x, dot(z, along), along)).unwrap())
        };
        let center = c.add_solid_point(foot).unwrap();
        let (start, end) = (d, turned_to);
        let arc = c.add_solid(SolidKind::Arc { center, start, end }).unwrap();
        let sector = c
            .add_solid(SolidKind::Sector { center, start, end })
            .unwrap();
        let r = number(&c, SolidQuantity::Distance, &[center, d]);
        let third = TAU / 3.0;
        let of = |quantity, id| number(&c, quantity, &[id]);
        assert!(near(of(SolidQuantity::Length, arc), third * r.sin()));
        assert!(near(
            of(SolidQuantity::Area, sector),
            third * (1.0 - r.cos())
        ));
        let around = third * r.sin() + 2.0 * r;
        assert!(near(of(SolidQuantity::Perimeter, sector), around));
        assert!(close(
            value(&c, arc).curve().unwrap().at(third),
            at(&c, end)
        ));
        let half = SolidKind::Semicircle { a, b, toward: d };
        let half = c.add_solid(half).unwrap();
        assert!(close(value(&c, half).curve().unwrap().at(PI), at(&c, b)));
        // Tangents from a point come as near to the centre as the sphere is large, and so does the plane at a point of it.
        let ball = |c: &mut Construction, kind: SolidKind| {
            let sphere = c.add_solid(kind).unwrap();
            let SValue::Sphere { center, radius } = value(c, sphere) else {
                panic!("not a sphere");
            };
            (sphere, center, radius)
        };
        let kind = SolidKind::SphereRadius {
            center: b,
            radius: 0.5,
        };
        let (sphere, center, radius) = ball(&mut c, kind);
        for (from, index) in [(e, 0), (e, 1), (d, 0), (d, 1)] {
            let kind = SolidKind::TangentLine {
                sphere,
                from,
                toward: if from == e { d } else { e },
                index,
            };
            let line = c.add_solid(kind).unwrap();
            let SValue::Straight { a, d, .. } = value(&c, line) else {
                panic!("not a line");
            };
            let nearest = dot(a, center).hypot(dot(d, center)).acos();
            assert!((nearest - radius).abs() < 1e-7);
        }
        let kind = SolidKind::Sphere {
            center: b,
            through: a,
        };
        let (sphere, center, radius) = ball(&mut c, kind);
        let plane = c.add_solid(SolidKind::TangentPlane { sphere, point: a });
        let SValue::Plane { normal, .. } = value(&c, plane.unwrap()) else {
            panic!("not a plane");
        };
        assert!(near(dot(normal, at(&c, a)), 0.0));
        assert!(near(dot(normal, center).abs(), radius.sin()));
    }

    #[test]
    fn halves_and_motions_keep_distances() {
        let (mut c, p) = with(&[
            v(0.4, 0.2, -0.3),
            v(-0.6, 0.8, 0.1),
            v(0.2, -0.5, 1.4),
            v(-3.0, 1.0, 2.0),
        ]);
        let [a, b, d, e] = [p[0], p[1], p[2], p[3]];
        let at = |c: &Construction, id| place(c, id);
        let plane = c.add_solid(SolidKind::BisectorPlane { a, b }).unwrap();
        for held in [v(0.0, 0.0, 0.0), v(0.3, 1.0, -2.0), v(9.0, 0.1, 4.0)] {
            let kind = SolidKind::PointOn {
                object: plane,
                at: held,
            };
            let q = c.add_solid(kind).unwrap();
            let q = at(&c, q);
            assert!(near(distance(q, at(&c, a)), distance(q, at(&c, b))));
        }
        let line = c.add_solid(SolidKind::AngleBisector { a, vertex: b, b: d });
        let on = SolidKind::PointOn {
            object: line.unwrap(),
            at: v(0.4, 0.0, 0.0),
        };
        let on = c.add_solid(on).unwrap();
        let half = |c: &Construction, end| number(c, SolidQuantity::Angle, &[end, b, on]);
        assert!(near(half(&c, a), half(&c, d)));
        assert!(near(
            2.0 * half(&c, a),
            number(&c, SolidQuantity::Angle, &[a, b, d])
        ));
        let axis = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let motions: [&dyn Fn(SolidId) -> SolidKind; 3] = [
            &|point| SolidKind::Reflect { point, plane },
            &|point| SolidKind::Rotate {
                point,
                axis,
                degrees: 73.0,
            },
            &|point| SolidKind::Translate {
                point,
                from: a,
                to: b,
            },
        ];
        for motion in motions {
            let moved = [a, b, d, e].map(|p| c.add_solid(motion(p)).unwrap());
            for (i, j) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
                let far = |p: [SolidId; 4]| distance(at(&c, p[i]), at(&c, p[j]));
                assert!(near(far(moved), far([a, b, d, e])));
            }
        }
        // The mirror swaps the two points, the axis stays, and the shift takes the one to the other.
        let mirrored = c.add_solid(SolidKind::Reflect { point: a, plane });
        assert!(close(at(&c, mirrored.unwrap()), at(&c, b)));
        let shifted = SolidKind::Translate {
            point: a,
            from: a,
            to: b,
        };
        let shifted = c.add_solid(shifted).unwrap();
        assert!(close(at(&c, shifted), at(&c, b)));
        let turned = SolidKind::Rotate {
            point: b,
            axis,
            degrees: 73.0,
        };
        let turned = c.add_solid(turned).unwrap();
        assert!(close(at(&c, turned), at(&c, b)));
        // About the upward axis it turns as in flat space: x comes to y.
        let (mut c, p) = with(&[v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.5), v(0.3, 0.0, 0.0)]);
        let axis = c.add_solid(SolidKind::Line { a: p[0], b: p[1] }).unwrap();
        let point = p[2];
        let degrees = 90.0;
        let kind = SolidKind::Rotate {
            point,
            axis,
            degrees,
        };
        let turned = c.add_solid(kind).unwrap();
        assert!(
            c.solid_point(turned)
                .unwrap()
                .sub(v(0.0, 0.3, 0.0))
                .length()
                < 1e-12
        );
    }

    #[test]
    fn what_the_space_has_not_is_refused() {
        let (mut c, p) = with(&[
            v(0.2, 0.0, 0.0),
            v(0.0, 0.5, 0.2),
            v(-0.3, 0.0, 0.4),
            v(-5.0, 0.0, 0.0),
        ]);
        let (a, b, d) = (p[0], p[1], p[2]);
        let before = c.clone();
        let kinds = [
            SolidKind::Ray { a, b },
            SolidKind::Prism {
                base: vec![a, b, d],
                top: p[3],
            },
            SolidKind::Vector { a, b },
        ];
        for kind in kinds {
            let refused = matches!(c.add_solid(kind), Err(GeometryError::Refused(m))
                if m == "This 3D object is not available in spherical space");
            assert!(refused);
        }
        // The two are opposite each other: `-1 / 0.2` is as far out on the other side.
        for kind in [
            SolidKind::Line { a, b: p[3] },
            SolidKind::Segment { a, b: p[3] },
            SolidKind::Midpoint { a, b: p[3] },
        ] {
            assert!(matches!(c.add_solid(kind), Err(GeometryError::Refused(m))
                if m.contains("opposite")));
        }
        assert!(near(number(&c, SolidQuantity::Distance, &[a, p[3]]), PI));
        let far = SolidKind::Polygon {
            vertices: vec![a, b, p[3]],
        };
        assert!(matches!(c.add_solid(far), Err(GeometryError::Refused(m)) if m.contains("half")));
        assert!(matches!(
            c.add_solid(SolidKind::Plane { a, b, c: p[3] }),
            Err(GeometryError::DegenerateDefinition)
        ));
        assert!(c == before);
        // Nor are they read from a file.
        c.add_solid(SolidKind::Segment { a, b }).unwrap();
        let file = c.to_json().unwrap();
        assert!(Construction::from_json(&file).is_ok());
        let ray = file.replace("\"segment\"", "\"ray\"");
        assert!(ray != file && Construction::from_json(&ray).is_err());
    }

    #[test]
    fn a_space_is_saved_and_opened_as_it_was() {
        let (mut c, p) = with(&[v(0.2, 0.0, 0.0), v(0.0, 0.5, 0.2), v(-30.0, 0.0, 0.4)]);
        let (a, b, d) = (p[0], p[1], p[2]);
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        c.add_solid(SolidKind::PointOn {
            object: plane,
            at: v(0.1, 0.2, 0.3),
        })
        .unwrap();
        c.add_solid(SolidKind::Sphere {
            center: a,
            through: d,
        })
        .unwrap();
        c.set_solid_label(a, Some("A".into())).unwrap();
        c.add_point(crate::Vec2::new(0.3, 0.4)).unwrap();
        let file = c.to_json().unwrap();
        assert!(file.contains("\"space\":true") || file.contains("\"space\": true"));
        let back = Construction::from_json(&file).unwrap();
        assert_eq!(back, c);
        let opened = back.opened().unwrap();
        assert!(opened.is_sphere_space());
        assert_eq!(opened.solids, c.solids);
        // As it is worked on, with its curvature set, it is saved and opened too.
        let again = Construction::from_json(&opened.to_json().unwrap()).unwrap();
        assert_eq!(again.opened().unwrap(), opened);
        assert_eq!(again.sphere_solid_items(0.6), c.sphere_solid_items(0.6));
        // Only the sphere has such a space.
        let other = file.replace("\"spherical\"", "\"elliptic\"");
        assert!(other != file && Construction::from_json(&other).is_err());
    }

    #[test]
    fn a_document_of_the_globe_is_as_it_was() {
        let mut globe = Construction::new_spherical();
        let a = globe.add_point(crate::Vec2::new(0.3, 0.4)).unwrap();
        let b = globe.add_point(crate::Vec2::new(-0.5, 0.1)).unwrap();
        globe.add_line(a, b).unwrap();
        globe.add_circle(a, b).unwrap();
        // Nothing of the space is in its file, and a file without it is the globe.
        let file = globe.to_json().unwrap();
        let geometry = serde_json::to_string(&globe.geometry).unwrap();
        assert!(!geometry.contains("space"));
        let opened = Construction::from_json(&file).unwrap().opened().unwrap();
        assert!(!opened.is_sphere_space());
        assert_eq!(opened.sphere_space_fade(), None);
        assert!(opened.solid_items(1.0e5).is_empty());
        assert_eq!(opened.spherical_items(), globe.spherical_items());
        // Being shown as space leaves it alone.
        let space = globe.as_sphere_space(true, false).unwrap().unwrap();
        assert!(space.is_sphere_space());
        assert_eq!(space.spherical_items(), globe.spherical_items());
        assert_eq!(space.positions(), globe.positions());
        // The flat picture is as large in it as under the globe.
        assert!(space.flat_in_space().is_some());
        assert_eq!(space.flat_in_space(), globe.flat_in_space());
        assert_eq!(space.as_sphere_space(false, false).unwrap(), Ok(globe));
    }

    #[test]
    fn the_figure_of_the_globe_is_a_plane_of_the_space() {
        let mut c = Construction::new_spherical();
        c.geometry.space = true;
        let a = c.add_point(crate::Vec2::new(0.3, 0.4)).unwrap();
        let b = c.add_point(crate::Vec2::new(-0.5, 0.1)).unwrap();
        c.add_segment(a, b).unwrap();
        let items = c.sphere_plane_items(0.0);
        let of = |id: crate::ObjectId| {
            let mine = |item: &&Item| item.id == Some(PLANE_FIGURE + id.0);
            items.iter().find(mine).unwrap()
        };
        // Where the 2D view has it, on the floor.
        let there = places(&of(a).kind)[0];
        assert!(there.sub(v(0.3, 0.4, 0.0)).length() < 1e-12);
        let flat = items.iter().flat_map(|item| places(&item.kind));
        assert!(flat.into_iter().all(|p| p.z == 0.0));
        // Turned, it moves with the points of the space.
        let point = c.add_solid_point(v(0.3, 0.4, 0.0)).unwrap();
        let turn = 1.7;
        let drawn = |items: Vec<Item>, id: u32| {
            let mine = items.into_iter().find(|item| item.id == Some(id));
            places(&mine.unwrap().kind)[0]
        };
        let one = drawn(c.sphere_solid_items(turn), point);
        let other = drawn(c.sphere_plane_items(turn), PLANE_FIGURE + a.0);
        assert!(one.sub(other).length() < 1e-12);
    }

    #[test]
    fn globe_and_space_change_into_each_other_as_one_step() {
        let mut c = Construction::new_spherical();
        let mut history = History::new();
        let globe = c.clone();
        let report = history.set_sphere_space(&mut c, true, false).unwrap();
        assert!(report.blockers.is_empty() && c.is_sphere_space());
        assert!(history.undo(&mut c) && c == globe);
        assert!(history.redo(&mut c) && c.is_sphere_space());
        let a = c.add_solid_point(v(0.2, 0.1, 0.0)).unwrap();
        let b = c.add_solid_point(v(-0.2, 0.1, 0.9)).unwrap();
        let line = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let full = c.clone();
        // The globe has no place for them, so they are in the way, and so they are of every other geometry.
        let report = history.set_sphere_space(&mut c, false, false).unwrap();
        assert_eq!(report.blockers.solids, vec![a, b, line]);
        assert!(c == full);
        assert_eq!(c.bend_blockers(0.0, false).solids, vec![a, b, line]);
        assert_eq!(c.bend_blockers(1.0, true).solids, vec![a, b, line]);
        let report = history.set_sphere_space(&mut c, false, true).unwrap();
        assert!(report.blockers.is_empty());
        assert!(!c.is_sphere_space() && c.solids.is_empty());
        assert!(history.undo(&mut c) && c == full);
        assert!(history.redo(&mut c) && c.solids.is_empty());
        // Only a spherical document has the choice.
        let mut flat = Construction::new();
        assert!(history.set_sphere_space(&mut flat, true, false).is_err());
        flat.geometry.space = true;
        assert!(flat.geometry.validate().is_err());
    }

    #[test]
    fn moving_and_copying_keep_everything_built_on_a_point() {
        let (mut c, p) = with(&[v(0.2, 0.1, 0.0), v(-0.2, 0.5, 0.9)]);
        let (a, b) = (p[0], p[1]);
        let m = c.add_solid(SolidKind::Midpoint { a, b }).unwrap();
        let sphere = c.add_solid(SolidKind::Sphere {
            center: a,
            through: b,
        });
        let sphere = sphere.unwrap();
        let on = SolidKind::PointOn {
            object: sphere,
            at: v(0.0, 1.0, 1.0),
        };
        let on = c.add_solid(on).unwrap();
        let before = (c.solids.clone(), c.next_solid_id);
        // Into the far half and on.
        c.move_solid_point(a, v(40.0, -3.0, 7.0)).unwrap();
        let half = number(&c, SolidQuantity::Distance, &[a, m]);
        let all = number(&c, SolidQuantity::Distance, &[a, b]);
        assert!(near(2.0 * half, all) && c.solid_point(m).unwrap().length() > 1.0);
        assert!(near(number(&c, SolidQuantity::Distance, &[a, on]), all));
        assert!(c.move_solid_point(a, v(f64::INFINITY, 0.0, 0.0)).is_err());
        // The way back is the list of objects as it was, which is what the page undoes with.
        let now = c.solids.clone();
        let (solids, next) = c.swap_solids(before.0.clone(), before.1);
        assert!(solids == now && c.solids == before.0);
        c.swap_solids(solids, next);
        assert!(c.solids == now);
        // A copy is the same figure somewhere else, with the points held on it where they were.
        let copies = c.duplicate_solids(&[a, b, m, on], v(0.1, -0.1, 0.0));
        let copies = copies.unwrap();
        for (i, j) in [(0, 1), (0, 2), (0, 3), (1, 3), (2, 3)] {
            let was = [a, b, m, on];
            let was = number(&c, SolidQuantity::Distance, &[was[i], was[j]]);
            let now = number(&c, SolidQuantity::Distance, &[copies[i], copies[j]]);
            assert!(near(was, now));
        }
        let by = 2.0 * (0.1 * 2f64.sqrt()).atan();
        for (was, now) in [(a, copies[0]), (b, copies[1])] {
            let gone = number(&c, SolidQuantity::Distance, &[was, now]);
            assert!(near(gone, by));
        }
    }

    #[test]
    fn a_change_of_curvature_keeps_the_space_or_says_what_has_no_room() {
        let (mut c, p) = with(&[v(0.2, 0.1, 0.0), v(-0.2, 0.5, 0.9), v(0.0, 6.0, 0.0)]);
        let center = p[0];
        c.add_solid(SolidKind::Line { a: p[0], b: p[1] }).unwrap();
        let small = c.add_solid(SolidKind::SphereRadius {
            center,
            radius: 0.5,
        });
        let small = small.unwrap();
        let on = SolidKind::PointOn {
            object: small,
            at: v(0.0, 1.0, 1.0),
        };
        let on = c.add_solid(on).unwrap();
        let mut c = c.opened().unwrap();
        // Flatter, the space is larger: lengths from the origin, and those that were typed, measure as they did.
        let flatter = c.bent(0.25, false).unwrap();
        assert!(flatter.is_sphere_space());
        let far = |c: &Construction, id| {
            let p = c.solid_point(id).unwrap();
            distance([0.0, 0.0, 0.0, 1.0], lift(p)) * c.length_scale()
        };
        for id in &p {
            assert!(near(far(&c, *id), far(&flatter, *id)));
        }
        let held = |c: &Construction| number(c, SolidQuantity::Distance, &[center, on]);
        assert!(near(held(&flatter), 0.5));
        assert!(near(number(&flatter, SolidQuantity::Radius, &[small]), 0.5));
        assert!(near(flatter.length_scale(), 2.0));
        // Curved again it is too small for what was put far out meanwhile, and only that is in the way.
        let mut wide = flatter.clone();
        let out = wide.add_solid_point(v(0.0, 0.0, 20.0)).unwrap();
        let large = SolidKind::SphereRadius {
            center,
            radius: 4.0,
        };
        let large = wide.add_solid(large).unwrap();
        assert_eq!(wide.bend_blockers(1.0, false).solids, vec![out, large]);
        let mut history = History::new();
        history.bend(&mut wide, 1.0, false, true).unwrap();
        assert!(wide.is_sphere_space());
        let left: Vec<SolidId> = wide.solids.iter().map(|s| s.id).collect();
        assert_eq!(left, c.solids.iter().map(|s| s.id).collect::<Vec<_>>());
        for id in &p {
            assert!(near(far(&c, *id), far(&wide, *id)));
        }
        // Any other plane has no such space.
        c.solids.clear();
        assert!(!c.bent(-0.5, false).unwrap().geometry.space);
        assert!(!c.bent(1.0, true).unwrap().geometry.space);
        assert!(c.geometry.family == GeometryFamily::Spherical);
    }
}
