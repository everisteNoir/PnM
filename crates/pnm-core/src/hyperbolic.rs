//! Hyperbolic geometry in the Poincaré disk (curvature `K = -1`).
//!
//! Points are the open unit disk `x² + y² < 1`; the boundary circle is not part of the
//! plane. A hyperbolic line (geodesic) is a diameter or an arc of a circle orthogonal to
//! the boundary. The disk is conformal, so angles are measured on the Euclidean tangents
//! of the geodesics. Nothing here draws; [`Geodesic::tessellate`] only produces points.

use crate::{cross, dot, Vec2, RELATIVE_TOLERANCE};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

/// A point must satisfy `1 - |p|² >= DISK_BOUNDARY_MARGIN`. This keeps the factors
/// `1 - |p|²` in distance formulas away from zero, so a point this close to the boundary
/// is about 22 units from the origin and every result stays finite.
pub const DISK_BOUNDARY_MARGIN: f64 = 1e-9;

/// Most segments [`Geodesic::tessellate`] will emit for one arc.
pub const MAX_TESSELLATION_SEGMENTS: usize = 4096;
/// How close to the unit circle a point must be to count as ideal (on the boundary, at infinity).
/// Between this and [`DISK_BOUNDARY_MARGIN`] a point is refused as neither inside nor ideal.
pub const IDEAL_TOLERANCE: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyperbolicError {
    /// A coordinate is NaN or infinite.
    InvalidCoordinate,
    /// The point is on or too close to the boundary circle, or outside the disk.
    OutsideDisk,
    /// The two points are the same, so they do not determine a geodesic.
    Coincident,
    /// The two geodesics are the same line.
    CoincidentGeodesics,
    /// The geodesics do not meet inside the disk (parallel or ultra-parallel).
    NoIntersection,
    /// The point lies on the geodesic, so there is no parallel to construct through it.
    PointOnGeodesic,
    /// The two lines meet or end at the same point at infinity, so no line is perpendicular to both.
    NoCommonPerpendicular,
    /// A point on the boundary circle is at infinity: it has no midpoint and no finite distance.
    AtInfinity,
    /// No circle of the hyperbolic plane fits the data: the radius is not a positive finite number, the
    /// circle would reach the boundary, or three points lie on a line, horocycle or hypercycle instead.
    NotACircle,
}

impl fmt::Display for HyperbolicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate => write!(f, "coordinates must be finite"),
            Self::OutsideDisk => write!(f, "the point must lie strictly inside the unit disk"),
            Self::Coincident => write!(f, "the two points coincide"),
            Self::CoincidentGeodesics => write!(f, "the two geodesics coincide"),
            Self::NoIntersection => write!(f, "the geodesics do not meet inside the disk"),
            Self::PointOnGeodesic => write!(f, "the point lies on the geodesic"),
            Self::AtInfinity => write!(f, "a point at infinity has no midpoint"),
            Self::NoCommonPerpendicular => write!(
                f,
                "these lines meet or end together at infinity, so they have no common perpendicular"
            ),
            Self::NotACircle => write!(f, "these do not make a circle of the hyperbolic plane"),
        }
    }
}

impl Error for HyperbolicError {}

fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.length();
    (l > RELATIVE_TOLERANCE).then(|| v * (1.0 / l))
}

fn perp(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

/// A point of the closed disk: inside the plane, or ideal (on the boundary circle, which is at
/// infinity and not part of the plane). Ideal points end geodesics; they are at infinite
/// distance from every other point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HPoint {
    Inside(DiskPoint),
    /// A unit vector.
    Ideal(Vec2),
}

impl From<DiskPoint> for HPoint {
    fn from(p: DiskPoint) -> Self {
        Self::Inside(p)
    }
}

impl HPoint {
    /// Classifies `p`: ideal when it is on the unit circle (within [`IDEAL_TOLERANCE`], and then
    /// made exactly unit), inside when it is in the open disk, an error otherwise.
    pub fn new(p: Vec2) -> Result<Self, HyperbolicError> {
        if !p.is_finite() {
            return Err(HyperbolicError::InvalidCoordinate);
        }
        let r = p.length();
        if (r - 1.0).abs() <= IDEAL_TOLERANCE {
            return Ok(Self::Ideal(p * (1.0 / r)));
        }
        DiskPoint::new(p).map(Self::Inside)
    }

    pub fn position(self) -> Vec2 {
        match self {
            Self::Inside(p) => p.position(),
            Self::Ideal(p) => p,
        }
    }

    pub fn is_ideal(self) -> bool {
        matches!(self, Self::Ideal(_))
    }

    pub fn inside(self) -> Option<DiskPoint> {
        match self {
            Self::Inside(p) => Some(p),
            Self::Ideal(_) => None,
        }
    }

    /// Hyperbolic distance: infinite as soon as either point is ideal (unless they are the same one).
    pub fn distance(self, other: Self) -> f64 {
        match (self, other) {
            (Self::Inside(a), Self::Inside(b)) => a.distance(b),
            (Self::Ideal(a), Self::Ideal(b)) if (a - b).length() <= IDEAL_TOLERANCE => 0.0,
            _ => f64::INFINITY,
        }
    }

    /// The geodesic through two distinct points, ideal ones included.
    pub fn geodesic_to(self, other: Self) -> Result<Geodesic, HyperbolicError> {
        geodesic_through(self.position(), other.position())
    }

    /// Unit direction at `self` of the geodesic towards `other`, in the coordinates of the disk. The
    /// model is conformal, so the angle between two such directions is the hyperbolic angle.
    /// `self` must be inside: at an ideal point there is no angle.
    pub fn direction_to(self, other: Self) -> Result<Vec2, HyperbolicError> {
        let from = self.inside().ok_or(HyperbolicError::AtInfinity)?.position();
        let geodesic = geodesic_through(from, other.position())?;
        Ok(geodesic.direction_towards(from, other.position()))
    }

    /// The end of the ray from `self` through `through` that lies on the boundary circle.
    pub fn ray_end(self, through: Self) -> Result<Self, HyperbolicError> {
        let g = self.geodesic_to(through)?;
        let sign = (g.parameter(through.position()) - g.parameter(self.position())).signum();
        let [e0, e1] = g.ideal_endpoints();
        let beyond = |e: Vec2| (g.parameter(e) - g.parameter(through.position())) * sign > 0.0;
        let end = if beyond(e0) { e0 } else { e1 };
        Ok(Self::Ideal(end))
    }

    /// The geodesic through `self` perpendicular to `line`. From an ideal point it joins the point
    /// to its mirror image; an end point of `line` itself has no perpendicular.
    pub fn perpendicular_to(self, line: Geodesic) -> Result<Geodesic, HyperbolicError> {
        match self {
            Self::Inside(p) => p.perpendicular_to(line),
            Self::Ideal(p) => {
                let mirrored = line.reflect(p);
                if (mirrored - p).length() <= RELATIVE_TOLERANCE {
                    return Err(HyperbolicError::PointOnGeodesic);
                }
                geodesic_through(p, mirrored)
            }
        }
    }
}

/// A circle of the hyperbolic plane: the points at one hyperbolic distance from a centre. In the
/// Poincaré disk it is an ordinary Euclidean circle inside the disk, with a different centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HCircle {
    center: DiskPoint,
    radius: f64,
}

