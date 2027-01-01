//! Constructions in a spherical document.
//!
//! The sphere is the unit sphere (curvature +1). A point is stored as its **stereographic image**: the
//! plane point `(x, y)` stands for the sphere point `(2x, 2y, 1 - r²) / (1 + r²)`, so the origin is the
//! north pole and the south pole is the one point at infinity, which has no plane position. This map
//! is conformal and keeps orientation, so the plane is the canvas, panning and dragging work as in the
//! Euclidean plane, and angles drawn are the true angles.
//!
//! The kinds `Point`, `Line`, `Segment`, `Ray`, `Midpoint`, `Intersection`, `Perpendicular`, the
//! bisectors, the circles, `Polygon`, `Angle`, `LineAngle`, the transformations and the others listed in
//! [`Construction::kind_supported`] are given spherical meaning: a line is a great circle, a segment its
//! shorter arc, a ray the half great circle from its start through its second point, and a circle the set
//! of points at one angular distance from its centre. Every great circle and every circle of the sphere is
//! a circle (or a line through the origin) in the plane, which is how they are drawn.
//!
//! All the work is done on unit vectors; only the stored positions and the drawn images use the plane.

use crate::carry::{turned_arrows, CARRIED_LENGTH};
use crate::euclid::CentreKind;
use crate::geometry::GeometryFamily;
use crate::marks::angle_mark;
use crate::scone::{meet_conics, meet_path, sconic};
use crate::space::Vec3;
use crate::spherical::SpherePoint;
use crate::surfaces::{ANGLE_ARC, ANGLE_WORDS};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, MAX_ABS_COORDINATE,
    PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;
type Positions = HashMap<ObjectId, Vec2>;

/// How far from the origin a drawn curve is followed towards the south pole; beyond it the image is cut.
const REACH: f64 = 1.0e4;
/// A circle whose image in the plane is larger than this (it passes near the south pole, where the image
/// becomes a line) is drawn as a polyline, which stays exact where a huge arc would lose precision.
const FLAT_RADIUS: f64 = 500.0;
/// A circle must be at least this far from being a point or the whole sphere.
const MIN_RADIUS: f64 = 1.0e-9;

// ---------------------------------------------------------------------------------------------
// The map between the plane and the sphere
// ---------------------------------------------------------------------------------------------

/// The sphere point whose stereographic image is `p`.
pub(crate) fn from_plane(p: Vec2) -> Option<SpherePoint> {
    let r2 = p.x * p.x + p.y * p.y;
    SpherePoint::new(Vec3::new(2.0 * p.x, 2.0 * p.y, 1.0 - r2)).ok()
}

/// The plane position of a sphere point; `None` at (or too near) the south pole.
pub(crate) fn to_plane(p: Vec3) -> Option<Vec2> {
    let d = 1.0 + p.z;
    if d <= RELATIVE_TOLERANCE {
        return None;
    }
    let image = Vec2::new(p.x / d, p.y / d);
    (image.x.abs() <= MAX_ABS_COORDINATE && image.y.abs() <= MAX_ABS_COORDINATE).then_some(image)
}

/// Like [`to_plane`], for drawing: near the south pole the image runs off to infinity and is cut at
/// [`REACH`] along the same direction.
fn to_plane_cut(p: Vec3) -> Vec2 {
    let d = 1.0 + p.z;
    let image = if d > RELATIVE_TOLERANCE {
        Vec2::new(p.x / d, p.y / d)
    } else {
        Vec2::new(p.x, p.y) * (REACH / p.x.hypot(p.y).max(f64::MIN_POSITIVE))
    };
    let r = image.length();
    if r > REACH {
        image * (REACH / r)
    } else {
        image
    }
}

/// Image on the plane of the plane direction `t` (a tangent vector at `v`): the angle of the arrow it
/// becomes. The map is conformal, so this is the true direction.
pub(crate) fn plane_heading(v: Vec3, t: Vec3) -> Option<f64> {
    let d = 1.0 + v.z;
    if d <= RELATIVE_TOLERANCE {
        return None;
    }
    let dx = (t.x - v.x * t.z / d) / d;
    let dy = (t.y - v.y * t.z / d) / d;
    Some(dy.atan2(dx))
}

/// A centre of the spherical triangle `abc` (unit vectors): where two of the great circles that define it
/// meet, whichever of the two opposite meeting points is nearer the triangle. `None` where they coincide.
pub(crate) fn triangle_centre(centre: CentreKind, a: Vec3, b: Vec3, c: Vec3) -> Option<Vec3> {
    let middle = |p: Vec3, q: Vec3| unit(p.add(q));
    // The normal of the great circle through two points.
    let circle = |p: Vec3, q: Vec3| unit(p.cross(q));
    let (first, second) = match centre {
        CentreKind::Centroid => (circle(a, middle(b, c)?)?, circle(b, middle(a, c)?)?),
        // Equidistant from two corners: perpendicular to the difference.
        CentreKind::Circumcentre => (unit(a.sub(b))?, unit(a.sub(c))?),
        CentreKind::Incentre => {
            let bisector = |p: Vec3, q: Vec3, r: Vec3| {
                let arms = perpendicular_part(q, p)?.add(perpendicular_part(r, p)?);
                unit(p.cross(unit(arms)?))
            };
            (bisector(a, b, c)?, bisector(b, a, c)?)
        }
        CentreKind::Orthocentre => {
            // The altitude from a corner passes through it and through the pole of the opposite side.
            let altitude = |p: Vec3, q: Vec3, r: Vec3| unit(p.cross(unit(q.cross(r))?));
            (altitude(a, b, c)?, altitude(b, a, c)?)
        }
    };
    let meet = unit(first.cross(second))?;
    let near = a.add(b).add(c);
    Some(if meet.dot(near) < 0.0 {
        meet.scale(-1.0)
    } else {
        meet
    })
}

/// The unit tangent at the sphere point `v` that is the plane direction `radians` anticlockwise from the x axis:
/// the inverse of [`plane_heading`]. `None` at the south pole.
pub(crate) fn plane_tangent(v: Vec3, radians: f64) -> Option<Vec3> {
    let p = to_plane(v)?;
    let (s, c) = radians.sin_cos();
    let along = p.x * c + p.y * s;
    let d = 1.0 + p.x * p.x + p.y * p.y;
    // The derivative of the inverse stereographic map `(2x, 2y, 1 - r²) / (1 + r²)` along `(c, s)`.
    let dn = Vec3::new(2.0 * c, 2.0 * s, -2.0 * along);
    unit(dn.sub(v.scale(2.0 * along)).scale(1.0 / d))
}

/// The plane heading, in radians, of the way from the sphere point `from` towards `to` along the shorter great
/// arc; `None` when they coincide or are opposite.
pub(crate) fn heading_towards(from: Vec3, to: Vec3) -> Option<f64> {
    plane_heading(from, perpendicular_part(to, from)?)
}

fn sp(positions: &Positions, id: &ObjectId) -> Option<SpherePoint> {
    from_plane(*positions.get(id)?)
}

pub(crate) fn vec(positions: &Positions, id: &ObjectId) -> Option<Vec3> {
    Some(sp(positions, id)?.vector())
}

pub(crate) fn unit(v: Vec3) -> Option<Vec3> {
    v.normalized()
}

/// Two unit vectors `(u, v)` perpendicular to the unit vector `n` and to each other, with `u × v = n`.
pub(crate) fn basis_of(n: Vec3) -> (Vec3, Vec3) {
    let helper = if n.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u = unit(helper.sub(n.scale(helper.dot(n)))).unwrap_or(Vec3::new(1.0, 0.0, 0.0));
    (u, n.cross(u))
}

/// The component of `v` perpendicular to the unit vector `n`, as a unit vector.
pub(crate) fn perpendicular_part(v: Vec3, n: Vec3) -> Option<Vec3> {
    let rest = v.sub(n.scale(v.dot(n)));
    (rest.length() > RELATIVE_TOLERANCE)
        .then(|| unit(rest))
        .flatten()
}

/// The point at fraction `t` of the shorter great arc from `a` to `b`.
fn slerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    match through(a, b) {
        Some(curve) => rotated(a, curve.n, angle_between(a, b) * t),
        None => a,
    }
}

/// The inside of a convex spherical polygon smaller than a hemisphere, as small flat triangles lying on the
/// sphere: a fan from the middle of the corners. Nothing for a polygon whose corners do not all lie around one
/// middle.
pub(crate) fn fill_pieces(corners: &[Vec3]) -> Vec<Vec<Vec3>> {
    let sum = corners
        .iter()
        .fold(Vec3::new(0.0, 0.0, 0.0), |sum, c| sum.add(*c));
    let Some(centre) = unit(sum) else {
        return Vec::new();
    };
    if corners.len() < 3 || corners.iter().any(|c| c.dot(centre) < 0.05) {
        return Vec::new();
    }
    let n = corners.len();
    let mut pieces = Vec::new();
    for (i, a) in corners.iter().enumerate() {
        fan_wedge(centre, *a, corners[(i + 1) % n], 6, &mut pieces);
    }
    pieces
}

/// The inside of a sector: a fan from the centre of its circle over the arc.
fn sector_fill_pieces(arc: &SArc) -> Vec<Vec<Vec3>> {
    const STEPS: usize = 24;
    let mut pieces = Vec::new();
    for i in 0..STEPS {
        let (a, b) = (
            arc.point_at(arc.sweep * i as f64 / STEPS as f64),
            arc.point_at(arc.sweep * (i + 1) as f64 / STEPS as f64),
        );
        fan_wedge(arc.centre, a, b, 4, &mut pieces);
    }
    pieces
}

/// The triangle `(centre, a, b)` on the sphere cut into `rows` rows of small flat triangles. Row `r` holds
/// `r + 1` points between the two sides.
fn fan_wedge(centre: Vec3, a: Vec3, b: Vec3, rows: usize, pieces: &mut Vec<Vec<Vec3>>) {
    let at = |r: usize, k: usize| {
        if r == 0 {
            centre
        } else {
            slerp(
                centre,
                slerp(a, b, k as f64 / r as f64),
                r as f64 / rows as f64,
            )
        }
    };
    for r in 0..rows {
        for k in 0..=r {
            pieces.push(vec![at(r, k), at(r + 1, k), at(r + 1, k + 1)]);
            if k < r {
                pieces.push(vec![at(r, k), at(r + 1, k + 1), at(r, k + 1)]);
            }
        }
    }
}

