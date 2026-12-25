//! The 3D side of a hyperbolic document: hyperbolic space in the Poincaré ball of radius 1. In the Klein
//! model of the same space lines and planes are flat, so they are sampled there and carried back. Spheres
//! of the space are Euclidean spheres in the ball, with their centres drawn towards the boundary.

use crate::hyperbolic::DISK_BOUNDARY_MARGIN;
use crate::solid::{Solid, SolidId, SolidKind, SolidQuantity};
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, GeometryError, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::collections::{BTreeSet, HashMap};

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

/// How far along a chord of the Klein model the sample at the share `t` of them is. Near the boundary a step there is a
/// long one in the ball, so the samples are closer together towards the ends; `spread(t) + spread(1 - t) = 1`.
fn spread(t: f64) -> f64 {
    (std::f64::consts::FRAC_PI_2 * t).sin().powi(2)
}

/// The geodesic along the chord `a + s (b - a)` of the Klein model for `s` from `from` to `to`, in the ball.
fn chord(a: Vec3, b: Vec3, from: f64, to: f64) -> Vec<Vec3> {
    (0..=RUN)
        .map(|i| {
            let s = from + (to - from) * spread(i as f64 / RUN as f64);
            from_klein(a.add(b.sub(a).scale(s)))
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
    let on = |ring: usize, angle: f64| {
        let rho = reach * (std::f64::consts::FRAC_PI_2 * ring as f64 / RINGS as f64).sin();
        from_klein(
            foot.add(u.scale(rho * angle.cos()))
                .add(v.scale(rho * angle.sin())),
        )
    };
    let turn = |k: usize, of: usize| std::f64::consts::TAU * (k % of) as f64 / of as f64;
    let at = |ring: usize, sector: usize| on(ring, turn(sector, SECTORS));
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
    // The rim is a line, which shows its corners more than the faces do.
    let rim = (0..=4 * SECTORS)
        .map(|k| on(RINGS, turn(k, 4 * SECTORS)))
        .collect();
    (faces, rim)
}

/// The faces of the flat (totally geodesic) triangle with these corners.
fn triangle(a: Vec3, b: Vec3, c: Vec3) -> Vec<Vec<Vec3>> {
    let (a, b, c) = (to_klein(a), to_klein(b), to_klein(c));
    let at = |i: usize, j: usize| {
        // Along a side the corners of the faces are places of [`chord`], so the edge lies on them.
        let share = |n: usize| spread(n as f64 / DIVISIONS as f64);
        let (s, t, rest) = (share(i), share(j), share(DIVISIONS - i - j));
        let sum = s + t + rest;
        from_klein(
            a.scale(rest / sum)
                .add(b.scale(s / sum))
                .add(c.scale(t / sum)),
        )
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

/// The faces of the flat convex quadrilateral with these corners.
fn quadrilateral([a, b, c, d]: [Vec3; 4]) -> Vec<Vec<Vec3>> {
    let [a, b, c, d] = [a, b, c, d].map(to_klein);
    let at = |i: usize, j: usize| {
        let share = |n: usize| spread(n as f64 / DIVISIONS as f64);
        let (s, t) = (share(i), share(j));
        let (near, far) = (a.add(b.sub(a).scale(s)), d.add(c.sub(d).scale(s)));
        from_klein(near.add(far.sub(near).scale(t)))
    };
    let mut faces = Vec::with_capacity(DIVISIONS * DIVISIONS);
    for i in 0..DIVISIONS {
        for j in 0..DIVISIONS {
            faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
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
        | SolidKind::Pyramid { .. }
        | SolidKind::Cube { .. }
        | SolidKind::Circle { .. }
        | SolidKind::Arc { .. }
        | SolidKind::Sector { .. }
        | SolidKind::Semicircle { .. }
        | SolidKind::LimitingLine { .. }
        | SolidKind::PerpLine { .. }
        | SolidKind::PerpPlane { .. }
        | SolidKind::BisectorPlane { .. }
        | SolidKind::AngleBisector { .. }
        | SolidKind::TangentPlane { .. }
        | SolidKind::TangentLine { .. }
        | SolidKind::LinePlane { .. }
        | SolidKind::PlanePlane { .. }
        | SolidKind::LineSphere { .. }
        | SolidKind::PlaneSphere { .. }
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
pub(crate) fn add(a: Vec3, x: Vec3) -> Vec3 {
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
    let (space, time) = lift(p);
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
    /// The circle of radius `radius` about `center` in the plane whose normal there is `axis`, a direction as seen with
    /// `center` in the middle of the ball. Only the part through `sweep` radians from the direction `start` of an arc.
    Circle {
        center: Vec3,
        axis: Vec3,
        radius: f64,
        start: Vec3,
        sweep: f64,
        /// How much of the plane goes with it.
        part: Part,
    },
    Polygon(Vec<Vec3>),
    /// A solid with flat faces, all of them anticlockwise seen from outside, and a place among its corners.
    Body {
        faces: Vec<Vec<Vec3>>,
        middle: Vec3,
    },
    Number {
        value: f64,
        anchor: Vec3,
        degrees: bool,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Circle,
    Arc,
    /// An arc with its two radii, filled.
    Sector,
}

/// The place at `angle` on the circle of radius `radius` about `center`, counted from `start` about `axis`.
fn round(center: Vec3, axis: Vec3, radius: f64, start: Vec3, angle: f64) -> Vec3 {
    add(
        center,
        turn(start, axis, angle).scale((radius / 2.0).tanh()),
    )
}

/// The point `p` on the hyperboloid, its place in space and its time.
fn lift(p: Vec3) -> (Vec3, f64) {
    let gap = 1.0 - p.dot(p);
    (p.scale(2.0 / gap), (1.0 + p.dot(p)) / gap)
}

/// The plane of the points as far from `a` as from `b`.
fn bisector(a: Vec3, b: Vec3) -> Option<(Vec3, f64)> {
    let ((a, s), (b, t)) = (lift(a), lift(b));
    unit_plane(a.sub(b), s - t)
}

/// The circle about `center` through `on`, from the direction to it towards that to `toward`: `sweep` radians of it, or as
/// far as `toward`.
fn arc(center: Vec3, on: Vec3, toward: Vec3, sweep: Option<f64>, part: Part) -> Option<HValue> {
    let (start, end) = (heading(center, on)?, heading(center, toward)?);
    let side = beside(end, start)?;
    Some(HValue::Circle {
        center,
        axis: start.cross(side),
        radius: distance(center, on),
        start,
        sweep: sweep.unwrap_or_else(|| start.cross(end).length().atan2(start.dot(end))),
        part,
    })
}

/// The plane through `p` perpendicular to the line `a b`: it is on the line that its pole is.
fn across(p: Vec3, a: Vec3, b: Vec3) -> Option<(Vec3, f64)> {
    let (p, a, b) = (to_klein(p), to_klein(a), to_klein(b));
    let (at_a, at_b) = (a.dot(p) - 1.0, b.dot(p) - 1.0);
    unit_plane(a.scale(at_b).sub(b.scale(at_a)), at_b - at_a)
}

/// `normal · k = offset` with a unit normal.
fn unit_plane(normal: Vec3, offset: f64) -> Option<(Vec3, f64)> {
    let size = normal.length();
    (size > RELATIVE_TOLERANCE).then(|| (normal.scale(1.0 / size), offset / size))
}

/// The direction in the Klein model of the perpendicular to a plane at `k`: all of them go through the pole of the plane.
fn upright(k: Vec3, normal: Vec3, offset: f64) -> Vec3 {
    normal.sub(k.scale(offset))
}

/// The point of a plane nearest to `p`.
fn foot(p: Vec3, normal: Vec3, offset: f64) -> Vec3 {
    let k = to_klein(p);
    let along = normal.dot(k);
    let s = (offset - along) / (1.0 - offset * along);
    from_klein(k.add(upright(k, normal, offset).scale(s)))
}

/// The unit normal of a plane at its point `p`, as seen with `p` in the middle of the ball.
fn facing(p: Vec3, normal: Vec3, offset: f64) -> Option<Vec3> {
    let k = to_klein(p);
    let up = upright(k, normal, offset);
    let (_, high) = inner_ends(k, k.add(up))?;
    heading(p, from_klein(k.add(up.scale(high / 2.0))))
}

/// The whole line through `a` in the direction `along` of the Klein model.
fn whole(a: Vec3, along: Vec3) -> Option<HValue> {
    let b = a.add(along);
    let (from, to) = inner_ends(a, b)?;
    Some(HValue::Straight { a, b, from, to })
}

/// The whole line through `p` in the unit direction `along`, seen with `p` in the middle of the ball.
fn line_from(p: Vec3, along: Vec3) -> Option<HValue> {
    let a = to_klein(p);
    whole(a, to_klein(add(p, along.scale(0.5))).sub(a))
}

/// The direction of `u` less its part along the unit vector `n`.
fn beside(u: Vec3, n: Vec3) -> Option<Vec3> {
    let rest = u.sub(n.scale(u.dot(n)));
    (rest.length() > RELATIVE_TOLERANCE.sqrt()).then(|| rest.normalized())?
}

/// The cube of hyperbolic space on the edge `a b` that stands on the plane `a b c`, on the side of `c`: all edges are as
/// long and all angles between faces are equal, and smaller than 90°.
fn cube(a: Vec3, b: Vec3, c: Vec3) -> Option<HValue> {
    // About the middle of the ball its corners are `s (±1, ±1, ±1)` in the Klein model.
    let cosh = distance(a, b).cosh();
    let s = ((cosh - 1.0) / (3.0 * cosh - 1.0)).sqrt();
    let edge = from_klein(Vec3::new(0.0, s, s));
    let half = angle(
        Vec3::new(0.0, 0.0, 0.0),
        edge,
        from_klein(Vec3::new(0.0, 0.0, s)),
    )?;
    // Its middle is half the angle between two faces up from the lower one.
    let m = midpoint(a, b);
    let along = heading(m, b)?;
    let floor = beside(heading(m, c)?, along)?;
    let up = along.cross(floor);
    let to_middle = floor.scale(half.cos()).add(up.scale(half.sin()));
    let middle = add(m, to_middle.scale(edge.length()));
    // Its axes, from the directions to the edge and to one end of it.
    let g = heading(middle, m)?;
    let x = beside(heading(middle, b)?, g)?;
    let j = x.cross(g);
    let turn = std::f64::consts::FRAC_1_SQRT_2;
    let (y, z) = (g.add(j).scale(turn), g.sub(j).scale(turn));
    let size = from_klein(Vec3::new(s, s, s)).length() / 3.0f64.sqrt();
    let corner = |i: usize| {
        let sign = |bit: usize| if i >> bit & 1 == 0 { size } else { -size };
        add(
            middle,
            x.scale(sign(0)).add(y.scale(sign(1))).add(z.scale(sign(2))),
        )
    };
    const FACES: [[usize; 4]; 6] = [
        [0, 2, 6, 4],
        [1, 5, 7, 3],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 6, 7, 5],
    ];
    let faces = FACES.map(|face| face.map(corner).to_vec()).to_vec();
    Some(body(faces, middle))
}

/// The volume between `peak` and the flat triangle `a b c`, negative where they are seen the other way round.
///
/// With `peak` in the middle of the ball it is `∫ r² dr / (1 - r²)²` along each ray of the Klein model, over the triangle.
/// Both that and the way out from the foot of `peak` in the plane of the triangle have closed forms, which leaves a smooth
/// integral along each side: of the slope of `atanh(r) / r`, as it depends on `r²`, between the foot and the side.
fn wedge(peak: Vec3, corners: [Vec3; 3]) -> f64 {
    let slope = |w: f64| {
        if w < 1.0e-2 {
            // The closed form loses its digits there.
            (0..9).rev().fold(0.0, |sum, n| {
                sum * w + f64::from(n + 1) / f64::from(2 * n + 3)
            })
        } else {
            let r = w.sqrt();
            (1.0 / (1.0 - w) - r.atanh() / r) / (2.0 * w)
        }
    };
    let height = |w: f64| {
        if w > 0.0 {
            w.sqrt().atanh() / w.sqrt()
        } else {
            1.0
        }
    };
    let corners = corners.map(|p| to_klein(add(peak.scale(-1.0), p)));
    let [a, b, c] = corners;
    let Some(normal) = b.sub(a).cross(c.sub(a)).normalized() else {
        return 0.0;
    };
    let up = normal.dot(a);
    let low = up * up;
    let foot = normal.scale(up);
    let between = |out: Vec3| {
        let w = out.dot(out);
        if w < 1.0e-4 * (1.0 - low) {
            slope(low + w / 2.0)
        } else {
            (height(low + w) - height(low)) / w
        }
    };
    let mut sum = 0.0;
    for i in 0..3 {
        let (p, q) = (corners[i].sub(foot), corners[(i + 1) % 3].sub(foot));
        let at = |t: f64| between(p.add(q.sub(p).scale(t)));
        sum += normal.dot(p.cross(q)) * integral(&at, (0.0, 1.0), gauss(&at, 0.0, 1.0), 40);
    }
    up * sum / 2.0
}

/// The integral of a positive function from `a` to `b` by Gauss's rule of eight points, halved where it has not settled:
/// `whole` is what the rule gives for all of it.
fn integral(f: &impl Fn(f64) -> f64, (a, b): (f64, f64), whole: f64, left: u32) -> f64 {
    let middle = (a + b) / 2.0;
    let (one, other) = (gauss(f, a, middle), gauss(f, middle, b));
    let halves = one + other;
    let settled = (halves - whole).abs() <= RELATIVE_TOLERANCE.max(PARAMETER_TOLERANCE * (b - a));
    if settled || left == 0 || !halves.is_finite() {
        return halves;
    }
    integral(f, (a, middle), one, left - 1) + integral(f, (middle, b), other, left - 1)
}

/// Gauss's rule of eight points for the integral of `f` from `a` to `b`.
fn gauss(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    const POINTS: [(f64, f64); 4] = [
        (0.183_434_642_495_649_8, 0.362_683_783_378_362),
        (0.525_532_409_916_329, 0.313_706_645_877_887_3),
        (0.796_666_477_413_626_7, 0.222_381_034_453_374_47),
        (0.960_289_856_497_536_2, 0.101_228_536_290_376_26),
    ];
    let (middle, half) = ((a + b) / 2.0, (b - a) / 2.0);
    let pairs = POINTS.map(|(x, weight)| weight * (f(middle - half * x) + f(middle + half * x)));
    half * pairs.iter().sum::<f64>()
}

/// The solid with these faces, whose corners go the same way round, turned about so that they are anticlockwise.
fn body(mut faces: Vec<Vec<Vec3>>, middle: Vec3) -> HValue {
    let from = to_klein(middle);
    let side = |f: &Vec<Vec3>| -> f64 {
        let k: Vec<Vec3> = f.iter().map(|p| to_klein(*p).sub(from)).collect();
        (1..k.len() - 1)
            .map(|i| k[0].dot(k[i].cross(k[i + 1])))
            .sum()
    };
    if faces.iter().map(side).sum::<f64>() < 0.0 {
        faces.iter_mut().for_each(|f| f.reverse());
    }
    HValue::Body { faces, middle }
}

/// The volume of a solid with these faces, whose corners go the same way round, counted from a place near it.
fn volume(faces: &[Vec<Vec3>], from: Vec3) -> f64 {
    let sides = |f: &Vec<Vec3>| -> f64 {
        (1..f.len() - 1)
            .map(|i| wedge(from, [f[0], f[i], f[i + 1]]))
            .sum()
    };
    faces.iter().map(sides).sum::<f64>().abs()
}

/// A place among these points: their mean in the Klein model.
fn among(points: &[Vec3]) -> Vec3 {
    let sum = points
        .iter()
        .fold(Vec3::new(0.0, 0.0, 0.0), |s, p| s.add(to_klein(*p)));
    from_klein(sum.scale(1.0 / points.len() as f64))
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
    let circle = || match one()? {
        HValue::Circle {
            center,
            axis,
            radius,
            start,
            sweep,
            part,
        } => {
            let middle = round(*center, *axis, *radius, *start, sweep / 2.0);
            Some((*center, *radius, *sweep, middle, *part))
        }
        _ => None,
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
        SolidQuantity::Length => match circle() {
            Some((_, _, _, _, Part::Sector)) => return None,
            Some((_, radius, sweep, middle, _)) => (sweep * radius.sinh() * scale, middle, false),
            None => {
                let (p, q) = one()?.ends()?;
                (distance(p, q) * scale, midpoint(p, q), false)
            }
        },
        SolidQuantity::Radius => {
            let (center, radius) = sphere().or_else(|| circle().map(|c| (c.0, c.1)))?;
            (radius * scale, center, false)
        }
        SolidQuantity::Area => match one()? {
            HValue::Sphere { center, radius } => (
                4.0 * PI * radius.sinh().powi(2) * scale * scale,
                *center,
                false,
            ),
            HValue::Circle {
                center,
                radius,
                sweep,
                part: Part::Circle | Part::Sector,
                ..
            } => (
                sweep * (radius.cosh() - 1.0) * scale * scale,
                *center,
                false,
            ),
            HValue::Body { faces, middle } => {
                let sides: Option<Vec<f64>> = faces.iter().map(|f| polygon_area(f)).collect();
                let sum: f64 = sides?.iter().sum();
                (sum * scale * scale, *middle, false)
            }
            _ => {
                let corners = polygon()?;
                (
                    polygon_area(&corners)? * scale * scale,
                    among(&corners),
                    false,
                )
            }
        },
        SolidQuantity::Perimeter => {
            if let Some((center, radius, sweep, _, Part::Sector)) = circle() {
                let around = sweep * radius.sinh() + 2.0 * radius;
                return Some((around * scale, center, false));
            }
            let corners = polygon()?;
            let sum: f64 = (0..corners.len())
                .map(|i| distance(corners[i], corners[(i + 1) % corners.len()]))
                .sum();
            (sum * scale, among(&corners), false)
        }
        SolidQuantity::Volume => {
            if let HValue::Body { faces, middle } = one()? {
                return Some((volume(faces, *middle) * scale.powi(3), *middle, false));
            }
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
                SolidKind::Pyramid { base, apex } => {
                    let ring = base.iter().map(point).collect::<Option<Vec<Vec3>>>()?;
                    let peak = point(apex)?;
                    let mut faces = vec![ring.clone()];
                    for (i, a) in ring.iter().enumerate() {
                        faces.push(vec![ring[(i + 1) % ring.len()], *a, peak]);
                    }
                    let mut corners = ring;
                    corners.push(peak);
                    let middle = among(&corners);
                    body(faces, middle)
                }
                SolidKind::Cube { a, b, c } => cube(point(a)?, point(b)?, point(c)?)?,
                SolidKind::Circle { a, b, c } => {
                    let (a, b, c) = (point(a)?, point(b)?, point(c)?);
                    let ((n1, d1), (n2, d2)) = (bisector(a, b)?, bisector(a, c)?);
                    let (n3, d3) = klein_plane(a, b, c)?;
                    let size = n1.dot(n2.cross(n3));
                    if size.abs() <= RELATIVE_TOLERANCE {
                        return None;
                    }
                    let middle = n2
                        .cross(n3)
                        .scale(d1)
                        .add(n3.cross(n1).scale(d2))
                        .add(n1.cross(n2).scale(d3))
                        .scale(1.0 / size);
                    // Otherwise they lie on a horocycle or on a curve as far from a line everywhere.
                    let center = (middle.dot(middle) < 1.0).then(|| from_klein(middle))?;
                    if !inside(center) {
                        return None;
                    }
                    let start = heading(center, a)?;
                    HValue::Circle {
                        center,
                        axis: facing(center, n3, d3)?,
                        radius: distance(center, a),
                        start,
                        sweep: std::f64::consts::TAU,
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
                    let half = Some(std::f64::consts::PI);
                    arc(midpoint(a, b), a, point(toward)?, half, Part::Arc)?
                }
                SolidKind::LimitingLine {
                    through,
                    line,
                    index,
                } => {
                    let (a, b, ..) = straight(line)?;
                    let (low, high) = ends(a, b)?;
                    let end = a.add(b.sub(a).scale(if *index == 0 { low } else { high }));
                    let p = to_klein(point(through)?);
                    whole(p, end.sub(p))?
                }
                SolidKind::PerpLine { through, plane: p } => {
                    let (normal, offset) = plane(p)?;
                    let k = to_klein(point(through)?);
                    whole(k, upright(k, normal, offset))?
                }
                SolidKind::PerpPlane { through, a, b } => {
                    let p = point(through)?;
                    let (normal, offset) = across(p, point(a)?, point(b)?)?;
                    HValue::Plane {
                        normal,
                        offset,
                        middle: to_klein(p),
                    }
                }
                SolidKind::BisectorPlane { a, b } => {
                    let (a, b) = (point(a)?, point(b)?);
                    let (normal, offset) = bisector(a, b)?;
                    HValue::Plane {
                        normal,
                        offset,
                        middle: to_klein(midpoint(a, b)),
                    }
                }
                SolidKind::AngleBisector { a, vertex, b } => {
                    let v = point(vertex)?;
                    let sum = heading(v, point(a)?)?.add(heading(v, point(b)?)?);
                    // Opposite arms bisect in a whole plane of directions: no single line.
                    if sum.length() <= RELATIVE_TOLERANCE.sqrt() {
                        return None;
                    }
                    line_from(v, sum.normalized()?)?
                }
                SolidKind::TangentPlane {
                    sphere: s,
                    point: p,
                } => {
                    let (center, radius) = sphere(s)?;
                    let p = point(p)?;
                    let slack = PARAMETER_TOLERANCE * radius.max(1.0);
                    if (distance(center, p) - radius).abs() > slack {
                        return None;
                    }
                    let (normal, offset) = across(p, center, p)?;
                    HValue::Plane {
                        normal,
                        offset,
                        middle: to_klein(p),
                    }
                }
                SolidKind::TangentLine {
                    sphere: s,
                    from,
                    toward,
                    index,
                } => {
                    let (center, radius) = sphere(s)?;
                    let (from, toward) = (point(from)?, point(toward)?);
                    let sine = radius.sinh() / distance(from, center).sinh();
                    // From inside the sphere nothing touches it.
                    if sine.is_nan() || sine > 1.0 + PARAMETER_TOLERANCE {
                        return None;
                    }
                    let sine = sine.min(1.0);
                    let ahead = heading(from, center)?;
                    let side = beside(heading(from, toward)?, ahead)?;
                    let side = side.scale(if *index == 0 { sine } else { -sine });
                    line_from(from, ahead.scale((1.0 - sine * sine).sqrt()).add(side))?
                }
                SolidKind::PlaneSphere {
                    plane: p,
                    sphere: s,
                } => {
                    let (normal, offset) = plane(p)?;
                    let (from, radius) = sphere(s)?;
                    let center = foot(from, normal, offset);
                    let cosh = radius.cosh() / distance(from, center).cosh();
                    if cosh <= 1.0 + RELATIVE_TOLERANCE {
                        return None;
                    }
                    let axis = facing(center, normal, offset)?;
                    HValue::Circle {
                        center,
                        axis,
                        radius: cosh.acosh(),
                        start: basis(axis).0,
                        sweep: std::f64::consts::TAU,
                        part: Part::Circle,
                    }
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
                    HValue::Circle {
                        center,
                        axis,
                        radius,
                        part: Part::Circle,
                        ..
                    } => round(*center, *axis, *radius, beside(*held, *axis)?, 0.0),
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
        HValue::Circle {
            center,
            axis,
            radius,
            start,
            sweep,
            part,
        } => {
            let at = |out: f64, angle: f64| round(*center, *axis, radius * out, *start, angle);
            let steps = (sweep / std::f64::consts::TAU * SECTORS as f64)
                .ceil()
                .max(8.0) as usize;
            let angle = |i: usize| sweep * i as f64 / steps as f64;
            // Three places between two of the faces.
            let line = (0..=3 * steps).map(|i| at(1.0, sweep * i as f64 / (3 * steps) as f64));
            if *part != Part::Sector {
                return vec![run(vec![line.collect()])];
            }
            let ring = |i: usize| i as f64 / DIVISIONS as f64;
            let mut out = Vec::new();
            for i in 0..DIVISIONS {
                for j in 0..steps {
                    let (near, far) = (ring(i), ring(i + 1));
                    let mut face = vec![at(near, angle(j)), at(far, angle(j))];
                    face.push(at(far, angle(j + 1)));
                    if i > 0 {
                        face.push(at(near, angle(j + 1)));
                    }
                    out.push(face);
                }
            }
            let mut out = faces(out, FACE_OPACITY);
            let middle = to_klein(*center);
            let side = |to: f64| chord(middle, to_klein(at(1.0, to)), 0.0, 1.0);
            out.push(run(vec![side(0.0), line.collect(), side(*sweep)]));
            out
        }
        HValue::Body { faces: sides, .. } => {
            let mut out = Vec::new();
            let mut edges: Vec<(Vec3, Vec3)> = Vec::new();
            for side in sides {
                // Four corners are those of a cube, or the base of a pyramid, which need not be flat nor convex.
                match (side.as_slice(), sides.len()) {
                    (&[a, b, c, d], 6) => {
                        out.extend(faces(quadrilateral([a, b, c, d]), FACE_OPACITY))
                    }
                    _ => (1..side.len() - 1).for_each(|i| {
                        out.extend(faces(triangle(side[0], side[i], side[i + 1]), FACE_OPACITY));
                    }),
                }
                for (i, a) in side.iter().enumerate() {
                    let b = side[(i + 1) % side.len()];
                    // An edge belongs to two faces.
                    if !edges.contains(&(*a, b)) && !edges.contains(&(b, *a)) {
                        edges.push((*a, b));
                    }
                }
            }
            let edges = edges
                .into_iter()
                .map(|(a, b)| chord(to_klein(a), to_klein(b), 0.0, 1.0))
                .collect();
            out.push(run(edges));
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
    // Where the curve `at`, as drawn, comes nearest to the ray.
    let nearest = |at: &dyn Fn(f64) -> Vec3, from: f64, to: f64| -> Option<f64> {
        let gap = |s: f64| {
            let q = at(s).sub(eye);
            q.sub(look.scale(q.dot(look))).length()
        };
        let steps = 200;
        let (best, _) = (0..=steps)
            .map(|i| from + (to - from) * i as f64 / steps as f64)
            .map(|s| (s, gap(s)))
            .min_by(|x, y| x.1.total_cmp(&y.1))?;
        let step = (to - from) / steps as f64;
        let (mut lo, mut hi) = ((best - step).max(from), (best + step).min(to));
        for _ in 0..80 {
            let third = (hi - lo) / 3.0;
            if gap(lo + third) < gap(hi - third) {
                hi -= third;
            } else {
                lo += third;
            }
        }
        Some((lo + hi) / 2.0)
    };
    match host {
        HValue::Straight { a, b, from, to } => {
            let at = |s: f64| from_klein(a.add(b.sub(*a).scale(s)));
            Some(Vec3::new(nearest(&at, *from, *to)?, 0.0, 0.0))
        }
        HValue::Circle {
            center,
            axis,
            radius,
            start,
            sweep,
            part: Part::Circle,
        } => {
            let at = |angle: f64| round(*center, *axis, *radius, *start, angle);
            Some(turn(*start, *axis, nearest(&at, 0.0, *sweep)?))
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

    /// The 3D objects that are defined now.
    pub(crate) fn hyperbolic_there(&self) -> BTreeSet<SolidId> {
        self.hyperbolic_values().into_keys().collect()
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
            return Err(GeometryError::Refused(
                if matches!(solid.kind, SolidKind::Point { .. }) {
                    "A point of hyperbolic space lies inside the ball".into()
                } else {
                    "This 3D object is not available in hyperbolic space".into()
                },
            ));
        }
        if !self.hyperbolic_values().contains_key(&solid.id) {
            let missing = match solid.kind {
                SolidKind::Circle { .. } => {
                    "No circle goes through these points: they lie on one line, on a horocycle or beside a line"
                }
                SolidKind::PlanePlane { .. } => "These planes do not meet in hyperbolic space",
                _ => return Err(GeometryError::DegenerateDefinition),
            };
            return Err(GeometryError::Refused(missing.into()));
        }
        Ok(())
    }

    pub(crate) fn hyperbolic_solid_points(&self) -> HashMap<SolidId, Vec3> {
        let point = |(id, value)| match value {
            HValue::Point(p) => Some((id, p)),
            _ => None,
        };
        self.hyperbolic_values()
            .into_iter()
            .filter_map(point)
            .collect()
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
        let parallel = SolidKind::ParallelPlane {
            through: a,
            plane: SolidId::from(5u8),
        };
        assert!(c.add_solid(parallel).is_err());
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

    /// A document with these points of the ball.
    fn with(points: &[Vec3]) -> (Construction, Vec<SolidId>) {
        let mut c = Construction::new_hyperbolic();
        let ids = points
            .iter()
            .map(|p| c.add_solid_point(*p).unwrap())
            .collect();
        (c, ids)
    }

    fn at(c: &Construction, id: SolidId) -> Vec3 {
        c.solid_point(id).unwrap()
    }

    fn number(c: &mut Construction, quantity: SolidQuantity, targets: Vec<SolidId>) -> f64 {
        let id = c
            .add_solid(SolidKind::Measure { quantity, targets })
            .unwrap();
        match c.hyperbolic_values().get(&id) {
            Some(HValue::Number { value, .. }) => *value,
            _ => panic!("no value"),
        }
    }

    /// Points along what is drawn for a straight object or a circle.
    fn run(c: &Construction, id: SolidId) -> Vec<Vec3> {
        let value = c.hyperbolic_values()[&id].clone();
        let along = |f: &dyn Fn(f64) -> Vec3| (1..8).map(|i| f(f64::from(i) / 8.0)).collect();
        match value {
            HValue::Straight { a, b, from, to } => {
                along(&|s| from_klein(a.add(b.sub(a).scale(from + (to - from) * s))))
            }
            HValue::Circle {
                center,
                axis,
                radius,
                start,
                sweep,
                ..
            } => along(&|s| round(center, axis, radius, start, sweep * s)),
            _ => panic!("not a curve"),
        }
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-8, "{a} is not {b}");
    }

    #[test]
    fn perpendiculars_and_bisectors_of_hyperbolic_space() {
        let (mut c, p) = with(&[
            v(0.2, 0.1, 0.0),
            v(-0.3, 0.4, 0.1),
            v(0.1, -0.5, 0.3),
            v(0.3, 0.2, 0.6),
        ]);
        let plane = c
            .add_solid(SolidKind::Plane {
                a: p[0],
                b: p[1],
                c: p[2],
            })
            .unwrap();
        // The perpendicular from a point goes through its mirror image, and the foot halves the way.
        let line = c
            .add_solid(SolidKind::PerpLine {
                through: p[3],
                plane,
            })
            .unwrap();
        let foot = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
        let image = c
            .add_solid(SolidKind::Reflect { point: p[3], plane })
            .unwrap();
        let half = midpoint(at(&c, p[3]), at(&c, image));
        near(distance(half, at(&c, foot)), 0.0);
        for corner in &p[..3] {
            let angle = number(&mut c, SolidQuantity::Angle, vec![p[3], foot, *corner]);
            near(angle, 90.0);
        }
        // The plane across the line at a point of it holds right angles too.
        let across = c
            .add_solid(SolidKind::PerpPlane {
                through: p[0],
                a: p[0],
                b: p[1],
            })
            .unwrap();
        let on = c
            .add_solid_point_on(across, v(0.3, -3.0, 0.25), v(0.0, 1.0, 0.0))
            .unwrap();
        near(
            number(&mut c, SolidQuantity::Angle, vec![on, p[0], p[1]]),
            90.0,
        );
        // The plane between two points is as far from both, and the line between two arms halves their angle.
        let between = c
            .add_solid(SolidKind::BisectorPlane { a: p[0], b: p[3] })
            .unwrap();
        for y in [-0.2, 0.1, 0.3] {
            let q = c
                .add_solid_point_on(between, v(y, 0.1, 3.0), v(0.0, 0.0, -1.0))
                .unwrap();
            let q = at(&c, q);
            near(distance(q, at(&c, p[0])), distance(q, at(&c, p[3])));
        }
        let halves = c
            .add_solid(SolidKind::AngleBisector {
                a: p[0],
                vertex: p[1],
                b: p[2],
            })
            .unwrap();
        let (a, w, b) = (at(&c, p[0]), at(&c, p[1]), at(&c, p[2]));
        for q in run(&c, halves) {
            near(angle(a, w, q).unwrap(), angle(b, w, q).unwrap());
        }
    }

    #[test]
    fn limiting_lines_meet_at_infinity_and_nowhere_else() {
        let (mut c, p) = with(&[v(0.2, 0.1, 0.0), v(-0.3, 0.4, 0.1), v(0.1, -0.5, 0.3)]);
        let line = c.add_solid(SolidKind::Line { a: p[0], b: p[1] }).unwrap();
        for index in 0..2 {
            let kind = SolidKind::LimitingLine {
                through: p[2],
                line,
                index,
            };
            let id = c.add_solid(kind).unwrap();
            let limit = c.hyperbolic_values()[&id].clone();
            let HValue::Straight { a, b, from, to } = limit else {
                panic!("not a line")
            };
            let (HValue::Straight { a: g, b: h, .. }, tips) =
                (c.hyperbolic_values()[&line].clone(), [from, to])
            else {
                panic!("not a line")
            };
            let (low, high) = ends(g, h).unwrap();
            let end = g.add(h.sub(g).scale(if index == 0 { low } else { high }));
            let gaps = tips.map(|s| a.add(b.sub(a).scale(s)).sub(end).length());
            assert!(gaps[0].min(gaps[1]) < 1e-8 && gaps[0].max(gaps[1]) > 0.1);
        }
        assert!(c
            .add_solid(SolidKind::LimitingLine {
                through: p[2],
                line,
                index: 2,
            })
            .is_err());
    }

    #[test]
    fn circles_and_tangents_of_hyperbolic_space() {
        let (mut c, p) = with(&[
            v(0.1, 0.0, 0.1),
            v(0.4, 0.1, 0.0),
            v(0.0, 0.3, 0.2),
            v(-0.2, -0.6, 0.4),
        ]);
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: p[0],
                through: p[1],
            })
            .unwrap();
        let radius = distance(at(&c, p[0]), at(&c, p[1]));
        // A line from a point outside touches the sphere once: no place of it is nearer.
        for index in 0..2 {
            let kind = SolidKind::TangentLine {
                sphere,
                from: p[3],
                toward: p[2],
                index,
            };
            let line = c.add_solid(kind).unwrap();
            let HValue::Straight { a, b, from, to } = c.hyperbolic_values()[&line] else {
                panic!("not a line")
            };
            let nearest = (0..=4000)
                .map(|i| from + (to - from) * f64::from(i) / 4000.0)
                .map(|s| distance(at(&c, p[0]), from_klein(a.add(b.sub(a).scale(s)))))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest > radius - 1e-9 && nearest < radius + 1e-5);
        }
        let inner = SolidKind::TangentLine {
            sphere,
            from: p[0],
            toward: p[2],
            index: 0,
        };
        assert!(c.add_solid(inner).is_err());
        // The tangent plane is square to the radius and only touches.
        let touch = c
            .add_solid(SolidKind::TangentPlane {
                sphere,
                point: p[1],
            })
            .unwrap();
        for x in [-0.2, 0.0, 0.2] {
            let q = c
                .add_solid_point_on(touch, v(3.0, x, 0.1), v(-1.0, 0.0, 0.0))
                .unwrap();
            assert!(distance(at(&c, q), at(&c, p[0])) > radius);
            near(
                number(&mut c, SolidQuantity::Angle, vec![q, p[1], p[0]]),
                90.0,
            );
        }
        assert!(c
            .add_solid(SolidKind::TangentPlane {
                sphere,
                point: p[3],
            })
            .is_err());
        // Three points of the sphere: their circle is where their plane cuts it.
        let mut three = Vec::new();
        for (x, y) in [(0.1, 0.05), (0.2, 0.2), (0.0, 0.1)] {
            let ray = (v(x, y, 3.0), v(0.0, 0.0, -1.0));
            three.push(c.add_solid_point_on(sphere, ray.0, ray.1).unwrap());
        }
        let (a, b, d) = (three[0], three[1], three[2]);
        let circle = c.add_solid(SolidKind::Circle { a, b, c: d }).unwrap();
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let cut = c
            .add_solid(SolidKind::PlaneSphere { plane, sphere })
            .unwrap();
        let mut size = |id| number(&mut c, SolidQuantity::Radius, vec![id]);
        let r = size(circle);
        near(r, size(cut));
        near(
            number(&mut c, SolidQuantity::Length, vec![cut]),
            std::f64::consts::TAU * r.sinh(),
        );
        near(
            number(&mut c, SolidQuantity::Area, vec![circle]),
            std::f64::consts::TAU * (r.cosh() - 1.0),
        );
        for q in run(&c, circle).into_iter().chain(run(&c, cut)) {
            near(distance(q, at(&c, p[0])), radius);
        }
        let held = c
            .add_solid_point_on(circle, v(0.1, -3.0, 0.3), v(0.0, 1.0, 0.0))
            .unwrap();
        near(distance(at(&c, held), at(&c, p[0])), radius);
        // Three points beside a line lie on no circle, and the reason is told.
        let (mut far, q) = with(&[v(-0.8, 0.1, 0.0), v(0.0, 0.2, 0.0), v(0.8, 0.1, 0.0)]);
        let refused = far.add_solid(SolidKind::Circle {
            a: q[0],
            b: q[1],
            c: q[2],
        });
        assert!(matches!(refused, Err(GeometryError::Refused(_))));
    }

    #[test]
    fn arcs_and_sectors_of_hyperbolic_space() {
        let (mut c, p) = with(&[v(0.2, 0.1, 0.0), v(0.5, 0.1, 0.2), v(0.1, -0.4, 0.3)]);
        let (center, start, end) = (p[0], p[1], p[2]);
        let arc = c.add_solid(SolidKind::Arc { center, start, end }).unwrap();
        let sector = c
            .add_solid(SolidKind::Sector { center, start, end })
            .unwrap();
        let r = distance(at(&c, center), at(&c, start));
        let turn = number(&mut c, SolidQuantity::Angle, vec![start, center, end]).to_radians();
        for q in run(&c, arc) {
            near(distance(q, at(&c, center)), r);
        }
        near(
            number(&mut c, SolidQuantity::Length, vec![arc]),
            turn * r.sinh(),
        );
        near(
            number(&mut c, SolidQuantity::Perimeter, vec![sector]),
            turn * r.sinh() + 2.0 * r,
        );
        near(
            number(&mut c, SolidQuantity::Area, vec![sector]),
            turn * (r.cosh() - 1.0),
        );
        let half = c
            .add_solid(SolidKind::Semicircle {
                a: start,
                b: end,
                toward: center,
            })
            .unwrap();
        let r = distance(at(&c, start), at(&c, end)) / 2.0;
        near(
            number(&mut c, SolidQuantity::Length, vec![half]),
            std::f64::consts::PI * r.sinh(),
        );
    }

    #[test]
    fn solids_of_hyperbolic_space_have_their_volumes() {
        // The regular tetrahedron and cube grow towards the ideal ones, whose volumes are known.
        let corner = |x: f64, y: f64, z: f64, r: f64| v(x, y, z).scale(r / 3.0f64.sqrt());
        let r = 0.999_999;
        let (mut c, p) = with(&[
            corner(1.0, 1.0, 1.0, r),
            corner(1.0, -1.0, -1.0, r),
            corner(-1.0, 1.0, -1.0, r),
            corner(-1.0, -1.0, 1.0, r),
        ]);
        let pyramid = |base: &[SolidId], apex| SolidKind::Pyramid {
            base: base.to_vec(),
            apex,
        };
        let whole = c.add_solid(pyramid(&p[..3], p[3])).unwrap();
        let volume = number(&mut c, SolidQuantity::Volume, vec![whole]);
        assert!(volume < 1.014_941_61 && volume > 1.014_93, "{volume}");
        // Cut from a point inside, the parts add up to the whole, whichever corner is the apex.
        let (mut c, p) = with(&[
            v(0.5, 0.1, -0.2),
            v(-0.4, 0.6, -0.1),
            v(-0.1, -0.7, -0.3),
            v(0.1, 0.0, 0.8),
            v(0.0, 0.0, 0.1),
        ]);
        let mut size = |a: usize, b: usize, d: usize, e: usize| {
            let id = c.add_solid(pyramid(&[p[a], p[b], p[d]], p[e])).unwrap();
            number(&mut c, SolidQuantity::Volume, vec![id])
        };
        let whole = size(0, 1, 2, 3);
        near(whole, size(3, 1, 2, 0));
        let parts = size(0, 1, 2, 4) + size(0, 1, 3, 4) + size(0, 2, 3, 4) + size(1, 2, 3, 4);
        near(whole, parts);
        // A small one is that of flat space, where the ball counts twice the length.
        let e = 1.0e-3;
        let (mut c, p) = with(&[
            v(0.0, 0.0, 0.0),
            v(e, 0.0, 0.0),
            v(0.0, e, 0.0),
            v(0.0, 0.0, e),
        ]);
        let small = c.add_solid(pyramid(&p[..3], p[3])).unwrap();
        let volume = number(&mut c, SolidQuantity::Volume, vec![small]);
        assert!((volume / (8.0 * e * e * e / 6.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_cube_of_hyperbolic_space_is_regular() {
        for (a, b, d) in [
            (v(0.1, 0.0, 0.1), v(0.4, 0.1, 0.0), v(0.0, 0.3, 0.2)),
            (v(-0.7, 0.1, 0.0), v(0.6, -0.2, 0.3), v(0.0, 0.5, 0.0)),
        ] {
            let (mut c, p) = with(&[a, b, d]);
            let cube = c
                .add_solid(SolidKind::Cube {
                    a: p[0],
                    b: p[1],
                    c: p[2],
                })
                .unwrap();
            let HValue::Body { faces, .. } = c.hyperbolic_values()[&cube].clone() else {
                panic!("not a solid")
            };
            // The given edge is one of its edges, and all are as long.
            let corners: Vec<Vec3> = faces.concat();
            for end in [a, b] {
                assert!(corners.iter().any(|q| distance(*q, end) < 1e-7));
            }
            for face in &faces {
                for i in 0..4 {
                    near(distance(face[i], face[(i + 1) % 4]), distance(a, b));
                }
                // The face is flat, and the third point is on the side of the cube its base is on.
                let (n, k) = klein_plane(face[0], face[1], face[2]).unwrap();
                near(n.dot(to_klein(face[3])), k);
            }
            let (n, k) = klein_plane(a, b, d).unwrap();
            let floor = faces
                .iter()
                .find(|f| f.iter().all(|q| (n.dot(to_klein(*q)) - k).abs() < 1e-7))
                .expect("a face lies in the plane of the three points");
            let third = floor
                .iter()
                .find(|q| distance(**q, a) > 1e-6 && distance(**q, b) > 1e-6)
                .unwrap();
            let across = b.sub(a).cross(d.sub(a));
            assert!(across.dot(b.sub(a).cross(third.sub(a))) > 0.0);
        }
        // A copy beside it is as large.
        let (mut c, p) = with(&[v(0.5, 0.1, 0.0), v(0.3, -0.4, 0.2), v(0.0, 0.5, 0.0)]);
        let [a, b, c3] = [p[0], p[1], p[2]];
        let cube = c.add_solid(SolidKind::Cube { a, b, c: c3 }).unwrap();
        let copy = c.duplicate_solids(&[cube], v(0.2, -0.2, 0.0)).unwrap()[0];
        let volume = |c: &mut Construction, id| number(c, SolidQuantity::Volume, vec![id]);
        let (one, other) = (volume(&mut c, cube), volume(&mut c, copy));
        assert!((one - other).abs() < 1e-9 * one, "{one} {other}");
        // Nearly without end, it has the volume of the ideal cube.
        let far = 1.0 - 1.0e-6;
        let side = v(far, 0.0, 0.0);
        let (mut c, p) = with(&[side.scale(-1.0), side, v(0.0, 0.5, 0.0)]);
        let cube = c
            .add_solid(SolidKind::Cube {
                a: p[0],
                b: p[1],
                c: p[2],
            })
            .unwrap();
        let volume = number(&mut c, SolidQuantity::Volume, vec![cube]);
        assert!(volume < 5.074_708_1 && volume > 5.0746, "{volume}");
        let copy = c.duplicate_solids(&[cube], v(0.0, 1.0e-7, 0.0)).unwrap()[0];
        assert_eq!(
            c.solid_items(1.0e5)
                .iter()
                .filter(|i| i.id == Some(copy))
                .count(),
            c.solid_items(1.0e5)
                .iter()
                .filter(|i| i.id == Some(cube))
                .count()
        );
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.solid_items(1.0e5).len(), c.solid_items(1.0e5).len());
    }
}