impl HCircle {
    /// A circle with a hyperbolic `radius`; it must stay clear of the boundary circle.
    pub fn new(center: DiskPoint, radius: f64) -> Result<Self, HyperbolicError> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err(HyperbolicError::NotACircle);
        }
        let circle = Self { center, radius };
        // The far side of the circle is at Euclidean distance (m + t) / (1 + m t) from the origin.
        let (m, t) = (center.position().length(), (radius / 2.0).tanh());
        if 1.0 - (m + t) / (1.0 + m * t) < DISK_BOUNDARY_MARGIN {
            return Err(HyperbolicError::NotACircle);
        }
        Ok(circle)
    }

    /// The circle about `center` through `p`.
    pub fn through(center: DiskPoint, p: DiskPoint) -> Result<Self, HyperbolicError> {
        if center == p {
            return Err(HyperbolicError::Coincident);
        }
        Self::new(center, center.distance(p))
    }

    /// The circle through three points, when there is one: the Euclidean circumcircle must lie
    /// wholly inside the disk (otherwise the points lie on a line, a horocycle or a hypercycle).
    pub fn through_three(
        a: DiskPoint,
        b: DiskPoint,
        c: DiskPoint,
    ) -> Result<Self, HyperbolicError> {
        let (pa, pb, pc) = (a.position(), b.position(), c.position());
        let d = 2.0 * cross(pb - pa, pc - pa);
        if d.abs() <= RELATIVE_TOLERANCE {
            return Err(HyperbolicError::NotACircle);
        }
        let (ua, ub, uc) = (dot(pa, pa), dot(pb, pb), dot(pc, pc));
        let o = Vec2::new(
            (ua * (pb.y - pc.y) + ub * (pc.y - pa.y) + uc * (pa.y - pb.y)) / d,
            (ua * (pc.x - pb.x) + ub * (pa.x - pc.x) + uc * (pb.x - pa.x)) / d,
        );
        let r = (pa - o).length();
        if !o.is_finite() || !r.is_finite() || o.length() + r >= 1.0 - DISK_BOUNDARY_MARGIN {
            return Err(HyperbolicError::NotACircle);
        }
        // The line through the origin and the centre cuts the circle in a diameter; that diameter is
        // also a hyperbolic one, so the hyperbolic centre is its midpoint.
        let Some(axis) = unit(o) else {
            return Self::new(DiskPoint::new(Vec2::ZERO)?, 2.0 * r.atanh());
        };
        let near = DiskPoint::new(axis * (o.length() - r))?;
        let far = DiskPoint::new(axis * (o.length() + r))?;
        Self::new(near.midpoint(far), near.distance(far) / 2.0)
    }

    pub fn center(self) -> DiskPoint {
        self.center
    }

    /// The geodesic through `p` that touches the circle; `which` (0 or 1) picks one of the two tangents
    /// of a point outside. At a point on the circle there is one, the perpendicular to the radius
    /// (`which` 0); inside there is none.
    pub fn tangent_from(self, p: DiskPoint, which: u8) -> Result<Geodesic, HyperbolicError> {
        if which > 1 {
            return Err(HyperbolicError::PointOnGeodesic);
        }
        // Work where the circle is centred at the origin, with Euclidean radius `rho`.
        let q = self.center.to_origin(p.position());
        let (rho, dq) = ((self.radius / 2.0).tanh(), q.length());
        let slack = RELATIVE_TOLERANCE * rho.max(dq);
        if dq < rho - slack {
            return Err(HyperbolicError::OutsideDisk);
        }
        let in_frame = if dq <= rho + slack {
            if which != 0 {
                return Err(HyperbolicError::PointOnGeodesic);
            }
            geodesic_with_tangent(q, perp(unit(q).ok_or(HyperbolicError::Coincident)?))
        } else {
            // A geodesic circle (centre `c`, radius `r`, |c|² = r² + 1) touching |z| = rho from outside:
            // |c| = r + rho, which gives r = (1 - rho²) / (2 rho). It passes through q when
            // q·c = (|q|² + 1) / 2.
            let r = (1.0 - rho * rho) / (2.0 * rho);
            let d = r + rho;
            let cosine = ((dq * dq + 1.0) / (2.0 * dq * d)).min(1.0);
            let alpha = q.y.atan2(q.x);
            let phi = alpha + if which == 0 { 1.0 } else { -1.0 } * cosine.acos();
            Geodesic::Arc {
                center: Vec2::new(phi.cos(), phi.sin()) * d,
                radius: r,
            }
        };
        // Carry it back to the disk: the ends of a geodesic go to the ends of its image.
        let [e0, e1] = in_frame.ideal_endpoints();
        let back = |e: Vec2| mobius(e, self.center.position(), true);
        geodesic_through(back(e0), back(e1))
    }

    pub fn radius(self) -> f64 {
        self.radius
    }

    /// The circle as drawn: Euclidean centre and radius in the disk.
    pub fn euclidean(self) -> (Vec2, f64) {
        let c = self.center.position();
        let (m2, t) = (dot(c, c), (self.radius / 2.0).tanh());
        let denominator = 1.0 - m2 * t * t;
        (
            c * ((1.0 - t * t) / denominator),
            t * (1.0 - m2) / denominator,
        )
    }

    /// `2π sinh r`.
    pub fn circumference(self) -> f64 {
        2.0 * PI * self.radius.sinh()
    }

    /// `2π (cosh r - 1)`, which is `4π sinh²(r/2)`.
    pub fn area(self) -> f64 {
        4.0 * PI * (self.radius / 2.0).sinh().powi(2)
    }
}

/// Perimeter and area of the hyperbolic polygon with these vertices in order (ideal vertices allowed).
/// The area is the Gauss–Bonnet one, `(n - 2)π` minus the interior angles, so the polygon must be
/// simple; an ideal vertex has angle 0. `None` for a degenerate or self-crossing outline.
pub fn polygon_metrics(points: &[HPoint]) -> Option<(f64, f64)> {
    let n = points.len();
    if n < 3 {
        return None;
    }
    let perimeter = (0..n)
        .map(|i| points[i].distance(points[(i + 1) % n]))
        .sum::<f64>();
    // Orientation from the signed area of the vertex polygon.
    let twice: f64 = (0..n)
        .map(|i| cross(points[i].position(), points[(i + 1) % n].position()))
        .sum();
    let orientation = if twice > 0.0 { 1.0 } else { -1.0 };
    let mut turning = 0.0;
    for i in 0..n {
        let (prev, here, next) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        turning += if here.is_ideal() {
            // Both sides run into the same boundary point: a cusp that turns all the way back.
            orientation * PI
        } else {
            let incoming = here.direction_to(prev).ok()? * -1.0;
            let outgoing = here.direction_to(next).ok()?;
            cross(incoming, outgoing).atan2(dot(incoming, outgoing))
        };
    }
    let area = orientation * turning - 2.0 * PI;
    (area.is_finite() && area > 0.0).then_some((perimeter, area))
}

/// A point of the open unit disk, at least [`DISK_BOUNDARY_MARGIN`] from the boundary.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiskPoint(Vec2);

impl DiskPoint {
    pub fn new(p: Vec2) -> Result<Self, HyperbolicError> {
        if !p.is_finite() {
            return Err(HyperbolicError::InvalidCoordinate);
        }
        if 1.0 - dot(p, p) < DISK_BOUNDARY_MARGIN {
            return Err(HyperbolicError::OutsideDisk);
        }
        Ok(Self(p))
    }

    pub fn position(self) -> Vec2 {
        self.0
    }

    /// `1 - |p|²`, always at least [`DISK_BOUNDARY_MARGIN`].
    fn gap(self) -> f64 {
        1.0 - dot(self.0, self.0)
    }

    /// Hyperbolic distance. With `sinh²(d/2) = |u-v|² / ((1-|u|²)(1-|v|²))` the result is
    /// `2·asinh(...)`, which is accurate for tiny and for very large distances alike.
    pub fn distance(self, other: Self) -> f64 {
        let s = (self.0 - other.0).length() / (self.gap() * other.gap()).sqrt();
        2.0 * s.asinh()
    }

    /// The isometry of the disk that sends `self` to the origin.
    pub(crate) fn to_origin(self, z: Vec2) -> Vec2 {
        mobius(z, self.0, false)
    }

    /// Midpoint of the geodesic segment: move one end to the origin, halve the distance
    /// there, and move back.
    pub fn midpoint(self, other: Self) -> Self {
        let m = self.to_origin(other.0);
        let rho = m.length();
        let half = m * (1.0 / (1.0 + (1.0 - rho * rho).max(0.0).sqrt()));
        Self(mobius(half, self.0, true))
    }

    /// The point reached by going `along` (hyperbolic distance) from `self` towards `towards`, then
    /// `side` perpendicular to that geodesic (positive to the left of the direction of travel, negative
    /// to the right). Points reached with one `side` and increasing `along` trace a hypercycle, the
    /// curve everywhere `side` away from the geodesic: the hyperbolic "parallel offset".
    pub fn beside(
        self,
        towards: impl Into<HPoint>,
        along: f64,
        side: f64,
    ) -> Result<Self, HyperbolicError> {
        let u =
            unit(self.to_origin(towards.into().position())).ok_or(HyperbolicError::Coincident)?;
        // In the frame that puts `self` at the origin the geodesic is the ray along `u`.
        let q = u * (along / 2.0).tanh();
        // Direction of the ray at `q`, seen from `q`: conformal, so a quarter turn of it is the perpendicular.
        let ahead = u * ((along + 1.0) / 2.0).tanh();
        let forward = unit(mobius(ahead, q, false)).ok_or(HyperbolicError::Coincident)?;
        let r = mobius(perp(forward) * (side / 2.0).tanh(), q, true);
        DiskPoint::new(mobius(r, self.0, true))
    }