/// A measured value as the plane view writes it: four significant digits at most, no trailing zeros.
pub(crate) fn measure_number(value: f64) -> String {
    if !value.is_finite() {
        return "undefined".into();
    }
    if value != 0.0 && (value.abs() >= 1e5 || value.abs() < 1e-3) {
        return format!("{value:.3e}");
    }
    let decimals = if value == 0.0 {
        0
    } else {
        (3 - value.abs().log10().floor() as i32).max(0) as usize
    };
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// Most the spherical offset may reach, in radians, so a dimension line stays close to what it measures.
const MAX_SPHERICAL_OFFSET: f64 = 0.6;

/// The dimension line of the great arc between two points of the sphere: the small circle everywhere the
/// same angle from the arc (the sphere's version of a parallel), with a short gauge line from each end up to
/// it. `offset` is a distance on the plane at the middle of the arc, turned into an angle by the map's scale
/// there. `None` for equal or antipodal points, which have no single arc between them.
pub(crate) fn spherical_dimension(
    a: Vec3,
    b: Vec3,
    offset: f64,
    elliptic: bool,
) -> Option<crate::measure::Dimension> {
    use crate::measure::{adaptive_line, lower_side, Dimension};
    let normal = unit(a.cross(b))?;
    let length = angle_between(a, b);
    let on = |t: f64| rotated(a, normal, length * t);
    let beside = |p: Vec3, side: f64| p.scale(side.cos()).add(normal.scale(side.sin()));
    let middle = to_plane_cut(on(0.5));
    // The map stretches a step by `(1 + r²) / 2`, and an arc through the far side of the sphere meets enormous
    // stretches: the angle is chosen for the largest along it, so that neither the line nor its gauge lines
    // leave the arc by more than `offset` on the plane.
    let stretch = (0..=16)
        .map(|i| {
            let mut p = on(f64::from(i) / 16.0);
            // The elliptic disk shows what is south of the equator as its antipodes.
            if elliptic {
                p.z = p.z.abs();
            }
            let r2 = to_plane(p).map_or(1.0e12, |q| q.x * q.x + q.y * q.y);
            (1.0 + r2) / 2.0
        })
        .fold(1.0, f64::max);
    let side = (offset / stretch).min(MAX_SPHERICAL_OFFSET);
    // Stand off towards the bottom of the screen.
    let sign = if lower_side(middle, to_plane_cut(beside(on(0.5), side))) {
        1.0
    } else {
        -1.0
    };
    let side = side * sign;
    let line = adaptive_line(&|t| Some(to_plane_cut(beside(on(t), side))), 0.0, 1.0)?;
    let foot = |t: f64| -> Vec<Vec2> {
        (0..=4)
            .map(|i| to_plane_cut(beside(on(t), side * 1.15 * f64::from(i) / 4.0)))
            .collect()
    };
    Some(Dimension {
        line,
        feet: [foot(0.0), foot(1.0)],
        middle: to_plane_cut(beside(on(0.5), side)),
    })
}

pub(crate) fn angle_between(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

// ---------------------------------------------------------------------------------------------
// Great circles and circles
// ---------------------------------------------------------------------------------------------

/// A great circle, or an arc of one. Points are `cos t · u + sin t · (n × u)`, so `t` runs anticlockwise
/// about the normal `n`, as seen from outside the sphere, from the base point `u`.
#[derive(Clone, Copy)]
pub(crate) struct SCurve {
    pub(crate) n: Vec3,
    pub(crate) u: Vec3,
    /// `(start, sweep)` of an arc (a segment or a ray) with `sweep` in `(0, 2π)`; `None` for a whole circle.
    pub(crate) arc: Option<(f64, f64)>,
}

impl SCurve {
    pub(crate) fn whole(n: Vec3, u: Vec3) -> Self {
        Self { n, u, arc: None }
    }

    pub(crate) fn v(&self) -> Vec3 {
        self.n.cross(self.u)
    }

    pub(crate) fn point_at(&self, t: f64) -> Vec3 {
        self.u.scale(t.cos()).add(self.v().scale(t.sin()))
    }

    pub(crate) fn parameter(&self, p: Vec3) -> f64 {
        p.dot(self.v()).atan2(p.dot(self.u))
    }

    /// The range `[from, to]` of parameters the curve covers.
    pub(crate) fn range(&self) -> (f64, f64) {
        match self.arc {
            Some((s, w)) => (s, s + w),
            None => (0.0, TAU),
        }
    }

    pub(crate) fn contains_parameter(&self, t: f64) -> bool {
        match self.arc {
            None => true,
            Some((s, w)) => {
                let offset = (t - s).rem_euclid(TAU);
                offset <= w + PARAMETER_TOLERANCE || offset >= TAU - PARAMETER_TOLERANCE
            }
        }
    }

    /// `t` moved to the nearest parameter the curve covers.
    pub(crate) fn clamp(&self, t: f64) -> f64 {
        let Some((s, w)) = self.arc else { return t };
        let offset = (t - s).rem_euclid(TAU);
        if offset <= w {
            s + offset
        } else if offset - w < TAU - offset {
            s + w
        } else {
            s
        }
    }
}

/// A circle of the sphere: the points at angular distance `rho` from `center`.
#[derive(Clone, Copy)]
pub(crate) struct SCircle {
    pub(crate) center: Vec3,
    pub(crate) rho: f64,
    /// Direction of parameter 0 (a unit vector perpendicular to the centre).
    pub(crate) u: Vec3,
}

impl SCircle {
    pub(crate) fn new(center: Vec3, rho: f64, towards: Option<Vec3>) -> Option<Self> {
        if !(MIN_RADIUS..=PI - MIN_RADIUS).contains(&rho) || !rho.is_finite() {
            return None;
        }
        let u = towards
            .and_then(|p| perpendicular_part(p, center))
            .unwrap_or_else(|| basis_of(center).0);
        Some(Self { center, rho, u })
    }

    pub(crate) fn v(&self) -> Vec3 {
        self.center.cross(self.u)
    }

    pub(crate) fn point_at(&self, t: f64) -> Vec3 {
        self.center
            .scale(self.rho.cos())
            .add(self.u.scale(t.cos() * self.rho.sin()))
            .add(self.v().scale(t.sin() * self.rho.sin()))
    }

    pub(crate) fn parameter(&self, p: Vec3) -> f64 {
        p.dot(self.v()).atan2(p.dot(self.u))
    }

    /// The circle as drawn in the plane: centre and radius of a Euclidean circle. The plane `c·x = cos ρ`
    /// becomes `(cos ρ + c_z)|z|² - 2 (c_x X + c_y Y) + (cos ρ - c_z) = 0`. A circle through the south
    /// pole is a line there; it is drawn as a very large circle instead.
    pub(crate) fn image(&self) -> Option<(Vec2, f64)> {
        let c = self.center;
        let mut a = self.rho.cos() + c.z;
        if a.abs() < 1.0e-9 {
            a = if a < 0.0 { -1.0e-9 } else { 1.0e-9 };
        }
        let center = Vec2::new(c.x / a, c.y / a);
        let radius = self.rho.sin() / a.abs();
        (center.length() <= MAX_ABS_COORDINATE && radius <= MAX_ABS_COORDINATE)
            .then_some((center, radius))
    }
}

/// A great circle through two points, oriented from `a` towards `b`.
pub(crate) fn through(a: Vec3, b: Vec3) -> Option<SCurve> {
    let normal = a.cross(b);
    if normal.length() <= RELATIVE_TOLERANCE {
        return None;
    }
    Some(SCurve::whole(unit(normal)?, a))
}

pub(crate) fn scurve(index: &Index, id: ObjectId, positions: &Positions) -> Option<SCurve> {
    match &index.get(&id)?.kind {
        ObjectKind::Line { start, end } => through(vec(positions, start)?, vec(positions, end)?),
        ObjectKind::Segment { start, end } => {
            let (a, b) = (vec(positions, start)?, vec(positions, end)?);
            let mut curve = through(a, b)?;
            curve.arc = Some((0.0, angle_between(a, b)));
            Some(curve)
        }
        ObjectKind::Ray {
            start,
            through: second,
        } => {
            let (a, b) = (vec(positions, start)?, vec(positions, second)?);
            let mut curve = through(a, b)?;
            curve.arc = Some((0.0, PI));
            Some(curve)
        }
        ObjectKind::Perpendicular {
            through: p,
            reference,
        } => {
            let reference = scurve(index, *reference, positions)?;
            let p = vec(positions, p)?;
            // The great circle through `p` and the poles of the reference; a pole itself has many.
            let normal = p.cross(reference.n);
            if normal.length() <= RELATIVE_TOLERANCE {
                return None;
            }
            Some(SCurve::whole(unit(normal)?, p))
        }
        ObjectKind::PerpendicularBisector { a, b } => {
            let (a, b) = (vec(positions, a)?, vec(positions, b)?);
            let normal = unit(a.sub(b))?;
            let middle = unit(a.add(b)).unwrap_or_else(|| basis_of(normal).0);
            Some(SCurve::whole(normal, middle))
        }
        ObjectKind::AngleBisector { a, vertex, b } => {
            let v = vec(positions, vertex)?;
            let ta = perpendicular_part(vec(positions, a)?, v)?;
            let tb = perpendicular_part(vec(positions, b)?, v)?;
            // Opposite arms bisect in every direction at once.
            let along = unit(ta.add(tb))?;
            Some(SCurve::whole(unit(v.cross(along))?, v))
        }
        ObjectKind::Tangent {
            point,
            circle,
            index: which,
        } => {
            let ring = scircle(index, *circle, positions)?;
            let p = vec(positions, point)?;
            let e1 = perpendicular_part(ring.center, p)?;
            let e2 = p.cross(e1);
            let r = ring.center.dot(e1);
            let ratio = ring.rho.sin() / r;
            if ratio > 1.0 + RELATIVE_TOLERANCE {
                return None;
            }
            let phi = ratio.min(1.0).acos();
            let sign = if *which == 0 { 1.0 } else { -1.0 };
            let n = e1.scale(phi.cos()).add(e2.scale(sign * phi.sin()));
            Some(SCurve::whole(unit(n)?, p))
        }
        ObjectKind::TangentAt { point } => {
            let ObjectKind::PointOn { curve, .. } = &index.get(point)?.kind else {
                return None;
            };
            let p = vec(positions, point)?;
            if let Some(conic) = sconic(index, *curve, positions, false) {
                let ObjectKind::PointOn { parameter, .. } = &index.get(point)?.kind else {
                    return None;
                };
                return Some(SCurve::whole(conic.tangent(*parameter)?, p));
            }
            match scircle(index, *curve, positions) {
                Some(ring) => Some(SCurve::whole(perpendicular_part(ring.center, p)?, p)),
                None => {
                    if let Some(arc) = sarc(&index.get(curve)?.kind, positions) {
                        return Some(SCurve::whole(perpendicular_part(arc.centre, p)?, p));
                    }
                    let mut whole = scurve(index, *curve, positions)?;
                    whole.arc = None;
                    Some(whole)
                }
            }
        }
        ObjectKind::Polar { of } => {
            let pole = vec(positions, of)?;
            Some(SCurve::whole(pole, basis_of(pole).0))
        }
        _ => None,
    }
}

fn scircle(index: &Index, id: ObjectId, positions: &Positions) -> Option<SCircle> {
    match &index.get(&id)?.kind {
        ObjectKind::Circle { center, through } => {
            let (c, p) = (vec(positions, center)?, vec(positions, through)?);
            SCircle::new(c, angle_between(c, p), Some(p))
        }
        ObjectKind::CircleRadius { center, radius } => {
            SCircle::new(vec(positions, center)?, *radius, None)
        }
        ObjectKind::CircleCompass { center, a, b } => SCircle::new(
            vec(positions, center)?,
            angle_between(vec(positions, a)?, vec(positions, b)?),
            None,
        ),
        ObjectKind::CircleThroughThree { a, b, c } => {
            let (a, b, c) = (vec(positions, a)?, vec(positions, b)?, vec(positions, c)?);
            // The plane of the three points cuts the sphere in the circle; its normal points at the nearer pole.
            let normal = unit(b.sub(a).cross(c.sub(a)))?;
            let normal = if normal.dot(a) < 0.0 {
                normal.scale(-1.0)
            } else {
                normal
            };
            SCircle::new(normal, normal.dot(a).clamp(-1.0, 1.0).acos(), Some(a))
        }
        _ => None,
    }
}

/// A line, segment, ray, … or a circle of a spherical document.
#[derive(Clone, Copy)]
pub(crate) enum Shape {
    Curve(SCurve),
    Circle(SCircle),
}

fn shape(index: &Index, id: ObjectId, positions: &Positions) -> Option<Shape> {
    scurve(index, id, positions)
        .map(Shape::Curve)
        .or_else(|| scircle(index, id, positions).map(Shape::Circle))
}

/// A shape that can be met: a line, segment, circle, … or the arc of an `Arc`, `Sector` or `Semicircle`, which is
/// its circle with the sweep it keeps from parameter 0.
type Reach = (Shape, Option<f64>);

fn reach(index: &Index, id: ObjectId, positions: &Positions) -> Option<Reach> {
    shape(index, id, positions).map(|s| (s, None)).or_else(|| {
        let arc = sarc(&index.get(&id)?.kind, positions)?;
        Some((Shape::Circle(arc.circle), Some(arc.sweep)))
    })
}

/// Whether the parameter `t` of a circle lies on the arc that sweeps from 0.
pub(crate) fn sweep_holds(sweep: f64, t: f64) -> bool {
    let t = t.rem_euclid(TAU);
    t <= sweep + PARAMETER_TOLERANCE || t >= TAU - PARAMETER_TOLERANCE
}

/// The parameter on the arc that sweeps from 0 nearest to `t`: its own, or the nearer end.
pub(crate) fn sweep_nearest(sweep: f64, t: f64) -> f64 {
    let t = t.rem_euclid(TAU);
    if t <= sweep {
        t
    } else if t - sweep < TAU - t {
        sweep
    } else {
        0.0
    }
}

/// [`meet`], but an arc is met only where it runs.
fn meeting(first: Reach, second: Reach, which: u8) -> Option<Vec3> {
    let p = meet(first.0, second.0, which)?;
    let runs = |(shape, sweep): Reach| match (shape, sweep) {
        (Shape::Circle(c), Some(sweep)) => sweep_holds(sweep, c.parameter(p)),
        _ => true,
    };
    (runs(first) && runs(second)).then_some(p)
}

/// The `which`-th point where two shapes meet. Two great circles meet in two opposite points; a great
/// circle and a circle, or two circles, in up to two; arcs and rays keep only the points they contain.
pub(crate) fn meet(first: Shape, second: Shape, which: u8) -> Option<Vec3> {
    let sign = if which == 0 { 1.0 } else { -1.0 };
    let p = match (first, second) {
        (Shape::Curve(a), Shape::Curve(b)) => unit(a.n.cross(b.n))?.scale(sign),
        (Shape::Curve(a), Shape::Circle(c)) | (Shape::Circle(c), Shape::Curve(a)) => {
            // On the great circle: (c·u) cos t + (c·v) sin t = cos ρ.
            let (cu, cv) = (c.center.dot(a.u), c.center.dot(a.v()));
            let r = cu.hypot(cv);
            let ratio = c.rho.cos() / r;
            if r <= RELATIVE_TOLERANCE || ratio.abs() > 1.0 + RELATIVE_TOLERANCE {
                return None;
            }
            let t = cv.atan2(cu) + sign * ratio.clamp(-1.0, 1.0).acos();
            a.point_at(t)
        }
        (Shape::Circle(a), Shape::Circle(b)) => {
            let g = a.center.dot(b.center);
            let denominator = 1.0 - g * g;
            if denominator <= RELATIVE_TOLERANCE {
                return None;
            }
            let alpha = (a.rho.cos() - g * b.rho.cos()) / denominator;
            let beta = (b.rho.cos() - g * a.rho.cos()) / denominator;
            let base = a.center.scale(alpha).add(b.center.scale(beta));
            let gamma2 = 1.0 - base.dot(base);
            if gamma2 < -RELATIVE_TOLERANCE {
                return None;
            }
            let along = unit(a.center.cross(b.center))?;
            base.add(along.scale(sign * gamma2.max(0.0).sqrt()))
        }
    };
    let reaches = |s: Shape| match s {
        Shape::Curve(c) => c.contains_parameter(c.parameter(p)),
        Shape::Circle(_) => true,
    };
    (reaches(first) && reaches(second)).then_some(p)
}

/// The `which`-th point where a conic meets a line, a circle or another conic: in order along the line or
/// circle, or along the first conic when both are conics.
fn conic_meeting(
    index: &Index,
    first: ObjectId,
    second: ObjectId,
    positions: &Positions,
    which: u8,
) -> Option<Vec3> {
    let (conic, other) = match sconic(index, first, positions, false) {
        Some(conic) => (conic, second),
        None => (sconic(index, second, positions, false)?, first),
    };
    let found = if let Some(second) = sconic(index, other, positions, false) {
        meet_conics(&conic, &second)
    } else {
        match reach(index, other, positions)? {
            (Shape::Curve(c), _) => {
                let (from, to) = c.range();
                meet_path(&|t| c.point_at(t), from, to, &conic)
            }
            (Shape::Circle(c), sweep) => {
                meet_path(&|t| c.point_at(t), 0.0, sweep.unwrap_or(TAU), &conic)
            }
        }
    };
    found.get(usize::from(which)).copied()
}

/// The point of the curve or circle `curve` at `parameter`.
fn on_curve(index: &Index, curve: ObjectId, positions: &Positions, parameter: f64) -> Option<Vec3> {
    if let Some(conic) = sconic(index, curve, positions, false) {
        return conic.point(parameter);
    }
    if let Some(c) = scurve(index, curve, positions) {
        return Some(c.point_at(c.clamp(parameter)));
    }
    if let Some(arc) = sarc(&index.get(&curve)?.kind, positions) {
        return Some(arc.point_at(parameter.clamp(0.0, arc.sweep)));
    }
    Some(scircle(index, curve, positions)?.point_at(parameter))
}

/// Rotation of `p` about the unit axis by `radians`, anticlockwise as seen from the tip of the axis.
pub(crate) fn rotated(p: Vec3, axis: Vec3, radians: f64) -> Vec3 {
    let (sin, cos) = radians.sin_cos();
    p.scale(cos)
        .add(axis.cross(p).scale(sin))
        .add(axis.scale(axis.dot(p) * (1.0 - cos)))
}

/// An arc of a circle: `start` and `sweep` are circle parameters.
#[derive(Clone, Copy)]
pub(crate) struct SArc {
    circle: SCircle,
    start: f64,
    sweep: f64,
    /// The centre of the circle and the end points on it, for outlines and measures.
    centre: Vec3,
}

impl SArc {
    fn point_at(&self, t: f64) -> Vec3 {
        self.circle.point_at(self.start + t)
    }

    pub(crate) fn length(&self) -> f64 {
        self.circle.rho.sin() * self.sweep
    }

    pub(crate) fn sector_area(&self) -> f64 {
        (1.0 - self.circle.rho.cos()) * self.sweep
    }
}

/// The arc of an `Arc`, `Sector` or `Semicircle`: anticlockwise about the centre from the start to the
/// direction of the end point (a semicircle runs from `b` round the midpoint to `a`).
fn sarc(kind: &ObjectKind, positions: &Positions) -> Option<SArc> {
    match kind {
        ObjectKind::Arc { center, start, end } | ObjectKind::Sector { center, start, end } => {
            let (c, s, e) = (
                vec(positions, center)?,
                vec(positions, start)?,
                vec(positions, end)?,
            );
            let circle = SCircle::new(c, angle_between(c, s), Some(s))?;
            let toward = perpendicular_part(e, c)?;
            let t = toward.dot(circle.v()).atan2(toward.dot(circle.u));
            let sweep = t.rem_euclid(TAU);
            Some(SArc {
                circle,
                start: 0.0,
                sweep: if sweep <= 1.0e-12 { TAU } else { sweep },
                centre: c,
            })
        }
        ObjectKind::Semicircle { a, b } => {
            let (a, b) = (vec(positions, a)?, vec(positions, b)?);
            let middle = unit(a.add(b))?;
            let circle = SCircle::new(middle, angle_between(a, b) / 2.0, Some(b))?;
            Some(SArc {
                circle,
                start: 0.0,
                sweep: PI,
                centre: middle,
            })
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Tessellation
// ---------------------------------------------------------------------------------------------

/// Appends the points of `f` over `[t0, t1]` as `x, y` pairs, both ends included, so that the polyline
/// stays within `tolerance_px` of the curve on a screen of `pixels_per_unit` pixels per plane unit.
pub(crate) fn tessellate(
    f: &dyn Fn(f64) -> Vec2,
    t0: f64,
    t1: f64,
    pixels_per_unit: f64,
    tolerance_px: f64,
    out: &mut Vec<f64>,
) {
    const START: usize = 24;
    let tolerance = tolerance_px / pixels_per_unit.max(f64::MIN_POSITIVE);
    fn refine(
        f: &dyn Fn(f64) -> Vec2,
        (ta, a): (f64, Vec2),
        (tb, b): (f64, Vec2),
        tolerance: f64,
        depth: u32,
        out: &mut Vec<f64>,
    ) {
        let tm = (ta + tb) / 2.0;
        let m = f(tm);
        let chord = (a + b) * 0.5;
        if depth < 12 && m.distance(chord) > tolerance {
            refine(f, (ta, a), (tm, m), tolerance, depth + 1, out);
            refine(f, (tm, m), (tb, b), tolerance, depth + 1, out);
        } else {
            out.extend([m.x, m.y, b.x, b.y]);
        }
    }
    let first = f(t0);
    out.extend([first.x, first.y]);
    let mut previous = (t0, first);
    for i in 1..=START {
        let t = t0 + (t1 - t0) * i as f64 / START as f64;
        let here = (t, f(t));
        // A midpoint is always added, so a closed loop that returns to its start is not mistaken for a point.
        refine(f, previous, here, tolerance, 0, out);
        previous = here;
    }
}

/// Outline of the arc from `t0` to `t1` of a great circle.
fn curve_polyline(curve: &SCurve, t0: f64, t1: f64, ppu: f64, tol: f64, out: &mut Vec<f64>) {
    tessellate(&|t| to_plane_cut(curve.point_at(t)), t0, t1, ppu, tol, out);
}

/// The great arc from `a` to `b` (the shorter one), without its last point.
fn side_polyline(a: Vec3, b: Vec3, ppu: f64, tol: f64, out: &mut Vec<f64>) -> Option<()> {
    let mut curve = through(a, b)?;
    let sweep = angle_between(a, b);
    curve.arc = Some((0.0, sweep));
    let mut side = Vec::new();
    curve_polyline(&curve, 0.0, sweep, ppu, tol, &mut side);
    side.truncate(side.len().saturating_sub(2));
    out.extend(side);
    Some(())
}

fn polygon_points(positions: &Positions, vertices: &[ObjectId]) -> Option<Vec<Vec3>> {
    vertices.iter().map(|v| vec(positions, v)).collect()
}

fn polygon_outline(points: &[Vec3], ppu: f64, tol: f64) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    for (i, a) in points.iter().enumerate() {
        side_polyline(*a, points[(i + 1) % points.len()], ppu, tol, &mut out)?;
    }
    Some(out)
}

/// Perimeter and area of the polygon whose corners are `points`: the area is of the smaller of the
/// two regions the outline cuts the sphere into (the signed triangle areas of a fan from the first corner
/// add up to the area on the left of the outline).
pub(crate) fn polygon_metrics(points: &[Vec3]) -> Option<(f64, f64)> {
    if points.len() < 3 {
        return None;
    }
    let mut perimeter = 0.0;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if a.cross(b).length() <= RELATIVE_TOLERANCE {
            return None;
        }
        perimeter += angle_between(*a, b);
    }
    let mut left = 0.0;
    for pair in points[1..].windows(2) {
        // Excess of the triangle (a, b, c): tan(E/2) = a·(b×c) / (1 + a·b + b·c + c·a).
        let (a, b, c) = (points[0], pair[0], pair[1]);
        let numerator = a.dot(b.cross(c));
        let denominator = 1.0 + a.dot(b) + b.dot(c) + c.dot(a);
        left += 2.0 * numerator.atan2(denominator);
    }
    let left = left.rem_euclid(2.0 * TAU);
    Some((perimeter, left.min(2.0 * TAU - left)))
}

fn sector_outline(arc: &SArc, ppu: f64, tol: f64) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    let (start, end) = (arc.point_at(0.0), arc.point_at(arc.sweep));
    side_polyline(arc.centre, start, ppu, tol, &mut out)?;
    let mut rim = Vec::new();
    tessellate(
        &|t| to_plane_cut(arc.point_at(t)),
        0.0,
        arc.sweep,
        ppu,
        tol,
        &mut rim,
    );
    // The first rim point is the start, already listed.
    out.extend(rim.iter().skip(2));
    let mut back = Vec::new();
    side_polyline(end, arc.centre, ppu, tol, &mut back)?;
    // The last arc point is the end already; the centre is the first vertex.
    out.extend(back.iter().skip(2));
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// The Construction
// ---------------------------------------------------------------------------------------------

/// Vertex of an angle object and the directions (in the plane) of its two arms there.
fn angle_at(index: &Index, positions: &Positions, kind: &ObjectKind) -> Option<(Vec2, f64, f64)> {
    let (v, ta, tb) = match kind {
        ObjectKind::Angle { a, vertex, b, .. } => {
            let v = vec(positions, vertex)?;
            (
                v,
                perpendicular_part(vec(positions, a)?, v)?,
                perpendicular_part(vec(positions, b)?, v)?,
            )
        }
        ObjectKind::LineAngle { first, second } => {
            let (f, s) = (
                scurve(index, *first, positions)?,
                scurve(index, *second, positions)?,
            );
            let v = unit(f.n.cross(s.n))?;
            (v, unit(f.n.cross(v))?, unit(s.n.cross(v))?)
        }
        _ => return None,
    };
    Some((to_plane(v)?, plane_heading(v, ta)?, plane_heading(v, tb)?))
}

impl Construction {
    /// The direction, in degrees anticlockwise from the x axis, of the way from `centre` towards `position` in
    /// the curved plane of this document, as drawn there; `None` on the centre or where there is no one way.
    pub(crate) fn heading_degrees(&self, centre: Vec2, position: Vec2) -> Option<f64> {
        let radians = match self.geometry.family {
            GeometryFamily::Hyperbolic => {
                let way = crate::hyperbolic::HPoint::new(centre)
                    .ok()?
                    .direction_to(crate::hyperbolic::HPoint::new(position).ok()?)
                    .ok()?;
                way.y.atan2(way.x)
            }
            GeometryFamily::Spherical | GeometryFamily::Elliptic => {
                let (v, w) = (from_plane(centre)?.vector(), from_plane(position)?.vector());
                // Opposite points are one in the elliptic plane: go the shorter way.
                let w = if self.is_elliptic() && v.dot(w) < 0.0 {
                    w.scale(-1.0)
                } else {
                    w
                };
                heading_towards(v, w)?
            }
            GeometryFamily::Riemannian => self.riemann_heading(centre, position)?,
            _ => {
                // On a glued surface by the short way.
                let way = self.glue().map_or(position, |g| g.lift(position, centre)) - centre;
                if way.length() <= RELATIVE_TOLERANCE {
                    return None;
                }
                way.y.atan2(way.x)
            }
        };
        Some(radians.to_degrees())
    }

    pub(crate) fn is_spherical(&self) -> bool {
        self.geometry.family == GeometryFamily::Spherical
    }

    /// Whether the document is in a geometry whose objects are computed by a family module rather
    /// than by the Euclidean code.
    pub(crate) fn is_curved(&self) -> bool {
        self.is_spherical()
            || self.is_elliptic()
            || self.is_hyperbolic()
            || self.is_projective()
            || self.is_kappa()
            || self.is_ck()
            || self.is_metric_plane()
            || self.is_riemannian()
            || self.is_inversive()
            || self.is_polyhedral()
            || self.is_finite_plane()
            || self.own_plane().is_some()
            || self.glue().is_some()
    }

    /// An empty spherical document: the unit sphere, shown by its stereographic image.
    pub fn new_spherical() -> Self {
        let mut c = Self::new();
        c.geometry = crate::geometry::GeometryConfig::new(GeometryFamily::Spherical);
        c
    }

    pub(crate) fn spherical_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::Rotate { .. }
                | ObjectKind::Translate { .. }
                | ObjectKind::Offset { .. }
                | ObjectKind::TriangleCentre { .. }
                | ObjectKind::Text { .. }
                | ObjectKind::Ellipse { .. }
                | ObjectKind::Hyperbola { .. }
                | ObjectKind::Parabola { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Tangent { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Arc { .. }
                | ObjectKind::Sector { .. }
                | ObjectKind::Semicircle { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Nearest { .. }
                | ObjectKind::Locus { .. }
                | ObjectKind::Antipode { .. }
                | ObjectKind::Pole { .. }
                | ObjectKind::Polar { .. }
        )
    }

    pub(crate) fn validate_spherical(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in spherical geometry"
            )))
        };
        if !self
            .constraints
            .iter()
            .all(|c| c.applies_in(GeometryFamily::Spherical))
        {
            return unsupported("some of these constraints");
        }
        let supported =
            |s: &crate::solid::Solid| self.is_sphere_space() && crate::ssolid::supports(&s.kind);
        if !self.space.is_empty() || !self.solids.iter().all(supported) {
            return unsupported(if self.is_sphere_space() {
                "some of these 3D objects"
            } else {
                "3D objects"
            });
        }
        for object in &self.objects {
            if !Self::spherical_kind_supported(&object.kind) {
                return unsupported("some of these objects");
            }
        }
        Ok(())
    }

    /// Positions (plane images) of every defined point of a spherical document, in ID order.
    pub(crate) fn spherical_positions(&self) -> Positions {
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut positions: Positions = HashMap::new();
        for object in ordered {
            if let ObjectKind::Point { position } = &object.kind {
                if position.is_finite() {
                    positions.insert(object.id, *position);
                }
                continue;
            }
            let at = |id: &ObjectId| vec(&positions, id);
            let found: Option<Vec3> = match &object.kind {
                ObjectKind::Midpoint { a, b } => match (sp(&positions, a), sp(&positions, b)) {
                    (Some(a), Some(b)) => a.midpoint(b).ok().map(SpherePoint::vector),
                    _ => None,
                },
                ObjectKind::Center { of } => scircle(&index, *of, &positions).map(|c| c.center),
                ObjectKind::Antipode { of } => at(of).map(|p| p.scale(-1.0)),
                ObjectKind::Pole { of } => scurve(&index, *of, &positions).map(|c| c.n),
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                    ..
                } => match (
                    reach(&index, *first, &positions),
                    reach(&index, *second, &positions),
                ) {
                    (Some(a), Some(b)) => meeting(a, b, *which),
                    _ => conic_meeting(&index, *first, *second, &positions, *which),
                },
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => on_curve(&index, *curve, &positions, *parameter),
                ObjectKind::Reflect { point, mirror } => {
                    match (at(point), scurve(&index, *mirror, &positions)) {
                        (Some(p), Some(m)) => Some(p.sub(m.n.scale(2.0 * p.dot(m.n)))),
                        _ => None,
                    }
                }
                ObjectKind::Rotate {
                    point,
                    center,
                    degrees,
                } => match (at(point), at(center)) {
                    (Some(p), Some(c)) => Some(rotated(p, c, degrees.to_radians())),
                    _ => None,
                },
                ObjectKind::Translate { point, from, to } => match (at(point), at(from), at(to)) {
                    (Some(p), Some(f), Some(t)) => {
                        unit(f.cross(t)).map(|axis| rotated(p, axis, angle_between(f, t)))
                    }
                    _ => None,
                },
                ObjectKind::TriangleCentre { a, b, c, centre } => match (at(a), at(b), at(c)) {
                    (Some(a), Some(b), Some(c)) => triangle_centre(*centre, a, b, c),
                    _ => None,
                },
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                } => at(from).and_then(|v| {
                    let t = plane_tangent(v, degrees.to_radians())?;
                    Some(v.scale(length.cos()).add(t.scale(length.sin())))
                }),
                _ => None,
            };
            if let Some(plane) = found
                .and_then(|v| SpherePoint::new(v).ok())
                .and_then(|p| to_plane(p.vector()))
            {
                positions.insert(object.id, plane);
            }
        }
        positions
    }

    /// Whether `id` is a line, segment, ray, perpendicular, … with a defined great circle.
    pub(crate) fn spherical_curve_defined(&self, id: ObjectId) -> bool {
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        scurve(&index, id, &positions).is_some()
    }

    /// Whether the geometry of the object `id` exists with the current points. Other kinds always do.
    pub(crate) fn spherical_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        match &object.kind {
            ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::Perpendicular { .. }
            | ObjectKind::PerpendicularBisector { .. }
            | ObjectKind::AngleBisector { .. }
            | ObjectKind::Tangent { .. }
            | ObjectKind::TangentAt { .. }
            | ObjectKind::Polar { .. } => scurve(&index, id, &positions).is_some(),
            ObjectKind::Circle { .. }
            | ObjectKind::CircleRadius { .. }
            | ObjectKind::CircleCompass { .. }
            | ObjectKind::CircleThroughThree { .. } => scircle(&index, id, &positions)
                .and_then(|c| c.image())
                .is_some(),
            ObjectKind::Arc { .. } | ObjectKind::Sector { .. } | ObjectKind::Semicircle { .. } => {
                sarc(&object.kind, &positions).is_some()
            }
            ObjectKind::Polygon { vertices } => polygon_points(&positions, vertices)
                .and_then(|p| polygon_metrics(&p))
                .is_some(),
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                angle_at(&index, &positions, &object.kind).is_some()
            }
            ObjectKind::Ellipse { .. }
            | ObjectKind::Hyperbola { .. }
            | ObjectKind::Parabola { .. }
            | ObjectKind::ConicFive { .. } => {
                sconic(&index, id, &positions, false).is_some_and(|c| c.exists())
            }
            _ => true,
        }
    }

    /// Whether two shapes meet in their `index`-th point.
    pub(crate) fn spherical_curves_meet(
        &self,
        first: ObjectId,
        second: ObjectId,
        which: u8,
    ) -> bool {
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        match (
            reach(&index, first, &positions),
            reach(&index, second, &positions),
        ) {
            (Some(a), Some(b)) => meeting(a, b, which).and_then(to_plane).is_some(),
            _ => conic_meeting(&index, first, second, &positions, which)
                .and_then(to_plane)
                .is_some(),
        }
    }

    /// Circles as drawn in the plane: Euclidean `(centre, radius)`.
    pub(crate) fn spherical_circle_images(&self) -> BTreeMap<ObjectId, (Vec2, f64)> {
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        self.objects
            .iter()
            .filter_map(|o| Some((o.id, scircle(&index, o.id, &positions)?.image()?)))
            .filter(|(_, (_, radius))| *radius <= FLAT_RADIUS)
            .collect()
    }

    /// Where the middle of an arc is drawn.
    pub(crate) fn spherical_arc_middle(arc: &SArc) -> Vec2 {
        to_plane_cut(arc.point_at(arc.sweep / 2.0))
    }

    /// Every angle as `(id, vertex, first, sweep)`: the arm towards the first point leaves at `first`
    /// radians and the angle opens anticlockwise by `sweep`, as in the plane (the map is conformal).
    pub fn spherical_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64)> {
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        self.objects
            .iter()
            .filter_map(|o| {
                let (vertex, first, second) = angle_at(&index, &positions, &o.kind)?;
                let (first, sweep) = o.kind.arc(first, second);
                Some((o.id, vertex, first, sweep))
            })
            .collect()
    }

    /// Polylines `(id, [x0, y0, ...])` of every defined line, segment, ray, … polygon, arc and sector.
    pub fn spherical_curves(&self, ppu: f64, tol: f64) -> Vec<(ObjectId, Vec<f64>)> {
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut out = Vec::new();
        for object in &self.objects {
            let mut points = Vec::new();
            match &object.kind {
                ObjectKind::Polygon { vertices } => {
                    let Some(outline) = polygon_points(&positions, vertices)
                        .and_then(|p| polygon_outline(&p, ppu, tol))
                    else {
                        continue;
                    };
                    points = outline;
                }
                ObjectKind::Arc { .. } | ObjectKind::Semicircle { .. } => {
                    let Some(arc) = sarc(&object.kind, &positions) else {
                        continue;
                    };
                    tessellate(
                        &|t| to_plane_cut(arc.point_at(t)),
                        0.0,
                        arc.sweep,
                        ppu,
                        tol,
                        &mut points,
                    );
                }
                ObjectKind::Sector { .. } => {
                    let Some(outline) =
                        sarc(&object.kind, &positions).and_then(|a| sector_outline(&a, ppu, tol))
                    else {
                        continue;
                    };
                    points = outline;
                }
                ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Tangent { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Polar { .. } => {
                    let Some(curve) = scurve(&index, object.id, &positions) else {
                        continue;
                    };
                    let (from, to) = curve.range();
                    curve_polyline(&curve, from, to, ppu, tol, &mut points);
                }
                ObjectKind::Ellipse { .. }
                | ObjectKind::Hyperbola { .. }
                | ObjectKind::Parabola { .. }
                | ObjectKind::ConicFive { .. } => {
                    let Some(conic) = sconic(&index, object.id, &positions, false) else {
                        continue;
                    };
                    for (k, from, to) in conic.runs() {
                        if !points.is_empty() {
                            points.extend([f64::NAN, f64::NAN]);
                        }
                        tessellate(
                            &|t| to_plane_cut(conic.at_or_end(k, t)),
                            from,
                            to,
                            ppu,
                            tol,
                            &mut points,
                        );
                    }
                }
                ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. } => {
                    let Some(circle) = scircle(&index, object.id, &positions) else {
                        continue;
                    };
                    // Only the circles that do not fit a Euclidean circle in the plane come this way.
                    if circle.image().is_some_and(|(_, r)| r <= FLAT_RADIUS) {
                        continue;
                    }
                    tessellate(
                        &|t| to_plane_cut(circle.point_at(t)),
                        0.0,
                        TAU,
                        ppu,
                        tol,
                        &mut points,
                    );
                }
                _ => continue,
            }
            out.push((object.id, points));
        }
        out
    }

    /// Polyline of the great circle (or its arc or half) through two loose plane points, for the rubber
    /// band of a line tool. `kind` is `"line"`, `"segment"` or `"ray"`.
    pub fn spherical_preview(a: Vec2, b: Vec2, kind: &str, ppu: f64, tol: f64) -> Vec<f64> {
        let (Some(a), Some(b)) = (from_plane(a), from_plane(b)) else {
            return Vec::new();
        };
        let (a, b) = (a.vector(), b.vector());
        let Some(mut curve) = through(a, b) else {
            return Vec::new();
        };
        match kind {
            "segment" => curve.arc = Some((0.0, angle_between(a, b))),
            "ray" => curve.arc = Some((0.0, PI)),
            _ => {}
        }
        let (from, to) = curve.range();
        let mut points = Vec::new();
        curve_polyline(&curve, from, to, ppu, tol, &mut points);
        points
    }

    /// Centre and radius, in the plane, of the circle about `center` through `through`.
    pub fn spherical_circle_preview(center: Vec2, through: Vec2) -> Option<(Vec2, f64)> {
        let (c, p) = (from_plane(center)?.vector(), from_plane(through)?.vector());
        SCircle::new(c, angle_between(c, p), Some(p))?.image()
    }

    /// The parameter of the point of `curve` nearest to `near`: where a point placed or dragged there goes.
    pub(crate) fn spherical_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let p = from_plane(near)?.vector();
        if let Some(conic) = sconic(&index, curve, &positions, false) {
            return conic.project(p, false);
        }
        if let Some(c) = scurve(&index, curve, &positions) {
            return Some(c.clamp(c.parameter(p)));
        }
        if let Some(arc) = sarc(&index.get(&curve)?.kind, &positions) {
            return Some(sweep_nearest(arc.sweep, arc.circle.parameter(p)));
        }
        Some(scircle(&index, curve, &positions)?.parameter(p))
    }

    /// Spherical distance (radians) between two points of a spherical document.
    pub fn spherical_distance(&self, a: ObjectId, b: ObjectId) -> Option<f64> {
        let positions = self.spherical_positions();
        Some(angle_between(vec(&positions, &a)?, vec(&positions, &b)?))
    }

    /// Spherical angle (radians, anticlockwise from the arm to `a` to the arm to `b`) at `vertex`.
    pub fn spherical_angle(&self, a: ObjectId, vertex: ObjectId, b: ObjectId) -> Option<f64> {
        let positions = self.spherical_positions();
        let v = vec(&positions, &vertex)?;
        let ta = perpendicular_part(vec(&positions, &a)?, v)?;
        let tb = perpendicular_part(vec(&positions, &b)?, v)?;
        Some(ta.cross(tb).dot(v).atan2(ta.dot(tb)).rem_euclid(TAU))
    }

    /// Current value and label position of every measurement in a spherical document. Lengths and
    /// radii are angles in radians on the unit sphere and areas are in steradians; no dimension lines.
    pub(crate) fn spherical_measurements(
        &self,
        pixels_per_unit: f64,
    ) -> Vec<crate::measure::Measurement> {
        use crate::measure::{Measurement, Quantity, DIMENSION_OFFSET_PX};
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let mut dimension = None;
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let place = |v: Option<Vec3>| v.map(to_plane_cut);
        let midway = |a: Vec3, b: Vec3| unit(a.add(b)).or_else(|| basis_of(a).0.into());
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let ring = scircle(&index, target, &positions);
            let arc = kind.and_then(|k| sarc(k, &positions));
            let polygon = match kind {
                Some(ObjectKind::Polygon { vertices }) => polygon_points(&positions, vertices),
                _ => None,
            };
            let corner_centre = |points: &Vec<Vec3>| {
                unit(
                    points
                        .iter()
                        .fold(Vec3::new(0.0, 0.0, 0.0), |s, p| s.add(*p)),
                )
                .or_else(|| points.first().copied())
            };
            let (value, anchor): (Option<f64>, Option<Vec2>) = match quantity {
                Quantity::Distance => {
                    match (vec(&positions, &targets[0]), vec(&positions, &targets[1])) {
                        (Some(a), Some(b)) => {
                            dimension = spherical_dimension(a, b, offset, false);
                            (Some(angle_between(a, b)), place(midway(a, b)))
                        }
                        _ => (None, None),
                    }
                }
                Quantity::Length => match (kind, &ring, &arc) {
                    (Some(ObjectKind::Segment { start, end }), _, _) => {
                        match (vec(&positions, start), vec(&positions, end)) {
                            (Some(a), Some(b)) => {
                                dimension = spherical_dimension(a, b, offset, false);
                                (Some(angle_between(a, b)), place(midway(a, b)))
                            }
                            _ => (None, None),
                        }
                    }
                    (_, Some(c), _) => (
                        Some(TAU * c.rho.sin()),
                        Some(to_plane_cut(c.point_at(FRAC_PI_2))),
                    ),
                    (_, _, Some(a)) => (Some(a.length()), Some(Self::spherical_arc_middle(a))),
                    _ => (None, None),
                },
                Quantity::Perimeter => match &polygon {
                    Some(points) => (
                        polygon_metrics(points).map(|(perimeter, _)| perimeter),
                        place(corner_centre(points)),
                    ),
                    None => (None, None),
                },
                Quantity::Area => match (&polygon, &ring, &arc) {
                    (Some(points), _, _) => (
                        polygon_metrics(points).map(|(_, area)| area),
                        place(corner_centre(points)),
                    ),
                    (_, Some(c), _) => (
                        Some(TAU * (1.0 - c.rho.cos())),
                        Some(to_plane_cut(c.center)),
                    ),
                    (_, _, Some(a)) => (
                        Some(a.sector_area()),
                        place(midway(a.centre, a.point_at(a.sweep / 2.0))),
                    ),
                    _ => (None, None),
                },
                Quantity::Radius => match &ring {
                    Some(c) => (Some(c.rho), place(midway(c.center, c.point_at(0.0)))),
                    None => (None, None),
                },
                Quantity::Slope
                | Quantity::CrossRatio
                | Quantity::ParallelAngle
                | Quantity::Corner
                | Quantity::Turn
                | Quantity::Redshift
                | Quantity::Dot
                | Quantity::Quadrance
                | Quantity::Ratio => (None, None),
            };
            // The number is written on its dimension line when it has one.
            let anchor = dimension
                .as_ref()
                .map(|d: &crate::measure::Dimension| d.middle)
                .or(anchor);
            out.push(Measurement {
                id: object.id,
                value: value.filter(|v| !v.is_nan()),
                anchor: anchor.unwrap_or(Vec2::ZERO),
                dimension: dimension.take(),
            });
        }
        out
    }

    /// The parameters a point sweeps going once along the curve `id` of a curved document.
    pub(crate) fn curved_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        // No point runs along a line of these.
        if self.is_projective() || self.is_finite_plane() {
            return None;
        }
        if let Some(plane) = self.own_plane() {
            return plane.range(self, id);
        }
        if self.glue().is_some() {
            return self.glued_parameter_range(id);
        }
        if self.is_elliptic() {
            return self.elliptic_parameter_range(id);
        }
        if self.is_kappa() {
            return self.kappa_parameter_range(id);
        }
        if self.is_ck() {
            return self.ck_parameter_range(id);
        }
        if self.is_riemannian() {
            return self.riemann_parameter_range(id);
        }
        if self.is_inversive() {
            return self.inversive_parameter_range(id);
        }
        if self.is_polyhedral() {
            return self.polyhedron_parameter_range(id);
        }
        if self.is_metric_plane() {
            return self.metric_parameter_range(id);
        }
        if !self.is_spherical() {
            return self.hyperbolic_parameter_range(id);
        }
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        if let Some(curve) = scurve(&index, id, &positions) {
            return Some(curve.range());
        }
        if let Some(conic) = sconic(&index, id, &positions, false) {
            return Some((0.0, conic.branches() as f64 * TAU));
        }
        if let Some(arc) = sarc(&index.get(&id)?.kind, &positions) {
            return Some((0.0, arc.sweep));
        }
        scircle(&index, id, &positions).map(|_| (0.0, TAU))
    }

    /// The checks below are the same question in either curved geometry.
    pub(crate) fn curved_curve_defined(&self, id: ObjectId) -> bool {
        if self.glue().is_some() {
            self.glued_curve_defined(id)
        } else if self.is_projective() {
            self.projective_curve_defined(id)
        } else if self.is_elliptic() {
            self.elliptic_curve_defined(id)
        } else if self.is_kappa() {
            self.kappa_curve_defined(id)
        } else if self.is_ck() {
            self.ck_curve_defined(id)
        } else if self.is_metric_plane() {
            self.metric_curve_defined(id)
        } else if self.is_riemannian() {
            self.riemann_curve_defined(id)
        } else if self.is_inversive() {
            self.inversive_curve_defined(id)
        } else if self.is_polyhedral() {
            self.polyhedron_curve_defined(id)
        } else if self.is_finite_plane() {
            self.finite_curve_defined(id)
        } else if let Some(plane) = self.own_plane() {
            plane.curve_defined(self, id)
        } else if self.is_spherical() {
            self.spherical_curve_defined(id)
        } else {
            self.hyperbolic_curve_defined(id)
        }
    }

    pub(crate) fn curved_object_defined(&self, id: ObjectId) -> bool {
        if self.glue().is_some() {
            self.glued_object_defined(id)
        } else if self.is_projective() {
            self.projective_object_defined(id)
        } else if self.is_elliptic() {
            self.elliptic_object_defined(id)
        } else if self.is_kappa() {
            self.kappa_object_defined(id)
        } else if self.is_ck() {
            self.ck_object_defined(id)
        } else if self.is_metric_plane() {
            self.metric_object_defined(id)
        } else if self.is_riemannian() {
            self.riemann_object_defined(id)
        } else if self.is_inversive() {
            self.inversive_object_defined(id)
        } else if self.is_polyhedral() {
            self.polyhedron_object_defined(id)
        } else if self.is_finite_plane() {
            self.finite_object_defined(id)
        } else if let Some(plane) = self.own_plane() {
            plane.object_defined(self, id)
        } else if self.is_spherical() {
            self.spherical_object_defined(id)
        } else {
            self.hyperbolic_object_defined(id)
        }
    }

    pub(crate) fn curved_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        if self.glue().is_some() {
            self.glued_project(curve, near)
        } else if self.is_projective() {
            self.projective_project(curve, near)
        } else if self.is_elliptic() {
            self.elliptic_project(curve, near)
        } else if self.is_kappa() {
            self.kappa_project(curve, near)
        } else if self.is_ck() {
            self.ck_project(curve, near)
        } else if self.is_metric_plane() {
            self.metric_project(curve, near)
        } else if self.is_riemannian() {
            self.riemann_project(curve, near)
        } else if self.is_inversive() {
            self.inversive_project(curve, near)
        } else if self.is_polyhedral() {
            self.polyhedron_project(curve, near)
        } else if self.is_finite_plane() {
            None
        } else if let Some(plane) = self.own_plane() {
            plane.project(self, curve, near)
        } else if self.is_spherical() {
            self.spherical_project(curve, near)
        } else {
            self.hyperbolic_project(curve, near)
        }
    }

    /// The plane position of the point of the unit sphere in direction `(x, y, z)`, for a click on the
    /// globe; `None` for a zero vector or at the south pole, which no plane point reaches.
    pub fn globe_direction_to_plane(x: f64, y: f64, z: f64) -> Option<(f64, f64)> {
        let length = (x * x + y * y + z * z).sqrt();
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        to_plane(Vec3::new(x / length, y / length, z / length)).map(|p| (p.x, p.y))
    }

    /// The spherical document as 3D items on the unit sphere: a graticule, the points and the curves as
    /// polylines. It is a view of the document; the objects are still dragged and built in the plane.
    pub fn spherical_items(&self) -> Vec<crate::space::Item> {
        use crate::space::Item;
        let positions = self.spherical_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut out = Vec::new();
        // Meridians every 30° and parallels every 30°; the equator is the faint circle |z| = 1 of the plane view.
        let ring = |f: &dyn Fn(f64) -> Vec3| {
            (0..=96)
                .map(|i| f(TAU * i as f64 / 96.0))
                .collect::<Vec<_>>()
        };
        let mut graticule = Vec::new();
        for k in 0..6 {
            let lon = PI * k as f64 / 6.0;
            graticule.push(ring(&|t| {
                Vec3::new(t.cos() * lon.cos(), t.cos() * lon.sin(), t.sin())
            }));
        }
        for k in 1..6 {
            let lat = -FRAC_PI_2 + PI * k as f64 / 6.0;
            graticule.push(ring(&|t| {
                Vec3::new(lat.cos() * t.cos(), lat.cos() * t.sin(), lat.sin())
            }));
        }
        let mut sphere = Item::polyline(None, graticule);
        sphere.opacity = 0.22;
        sphere.color = Some("#8aa0b8".into());
        out.push(sphere);
        let on_sphere = |from: f64, to: f64, f: &dyn Fn(f64) -> Vec3| {
            let steps = (((to - from).abs() / TAU) * 180.0).ceil().max(2.0) as usize;
            (0..=steps)
                .map(|i| f(from + (to - from) * i as f64 / steps as f64))
                .collect::<Vec<_>>()
        };
        for object in &self.objects {
            if object.hidden {
                continue;
            }
            let runs: Option<Vec<Vec<Vec3>>> = match &object.kind {
                ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Tangent { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Polar { .. } => scurve(&index, object.id, &positions).map(|c| {
                    let (from, to) = c.range();
                    vec![on_sphere(from, to, &|t| c.point_at(t))]
                }),
                ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. } => scircle(&index, object.id, &positions)
                    .map(|c| vec![on_sphere(0.0, TAU, &|t| c.point_at(t))]),
                ObjectKind::Ellipse { .. }
                | ObjectKind::Hyperbola { .. }
                | ObjectKind::Parabola { .. }
                | ObjectKind::ConicFive { .. } => {
                    sconic(&index, object.id, &positions, false).map(|conic| {
                        conic
                            .runs()
                            .into_iter()
                            .map(|(k, from, to)| on_sphere(from, to, &|t| conic.at_or_end(k, t)))
                            .collect()
                    })
                }
                ObjectKind::Arc { .. } | ObjectKind::Semicircle { .. } => {
                    sarc(&object.kind, &positions)
                        .map(|a| vec![on_sphere(0.0, a.sweep, &|t| a.point_at(t))])
                }
                ObjectKind::Sector { .. } => sarc(&object.kind, &positions).map(|a| {
                    let (start, end) = (a.point_at(0.0), a.point_at(a.sweep));
                    let mut run = on_sphere(0.0, 1.0, &|t| slerp(a.centre, start, t));
                    run.extend(on_sphere(0.0, a.sweep, &|t| a.point_at(t)));
                    run.extend(on_sphere(0.0, 1.0, &|t| slerp(end, a.centre, t)));
                    vec![run]
                }),
                ObjectKind::Polygon { vertices } => polygon_points(&positions, vertices).map(|p| {
                    let mut run = Vec::new();
                    for (i, a) in p.iter().enumerate() {
                        let b = p[(i + 1) % p.len()];
                        run.extend(on_sphere(0.0, 1.0, &|t| slerp(*a, b, t)));
                    }
                    vec![run]
                }),
                _ => None,
            };
            let mut item = if let Some(runs) = runs {
                Item::polyline(None, runs)
            } else if let Some(p) = positions.get(&object.id).and_then(|p| from_plane(*p)) {
                let mut point = Item::point(Some(format!("P{}", object.id.0)), p.vector());
                point.label = object.label.clone().or(point.label);
                point
            } else {
                continue;
            };
            item.id = Some(object.id.0);
            item.color = object.style.as_ref().and_then(|s| s.color.clone());
            if let Some(opacity) = object.style.as_ref().and_then(|s| s.opacity) {
                item.opacity = opacity;
            }
            out.push(item);
            let pieces = match &object.kind {
                ObjectKind::Polygon { vertices } => polygon_points(&positions, vertices)
                    .map(|corners| fill_pieces(&corners))
                    .unwrap_or_default(),
                ObjectKind::Sector { .. } => sarc(&object.kind, &positions)
                    .map(|arc| sector_fill_pieces(&arc))
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            for piece in pieces {
                let mut tile = Item {
                    id: Some(object.id.0),
                    label: None,
                    hidden: false,
                    color: object.style.as_ref().and_then(|s| s.color.clone()),
                    opacity: 0.16,
                    detail: 0,
                    kind: crate::space::ItemKind::Polygon { ring: piece },
                };
                if let Some(opacity) = object.style.as_ref().and_then(|s| s.opacity) {
                    tile.opacity = opacity * 0.5;
                }
                out.push(tile);
            }
        }
        self.spherical_angle_items(&index, &mut out);
        self.spherical_measure_items(&index, &mut out);
        out
    }

    /// The arc of every angle about its vertex, equally large wherever it is on the globe, and its size in degrees.
    fn spherical_angle_items(&self, index: &Index, out: &mut Vec<crate::space::Item>) {
        use crate::space::{Item, ItemKind};
        for (id, vertex, first, sweep) in self.spherical_angles() {
            let Some(object) = index.get(&id).filter(|o| !o.hidden) else {
                continue;
            };
            let Some(vertex) = from_plane(vertex).map(|p| p.vector()) else {
                continue;
            };
            let at = |part: f64, radius: f64| {
                let toward = plane_tangent(vertex, first + sweep * part)?;
                Some(vertex.scale(radius.cos()).add(toward.scale(radius.sin())))
            };
            let mark = angle_mark(object.style.as_ref(), sweep, self.is_right_angle(sweep));
            let run = |run: &Vec<(f64, f64)>| {
                run.iter()
                    .filter_map(|(part, distance)| at(*part, ANGLE_ARC * distance))
                    .collect()
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            let mut line = Item::polyline(None, mark.runs.iter().map(run).collect());
            line.id = Some(id.0);
            line.color = color.clone();
            line.opacity = 0.85;
            out.push(line);
            let words = at(0.5, ANGLE_ARC * (ANGLE_WORDS + mark.outward))
                .filter(|_| object.style.as_ref().is_none_or(|s| !s.size_hidden));
            let Some(position) = words else {
                continue;
            };
            out.push(Item {
                id: Some(id.0),
                label: Some(format!("{:.1}°", sweep.to_degrees())),
                hidden: false,
                color,
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Label { position },
            });
        }
    }

    /// The measurements of the document on the globe: each one's number, floating just off the sphere where the
    /// plane view writes it, and its dimension line and gauge lines when it has them.
    fn spherical_measure_items(&self, index: &Index, out: &mut Vec<crate::space::Item>) {
        use crate::space::{Item, ItemKind};
        let up = |p: Vec2| from_plane(p).map(|s| s.vector());
        for (id, style, regions) in self.nearest_lines() {
            let runs = regions.runs.iter();
            let runs = runs.map(|run| run.iter().filter_map(|p| up(*p)).collect());
            let mut lines = Item::polyline(None, runs.collect());
            lines.id = Some(id.0);
            lines.color = style.color;
            lines.opacity = style.opacity.unwrap_or(1.0);
            out.push(lines);
        }
        for m in self.with_turns(self.spherical_measurements(100.0), 200.0) {
            let Some(object) = index.get(&m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            if let Some(dimension) = &m.dimension {
                let runs: Vec<Vec<Vec3>> = std::iter::once(&dimension.line)
                    .chain(dimension.feet.iter())
                    .map(|run| run.iter().filter_map(|p| up(*p)).collect::<Vec<_>>())
                    .filter(|run| run.len() > 1)
                    .collect();
                let mut line = Item::polyline(None, runs);
                line.id = Some(m.id.0);
                line.color = color.clone();
                line.opacity = 0.7;
                out.push(line);
            }
            for (strength, arrows) in turned_arrows(self, *quantity, targets, CARRIED_LENGTH) {
                let runs = arrows
                    .iter()
                    .map(|run| run.iter().filter_map(|p| up(*p)).collect())
                    .collect();
                let mut arrows = Item::polyline(None, runs);
                arrows.id = Some(m.id.0);
                arrows.color = color.clone();
                arrows.opacity = strength;
                out.push(arrows);
            }
            let Some(at) = up(m.anchor) else { continue };
            let text = quantity.written(m.value);
            out.push(Item {
                id: Some(m.id.0),
                label: Some(text),
                hidden: false,
                color,
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Label {
                    position: Vec3::new(at.x * 1.05, at.y * 1.05, at.z * 1.05),
                },
            });
        }
    }

    /// Turns the whole sphere so that the point `on` lands at the centre of the plane view (the north pole).
    /// It is an isometry: every free point is rotated by the same rotation, so distances, angles and areas
    /// stay as they are and everything built on the points follows. It is refused when a point would land
    /// on the south pole, which no plane position reaches.
    pub fn recentre_sphere(&mut self, on: ObjectId) -> Result<(), GeometryError> {
        let Some((axis, angle)) = self.turn_to_centre(on)? else {
            return Ok(());
        };
        let moved = self.turned_points(axis, angle).ok_or_else(|| {
            GeometryError::InvalidProject(
                "turning the sphere would put a point on the south pole".into(),
            )
        })?;
        self.turn(moved, axis, angle);
        Ok(())
    }

    /// The construction part way through [`Self::recentre_sphere`], for showing the turn: `fraction` runs
    /// from 0 (as it is) to 1 (turned). A frame that would put a point on the south pole leaves it where it
    /// is.
    pub fn turned_sphere(&self, on: ObjectId, fraction: f64) -> Result<Self, GeometryError> {
        let mut turned = self.clone();
        if let Some((axis, angle)) = self.turn_to_centre(on)? {
            let angle = angle * fraction.clamp(0.0, 1.0);
            if let Some(moved) = self.turned_points(axis, angle) {
                turned.turn(moved, axis, angle);
            }
        }
        Ok(turned)
    }

    /// The rotation that brings `on` to the north pole, `None` when it is there already (or opposite, which
    /// has no plane position).
    fn turn_to_centre(&self, on: ObjectId) -> Result<Option<(Vec3, f64)>, GeometryError> {
        self.require_spherical("turning the sphere")?;
        let positions = self.spherical_positions();
        let target = vec(&positions, &on).ok_or(GeometryError::UndefinedPoint(on))?;
        let north = Vec3::new(0.0, 0.0, 1.0);
        // Already at the pole (the opposite one has no plane position): nothing to turn.
        let Some(axis) = unit(target.cross(north)) else {
            return Ok(None);
        };
        let angle = angle_between(target, north);
        Ok(Some((axis, angle)))
    }

    fn turned_points(&self, axis: Vec3, angle: f64) -> Option<Vec<(ObjectId, Vec2)>> {
        self.objects
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Point { position } => Some((o.id, *position)),
                _ => None,
            })
            .map(|(id, position)| {
                let p = from_plane(position)?.vector();
                Some((id, to_plane(rotated(p, axis, angle))?))
            })
            .collect()
    }

    /// Puts the free points at their turned positions. A point sliding on a circle given by its radius is
    /// carried too: its parameter is an angle in a frame the rotation does not turn, so it is read off the
    /// turned position again.
    fn turn(&mut self, moved: Vec<(ObjectId, Vec2)>, axis: Vec3, angle: f64) {
        let positions = self.spherical_positions();
        let mut sliding: Vec<(ObjectId, ObjectId, Vec2)> = self
            .objects
            .iter()
            .filter_map(|o| {
                let ObjectKind::PointOn { curve, .. } = &o.kind else {
                    return None;
                };
                matches!(
                    self.get(*curve).map(|host| &host.kind),
                    Some(ObjectKind::CircleRadius { .. } | ObjectKind::CircleCompass { .. })
                )
                .then_some(())?;
                let p = vec(&positions, &o.id)?;
                Some((o.id, *curve, to_plane(rotated(p, axis, angle))?))
            })
            .collect();
        for (id, image) in moved {
            if let Some(ObjectKind::Point { position }) = self
                .objects
                .iter_mut()
                .find(|o| o.id == id)
                .map(|o| &mut o.kind)
            {
                *position = image;
            }
        }
        // In id order, so that a circle measured from an earlier sliding point is already in place.
        sliding.sort_by_key(|(id, ..)| *id);
        for (id, curve, image) in sliding {
            let Some(found) = self.spherical_project(curve, image) else {
                continue;
            };
            if let Some(ObjectKind::PointOn { parameter, .. }) = self
                .objects
                .iter_mut()
                .find(|o| o.id == id)
                .map(|o| &mut o.kind)
            {
                *parameter = found;
            }
        }
    }

    /// Adds the antipode of a point.
    pub fn add_antipode(&mut self, of: ObjectId) -> Result<ObjectId, GeometryError> {
        self.require_spherical("the antipode of a point")?;
        self.defined_point(of)?;
        self.push_derived_point(ObjectKind::Antipode { of })
    }

    /// Adds the pole of a great circle (the point at its positive normal).
    pub fn add_pole(&mut self, of: ObjectId) -> Result<ObjectId, GeometryError> {
        if !self.is_elliptic() {
            self.require_spherical("the pole of a line")?;
        }
        if !self
            .get(of)
            .ok_or(GeometryError::UnknownObject(of))?
            .kind
            .is_straight()
        {
            return Err(GeometryError::ExpectedStraight(of));
        }
        if !self.curved_curve_defined(of) {
            return Err(GeometryError::DegenerateDefinition);
        }
        self.push_derived_point(ObjectKind::Pole { of })
    }

    /// Adds the polar of a point: the great circle whose pole it is.
    pub fn add_polar(&mut self, of: ObjectId) -> Result<ObjectId, GeometryError> {
        if !self.is_elliptic() {
            self.require_spherical("the polar of a point")?;
        }
        self.defined_point(of)?;
        self.push_object(ObjectKind::Polar { of })
    }

    fn require_spherical(&self, what: &str) -> Result<(), GeometryError> {
        if self.is_spherical() {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(format!(
                "{what} exists only in spherical geometry"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_dimension_line_through_the_far_side_stays_near_its_arc() {
        // Two points 129° apart whose arc runs through the southern hemisphere, where the map stretches enormously.
        let a = from_plane(Vec2::new(-0.3, 0.1)).unwrap().vector();
        let b = from_plane(Vec2::new(2.2, 0.4)).unwrap().vector();
        assert!(angle_between(a, b) > 2.0);
        let offset = 0.3;
        let dimension = spherical_dimension(a, b, offset, false).unwrap();
        // The gauge lines are short on the plane, and so is the line's stand-off from its ends.
        for foot in &dimension.feet {
            let length: f64 = foot.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!(length < 4.0 * offset, "a gauge line {length} long");
        }
        let (first, last) = (dimension.feet[0][0], dimension.feet[1][0]);
        let near = |end: Vec2| {
            dimension
                .line
                .iter()
                .map(|p| p.distance(end))
                .fold(f64::INFINITY, f64::min)
        };
        assert!(near(first) < 4.0 * offset && near(last) < 4.0 * offset);
    }

    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn doc() -> Construction {
        Construction::new_spherical()
    }

    /// The plane position of the point at longitude `lon` and latitude `lat` (radians).
    fn at(lon: f64, lat: f64) -> Vec2 {
        to_plane(Vec3::new(
            lat.cos() * lon.cos(),
            lat.cos() * lon.sin(),
            lat.sin(),
        ))
        .unwrap()
    }

    fn value(c: &Construction, id: ObjectId) -> f64 {
        c.measurements(100.0)
            .iter()
            .find(|m| m.id == id)
            .and_then(|m| m.value)
            .unwrap()
    }

    #[test]
    fn the_stereographic_map_round_trips_and_is_conformal() {
        for (x, y) in [(0.0, 0.0), (0.3, -1.2), (5.0, 2.0), (-0.01, 0.4)] {
            let p = Vec2::new(x, y);
            let back = to_plane(from_plane(p).unwrap().vector()).unwrap();
            assert!(p.distance(back) < 1e-9, "{p:?} -> {back:?}");
        }
        // The origin is the north pole; the unit circle is the equator; the south pole has no image.
        assert!(near(from_plane(Vec2::ZERO).unwrap().vector().z, 1.0));
        assert!(near(
            from_plane(Vec2::new(1.0, 0.0)).unwrap().vector().z,
            0.0
        ));
        assert!(to_plane(Vec3::new(0.0, 0.0, -1.0)).is_none());
    }

    #[test]
    fn an_octant_triangle_has_three_right_angles_and_a_quarter_hemisphere() {
        let mut c = doc();
        let north = c.add_point(Vec2::ZERO).unwrap();
        let x = c.add_point(at(0.0, 0.0)).unwrap();
        let y = c.add_point(at(FRAC_PI_2, 0.0)).unwrap();
        let triangle = c.add_polygon(&[north, x, y]).unwrap();
        let area = c
            .add_measure(crate::measure::Quantity::Area, vec![triangle])
            .unwrap();
        let perimeter = c
            .add_measure(crate::measure::Quantity::Perimeter, vec![triangle])
            .unwrap();
        assert!(near(value(&c, area), FRAC_PI_2));
        assert!(near(value(&c, perimeter), 3.0 * FRAC_PI_2));
        // Each corner is a right angle (read in either direction round the corner).
        let sum = [
            c.spherical_angle(x, north, y).unwrap(),
            c.spherical_angle(north, y, x).unwrap(),
            c.spherical_angle(y, x, north).unwrap(),
        ];
        for a in sum {
            assert!(near(a, FRAC_PI_2) || near(a, 3.0 * FRAC_PI_2), "{a}");
        }
    }

    #[test]
    fn distances_are_angles_and_are_kept_by_rotations() {
        let mut c = doc();
        let a = c.add_point(at(0.3, 0.2)).unwrap();
        let b = c.add_point(at(1.1, -0.4)).unwrap();
        let before = c.spherical_distance(a, b).unwrap();
        let axis = c.add_point(at(2.0, 0.9)).unwrap();
        let ra = c.add_rotation(a, axis, 77.0).unwrap();
        let rb = c.add_rotation(b, axis, 77.0).unwrap();
        assert!(near(c.spherical_distance(ra, rb).unwrap(), before));
        let measure = c
            .add_measure(crate::measure::Quantity::Distance, vec![a, b])
            .unwrap();
        assert!(near(value(&c, measure), before));
        // A quarter turn about the north pole takes the point on the x axis to the y axis.
        let north = c.add_point(Vec2::ZERO).unwrap();
        let x = c.add_point(at(0.0, 0.0)).unwrap();
        let turned = c.add_rotation(x, north, 90.0).unwrap();
        assert!(c.positions()[&turned].distance(at(FRAC_PI_2, 0.0)) < 1e-9);
    }

    #[test]
    fn two_great_circles_meet_in_two_opposite_points() {
        let mut c = doc();
        let a = c.add_point(at(0.0, 0.0)).unwrap();
        let b = c.add_point(at(1.0, 0.3)).unwrap();
        let d = c.add_point(at(0.4, 0.8)).unwrap();
        let e = c.add_point(at(2.0, -0.2)).unwrap();
        let first = c.add_line(a, b).unwrap();
        let second = c.add_line(d, e).unwrap();
        let p = c.add_intersection(first, second, 0).unwrap();
        let q = c.add_intersection(first, second, 1).unwrap();
        let positions = c.positions();
        let (p, q) = (
            from_plane(positions[&p]).unwrap().vector(),
            from_plane(positions[&q]).unwrap().vector(),
        );
        assert!(p.add(q).length() < 1e-9, "the two points are antipodal");
        assert!(c.add_intersection(first, second, 2).is_err());
        // Every great circle meets every other: there are no parallels.
        let m = c.add_line(a, d).unwrap();
        assert!(c.add_parallel(e, m).is_err());
    }

    #[test]
    fn antipodal_points_do_not_span_a_line_but_have_an_antipode() {
        let mut c = doc();
        let a = c.add_point(at(0.7, 0.2)).unwrap();
        let anti = c.add_antipode(a).unwrap();
        assert!(near(c.spherical_distance(a, anti).unwrap(), PI));
        assert!(c.add_line(a, anti).is_err());
        assert!(c.add_segment(a, anti).is_err());
        assert!(c.add_midpoint(a, anti).is_err());
    }

    #[test]
    fn a_pole_and_its_polar_belong_together() {
        let mut c = doc();
        let a = c.add_point(at(0.0, 0.0)).unwrap();
        let b = c.add_point(at(FRAC_PI_2, 0.0)).unwrap();
        let equator = c.add_line(a, b).unwrap();
        let pole = c.add_pole(equator).unwrap();
        assert!(
            c.positions()[&pole].length() < 1e-9,
            "the pole of the equator is the north pole"
        );
        let polar = c.add_polar(pole).unwrap();
        for id in [a, b] {
            let p = from_plane(c.positions()[&id]).unwrap();
            let ObjectKind::Polar { of } = c.get(polar).unwrap().kind else {
                unreachable!()
            };
            assert_eq!(of, pole);
            assert!(near(
                p.vector()
                    .dot(from_plane(c.positions()[&pole]).unwrap().vector()),
                0.0
            ));
        }
    }

    #[test]
    fn circles_are_measured_on_the_sphere() {
        use crate::measure::Quantity::{Area, Length, Radius};
        let mut c = doc();
        let centre = c.add_point(Vec2::ZERO).unwrap();
        let rim = c.add_point(at(0.0, 0.0)).unwrap();
        let circle = c.add_circle(centre, rim).unwrap();
        // A circle a quarter turn from its centre is a great circle: length 2π, area 2π.
        let length = c.add_measure(Length, vec![circle]).unwrap();
        let area = c.add_measure(Area, vec![circle]).unwrap();
        let radius = c.add_measure(Radius, vec![circle]).unwrap();
        assert!(near(value(&c, length), TAU));
        assert!(near(value(&c, area), TAU));
        assert!(near(value(&c, radius), FRAC_PI_2));
        let small = c.add_circle_radius(centre, 0.5).unwrap();
        let length = c.add_measure(Length, vec![small]).unwrap();
        let area = c.add_measure(Area, vec![small]).unwrap();
        assert!(near(value(&c, length), TAU * 0.5f64.sin()));
        assert!(near(value(&c, area), TAU * (1.0 - 0.5f64.cos())));
        // Drawn in the plane, the small circle about the north pole is a circle about the origin.
        let (centre_image, r) = c.circle_geometries()[&small];
        assert!(centre_image.length() < 1e-9);
        assert!(near(r, (0.25f64).tan()));
    }

    #[test]
    fn a_circle_stays_on_the_sphere_and_meets_a_line_where_it_should() {
        let mut c = doc();
        let centre = c.add_point(Vec2::ZERO).unwrap();
        let a = c.add_point(at(0.0, 0.0)).unwrap();
        let b = c.add_point(at(FRAC_PI_2, 0.0)).unwrap();
        let equator = c.add_line(a, b).unwrap();
        let ring = c.add_circle_radius(centre, FRAC_PI_2).unwrap();
        // The circle a quarter turn from the north pole is the equator itself, so it does not cross it in two points.
        let tilted = c.add_circle_radius(a, 0.5).unwrap();
        let p = c.add_intersection(equator, tilted, 0).unwrap();
        let q = c.add_intersection(equator, tilted, 1).unwrap();
        let positions = c.positions();
        for id in [p, q] {
            let on = from_plane(positions[&id]).unwrap().vector();
            assert!(near(
                angle_between(on, from_plane(positions[&a]).unwrap().vector()),
                0.5
            ));
            assert!(on.z.abs() < 1e-9);
        }
        let _ = ring;
    }

    #[test]
    fn the_curves_drawn_follow_the_great_circles() {
        let mut c = doc();
        let a = c.add_point(at(0.0, 0.0)).unwrap();
        let b = c.add_point(at(FRAC_PI_2, 0.0)).unwrap();
        let segment = c.add_segment(a, b).unwrap();
        let curves = c.spherical_curves(100.0, 0.5);
        let (_, points) = curves.iter().find(|(id, _)| *id == segment).unwrap();
        assert!(points.len() >= 6);
        // The quarter of the equator is a quarter of the unit circle in the plane.
        for xy in points.chunks(2) {
            assert!(near(Vec2::new(xy[0], xy[1]).length(), 1.0));
        }
        assert_eq!((points[0], points[1]), (at(0.0, 0.0).x, at(0.0, 0.0).y));
    }

    #[test]
    fn a_line_through_the_north_pole_is_a_line_through_the_origin() {
        let mut c = doc();
        let north = c.add_point(Vec2::ZERO).unwrap();
        let a = c.add_point(at(0.5, 0.4)).unwrap();
        let line = c.add_line(north, a).unwrap();
        let curves = c.spherical_curves(100.0, 0.5);
        let (_, points) = curves.iter().find(|(id, _)| *id == line).unwrap();
        for xy in points.chunks(2) {
            // Every drawn point is on the meridian of longitude 0.5 or on its opposite.
            let cross = xy[0] * 0.5f64.sin() - xy[1] * 0.5f64.cos();
            assert!(cross.abs() < 1e-6 * (1.0 + xy[0].abs() + xy[1].abs()));
        }
    }

    #[test]
    fn spherical_documents_round_trip_and_reject_foreign_content() {
        let mut c = doc();
        let a = c.add_point(at(0.2, 0.1)).unwrap();
        let b = c.add_point(at(1.0, 0.5)).unwrap();
        let line = c.add_line(a, b).unwrap();
        c.add_pole(line).unwrap();
        c.add_antipode(a).unwrap();
        let json = c.to_json().unwrap();
        assert!(json.contains("\"spherical\""));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        // A parallel smuggled into a spherical file is rejected rather than drawn as Euclidean.
        let bad = json
            .replace("\"type\": \"line\"", "\"type\": \"parallel\"")
            .replace("\"start\"", "\"through\"")
            .replace("\"end\"", "\"reference\"");
        assert!(Construction::from_json(&bad).is_err());
        // The spherical-only kinds do not exist elsewhere.
        let euclid = Construction::new();
        assert!(!euclid.kind_supported(&ObjectKind::Antipode { of: ObjectId(1) }));
        assert!(
            !Construction::new_hyperbolic().kind_supported(&ObjectKind::Pole { of: ObjectId(1) })
        );
        let mut flat = Construction::new();
        let p = flat.add_point(Vec2::new(1.0, 1.0)).unwrap();
        assert!(flat.add_antipode(p).is_err());
    }

    #[test]
    fn a_dragged_point_stays_a_point_of_the_sphere() {
        let mut c = doc();
        let a = c.add_point(at(0.0, 0.0)).unwrap();
        let b = c.add_point(at(1.0, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let on = c.add_point_on(line, at(0.5, 0.0)).unwrap();
        assert!(c.positions()[&on].distance(at(0.5, 0.0)) < 1e-9);
        c.move_point(a, at(0.0, 0.3)).unwrap();
        let p = from_plane(c.positions()[&on]).unwrap().vector();
        let normal = scurve(
            &c.objects.iter().map(|o| (o.id, o)).collect(),
            line,
            &c.positions(),
        )
        .unwrap()
        .n;
        assert!(near(p.dot(normal), 0.0), "the point slid along the line");
    }

    #[test]
    fn arcs_sectors_angles_and_reflections_follow_the_sphere() {
        use crate::measure::Quantity::{Area, Length};
        let mut c = doc();
        let north = c.add_point(Vec2::ZERO).unwrap();
        let x = c.add_point(at(0.0, 0.0)).unwrap();
        let y = c.add_point(at(FRAC_PI_2, 0.0)).unwrap();
        // A quarter of the equator seen from the north pole's circle: arc a quarter of a unit-radius great circle.
        let arc = c.add_arc(north, x, y).unwrap();
        let sector = c.add_sector(north, x, y).unwrap();
        let length = c.add_measure(Length, vec![arc]).unwrap();
        let area = c.add_measure(Area, vec![sector]).unwrap();
        assert!(near(value(&c, length), FRAC_PI_2));
        // A quarter of the cap of radius π/2 (the hemisphere, 2π).
        assert!(near(value(&c, area), FRAC_PI_2));
        // The angle at the pole between the two meridians is a right angle, drawn as such in the plane.
        let angle = c.add_angle(x, north, y).unwrap();
        let shapes = c.spherical_angles();
        let (_, vertex, first, sweep) = shapes.iter().find(|s| s.0 == angle).unwrap();
        assert!(vertex.length() < 1e-9);
        assert!(near(*first, 0.0) && near(*sweep, FRAC_PI_2));
        // The mirror image of a point in the equator is its reflection through the plane z = 0.
        let equator = c.add_line(x, y).unwrap();
        let p = c.add_point(at(0.4, 0.5)).unwrap();
        let q = c.add_reflection(p, equator).unwrap();
        assert!(c.positions()[&q].distance(at(0.4, -0.5)) < 1e-9);
        // A rotation keeps the arc's length (an isometry).
        let turned = c.add_rotation(x, y, 40.0).unwrap();
        assert!(near(c.spherical_distance(y, turned).unwrap(), FRAC_PI_2));
        // Translating along the equator by a quarter turn takes the x axis to the y axis.
        let moved = c.add_translation(x, x, y).unwrap();
        assert!(c.positions()[&moved].distance(c.positions()[&y]) < 1e-9);
        // The globe lists the graticule plus every visible object.
        assert!(c.spherical_items().len() > 8);
    }

    #[test]
    fn points_lie_on_arcs_of_the_sphere_and_arcs_meet_only_where_they_run() {
        let mut c = doc();
        let spot =
            |c: &Construction, id: ObjectId| from_plane(c.positions()[&id]).unwrap().vector();
        let (o, r, q) = (
            c.add_point(Vec2::ZERO).unwrap(),
            c.add_point(at(0.0, 0.8)).unwrap(),
            c.add_point(at(FRAC_PI_2, 0.8)).unwrap(),
        );
        // A quarter of a circle about the north pole, a sector on it, and the semicircle over r and q.
        let arc = c.add_arc(o, r, q).unwrap();
        let sector = c.add_sector(o, r, q).unwrap();
        let half = c.add_semicircle(r, q).unwrap();
        for host in [arc, sector] {
            // Beside the arc: onto it. Past an end: to that end, on the shorter way round.
            for (near_to, there) in [
                (at(0.6, 0.3), at(0.6, 0.8)),
                (at(-0.5, 0.8), at(0.0, 0.8)),
                (at(2.5, 0.8), at(FRAC_PI_2, 0.8)),
            ] {
                let on = c.add_point_on(host, near_to).unwrap();
                assert!(c.positions()[&on].distance(there) < 1e-9);
            }
        }
        // The point on the semicircle sees its diameter's ends equally far from the midpoint.
        let middle = unit(spot(&c, r).add(spot(&c, q))).unwrap();
        let on = c.add_point_on(half, at(FRAC_PI_2 / 2.0, 0.1)).unwrap();
        let radius = angle_between(middle, spot(&c, r));
        assert!(near(angle_between(middle, spot(&c, on)), radius));
        // A tangent touches an arc at a point on it.
        assert!(c.add_tangent_at(on).is_ok());
        // The meridian at 45° meets the whole circle twice, the quarter once; the one at −45° never.
        let meridian = |c: &mut Construction, along: f64| {
            let a = c.add_point(at(along, 1.0)).unwrap();
            c.add_line(o, a).unwrap()
        };
        let through = meridian(&mut c, FRAC_PI_2 / 2.0);
        let past = meridian(&mut c, -FRAC_PI_2 / 2.0);
        let ring = c.add_circle(r, o).unwrap();
        for host in [arc, sector] {
            let met: Vec<_> = (0..2)
                .filter_map(|i| c.add_intersection(through, host, i).ok())
                .collect();
            assert_eq!(met.len(), 1);
            assert!(c.positions()[&met[0]].distance(at(FRAC_PI_2 / 2.0, 0.8)) < 1e-9);
            assert!((0..2).all(|i| c.add_intersection(past, host, i).is_err()));
            // Of the two points where the circles meet, one lies on the quarter.
            let met = (0..2)
                .filter(|i| c.add_intersection(ring, host, *i).is_ok())
                .count();
            assert_eq!(met, 1);
        }
        // Turning the sphere carries the points on arcs along, and the file keeps them.
        let sliding: Vec<ObjectId> = c.add_point_on(arc, at(0.9, 0.8)).into_iter().collect();
        let apart = |c: &Construction| angle_between(spot(c, sliding[0]), spot(c, r));
        let before = apart(&c);
        c.recentre_sphere(q).unwrap();
        assert!(near(apart(&c), before));
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert!(near(apart(&again), before));
        // An arc dragged shorter keeps its point at the end it can no longer pass.
        let free = c.add_point(at(1.0, 1.2)).unwrap();
        let short = c.add_arc(q, r, free).unwrap();
        assert!(c.add_point_on(short, at(0.3, 0.3)).is_ok());
    }

    #[test]
    fn a_distance_on_the_sphere_has_a_dimension_line_standing_the_same_angle_off_the_arc() {
        use crate::measure::Quantity::Distance;
        let mut c = doc();
        let a = c.add_point(at(0.2, 0.1)).unwrap();
        let b = c.add_point(at(1.1, 0.4)).unwrap();
        let d = c.add_measure(Distance, vec![a, b]).unwrap();
        let m = c
            .measurements(100.0)
            .into_iter()
            .find(|m| m.id == d)
            .unwrap();
        let dim = m
            .dimension
            .expect("a distance on the sphere has a dimension line");
        // Every point of the line is the same angle from the great circle through the two points.
        let (va, vb) = (
            from_plane(c.positions()[&a]).unwrap().vector(),
            from_plane(c.positions()[&b]).unwrap().vector(),
        );
        let n = unit(va.cross(vb)).unwrap();
        let heights: Vec<f64> = dim
            .line
            .iter()
            .map(|p| from_plane(*p).unwrap().vector().dot(n).asin())
            .collect();
        assert!(heights.iter().all(|h| (h - heights[0]).abs() < 1e-9) && heights[0].abs() > 1e-3);
        // Gauge lines start on the two points, and the number sits on the line.
        assert!(dim.feet[0][0].distance(c.positions()[&a]) < 1e-9);
        assert!(dim.feet[1][0].distance(c.positions()[&b]) < 1e-9);
        assert!(dim.line.iter().any(|p| p.distance(dim.middle) < 0.2));
        assert_eq!(m.anchor, dim.middle);
        // Antipodal points have no single arc between them, so no line (the value is still π).
        let z = c.add_point(at(0.3, 0.3)).unwrap();
        let far = c.add_antipode(z).unwrap();
        let e = c.add_measure(Distance, vec![z, far]).unwrap();
        let m = c
            .measurements(100.0)
            .into_iter()
            .find(|m| m.id == e)
            .unwrap();
        assert!(m.dimension.is_none() && near(m.value.unwrap(), PI));
    }

    #[test]
    fn the_globe_shows_each_measurement_with_its_dimension_line() {
        use crate::space::ItemKind;
        let mut c = doc();
        let a = c.add_point(at(0.2, 0.1)).unwrap();
        let b = c.add_point(at(1.1, 0.4)).unwrap();
        let d = c
            .add_measure(crate::measure::Quantity::Distance, vec![a, b])
            .unwrap();
        let items = c.spherical_items();
        let label = items
            .iter()
            .find(|i| i.id == Some(d.0) && matches!(i.kind, ItemKind::Label { .. }))
            .expect("a number floats over the globe");
        assert!(label.label.as_deref().unwrap().starts_with("d = 0."));
        let line = items
            .iter()
            .find(|i| i.id == Some(d.0) && matches!(i.kind, ItemKind::Polyline { .. }))
            .expect("and so does its dimension line");
        let ItemKind::Polyline { runs } = &line.kind else {
            unreachable!()
        };
        assert_eq!(runs.len(), 3, "the line and two gauge lines");
        assert!(runs
            .iter()
            .flatten()
            .all(|p| (p.length() - 1.0).abs() < 1e-9));
        assert_eq!(measure_number(3.1417), "3.142");
        assert_eq!(measure_number(5.0), "5");
        assert_eq!(measure_number(12.5664), "12.57");
        c.set_hidden(d, true).unwrap();
        assert!(!c.spherical_items().iter().any(|i| i.id == Some(d.0)));
    }

    #[test]
    fn a_polygon_on_the_globe_is_filled_with_pieces_lying_on_the_sphere() {
        use crate::space::ItemKind;
        let mut c = doc();
        let ids: Vec<_> = [(0.1, 0.0), (1.0, 0.0), (0.5, 0.9)]
            .iter()
            .map(|&(lon, lat)| c.add_point(at(lon, lat)).unwrap())
            .collect();
        let triangle = c.add_polygon(&ids).unwrap();
        let tiles: Vec<_> = c
            .spherical_items()
            .into_iter()
            .filter(|i| i.id == Some(triangle.0) && matches!(i.kind, ItemKind::Polygon { .. }))
            .collect();
        assert_eq!(tiles.len(), 3 * 36);
        for tile in tiles {
            let ItemKind::Polygon { ring } = tile.kind else {
                unreachable!()
            };
            assert!(ring.iter().all(|p| (p.length() - 1.0).abs() < 1e-9));
        }
    }

    #[test]
    fn turning_the_sphere_puts_a_point_at_the_centre_and_keeps_every_measure() {
        use crate::measure::Quantity::{Area, Distance};
        let mut c = doc();
        let a = c.add_point(at(0.3, 0.4)).unwrap();
        let b = c.add_point(at(1.2, -0.3)).unwrap();
        let d = c.add_point(at(-0.8, 0.1)).unwrap();
        let triangle = c.add_polygon(&[a, b, d]).unwrap();
        let distance = c.add_measure(Distance, vec![a, b]).unwrap();
        let area = c.add_measure(Area, vec![triangle]).unwrap();
        let value = |c: &Construction, id| {
            c.measurements(100.0)
                .into_iter()
                .find(|m| m.id == id)
                .and_then(|m| m.value)
                .unwrap()
        };
        let (before_d, before_a) = (value(&c, distance), value(&c, area));
        c.recentre_sphere(b).unwrap();
        assert!(
            c.positions()[&b].length() < 1e-9,
            "the chosen point is at the centre"
        );
        assert!(near(value(&c, distance), before_d) && near(value(&c, area), before_a));
        // Turning again to another point keeps them too.
        c.recentre_sphere(d).unwrap();
        assert!(c.positions()[&d].length() < 1e-9);
        assert!(near(value(&c, distance), before_d) && near(value(&c, area), before_a));
    }

    #[test]
    fn turning_the_sphere_is_refused_when_a_point_would_reach_the_south_pole() {
        let mut c = doc();
        let a = c.add_point(at(0.3, 0.4)).unwrap();
        c.add_point(at(0.3 + PI, -0.4)).unwrap();
        let before = c.positions().clone();
        assert!(c.recentre_sphere(a).is_err());
        assert_eq!(c.positions(), before, "nothing moved");
    }

    #[test]
    fn a_point_on_a_circle_given_by_its_radius_is_carried_through_the_turn() {
        let mut c = doc();
        let centre = c.add_point(at(0.3, 0.4)).unwrap();
        let other = c.add_point(at(1.0, 0.0)).unwrap();
        let ring = c.add_circle_radius(centre, 0.5).unwrap();
        let on = c.add_point_on(ring, at(0.3, 0.9)).unwrap();
        let before = [
            c.spherical_distance(on, centre).unwrap(),
            c.spherical_distance(on, other).unwrap(),
        ];
        c.recentre_sphere(other).unwrap();
        assert!((c.spherical_distance(on, centre).unwrap() - before[0]).abs() < 1e-9);
        assert!((c.spherical_distance(on, other).unwrap() - before[1]).abs() < 1e-9);
    }

    #[test]
    fn a_circle_through_the_south_pole_is_drawn_as_a_polyline_not_a_huge_circle() {
        let mut c = doc();
        let centre = c.add_point(at(0.3, 0.2)).unwrap();
        let near_pole = c.add_point(at(0.9, -1.5695)).unwrap();
        let circle = c.add_circle(centre, near_pole).unwrap();
        assert!(!c.circle_geometries().contains_key(&circle));
        let curves = c.spherical_curves(100.0, 0.5);
        let (_, points) = curves
            .iter()
            .find(|(id, _)| *id == circle)
            .expect("drawn as a polyline");
        assert!(points.len() > 20 && points.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn a_sector_on_the_globe_is_filled() {
        use crate::space::ItemKind;
        let mut c = doc();
        let north = c.add_point(Vec2::ZERO).unwrap();
        let x = c.add_point(at(0.0, 0.0)).unwrap();
        let y = c.add_point(at(FRAC_PI_2, 0.0)).unwrap();
        let sector = c.add_sector(north, x, y).unwrap();
        let tiles = c
            .spherical_items()
            .into_iter()
            .filter(|i| i.id == Some(sector.0) && matches!(i.kind, ItemKind::Polygon { .. }))
            .count();
        assert_eq!(tiles, 24 * 16);
    }

    #[test]
    fn a_click_on_the_globe_gives_the_plane_point_that_maps_back_to_it() {
        // The equator point (1, 0, 0) is the plane point (1, 0); the north pole is the origin.
        let (x, y) = Construction::globe_direction_to_plane(2.0, 0.0, 0.0).unwrap();
        assert!((x - 1.0).abs() < 1e-12 && y.abs() < 1e-12);
        let (x, y) = Construction::globe_direction_to_plane(0.0, 0.0, 3.0).unwrap();
        assert!(x.abs() < 1e-12 && y.abs() < 1e-12);
        // The round trip through the plane returns the same direction.
        let v = (0.3_f64, -0.5_f64, 0.6_f64);
        let n = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
        let (px, py) = Construction::globe_direction_to_plane(v.0, v.1, v.2).unwrap();
        let back = from_plane(Vec2::new(px, py)).unwrap().vector();
        assert!(
            (back.x - v.0 / n).abs() < 1e-12
                && (back.y - v.1 / n).abs() < 1e-12
                && (back.z - v.2 / n).abs() < 1e-12
        );
        // Nothing on the plane is the south pole, and a zero vector has no direction.
        assert!(Construction::globe_direction_to_plane(0.0, 0.0, -1.0).is_none());
        assert!(Construction::globe_direction_to_plane(0.0, 0.0, 0.0).is_none());
    }

    #[test]
    fn a_locus_on_the_sphere_is_traced_by_replaying_the_construction() {
        let mut c = doc();
        let centre = c.add_point(at(0.0, 1.0)).unwrap();
        let rim = c.add_point(at(0.7, 0.2)).unwrap();
        let ring = c.add_circle(centre, rim).unwrap();
        let radius = angle_between(
            from_plane(c.positions()[&centre]).unwrap().vector(),
            from_plane(c.positions()[&rim]).unwrap().vector(),
        );
        let mover = c.add_point_on(ring, c.positions()[&rim]).unwrap();
        let opposite = c.add_antipode(mover).unwrap();
        let locus = c.add_locus(opposite, mover).unwrap();
        let outline = &c.conic_geometries()[&locus];
        let centre = from_plane(c.positions()[&centre]).unwrap().vector();
        let mut seen = 0;
        for p in outline.iter().filter(|p| p.x.is_finite()) {
            let d = angle_between(centre, from_plane(*p).unwrap().vector());
            assert!(near(d, PI - radius), "{d}");
            seen += 1;
        }
        assert!(seen > 100, "most of the circle is drawn ({seen})");
        // An envelope needs the Euclidean plane; it draws nothing here.
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_turn_part_way_is_an_isometry_that_ends_where_the_turn_does() {
        let mut c = Construction::new_spherical();
        let a = c.add_point(Vec2::new(0.6, 0.2)).unwrap();
        let b = c.add_point(Vec2::new(-0.3, 0.5)).unwrap();
        let measure = c
            .add_measure(crate::measure::Quantity::Distance, vec![a, b])
            .unwrap();
        let distance = |c: &Construction| {
            c.measurements(300.0)
                .iter()
                .find(|m| m.id == measure)
                .unwrap()
                .value
                .unwrap()
        };
        let half = c.turned_sphere(a, 0.5).unwrap();
        assert!((distance(&half) - distance(&c)).abs() < 1e-9);
        assert!(half.positions()[&a].length() < c.positions()[&a].length());
        let done = c.turned_sphere(a, 1.0).unwrap();
        assert!(done.positions()[&a].length() < 1e-9);
        c.recentre_sphere(a).unwrap();
        assert_eq!(c, done);
    }

    #[test]
    fn the_globe_shows_the_angles_of_a_triangle() {
        use crate::space::ItemKind;
        // The corner of an octant: three right angles.
        let mut c = Construction::new_spherical();
        let a = c.add_point(Vec2::ZERO).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let d = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let angles = [(b, a, d), (d, b, a), (a, d, b)]
            .map(|(first, vertex, second)| c.add_angle(first, vertex, second).unwrap());
        let shown = |c: &Construction, id: ObjectId| -> Vec<ItemKind> {
            c.spherical_items()
                .into_iter()
                .filter(|item| item.id == Some(id.0))
                .inspect(|item| {
                    if let ItemKind::Label { .. } = item.kind {
                        assert_eq!(item.label.as_deref(), Some("90.0°"));
                    }
                })
                .map(|item| item.kind)
                .collect()
        };
        let corner = |id: ObjectId| from_plane(c.positions()[&id]).unwrap().vector();
        for (angle, vertex) in angles.into_iter().zip([a, b, d]) {
            let vertex = corner(vertex);
            let [ItemKind::Polyline { runs }, ItemKind::Label { position }] = &shown(&c, angle)[..]
            else {
                panic!("an angle is an arc and its size");
            };
            assert_eq!(runs.len(), 1);
            for p in &runs[0] {
                assert!(near(p.length(), 1.0) && near(angle_between(vertex, *p), ANGLE_ARC));
            }
            // It opens between the arms, and its size stands in the triangle.
            let ends = [runs[0][0], runs[0][runs[0].len() - 1]];
            assert!(near(
                angle_between(ends[0], ends[1]).cos(),
                ANGLE_ARC.cos().powi(2)
            ));
            assert!(position.x > 0.0 && position.y > 0.0 && position.z > 0.0);
        }
        c.set_hidden(angles[0], true).unwrap();
        assert!(shown(&c, angles[0]).is_empty());
        assert_eq!(shown(&c, angles[1]).len(), 2);
    }

    #[test]
    fn two_circles_meet_on_both_of_them() {
        let mut c = Construction::new_spherical();
        let a = c.add_point(Vec2::new(-0.6, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.6, 0.1)).unwrap();
        let one = c.add_circle_radius(a, 1.4).unwrap();
        let two = c.add_circle_radius(b, 1.2).unwrap();
        for index in 0..2 {
            let x = c.add_intersection(one, two, index).unwrap();
            for (centre, radius) in [(a, 1.4), (b, 1.2)] {
                let d = c
                    .add_measure(crate::measure::Quantity::Distance, vec![centre, x])
                    .unwrap();
                assert!((value(&c, d) - radius).abs() < 1e-9, "meeting {index}");
            }
        }
    }
}