    /// The geodesic through two distinct points.
    pub fn geodesic_to(self, other: Self) -> Result<Geodesic, HyperbolicError> {
        geodesic_through(self.0, other.0)
    }

    /// Angle in `[0, π]` at `self` between the geodesics towards `a` and towards `b`.
    pub fn angle(self, a: Self, b: Self) -> Result<f64, HyperbolicError> {
        let ta = self.geodesic_to(a)?.direction_towards(self.0, a.0);
        let tb = self.geodesic_to(b)?.direction_towards(self.0, b.0);
        Ok(cross(ta, tb).abs().atan2(dot(ta, tb)))
    }

    /// The geodesic through `self` perpendicular to `line`.
    pub fn perpendicular_to(self, line: Geodesic) -> Result<Geodesic, HyperbolicError> {
        let mirrored = line.reflect(self.0);
        if (mirrored - self.0).length() > RELATIVE_TOLERANCE {
            // Off the line: the perpendicular joins the point to its mirror image.
            return geodesic_through(self.0, mirrored);
        }
        // On the line: leave along the normal of the line's tangent.
        let tangent = line.tangent_at(self.0);
        Ok(geodesic_with_tangent(self.0, perp(tangent)))
    }

    /// The geodesic bisecting the angle from the arm towards `a` to the arm towards `b`; a straight
    /// angle is bisected by the perpendicular, as in the plane.
    pub fn bisector(self, a: HPoint, b: HPoint) -> Result<Geodesic, HyperbolicError> {
        let here = HPoint::from(self);
        let (ta, tb) = (here.direction_to(a)?, here.direction_to(b)?);
        let sum = ta + tb;
        let direction = unit(sum)
            .or_else(|| unit(perp(ta)))
            .ok_or(HyperbolicError::Coincident)?;
        Ok(geodesic_with_tangent(self.0, direction))
    }

    /// The perpendicular bisector of the segment to `other`: perpendicular to it at its midpoint.
    pub fn bisector_with(self, other: Self) -> Result<Geodesic, HyperbolicError> {
        self.midpoint(other)
            .perpendicular_to(self.geodesic_to(other)?)
    }

    /// The point `length` away from `self` in the direction `radians` anticlockwise from the x axis. The model
    /// is conformal and the isometry that takes `self` to the origin does not turn, so that is the true heading.
    pub fn offset(self, length: f64, radians: f64) -> Result<Self, HyperbolicError> {
        let (sin, cos) = radians.sin_cos();
        let q = Vec2::new(cos, sin) * (length / 2.0).tanh();
        DiskPoint::new(mobius(q, self.0, true))
    }

    /// `p` turned about `self` by `radians` (anticlockwise), an isometry of the disk. `p` may be ideal.
    pub fn rotate(self, p: Vec2, radians: f64) -> Vec2 {
        let (sin, cos) = radians.sin_cos();
        let q = self.to_origin(p);
        mobius(
            Vec2::new(q.x * cos - q.y * sin, q.x * sin + q.y * cos),
            self.0,
            true,
        )
    }

    /// `p` carried by the translation along the geodesic from `self` to `to`, by their distance: the
    /// isometry that sends `self` to `to` and keeps that geodesic. `p` may be ideal.
    pub fn translate(self, to: Self, p: Vec2) -> Vec2 {
        let u = self.to_origin(to.0);
        mobius(mobius(self.to_origin(p), u, true), self.0, true)
    }

    /// The two geodesics through `self` that approach the ends of `line` without meeting it
    /// (the limiting parallels).
    pub fn limiting_parallels(self, line: Geodesic) -> Result<[Geodesic; 2], HyperbolicError> {
        if line.contains(self.0) {
            return Err(HyperbolicError::PointOnGeodesic);
        }
        let [e0, e1] = line.ideal_endpoints();
        Ok([geodesic_through(self.0, e0)?, geodesic_through(self.0, e1)?])
    }
}

/// `(z - a)/(1 - conj(a) z)` sends `a` to the origin; with `inverse` it is the map back.
fn mobius(z: Vec2, a: Vec2, inverse: bool) -> Vec2 {
    let (num, den) = if inverse {
        // (z + a) / (1 + conj(a) z)
        (
            z + a,
            Vec2::new(1.0 + (a.x * z.x + a.y * z.y), a.x * z.y - a.y * z.x),
        )
    } else {
        (
            z - a,
            Vec2::new(1.0 - (a.x * z.x + a.y * z.y), -(a.x * z.y - a.y * z.x)),
        )
    };
    let d = dot(den, den);
    Vec2::new(
        (num.x * den.x + num.y * den.y) / d,
        (num.y * den.x - num.x * den.y) / d,
    )
}

/// A hyperbolic line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Geodesic {
    /// A diameter, with a unit direction.
    Diameter { direction: Vec2 },
    /// An arc of a circle orthogonal to the boundary: `|center|² = radius² + 1`.
    Arc { center: Vec2, radius: f64 },
}

/// Geodesic through two distinct points of the closed disk (ideal end points allowed).
fn geodesic_through(a: Vec2, b: Vec2) -> Result<Geodesic, HyperbolicError> {
    if !a.is_finite() || !b.is_finite() {
        return Err(HyperbolicError::InvalidCoordinate);
    }
    if (a - b).length() <= RELATIVE_TOLERANCE {
        return Err(HyperbolicError::Coincident);
    }
    let det = cross(a, b);
    if det.abs() <= RELATIVE_TOLERANCE {
        // On one line through the origin.
        let far = if a.length() >= b.length() { a } else { b };
        let direction = unit(far).ok_or(HyperbolicError::Coincident)?;
        return Ok(Geodesic::Diameter { direction });
    }
    // The circle orthogonal to the unit circle satisfies 2 p·c = |p|² + 1 for its points.
    let (ra, rb) = ((dot(a, a) + 1.0) / 2.0, (dot(b, b) + 1.0) / 2.0);
    let center = Vec2::new((ra * b.y - rb * a.y) / det, (a.x * rb - b.x * ra) / det);
    let radius = (dot(center, center) - 1.0).max(0.0).sqrt();
    Ok(Geodesic::Arc { center, radius })
}

/// The geodesic through `p` whose tangent there is the unit vector `t`.
fn geodesic_with_tangent(p: Vec2, t: Vec2) -> Geodesic {
    let m = perp(t);
    let along = dot(p, m);
    if along.abs() <= RELATIVE_TOLERANCE {
        return Geodesic::Diameter { direction: t };
    }
    // Centre p + λm with |c|² = λ² + 1  =>  λ = (1 - |p|²) / (2 p·m).
    let lambda = (1.0 - dot(p, p)) / (2.0 * along);
    Geodesic::Arc {
        center: p + m * lambda,
        radius: lambda.abs(),
    }
}

impl Geodesic {
    pub fn contains(self, p: Vec2) -> bool {
        match self {
            Self::Diameter { direction } => cross(direction, p).abs() <= RELATIVE_TOLERANCE,
            Self::Arc { center, radius } => {
                ((p - center).length() - radius).abs() <= RELATIVE_TOLERANCE * radius.max(1.0)
            }
        }
    }

    /// Unit tangent at a point of the geodesic: a fixed orientation along it, counter-clockwise about the
    /// centre of an arc.
    pub fn tangent_at(self, p: Vec2) -> Vec2 {
        match self {
            Self::Diameter { direction } => direction,
            Self::Arc { center, .. } => unit(perp(p - center)).unwrap_or(Vec2::new(1.0, 0.0)),
        }
    }

    /// Tangent at `from`, oriented towards `to` (both on the geodesic). A geodesic arc
    /// is shorter than half of its circle, so the chord and the tangent agree in sign.
    fn direction_towards(self, from: Vec2, to: Vec2) -> Vec2 {
        let t = self.tangent_at(from);
        if dot(t, to - from) < 0.0 {
            t * -1.0
        } else {
            t
        }
    }

    /// Mirror image of a point in this line (the hyperbolic reflection).
    pub fn reflect(self, p: Vec2) -> Vec2 {
        match self {
            Self::Diameter { direction } => {
                let along = dot(p, direction);
                direction * (2.0 * along) - p
            }
            Self::Arc { center, radius } => {
                let v = p - center;
                center + v * (radius * radius / dot(v, v))
            }
        }
    }

    /// A coordinate along the line that grows monotonically from one end to the other, for telling
    /// which of three points of the line lies between the other two (ideal end points allowed).
    pub fn parameter(self, p: Vec2) -> f64 {
        match self {
            Self::Diameter { direction } => dot(p, direction),
            Self::Arc { center, .. } => {
                // The visible arc is centred on the direction from `center` to the origin and spans
                // less than half the circle, so the angle from that direction never wraps.
                let from = |v: Vec2| v.y.atan2(v.x);
                let mut turn = from(p - center) - from(center * -1.0);
                if turn > PI {
                    turn -= 2.0 * PI;
                } else if turn < -PI {
                    turn += 2.0 * PI;
                }
                turn
            }
        }
    }

    /// The point at coordinate `t` (see [`Geodesic::parameter`]); outside the disk when `t` is beyond the ends.
    pub fn point_at(self, t: f64) -> Vec2 {
        match self {
            Self::Diameter { direction } => direction * t,
            Self::Arc { center, radius } => {
                let back = center * -1.0;
                let angle = back.y.atan2(back.x) + t;
                center + Vec2::new(angle.cos(), angle.sin()) * radius
            }
        }
    }

    /// The point of this line nearest to `p` (the foot of the perpendicular from it); `p` may be ideal.
    pub fn foot_of(self, p: Vec2) -> Result<DiskPoint, HyperbolicError> {
        let perpendicular = HPoint::new(p)?.perpendicular_to(self)?;
        self.intersect(perpendicular)
    }

    /// The point of the line closest to the origin (its middle, as drawn).
    pub fn nearest_to_origin(self) -> Vec2 {
        match self {
            Self::Diameter { .. } => Vec2::ZERO,
            Self::Arc { center, radius } => center * (1.0 - radius / center.length()),
        }
    }

    /// The line perpendicular to both `self` and `other`, which must be ultraparallel (they meet neither in the
    /// disk nor on the boundary). A geodesic is the circle `a|x|² - 2 b·x + a = 0` (a line `b·x = 0` when `a = 0`),
    /// and two are perpendicular when `b·b' = a a'`: the common perpendicular is the Lorentz cross product.
    pub fn common_perpendicular(self, other: Self) -> Result<Self, HyperbolicError> {
        let form = |g: Self| match g {
            Self::Diameter { direction } => (0.0, perp(direction)),
            Self::Arc { center, .. } => (1.0, center),
        };
        let ((a1, b1), (a2, b2)) = (form(self), form(other));
        // w ⟂ (b1, -a1) and (b2, -a2), with w = (b, a) of the answer.
        let (u1, u2) = ([b1.x, b1.y, -a1], [b2.x, b2.y, -a2]);
        let w = [
            u1[1] * u2[2] - u1[2] * u2[1],
            u1[2] * u2[0] - u1[0] * u2[2],
            u1[0] * u2[1] - u1[1] * u2[0],
        ];
        let (b, a) = (Vec2::new(w[0], w[1]), w[2]);
        let size = (b.x * b.x + b.y * b.y + a * a).sqrt();
        if size <= RELATIVE_TOLERANCE || !size.is_finite() {
            return Err(HyperbolicError::CoincidentGeodesics);
        }
        // Spacelike (a geodesic) only when the lines are ultraparallel.
        if dot(b, b) - a * a <= RELATIVE_TOLERANCE * size * size {
            return Err(HyperbolicError::NoCommonPerpendicular);
        }
        let (b, a) = (b * (1.0 / size), a / size);
        if a.abs() <= RELATIVE_TOLERANCE {
            let length = b.length();
            return Ok(Self::Diameter {
                direction: perp(b) * (1.0 / length),
            });
        }
        Ok(Self::Arc {
            center: b * (1.0 / a),
            radius: ((dot(b, b) - a * a) / (a * a)).sqrt(),
        })
    }

    /// The two points of the boundary circle where the line ends (not part of the plane).
    pub fn ideal_endpoints(self) -> [Vec2; 2] {
        match self {
            Self::Diameter { direction } => [direction, direction * -1.0],
            Self::Arc { center, .. } => {
                // |x| = 1 and c·x = 1.
                let c2 = dot(center, center);
                let foot = center * (1.0 / c2);
                let half = (1.0 - 1.0 / c2).max(0.0).sqrt();
                let side = perp(center) * (half / c2.sqrt());
                [foot + side, foot - side]
            }
        }
    }

    /// The point where two geodesics cross.
    ///
    /// Two diameters meet at the origin. Otherwise the problem reduces to a diameter and a
    /// circle: the common points of two orthogonal circles lie on their radical axis, a line
    /// through the origin.
    pub fn intersect(self, other: Self) -> Result<DiskPoint, HyperbolicError> {
        let (direction, circle_center) = match (self, other) {
            (Self::Diameter { direction: a }, Self::Diameter { direction: b }) => {
                return if cross(a, b).abs() <= RELATIVE_TOLERANCE {
                    Err(HyperbolicError::CoincidentGeodesics)
                } else {
                    DiskPoint::new(Vec2::ZERO)
                };
            }
            (Self::Diameter { direction }, Self::Arc { center, .. })
            | (Self::Arc { center, .. }, Self::Diameter { direction }) => (direction, center),
            (Self::Arc { center: c1, .. }, Self::Arc { center: c2, .. }) => {
                let axis = c1 - c2;
                if axis.length() <= RELATIVE_TOLERANCE {
                    return Err(HyperbolicError::CoincidentGeodesics);
                }
                (
                    unit(perp(axis)).ok_or(HyperbolicError::CoincidentGeodesics)?,
                    c1,
                )
            }
        };
        // Points t·d with t² - 2 (d·c) t + 1 = 0; the roots multiply to 1, so a real
        // pair always has exactly one inside the disk.
        let s = dot(direction, circle_center);
        let discriminant = s * s - 1.0;
        if discriminant <= RELATIVE_TOLERANCE {
            return Err(HyperbolicError::NoIntersection);
        }
        let t = s - s.signum() * discriminant.sqrt();
        DiskPoint::new(direction * t).map_err(|_| HyperbolicError::NoIntersection)
    }

    /// Appends the polyline `x0, y0, x1, y1, ...` approximating the geodesic from `from` to
    /// `to` (both on the line; ideal end points allowed) so that it deviates from the true
    /// arc by at most `tolerance_px` on a screen showing `pixels_per_unit` pixels per
    /// disk-radius unit. A circle bends uniformly, so the segment count follows in closed
    /// form from the sagitta `r(1 - cos(Δθ/2n))` instead of recursive midpoint tests.
    /// Returns the number of segments, never more than [`MAX_TESSELLATION_SEGMENTS`].
    pub fn tessellate(
        self,
        from: Vec2,
        to: Vec2,
        pixels_per_unit: f64,
        tolerance_px: f64,
        out: &mut Vec<f64>,
    ) -> usize {
        let valid = pixels_per_unit.is_finite()
            && pixels_per_unit > 0.0
            && tolerance_px.is_finite()
            && tolerance_px > 0.0;
        match self {
            Self::Arc { center, radius } if valid && radius > 0.0 => {
                let a = (from - center).y.atan2((from - center).x);
                let b = (to - center).y.atan2((to - center).x);
                // Take the short way round: a geodesic arc spans less than π.
                let mut span = b - a;
                if span > PI {
                    span -= 2.0 * PI;
                } else if span < -PI {
                    span += 2.0 * PI;
                }
                let allowed = (tolerance_px / (pixels_per_unit * radius)).min(1.0);
                let step = 2.0 * (1.0 - allowed).acos();
                let n = if step > 0.0 {
                    ((span.abs() / step).ceil() as usize).clamp(1, MAX_TESSELLATION_SEGMENTS)
                } else {
                    MAX_TESSELLATION_SEGMENTS
                };
                out.reserve((n + 1) * 2);
                out.extend_from_slice(&[from.x, from.y]);
                for i in 1..n {
                    let angle = a + span * (i as f64 / n as f64);
                    out.extend_from_slice(&[
                        center.x + radius * angle.cos(),
                        center.y + radius * angle.sin(),
                    ]);
                }
                out.extend_from_slice(&[to.x, to.y]);
                n
            }
            _ => {
                out.extend_from_slice(&[from.x, from.y, to.x, to.y]);
                1
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dp(x: f64, y: f64) -> DiskPoint {
        DiskPoint::new(Vec2::new(x, y)).unwrap()
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// An isometry of the disk, used to check that the construction is invariant.
    fn isometry(p: DiskPoint, a: DiskPoint) -> DiskPoint {
        DiskPoint::new(mobius(p.0, a.0, false)).unwrap()
    }

    #[test]
    fn only_the_open_disk_is_valid() {
        assert!(DiskPoint::new(Vec2::new(0.0, 0.0)).is_ok());
        assert!(DiskPoint::new(Vec2::new(0.999, 0.0)).is_ok());
        assert_eq!(
            DiskPoint::new(Vec2::new(1.0, 0.0)),
            Err(HyperbolicError::OutsideDisk)
        );
        assert_eq!(
            DiskPoint::new(Vec2::new(0.8, 0.8)),
            Err(HyperbolicError::OutsideDisk)
        );
        assert_eq!(
            DiskPoint::new(Vec2::new(f64::NAN, 0.0)),
            Err(HyperbolicError::InvalidCoordinate)
        );
        assert!(DiskPoint::new(Vec2::new(1.0 - 1e-12, 0.0)).is_err());
    }

    #[test]
    fn distance_matches_known_values_and_is_a_metric() {
        let d = 2.0;
        let z = dp((d / 2.0_f64).tanh(), 0.0);
        assert!(close(dp(0.0, 0.0).distance(z), d, 1e-12));
        let (a, b, c) = (dp(0.3, 0.2), dp(-0.5, 0.4), dp(0.1, -0.7));
        assert_eq!(a.distance(b), b.distance(a));
        assert_eq!(a.distance(a), 0.0);
        assert!(a.distance(b) > 0.0);
        assert!(a.distance(c) <= a.distance(b) + b.distance(c) + 1e-12);
        // Agrees with the textbook arcosh formula away from the extremes.
        let (u, v) = (a.0, b.0);
        let direct =
            (1.0 + 2.0 * dot(u - v, u - v) / ((1.0 - dot(u, u)) * (1.0 - dot(v, v)))).acosh();
        assert!(close(a.distance(b), direct, 1e-12));
    }

    #[test]
    fn distance_is_stable_near_the_boundary_and_for_tiny_steps() {
        let near = dp(1.0 - 1e-9 / 2.0 - 1e-12, 0.0);
        let d = dp(0.0, 0.0).distance(near);
        assert!(d.is_finite() && d > 15.0);
        let tiny = dp(0.0, 0.0).distance(dp(1e-12, 0.0));
        assert!(close(tiny, 2e-12, 1e-24));
    }

    #[test]
    fn distances_are_preserved_by_isometries() {
        let (a, b, c) = (dp(0.3, 0.2), dp(-0.5, 0.4), dp(0.1, -0.7));
        let (ia, ib) = (isometry(a, c), isometry(b, c));
        assert!(close(a.distance(b), ia.distance(ib), 1e-12));
    }

    #[test]
    fn midpoint_is_equidistant_halves_and_lies_on_the_geodesic() {
        let (a, b) = (dp(0.3, 0.2), dp(-0.5, 0.4));
        let m = a.midpoint(b);
        assert!(close(a.distance(m), m.distance(b), 1e-12));
        assert!(close(2.0 * a.distance(m), a.distance(b), 1e-12));
        assert!(a.geodesic_to(b).unwrap().contains(m.0));
        let m2 = b.midpoint(a);
        assert!((m.0 - m2.0).length() < 1e-12);
        assert_eq!(a.midpoint(a), a);
    }

    #[test]
    fn ideal_points_are_on_the_boundary_and_infinitely_far() {
        let inside = HPoint::new(Vec2::new(0.3, 0.1)).unwrap();
        let ideal = HPoint::new(Vec2::new(0.6, 0.8 + 1e-14)).unwrap();
        assert!(!inside.is_ideal() && ideal.is_ideal());
        // An ideal point is made exactly unit.
        assert!((ideal.position().length() - 1.0).abs() < 1e-16);
        assert_eq!(inside.distance(ideal), f64::INFINITY);
        assert_eq!(ideal.distance(inside), f64::INFINITY);
        let other = HPoint::new(Vec2::new(-1.0, 0.0)).unwrap();
        assert_eq!(ideal.distance(other), f64::INFINITY);
        assert_eq!(ideal.distance(ideal), 0.0);
        // Neither inside nor ideal: refused.
        assert!(HPoint::new(Vec2::new(1.0 - 1e-10, 0.0)).is_err());
        assert!(HPoint::new(Vec2::new(1.0 + 1e-9, 0.0)).is_err());
        assert!(HPoint::new(Vec2::new(0.0, 2.0)).is_err());
        assert!(HPoint::new(Vec2::new(f64::NAN, 0.0)).is_err());
    }

    #[test]
    fn a_geodesic_through_an_ideal_point_ends_there() {
        let p = HPoint::new(Vec2::new(0.2, -0.1)).unwrap();
        let end = HPoint::new(Vec2::new(0.0, 1.0)).unwrap();
        let line = p.geodesic_to(end).unwrap();
        let [e0, e1] = line.ideal_endpoints();
        assert!([e0, e1]
            .iter()
            .any(|e| (*e - end.position()).length() < 1e-9));
        assert!(line.contains(end.position()) && line.contains(p.position()));
        // Two ideal points give the geodesic between them.
        let far = HPoint::new(Vec2::new(1.0, 0.0)).unwrap();
        let chord = end.geodesic_to(far).unwrap();
        assert!(chord.contains(end.position()) && chord.contains(far.position()));
    }

    #[test]
    fn the_parameter_orders_points_along_a_line() {
        let a = dp(-0.5, 0.2);
        let b = dp(0.4, 0.3);
        let line = a.geodesic_to(b).unwrap();
        let mid = a.midpoint(b);
        let (ta, tm, tb) = (
            line.parameter(a.position()),
            line.parameter(mid.position()),
            line.parameter(b.position()),
        );
        assert!(
            (ta < tm && tm < tb) || (ta > tm && tm > tb),
            "{ta} {tm} {tb}"
        );
        // The ends of the whole line lie outside the segment, on either side of it.
        let [e0, e1] = line.ideal_endpoints();
        let (t0, t1) = (line.parameter(e0), line.parameter(e1));
        assert!(t0.min(t1) < ta.min(tb) && t0.max(t1) > ta.max(tb));
        // A diameter too.
        let d = dp(0.0, 0.0).geodesic_to(dp(0.5, 0.0)).unwrap();
        assert!(d.parameter(Vec2::ZERO) < d.parameter(Vec2::new(0.25, 0.0)));
        assert!(d.parameter(Vec2::new(0.25, 0.0)) < d.parameter(Vec2::new(0.9, 0.0)));
        assert_eq!(d.nearest_to_origin(), Vec2::ZERO);
        let n = line.nearest_to_origin();
        assert!(
            line.contains(n) && n.length() < a.position().length().min(b.position().length()) + 1.0
        );
    }

    #[test]
    fn the_perpendicular_from_an_ideal_point_meets_the_line_at_a_right_angle() {
        let line = dp(-0.5, 0.2).geodesic_to(dp(0.4, 0.3)).unwrap();
        let p = HPoint::new(Vec2::new(0.0, -1.0)).unwrap();
        let m = p.perpendicular_to(line).unwrap();
        assert!(m.contains(p.position()));
        let foot = line.intersect(m).unwrap();
        let on_line = dp(-0.5, 0.2);
        // Any point of the perpendicular other than the foot, e.g. the point of m closest to the origin.
        let q = DiskPoint::new(m.nearest_to_origin()).unwrap();
        let angle = foot.angle(on_line, q).unwrap();
        assert!(close(angle, std::f64::consts::FRAC_PI_2, 1e-6), "{angle}");
        // An end point of the line has no perpendicular.
        let [e0, _] = line.ideal_endpoints();
        assert!(HPoint::new(e0).unwrap().perpendicular_to(line).is_err());
    }

    #[test]
    fn a_tangent_touches_the_circle_once_and_is_orthogonal_to_its_radius() {
        let circle = HCircle::new(dp(0.2, -0.1), 0.8).unwrap();
        for p in [dp(0.6, 0.5), dp(-0.5, -0.3), dp(0.0, 0.9)] {
            for which in 0..2 {
                let g = circle.tangent_from(p, which).unwrap();
                assert!(g.contains(p.position()));
                // The foot of the perpendicular from the centre is on the circle: that is the touching point,
                // and no other point of the geodesic is closer to the centre.
                let foot = g.foot_of(circle.center().position()).unwrap();
                assert!(close(circle.center().distance(foot), circle.radius(), 1e-9));
            }
            let (a, b) = (
                circle.tangent_from(p, 0).unwrap(),
                circle.tangent_from(p, 1).unwrap(),
            );
            assert!(a != b);
        }
        // On the circle there is one tangent, and inside there is none.
        let on =
            DiskPoint::new(circle.euclidean().0 + Vec2::new(circle.euclidean().1, 0.0)).unwrap();
        let g = circle.tangent_from(on, 0).unwrap();
        assert!(close(
            circle
                .center()
                .distance(g.foot_of(circle.center().position()).unwrap()),
            circle.radius(),
            1e-9
        ));
        assert!(circle.tangent_from(on, 1).is_err());
        assert!(circle.tangent_from(circle.center(), 0).is_err());
    }

    #[test]
    fn points_on_a_geodesic_come_back_from_their_coordinate() {
        for g in [
            dp(0.1, 0.1).geodesic_to(dp(0.5, -0.2)).unwrap(),
            dp(0.1, 0.1).geodesic_to(dp(-0.3, -0.3)).unwrap(),
        ] {
            let p = g.nearest_to_origin() + Vec2::ZERO;
            let t = g.parameter(p);
            assert!((g.point_at(t) - p).length() < 1e-9);
            let t = g.parameter(g.point_at(t + 0.2));
            assert!(g.contains(g.point_at(t)));
        }
        let g = dp(0.1, 0.1).geodesic_to(dp(0.5, -0.2)).unwrap();
        let off = dp(-0.4, 0.4);
        let foot = g.foot_of(off.position()).unwrap();
        assert!(g.contains(foot.position()));
        // Nothing on the line is nearer to `off` than the foot.
        let t = g.parameter(foot.position());
        for dt in [-0.05, 0.05] {
            let other = DiskPoint::new(g.point_at(t + dt)).unwrap();
            assert!(other.distance(off) > foot.distance(off));
        }
    }

    #[test]
    fn rotations_and_translations_are_isometries() {
        let (a, b, c) = (dp(0.3, 0.1), dp(-0.4, 0.5), dp(0.5, -0.2));
        let image = |p: Vec2| HPoint::new(p).unwrap().inside().unwrap();
        let turned = |p: DiskPoint| image(c.rotate(p.position(), 1.1));
        assert!(close(a.distance(b), turned(a).distance(turned(b)), 1e-9));
        let moved = |p: DiskPoint| image(a.translate(b, p.position()));
        assert!(close(c.distance(a), moved(c).distance(moved(a)), 1e-9));
        // The translation takes its start to its end, and a full turn is the identity.
        assert!((a.translate(b, a.position()) - b.position()).length() < 1e-9);
        assert!((c.rotate(a.position(), std::f64::consts::TAU) - a.position()).length() < 1e-9);
        // The centre stays put, and a quarter turn at the origin is the plain quarter turn.
        assert!((c.rotate(c.position(), 0.7) - c.position()).length() < 1e-9);
        let o = dp(0.0, 0.0);
        assert!(
            (o.rotate(Vec2::new(0.5, 0.0), std::f64::consts::FRAC_PI_2) - Vec2::new(0.0, 0.5))
                .length()
                < 1e-9
        );
        // Ideal points stay on the boundary.
        let rim = Vec2::new(0.6, 0.8);
        assert!((c.rotate(rim, 0.9).length() - 1.0).abs() < 1e-9);
        assert!((a.translate(b, rim).length() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn bisectors_are_equidistant_and_split_the_angle() {
        let (a, b) = (dp(0.5, 0.2), dp(-0.3, 0.6));
        let mid = a.bisector_with(b).unwrap();
        // Every point of the perpendicular bisector is as far from a as from b: its mirror image swaps them.
        assert!((mid.reflect(a.position()) - b.position()).length() < 1e-9);
        let p = mid.nearest_to_origin();
        let p = dp(p.x, p.y);
        assert!(close(p.distance(a), p.distance(b), 1e-9));
        // The angle bisector makes equal angles with both arms.
        let (v, x, y) = (
            dp(-0.1, -0.2),
            HPoint::from(dp(0.6, -0.1)),
            HPoint::from(dp(0.2, 0.7)),
        );
        let g = v.bisector(x, y).unwrap();
        let half = |arm: HPoint| {
            let along = g.tangent_at(v.position());
            let t = HPoint::from(v).direction_to(arm).unwrap();
            cross(along, t).abs().atan2(dot(along, t).abs())
        };
        assert!(close(half(x), half(y), 1e-9));
        // A straight angle is bisected by the perpendicular.
        let straight = dp(-0.4, 0.0)
            .bisector(HPoint::from(dp(-0.8, 0.0)), HPoint::from(dp(0.1, 0.0)))
            .unwrap();
        assert!(straight.contains(Vec2::new(-0.4, 0.0)));
        assert!(
            dot(
                straight.tangent_at(Vec2::new(-0.4, 0.0)),
                Vec2::new(1.0, 0.0)
            )
            .abs()
                < 1e-9
        );
    }

    #[test]
    fn a_ray_ends_on_the_boundary_beyond_its_second_point() {
        let (a, b) = (HPoint::from(dp(0.1, 0.1)), HPoint::from(dp(0.3, -0.2)));
        let end = a.ray_end(b).unwrap();
        assert!(end.is_ideal());
        let g = a.geodesic_to(b).unwrap();
        // Walking from a through b reaches the end, not the opposite end.
        let (pa, pb, pe) = (
            g.parameter(a.position()),
            g.parameter(b.position()),
            g.parameter(end.position()),
        );
        assert!((pb - pa) * (pe - pb) > 0.0);
        assert!(g.contains(end.position()));
        // Swapping the points sends the ray the other way.
        let back = b.ray_end(a).unwrap();
        assert!((back.position() - end.position()).length() > 0.5);
    }

    #[test]
    fn distance_agrees_with_the_logarithmic_formulas() {
        // d(u, v) = ln((|1 - conj(u) v| + |v - u|) / (|1 - conj(u) v| - |v - u|)), and with a point at
        // the centre d(O, z) = ln((1 + r) / (1 - r)).
        for (u, v) in [
            ((0.3, -0.2), (-0.5, 0.4)),
            ((0.0, 0.0), (0.6, 0.3)),
            ((0.9, 0.1), (0.8, -0.3)),
        ] {
            let (a, b) = (dp(u.0, u.1), dp(v.0, v.1));
            // 1 - conj(u) v, with u and v as complex numbers.
            let (re, im) = (1.0 - (u.0 * v.0 + u.1 * v.1), -(u.0 * v.1 - u.1 * v.0));
            let (m, d) = (re.hypot(im), (v.0 - u.0).hypot(v.1 - u.1));
            assert!(close(a.distance(b), ((m + d) / (m - d)).ln(), 1e-9));
        }
        let r = 0.7_f64;
        assert!(close(
            dp(0.0, 0.0).distance(dp(r, 0.0)),
            ((1.0 + r) / (1.0 - r)).ln(),
            1e-12
        ));
    }

    #[test]
    fn circles_are_equidistant_from_their_centre() {
        let center = dp(0.3, -0.2);
        let circle = HCircle::new(center, 1.3).unwrap();
        let (c, r) = circle.euclidean();
        for k in 0..12 {
            let a = f64::from(k) * 0.5;
            let p = dp(c.x + r * a.cos(), c.y + r * a.sin());
            assert!(
                close(center.distance(p), 1.3, 1e-9),
                "{}",
                center.distance(p)
            );
        }
        // Centred at the origin the drawn circle is the Euclidean one of radius tanh(r/2).
        let (c0, r0) = HCircle::new(dp(0.0, 0.0), 2.0).unwrap().euclidean();
        assert!(c0.length() < 1e-15 && close(r0, 1.0_f64.tanh(), 1e-15));
        // Circumference and area: 2π sinh r, 2π (cosh r - 1) and the small-circle limit πr².
        let unit = HCircle::new(dp(0.0, 0.0), 1.0).unwrap();
        assert!(close(
            unit.circumference(),
            2.0 * PI * 1.0_f64.sinh(),
            1e-12
        ));
        assert!(close(unit.area(), 2.0 * PI * (1.0_f64.cosh() - 1.0), 1e-12));
        let tiny = HCircle::new(dp(0.0, 0.0), 1e-4).unwrap();
        assert!(close(tiny.area() / (PI * 1e-8), 1.0, 1e-6));
        // Too big for the disk, or not a radius at all.
        assert!(HCircle::new(dp(0.0, 0.0), 40.0).is_err());
        assert!(HCircle::new(dp(0.0, 0.0), 0.0).is_err());
        assert!(HCircle::new(dp(0.0, 0.0), f64::NAN).is_err());
        assert!(HCircle::through(center, center).is_err());
    }

    #[test]
    fn a_circle_through_three_points_has_the_right_centre_and_radius() {
        let center = dp(-0.2, 0.35);
        let circle = HCircle::new(center, 0.9).unwrap();
        let (c, r) = circle.euclidean();
        let at = |a: f64| dp(c.x + r * a.cos(), c.y + r * a.sin());
        let found = HCircle::through_three(at(0.3), at(2.2), at(4.4)).unwrap();
        assert!(close(found.radius(), 0.9, 1e-8), "{}", found.radius());
        assert!(found.center().distance(center) < 1e-8);
        // Centred at the origin takes the special case.
        let origin = HCircle::new(dp(0.0, 0.0), 1.5).unwrap();
        let (c0, r0) = origin.euclidean();
        let at0 = |a: f64| dp(c0.x + r0 * a.cos(), c0.y + r0 * a.sin());
        let found0 = HCircle::through_three(at0(0.1), at0(2.0), at0(4.0)).unwrap();
        assert!(close(found0.radius(), 1.5, 1e-9));
        // Three points on a geodesic, or whose Euclidean circle leaves the disk, are not on a circle.
        assert!(HCircle::through_three(dp(-0.5, 0.0), dp(0.0, 0.0), dp(0.5, 0.0)).is_err());
        let on = |cx: f64, r: f64, a: f64| dp(cx + r * a.cos(), r * a.sin());
        // Crossing the boundary (a hypercycle) and touching it (a horocycle).
        assert!(
            HCircle::through_three(on(0.8, 0.4, 2.0), on(0.8, 0.4, 2.6), on(0.8, 0.4, 3.6))
                .is_err()
        );
        assert!(
            HCircle::through_three(on(0.5, 0.5, 1.0), on(0.5, 0.5, 2.0), on(0.5, 0.5, 3.0))
                .is_err()
        );
    }

    #[test]
    fn polygon_area_follows_gauss_bonnet() {
        let (a, b, c) = (dp(-0.4, -0.3), dp(0.5, -0.2), dp(0.1, 0.55));
        let pts = [HPoint::Inside(a), HPoint::Inside(b), HPoint::Inside(c)];
        let (perimeter, area) = polygon_metrics(&pts).unwrap();
        let angles = a.angle(b, c).unwrap() + b.angle(a, c).unwrap() + c.angle(a, b).unwrap();
        assert!(close(area, PI - angles, 1e-9), "{area} {}", PI - angles);
        assert!(close(
            perimeter,
            a.distance(b) + b.distance(c) + c.distance(a),
            1e-12
        ));
        // The other way round is the same polygon.
        let rev = [pts[2], pts[1], pts[0]];
        assert!(close(polygon_metrics(&rev).unwrap().1, area, 1e-12));
        // Area is additive: a quadrilateral is the sum of the two triangles it splits into.
        let d = dp(-0.5, 0.3);
        let quad = [pts[0], pts[1], pts[2], HPoint::Inside(d)];
        let second = [pts[0], pts[2], HPoint::Inside(d)];
        let whole = polygon_metrics(&quad).unwrap().1;
        assert!(close(
            whole,
            area + polygon_metrics(&second).unwrap().1,
            1e-9
        ));
        // An ideal triangle has area π and an ideal quadrilateral 2π, however its vertices sit.
        let ideal = |t: f64| HPoint::new(Vec2::new(t.cos(), t.sin())).unwrap();
        let tri = [ideal(0.2), ideal(2.3), ideal(4.1)];
        let (p, tri_area) = polygon_metrics(&tri).unwrap();
        assert!(close(tri_area, PI, 1e-9) && p == f64::INFINITY);
        let quad = [ideal(0.2), ideal(1.7), ideal(3.4), ideal(5.0)];
        assert!(close(polygon_metrics(&quad).unwrap().1, 2.0 * PI, 1e-9));
        // A mix of inside and ideal vertices stays below that bound.
        let mixed = [HPoint::Inside(a), ideal(0.5), ideal(2.0)];
        let m = polygon_metrics(&mixed).unwrap().1;
        assert!(m > 0.0 && m < PI);
        assert!(polygon_metrics(&pts[..2]).is_none());
    }

    #[test]
    fn directions_give_the_hyperbolic_angle() {
        let v = dp(0.1, 0.2);
        let (a, b) = (HPoint::Inside(dp(0.5, 0.3)), HPoint::Inside(dp(-0.3, -0.4)));
        let (ta, tb) = (
            HPoint::Inside(v).direction_to(a).unwrap(),
            HPoint::Inside(v).direction_to(b).unwrap(),
        );
        let angle = cross(ta, tb).abs().atan2(dot(ta, tb));
        assert!(close(
            angle,
            v.angle(dp(0.5, 0.3), dp(-0.3, -0.4)).unwrap(),
            1e-12
        ));
        // Towards a point at infinity works too; from one it does not.
        let rim = HPoint::new(Vec2::new(0.0, 1.0)).unwrap();
        assert!(HPoint::Inside(v).direction_to(rim).is_ok());
        assert_eq!(rim.direction_to(a), Err(HyperbolicError::AtInfinity));
    }

    #[test]
    fn beside_traces_an_equidistant_curve_at_right_angles() {
        let a = dp(-0.3, 0.2);
        let b = dp(0.5, -0.4);
        let d = a.distance(b);
        let side = 0.4;
        for i in 0..=8 {
            let along = d * f64::from(i) / 8.0;
            let foot = a.beside(b, along, 0.0).unwrap();
            let off = a.beside(b, along, side).unwrap();
            assert!(close(a.distance(foot), along, 1e-9));
            assert!(close(foot.distance(off), side, 1e-9));
            // The offset point is straight out of the foot: the angle at the foot with the segment is a right angle.
            let ahead = a.beside(b, along + 0.01, 0.0).unwrap();
            let angle = foot.angle(ahead, off).unwrap();
            assert!(close(angle, std::f64::consts::FRAC_PI_2, 1e-6), "{angle}");
        }
        // Opposite sides are on opposite sides, the same distance away.
        let left = a.beside(b, d / 2.0, side).unwrap();
        let right = a.beside(b, d / 2.0, -side).unwrap();
        assert!(close(left.distance(right), 2.0 * side, 1e-9));
        assert_eq!(a.beside(a, 0.1, 0.1), Err(HyperbolicError::Coincident));
    }

    #[test]
    fn diameters_and_arcs_are_distinguished() {
        let g = dp(0.2, 0.1).geodesic_to(dp(-0.4, -0.2)).unwrap();
        assert!(matches!(g, Geodesic::Diameter { .. }));
        let g = dp(0.5, 0.0).geodesic_to(dp(0.0, 0.5)).unwrap();
        let Geodesic::Arc { center, radius } = g else {
            panic!("expected an arc");
        };
        // Orthogonal to the boundary: |c|² = r² + 1; both points lie on it.
        assert!(close(dot(center, center), radius * radius + 1.0, 1e-12));
        assert!(g.contains(Vec2::new(0.5, 0.0)) && g.contains(Vec2::new(0.0, 0.5)));
        assert_eq!(
            dp(0.1, 0.1).geodesic_to(dp(0.1, 0.1)),
            Err(HyperbolicError::Coincident)
        );
    }

    #[test]
    fn geodesics_end_on_the_boundary() {
        let g = dp(0.5, 0.1).geodesic_to(dp(0.1, 0.5)).unwrap();
        for e in g.ideal_endpoints() {
            assert!(close(e.length(), 1.0, 1e-12));
            assert!(g.contains(e));
        }
    }

    #[test]
    fn angles_are_conformal_and_invariant() {
        let o = dp(0.0, 0.0);
        let on_x = dp(0.5, 0.0);
        let (sin, cos) = 30.0_f64.to_radians().sin_cos();
        let thirty = dp(0.5 * cos, 0.5 * sin);
        assert!(close(
            o.angle(on_x, thirty).unwrap(),
            30.0_f64.to_radians(),
            1e-12
        ));
        // The angle at a vertex away from the origin is unchanged by an isometry.
        let (v, a, b) = (dp(0.3, 0.1), dp(0.6, -0.2), dp(0.1, 0.5));
        let before = v.angle(a, b).unwrap();
        let after = isometry(v, a)
            .angle(isometry(a, a), isometry(b, a))
            .unwrap();
        assert!(close(before, after, 1e-9));
        assert!(before > 0.0 && before < PI);
        assert_eq!(v.angle(v, b), Err(HyperbolicError::Coincident));
    }

    #[test]
    fn triangle_angle_sum_is_less_than_pi() {
        let (a, b, c) = (dp(0.4, 0.0), dp(-0.2, 0.5), dp(-0.3, -0.4));
        let sum = a.angle(b, c).unwrap() + b.angle(a, c).unwrap() + c.angle(a, b).unwrap();
        assert!(sum < PI - 1e-3);
    }

    #[test]
    fn intersections_lie_on_both_geodesics() {
        let g1 = dp(0.5, 0.0).geodesic_to(dp(0.0, 0.5)).unwrap();
        let g2 = dp(0.4, 0.4).geodesic_to(dp(-0.1, 0.1)).unwrap();
        let x = g1.intersect(g2).unwrap();
        assert!(g1.contains(x.0) && g2.contains(x.0));
        assert!(x.0.length() < 1.0);
        let diameter = dp(0.0, 0.0).geodesic_to(dp(0.3, 0.3)).unwrap();
        let y = g1.intersect(diameter).unwrap();
        assert!(g1.contains(y.0) && diameter.contains(y.0));
        let axes = dp(0.0, 0.0).geodesic_to(dp(0.0, 0.2)).unwrap();
        assert!(close(
            axes.intersect(diameter).unwrap().0.length(),
            0.0,
            1e-15
        ));
        assert_eq!(g1.intersect(g1), Err(HyperbolicError::CoincidentGeodesics));
        assert_eq!(
            diameter.intersect(diameter),
            Err(HyperbolicError::CoincidentGeodesics)
        );
    }

    #[test]
    fn ultra_parallel_geodesics_do_not_meet() {
        let g1 = dp(0.8, 0.1).geodesic_to(dp(0.8, -0.1)).unwrap();
        let g2 = dp(-0.8, 0.1).geodesic_to(dp(-0.8, -0.1)).unwrap();
        assert_eq!(g1.intersect(g2), Err(HyperbolicError::NoIntersection));
    }

    #[test]
    fn perpendicular_meets_the_line_at_a_right_angle() {
        let line = dp(0.5, 0.0).geodesic_to(dp(0.0, 0.5)).unwrap();
        let p = dp(-0.3, -0.2);
        let perpendicular = p.perpendicular_to(line).unwrap();
        assert!(perpendicular.contains(p.0));
        let foot = line.intersect(perpendicular).unwrap();
        let (ta, tb) = (line.tangent_at(foot.0), perpendicular.tangent_at(foot.0));
        assert!(dot(ta, tb).abs() < 1e-9);
        // Also from a point that is on the line.
        let on_line = line
            .intersect(dp(0.0, 0.0).geodesic_to(dp(0.3, 0.3)).unwrap())
            .unwrap();
        let through = on_line.perpendicular_to(line).unwrap();
        assert!(through.contains(on_line.0));
        assert!(dot(line.tangent_at(on_line.0), through.tangent_at(on_line.0)).abs() < 1e-9);
    }

    #[test]
    fn ultraparallel_lines_have_one_common_perpendicular() {
        let ideal = |degrees: f64| {
            HPoint::new(Vec2::new(
                degrees.to_radians().cos(),
                degrees.to_radians().sin(),
            ))
            .unwrap()
        };
        let x_axis = ideal(0.0).geodesic_to(ideal(180.0)).unwrap();
        let across = ideal(40.0).geodesic_to(ideal(140.0)).unwrap();
        let common = x_axis.common_perpendicular(across).unwrap();
        // By symmetry it is the y axis.
        assert!(common.contains(Vec2::new(0.0, 0.3)) && common.contains(Vec2::new(0.0, -0.7)));
        // Off the symmetric position: the reflection in each line maps the common perpendicular to itself.
        let slanted = ideal(10.0).geodesic_to(ideal(95.0)).unwrap();
        let other = ideal(200.0).geodesic_to(ideal(330.0)).unwrap();
        let common = slanted.common_perpendicular(other).unwrap();
        for line in [slanted, other] {
            for t in [-0.4, 0.1, 0.5] {
                let p = common.point_at(t);
                assert!(
                    common.contains(line.reflect(p)),
                    "perpendicular to both lines"
                );
            }
        }
        // Lines that meet, or share an end at infinity, have none.
        assert_eq!(
            x_axis.common_perpendicular(ideal(90.0).geodesic_to(ideal(270.0)).unwrap()),
            Err(HyperbolicError::NoCommonPerpendicular)
        );
        assert_eq!(
            x_axis.common_perpendicular(ideal(0.0).geodesic_to(ideal(120.0)).unwrap()),
            Err(HyperbolicError::NoCommonPerpendicular)
        );
    }

    #[test]
    fn limiting_parallels_follow_the_angle_of_parallelism() {
        // Line: the x diameter. Point at distance d above it on the y axis.
        let line = dp(0.0, 0.0).geodesic_to(dp(0.5, 0.0)).unwrap();
        let d = 1.3;
        let p = dp(0.0, (d / 2.0_f64).tanh());
        let [first, second] = p.limiting_parallels(line).unwrap();
        for g in [first, second] {
            assert!(g.contains(p.0));
            assert_eq!(g.intersect(line), Err(HyperbolicError::NoIntersection));
        }
        // Angle between the perpendicular (the y axis) and a limiting parallel satisfies
        // tan(Π/2) = e^(-d).
        let down = Vec2::new(0.0, -1.0);
        let t = first.direction_towards(p.0, first.ideal_endpoints()[0]);
        let t = if dot(t, down) < 0.0 {
            second.direction_towards(p.0, second.ideal_endpoints()[0])
        } else {
            t
        };
        let angle = cross(down, t).abs().atan2(dot(down, t));
        assert!(close((angle / 2.0).tan(), (-d).exp(), 1e-9));
        // A point on the line has no parallel to construct.
        assert_eq!(
            dp(0.2, 0.0).limiting_parallels(line),
            Err(HyperbolicError::PointOnGeodesic)
        );
    }

    #[test]
    fn tessellation_stays_within_tolerance_and_budget() {
        let g = dp(0.5, 0.1).geodesic_to(dp(0.1, 0.5)).unwrap();
        let [e0, e1] = g.ideal_endpoints();
        let mut out = Vec::new();
        let (scale, tol) = (400.0, 0.25);
        let n = g.tessellate(e0, e1, scale, tol, &mut out);
        assert_eq!(out.len(), (n + 1) * 2);
        assert_eq!((out[0], out[1]), (e0.x, e0.y));
        assert_eq!((out[out.len() - 2], out[out.len() - 1]), (e1.x, e1.y));
        let Geodesic::Arc { center, radius } = g else {
            panic!()
        };
        for pair in out.chunks(2) {
            assert!(close(
                (Vec2::new(pair[0], pair[1]) - center).length(),
                radius,
                1e-9
            ));
        }
        for w in out.windows(4).step_by(2) {
            let mid = Vec2::new((w[0] + w[2]) / 2.0, (w[1] + w[3]) / 2.0);
            let sagitta = radius - (mid - center).length();
            assert!(sagitta * scale <= tol * (1.0 + 1e-9));
        }
        // A tighter tolerance needs more segments; the budget always holds.
        let mut finer = Vec::new();
        assert!(g.tessellate(e0, e1, scale, tol / 100.0, &mut finer) > n);
        let mut capped = Vec::new();
        assert!(g.tessellate(e0, e1, 1e12, 1e-9, &mut capped) <= MAX_TESSELLATION_SEGMENTS);
        assert!(capped.iter().all(|c| c.is_finite()));
    }

    #[test]
    fn a_diameter_tessellates_to_one_segment() {
        let g = dp(0.0, 0.0).geodesic_to(dp(0.5, 0.0)).unwrap();
        let mut out = Vec::new();
        let [e0, e1] = g.ideal_endpoints();
        assert_eq!(g.tessellate(e0, e1, 400.0, 0.25, &mut out), 1);
        assert_eq!(out.len(), 4);
    }

    #[test]
    #[ignore = "timing probe; run with --ignored --nocapture"]
    fn timing_probe() {
        for n in [100_usize, 1_000, 10_000, 100_000] {
            let start = std::time::Instant::now();
            let mut sum = 0.0;
            let mut out = Vec::new();
            for i in 0..n {
                let t = (i % 997) as f64 / 1000.0;
                let (a, b) = (dp(0.5 * t, 0.2), dp(-0.4, 0.5 * t));
                sum += a.distance(b);
                let g = a.geodesic_to(b).unwrap();
                out.clear();
                let [e0, e1] = g.ideal_endpoints();
                g.tessellate(e0, e1, 400.0, 0.25, &mut out);
            }
            println!(
                "{n} distance+geodesic+tessellate: {:?} ({sum:.3})",
                start.elapsed()
            );
        }
    }
}
