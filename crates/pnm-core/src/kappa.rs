//! Constructions on a plane of any constant curvature `K` in `[-1, 1]`.
//!
//! The plane carries the metric `|dz|² / (1 + K|z|²/4)²`. At `K = 0` it is the Euclidean plane with the
//! document's own distances, at `K = -1` the hyperbolic plane (the disk of radius 2) and at `K = +1` the sphere
//! seen by stereographic projection. Every formula here is regular at `K = 0`, so a figure changes continuously
//! as the curvature does.
//!
//! * lines and circles are all "circlines" `a|z|² + b·z + c = 0`;
//! * a point has the coordinates `(x, y, 1 - K|z|²/4) / (1 + K|z|²/4)`, in which a line is a linear equation;
//! * the isometry taking `v` to the origin is `z -> (z - v) / (1 + K·conj(v)·z/4)`.
//!
//! A free point outside the plane (`|z| >= 2/√-K`) keeps its coordinates and is undefined, with all that follows
//! from it, until the curvature lets it back in.

use crate::geometry::{GeometryConfig, GeometryFamily};
use crate::measure::{
    adaptive_line, lower_side, Dimension, Measurement, Quantity, DIMENSION_OFFSET_PX,
};
use crate::view::ViewMap;
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE,
    RELATIVE_TOLERANCE,
};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;
type Positions = HashMap<ObjectId, Vec2>;

/// What is this close to a limit (the boundary, a half turn, tangency) is on it.
const EDGE: f64 = 1.0e3 * RELATIVE_TOLERANCE;
/// Curves are drawn no farther out than this, in world units.
const REACH: f64 = 500.0;
/// The farthest a dimension line stands off what it measures, in the plane's own length.
const MAX_OFFSET: f64 = 1.5;

// ---------------------------------------------------------------------------------------------
// Complex numbers, as points of the plane
// ---------------------------------------------------------------------------------------------

pub(crate) fn times(a: Vec2, b: Vec2) -> Vec2 {
    Vec2::new(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x)
}

fn over(a: Vec2, b: Vec2) -> Vec2 {
    let d = b.x * b.x + b.y * b.y;
    Vec2::new((a.x * b.x + a.y * b.y) / d, (a.y * b.x - a.x * b.y) / d)
}

pub(crate) fn conj(a: Vec2) -> Vec2 {
    Vec2::new(a.x, -a.y)
}

fn inner(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn heading(a: Vec2) -> f64 {
    a.y.atan2(a.x)
}

fn turned(angle: f64) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

// ---------------------------------------------------------------------------------------------
// The plane of curvature K
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub(crate) struct Kappa(pub(crate) f64);

impl Kappa {
    pub(crate) fn root(self) -> f64 {
        self.0.abs().sqrt()
    }

    /// The sine of this curvature: `sin(sx)/s`, `x`, or `sinh(sx)/s`.
    pub(crate) fn sn(self, x: f64) -> f64 {
        let s = self.root();
        if self.0 > 0.0 {
            (s * x).sin() / s
        } else if self.0 < 0.0 {
            (s * x).sinh() / s
        } else {
            x
        }
    }

    /// The tangent of this curvature.
    pub(crate) fn tn(self, x: f64) -> f64 {
        let s = self.root();
        if self.0 > 0.0 {
            (s * x).tan() / s
        } else if self.0 < 0.0 {
            (s * x).tanh() / s
        } else {
            x
        }
    }

    pub(crate) fn atn(self, t: f64) -> f64 {
        let s = self.root();
        if self.0 > 0.0 {
            (s * t).atan() / s
        } else if self.0 < 0.0 {
            (s * t).atanh() / s
        } else {
            t
        }
    }

    /// Half the way round: the farthest apart two points of the sphere can be.
    fn half_turn(self) -> f64 {
        if self.0 > 0.0 {
            PI / self.root()
        } else {
            f64::INFINITY
        }
    }

    /// The conformal factor: a short step at `p` is as long as the drawn step divided by this.
    fn factor(self, p: Vec2) -> f64 {
        1.0 + self.0 * inner(p, p) / 4.0
    }

    pub(crate) fn inside(self, p: Vec2) -> bool {
        p.is_valid() && self.factor(p) > EDGE
    }

    /// The isometry that takes `v` to the origin without turning.
    pub(crate) fn to(self, v: Vec2, z: Vec2) -> Vec2 {
        over(
            z - v,
            Vec2::new(1.0, 0.0) + times(conj(v), z) * (self.0 / 4.0),
        )
    }

    /// Its inverse: takes the origin to `v`.
    pub(crate) fn from(self, v: Vec2, w: Vec2) -> Vec2 {
        self.to(v * -1.0, w)
    }

    pub(crate) fn distance(self, a: Vec2, b: Vec2) -> f64 {
        let half = a.distance(b) / 2.0;
        let under = (Vec2::new(1.0, 0.0) + times(conj(a), b) * (self.0 / 4.0)).length();
        if self.0 > 0.0 {
            let s = self.root();
            2.0 * (s * half).atan2(under) / s
        } else {
            2.0 * self.atn(half / under)
        }
    }

    /// The point `t` from `a` going the way `u` (a unit vector at `a`).
    pub(crate) fn along(self, a: Vec2, u: Vec2, t: f64) -> Vec2 {
        self.from(a, u * (2.0 * self.tn(t / 2.0)))
    }

    /// The point `t` from `a` going the way `u`, and the direction of the way there.
    pub(crate) fn going(self, a: Vec2, u: Vec2, t: f64) -> (Vec2, Vec2) {
        let w = u * (2.0 * self.tn(t / 2.0));
        let d = Vec2::new(1.0, 0.0) + times(conj(a), w) * (-self.0 / 4.0);
        let way = times(u, times(conj(d), conj(d)));
        (self.from(a, w), way * (1.0 / way.length()))
    }

    /// The direction at `a` of the shortest way to `b`, and its length; `None` when they are one point or
    /// opposite ones.
    pub(crate) fn way(self, a: Vec2, b: Vec2) -> Option<(Vec2, f64)> {
        let length = self.distance(a, b);
        let w = self.to(a, b);
        let size = w.length();
        (length > PARAMETER_TOLERANCE
            && length < self.half_turn() - EDGE
            && size.is_finite()
            && size > 0.0)
            .then(|| (w * (1.0 / size), length))
    }

    fn midpoint(self, a: Vec2, b: Vec2) -> Option<Vec2> {
        if self.distance(a, b) >= self.half_turn() - EDGE {
            return None;
        }
        let w = self.to(a, b);
        let half = w * (1.0 / (1.0 + (1.0 + self.0 * inner(w, w) / 4.0).max(0.0).sqrt()));
        Some(self.from(a, half))
    }

    /// The half turn about `p`.
    fn about(self, p: Vec2, z: Vec2) -> Vec2 {
        self.from(p, self.to(p, z) * -1.0)
    }

    pub(crate) fn lift(self, p: Vec2) -> [f64; 3] {
        let q = self.0 * inner(p, p) / 4.0;
        [p.x / (1.0 + q), p.y / (1.0 + q), (1.0 - q) / (1.0 + q)]
    }

    /// The form in which the points of this curvature lie on the unit quadric.
    fn product(self, a: [f64; 3], b: [f64; 3]) -> f64 {
        self.0 * (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
    }

    /// The signed area of the triangle `a b c`, anticlockwise positive.
    pub(crate) fn triangle(self, a: Vec2, b: Vec2, c: Vec2) -> f64 {
        let (a, b, c) = (self.lift(a), self.lift(b), self.lift(c));
        let cross = cross3(b, c);
        let det = a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2];
        let under = 1.0 + self.product(a, b) + self.product(b, c) + self.product(c, a);
        if self.0 == 0.0 {
            2.0 * det / under
        } else {
            2.0 * (self.0 * det).atan2(under) / self.0
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lines and circles
// ---------------------------------------------------------------------------------------------

/// `a|z|² + b·z + c = 0`, scaled so that `|b|² - 4ac = 1`: the gradient on the curve is then a unit vector.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Circline {
    pub(crate) a: f64,
    b: Vec2,
    c: f64,
}

impl Circline {
    fn new(a: f64, b: Vec2, c: f64) -> Option<Self> {
        let size = inner(b, b) - 4.0 * a * c;
        (size.is_finite() && size > 0.0).then(|| {
            let k = 1.0 / size.sqrt();
            Self {
                a: a * k,
                b: b * k,
                c: c * k,
            }
        })
    }

    fn value(self, p: Vec2) -> f64 {
        self.a * inner(p, p) + inner(self.b, p) + self.c
    }

    /// The common points of two circlines, at most two, in an order that turns with the figure.
    pub(crate) fn common(self, other: Self) -> Vec<Vec2> {
        if self.a == 0.0 && other.a == 0.0 {
            let det = self.b.x * other.b.y - self.b.y * other.b.x;
            if det.abs() <= EDGE {
                return Vec::new();
            }
            return vec![Vec2::new(
                (self.b.y * other.c - other.b.y * self.c) / det,
                (other.b.x * self.c - self.b.x * other.c) / det,
            )];
        }
        // Their radical line, then that line with the rounder of the two.
        let scale = self.a.abs().max(other.a.abs());
        let normal = (other.b * self.a - self.b * other.a) * (1.0 / scale);
        let offset = (other.c * self.a - self.c * other.a) / scale;
        let length = normal.length();
        if length <= EDGE {
            return Vec::new();
        }
        let (normal, offset) = (normal * (1.0 / length), offset / length);
        let round = if self.a.abs() >= other.a.abs() {
            self
        } else {
            other
        };
        let start = normal * -offset;
        let way = Vec2::new(-normal.y, normal.x);
        let (a, b, c) = (round.a, inner(round.b, way), round.value(start));
        let square = b * b - 4.0 * a * c;
        if square < -EDGE {
            return Vec::new();
        }
        let at = |t: f64| start + way * t;
        if square <= EDGE {
            let touch = at(-b / (2.0 * a));
            return vec![touch, touch];
        }
        let q = -0.5 * (b + square.sqrt().copysign(b));
        let mut roots = [q / a, c / q];
        roots.sort_by(f64::total_cmp);
        roots
            .iter()
            .map(|&t| at(t))
            .filter(|p| p.is_finite())
            .collect()
    }
}

/// A line, ray or segment: the points `lo..=hi` along the way `u` from `start`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Line {
    pub(crate) form: Circline,
    start: Vec2,
    u: Vec2,
    /// The length the parameter of a point on it is measured in.
    span: f64,
    lo: f64,
    hi: f64,
}

impl Line {
    /// The whole line through `start` going the way `u`.
    pub(crate) fn new(plane: Kappa, start: Vec2, u: Vec2, span: f64) -> Option<Self> {
        // A step of one is less than half way round at every curvature.
        let next = plane.along(start, u, 1.0);
        let q = |p: Vec2| 1.0 - plane.0 * inner(p, p) / 4.0;
        let [b, c, d] = cross3([start.x, start.y, q(start)], [next.x, next.y, q(next)]);
        Some(Self {
            form: Circline::new(-plane.0 * d / 4.0, Vec2::new(b, c), d)?,
            start,
            u,
            span,
            lo: -plane.half_turn(),
            hi: plane.half_turn(),
        })
    }

    fn whole(self, plane: Kappa) -> Self {
        Self {
            lo: -plane.half_turn(),
            hi: plane.half_turn(),
            ..self
        }
    }

    fn point(&self, plane: Kappa, t: f64) -> Vec2 {
        plane.along(self.start, self.u, t)
    }

    /// How far along the line the point of it nearest to `p` is.
    pub(crate) fn parameter(&self, plane: Kappa, p: Vec2) -> f64 {
        // Seen from the start with the line as the real axis, the foot of the perpendicular from `w`.
        let w = times(plane.to(self.start, p), conj(self.u));
        let under = 1.0 - plane.0 * inner(w, w) / 4.0;
        let root = (under * under + plane.0 * w.x * w.x).max(0.0).sqrt();
        let mut foot = 2.0 * w.x / (under + root);
        if plane.0 > 0.0 {
            let other = 2.0 * w.x / (under - root);
            let at = |t: f64| plane.distance(w, Vec2::new(t, 0.0));
            if !foot.is_finite() || (other.is_finite() && at(other) < at(foot)) {
                foot = other;
            }
        }
        if !foot.is_finite() {
            return 0.0;
        }
        2.0 * plane.atn(foot / 2.0)
    }

    /// `t`, or the nearer end when the line does not reach there.
    fn clamp(&self, plane: Kappa, t: f64) -> f64 {
        if t >= self.lo && t <= self.hi {
            return t;
        }
        let ends = [self.lo, self.hi].into_iter().filter(|e| e.is_finite());
        let target = self.point(plane, t);
        ends.min_by(|a, b| {
            plane
                .distance(self.point(plane, *a), target)
                .total_cmp(&plane.distance(self.point(plane, *b), target))
        })
        .unwrap_or(t)
    }

    /// Whether the point `p` of the whole line is on this part of it.
    fn reaches(&self, plane: Kappa, p: Vec2) -> bool {
        let t = self.parameter(plane, p);
        t >= self.lo - EDGE && t <= self.hi + EDGE
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ring {
    center: Vec2,
    radius: f64,
    pub(crate) form: Circline,
}

impl Ring {
    pub(crate) fn new(plane: Kappa, center: Vec2, radius: f64) -> Option<Self> {
        if !(radius.is_finite()
            && radius > PARAMETER_TOLERANCE
            && radius < plane.half_turn() - EDGE
            && plane.inside(center))
        {
            return None;
        }
        let h = plane.sn(radius / 2.0);
        let q = h * h * plane.factor(center);
        Some(Self {
            center,
            radius,
            form: Circline::new(
                1.0 - plane.0 * q,
                center * -2.0,
                inner(center, center) - 4.0 * q,
            )?,
        })
    }

    fn point(&self, plane: Kappa, angle: f64) -> Vec2 {
        plane.along(self.center, turned(angle), self.radius)
    }

    fn parameter(&self, plane: Kappa, p: Vec2) -> f64 {
        heading(plane.to(self.center, p))
    }

    /// The circle through three points. In the hyperbolic plane three points may lie on a horocycle or a
    /// hypercycle instead, which is not a circle.
    fn through(plane: Kappa, a: Vec2, b: Vec2, c: Vec2) -> Option<Self> {
        // The points as (x, y, -|z|²/2) / n: their differences are what a circle's plane is made of, and
        // nothing here divides by the curvature.
        let y = |p: Vec2| {
            let n = plane.factor(p);
            [p.x / n, p.y / n, -inner(p, p) / (2.0 * n)]
        };
        let (ya, yb, yc) = (y(a), y(b), y(c));
        let minus = |p: [f64; 3]| [p[0] - ya[0], p[1] - ya[1], p[2] - ya[2]];
        let (u, v) = (minus(yb), minus(yc));
        let normal = cross3(u, v);
        let size = |p: [f64; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        if size(normal) <= RELATIVE_TOLERANCE * size(u) * size(v) {
            return None;
        }
        let square = plane.product(normal, normal);
        if square <= EDGE * size(normal) * size(normal) {
            return None;
        }
        let scale = square.sqrt().recip().copysign(normal[2]);
        let centre = |k: f64| Vec2::new(normal[0], normal[1]) * (2.0 * k / (1.0 + k * normal[2]));
        let mut center = centre(scale);
        let mut radius = plane.distance(center, a);
        // On the sphere both ends of the axis are centres: the smaller circle is meant.
        if plane.0 > 0.0 && radius > plane.half_turn() / 2.0 {
            center = centre(-scale);
            radius = plane.distance(center, a);
        }
        Self::new(plane, center, radius)
    }
}

#[derive(Debug, Clone, Copy)]
enum Shape {
    Line(Line),
    Ring(Ring),
}

impl Shape {
    fn form(&self) -> Circline {
        match self {
            Self::Line(line) => line.form,
            Self::Ring(ring) => ring.form,
        }
    }

    fn reaches(&self, plane: Kappa, p: Vec2) -> bool {
        match self {
            Self::Line(line) => line.reaches(plane, p),
            Self::Ring(_) => true,
        }
    }
}

/// The `which`-th common point of two shapes. Of the two common points of two lines, which the sphere has, the
/// first is the one on the side the lines were drawn from.
fn meeting(plane: Kappa, first: &Shape, second: &Shape, which: u8) -> Option<Vec2> {
    let mut common = first.form().common(second.form());
    if let (Shape::Line(a), Shape::Line(b)) = (first, second) {
        common.retain(|p| plane.inside(*p));
        let mut middle = [0.0; 3];
        for p in [a.start, a.point(plane, 1.0), b.start, b.point(plane, 1.0)] {
            let lifted = plane.lift(p);
            for (sum, value) in middle.iter_mut().zip(lifted) {
                *sum += value;
            }
        }
        common.sort_by(|p, q| {
            plane
                .product(plane.lift(*q), middle)
                .total_cmp(&plane.product(plane.lift(*p), middle))
        });
    }
    let p = *common.get(usize::from(which))?;
    (plane.inside(p) && first.reaches(plane, p) && second.reaches(plane, p)).then_some(p)
}

fn line_between(plane: Kappa, a: Vec2, b: Vec2) -> Option<Line> {
    let (u, length) = plane.way(a, b)?;
    Line::new(plane, a, u, length)
}

fn line_of(plane: Kappa, index: &Index, id: ObjectId, positions: &Positions) -> Option<Line> {
    let at = |id: &ObjectId| positions.get(id).copied();
    match &index.get(&id)?.kind {
        ObjectKind::Line { start, end } => line_between(plane, at(start)?, at(end)?),
        ObjectKind::Segment { start, end } => {
            let line = line_between(plane, at(start)?, at(end)?)?;
            Some(Line {
                lo: 0.0,
                hi: line.span,
                ..line
            })
        }
        ObjectKind::Ray { start, through } => {
            let line = line_between(plane, at(start)?, at(through)?)?;
            Some(Line { lo: 0.0, ..line })
        }
        ObjectKind::Perpendicular { through, reference } => {
            let reference = line_of(plane, index, *reference, positions)?;
            let p = at(through)?;
            // Seen from `p` the reference is a circle, and the way to its centre crosses it squarely.
            let seen = [reference.start, reference.point(plane, 1.0)].map(|q| plane.to(p, q));
            let q = |z: Vec2| 1.0 - plane.0 * inner(z, z) / 4.0;
            let [b, c, _] = cross3(
                [seen[0].x, seen[0].y, q(seen[0])],
                [seen[1].x, seen[1].y, q(seen[1])],
            );
            let normal = Vec2::new(b, c);
            let size = normal.length();
            (size > EDGE).then_some(())?;
            Line::new(plane, p, normal * (1.0 / size), 1.0)
        }
        ObjectKind::PerpendicularBisector { a, b } => {
            let (a, b) = (at(a)?, at(b)?);
            plane.way(a, b)?;
            let middle = plane.midpoint(a, b)?;
            let (u, _) = plane.way(middle, b)?;
            Line::new(plane, middle, Vec2::new(-u.y, u.x), 1.0)
        }
        ObjectKind::AngleBisector { a, vertex, b } => {
            let v = at(vertex)?;
            let (ua, _) = plane.way(v, at(a)?)?;
            let (ub, _) = plane.way(v, at(b)?)?;
            let sum = ua + ub;
            let size = sum.length();
            (size > EDGE).then_some(())?;
            Line::new(plane, v, sum * (1.0 / size), 1.0)
        }
        _ => None,
    }
}

fn ring_of(plane: Kappa, index: &Index, id: ObjectId, positions: &Positions) -> Option<Ring> {
    let at = |id: &ObjectId| positions.get(id).copied();
    match &index.get(&id)?.kind {
        ObjectKind::Circle { center, through } => {
            let c = at(center)?;
            Ring::new(plane, c, plane.distance(c, at(through)?))
        }
        ObjectKind::CircleRadius { center, radius } => Ring::new(plane, at(center)?, *radius),
        ObjectKind::CircleCompass { center, a, b } => {
            Ring::new(plane, at(center)?, plane.distance(at(a)?, at(b)?))
        }
        ObjectKind::CircleThroughThree { a, b, c } => Ring::through(plane, at(a)?, at(b)?, at(c)?),
        _ => None,
    }
}

fn shape(plane: Kappa, index: &Index, id: ObjectId, positions: &Positions) -> Option<Shape> {
    line_of(plane, index, id, positions)
        .map(Shape::Line)
        .or_else(|| ring_of(plane, index, id, positions).map(Shape::Ring))
}

// ---------------------------------------------------------------------------------------------
// Polygons and angles
// ---------------------------------------------------------------------------------------------

/// The corners and sides of a polygon; `None` when a side does not exist or two sides cross.
fn polygon(
    plane: Kappa,
    positions: &Positions,
    vertices: &[ObjectId],
) -> Option<(Vec<Vec2>, Vec<Line>)> {
    let corners: Vec<Vec2> = vertices
        .iter()
        .map(|id| positions.get(id).copied())
        .collect::<Option<_>>()?;
    let n = corners.len();
    let sides: Vec<Line> = (0..n)
        .map(|i| {
            let line = line_between(plane, corners[i], corners[(i + 1) % n])?;
            Some(Line {
                lo: 0.0,
                hi: line.span,
                ..line
            })
        })
        .collect::<Option<_>>()?;
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (Shape::Line(sides[i]), Shape::Line(sides[j]));
            if meeting(plane, &a, &b, 0).is_some() || meeting(plane, &a, &b, 1).is_some() {
                return None;
            }
        }
    }
    Some((corners, sides))
}

fn area(plane: Kappa, corners: &[Vec2]) -> f64 {
    corners
        .windows(2)
        .skip(1)
        .map(|w| plane.triangle(corners[0], w[0], w[1]))
        .sum::<f64>()
        .abs()
}

/// Vertex of an angle object and the headings of its two arms there. The plane is drawn conformally, so they
/// are the headings on the screen.
fn angle_at(
    plane: Kappa,
    index: &Index,
    positions: &Positions,
    kind: &ObjectKind,
) -> Option<(Vec2, f64, f64)> {
    match kind {
        ObjectKind::Angle { a, vertex, b, .. } => {
            let v = *positions.get(vertex)?;
            let (ua, _) = plane.way(v, *positions.get(a)?)?;
            let (ub, _) = plane.way(v, *positions.get(b)?)?;
            Some((v, heading(ua), heading(ub)))
        }
        ObjectKind::LineAngle { first, second } => {
            let f = line_of(plane, index, *first, positions)?;
            let s = line_of(plane, index, *second, positions)?;
            let whole = [f, s].map(|l| Shape::Line(l.whole(plane)));
            let v = meeting(plane, &whole[0], &whole[1], 0)?;
            let forward = |line: &Line| {
                let t = line.parameter(plane, v);
                heading(plane.to(v, line.point(plane, t + 1.0)))
            };
            Some((v, forward(&f), forward(&s)))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Outlines
// ---------------------------------------------------------------------------------------------

/// Appends the path `f(t)`, `t` from `from` to `to`, as `[x, y, ...]`, refined until it is within `tolerance`
/// of its chords; a NaN point stands where it goes out of reach.
fn trace(f: &dyn Fn(f64) -> Vec2, from: f64, to: f64, tolerance: f64, out: &mut Vec<f64>) {
    const START: u32 = 48;
    let sample = |t: f64| {
        let p = f(t);
        (p.is_finite() && p.length() <= REACH).then_some(p)
    };
    fn emit(out: &mut Vec<f64>, p: Option<Vec2>) {
        match p {
            Some(p) => out.extend([p.x, p.y]),
            None if out.last().is_some_and(|v| !v.is_nan()) => {
                out.extend([f64::NAN, f64::NAN]);
            }
            None => {}
        }
    }
    fn refine(
        sample: &dyn Fn(f64) -> Option<Vec2>,
        (ta, a): (f64, Option<Vec2>),
        (tb, b): (f64, Option<Vec2>),
        tolerance: f64,
        depth: u32,
        out: &mut Vec<f64>,
    ) {
        let tm = (ta + tb) / 2.0;
        let m = sample(tm);
        let bent = match (a, m, b) {
            (Some(a), Some(m), Some(b)) => m.distance((a + b) * 0.5) > tolerance,
            (None, None, None) => false,
            _ => true,
        };
        if bent && depth < 14 {
            refine(sample, (ta, a), (tm, m), tolerance, depth + 1, out);
            refine(sample, (tm, m), (tb, b), tolerance, depth + 1, out);
        } else {
            emit(out, b);
        }
    }
    let mut previous = (from, sample(from));
    emit(out, previous.1);
    for i in 1..=START {
        let t = from + (to - from) * f64::from(i) / f64::from(START);
        let next = (t, sample(t));
        refine(&sample, previous, next, tolerance, 0, out);
        previous = next;
    }
}

fn outline(plane: Kappa, shape: &Shape, tolerance: f64) -> Vec<f64> {
    let mut out = Vec::new();
    match shape {
        Shape::Line(line) => {
            // Far enough along an unbounded line to have left the screen, or to have reached the boundary.
            let far = if plane.0 < 0.0 {
                40.0 / plane.root()
            } else {
                REACH
            };
            let (lo, hi) = (line.lo.max(-far), line.hi.min(far));
            trace(&|t| line.point(plane, t), lo, hi, tolerance, &mut out);
        }
        Shape::Ring(ring) => trace(&|t| ring.point(plane, t), 0.0, TAU, tolerance, &mut out),
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The Construction
// ---------------------------------------------------------------------------------------------

impl Construction {
    pub(crate) fn is_kappa(&self) -> bool {
        self.geometry.family == GeometryFamily::Curvature
    }

    pub(crate) fn kappa(&self) -> Kappa {
        Kappa(self.geometry.curvature.unwrap_or(0.0))
    }

    /// An empty document on the plane of curvature `k`.
    pub fn new_curvature(k: f64) -> Result<Self, GeometryError> {
        let mut c = Self::new();
        c.geometry = GeometryConfig::new(GeometryFamily::Curvature);
        c.set_curvature(k)?;
        Ok(c)
    }

    /// The curvature of a document that lets it be chosen.
    pub fn curvature(&self) -> Option<f64> {
        self.geometry.curvature
    }

    /// Bends the plane. Free points keep their coordinates; everything built from them follows.
    pub fn set_curvature(&mut self, k: f64) -> Result<(), GeometryError> {
        if !self.is_kappa() || !(-1.0..=1.0).contains(&k) {
            return Err(GeometryError::InvalidProject(
                "the curvature must be between -1 and 1".into(),
            ));
        }
        self.geometry.curvature = Some(k);
        Ok(())
    }

    /// The radius of the boundary of the plane (at `K < 0`) or of its equator (at `K > 0`), in world units.
    pub fn curvature_rim(&self) -> Option<f64> {
        let k = self.geometry.curvature?;
        if self.geometry.family != GeometryFamily::Curvature {
            return Some(self.scales().0);
        }
        (k != 0.0).then(|| 2.0 / k.abs().sqrt())
    }

    pub(crate) fn kappa_kind_supported(kind: &ObjectKind) -> bool {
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
                | ObjectKind::PointOn { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Nearest { .. }
        )
    }

    pub(crate) fn validate_kappa(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported on a plane of chosen curvature"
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
            .all(|o| Self::kappa_kind_supported(&o.kind))
        {
            return unsupported("some of these objects");
        }
        Ok(())
    }

    /// The position of every defined point, in ID order.
    pub(crate) fn kappa_positions(&self) -> Positions {
        let plane = self.kappa();
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut positions: Positions = HashMap::new();
        for object in ordered {
            let at = |id: &ObjectId| positions.get(id).copied();
            let found = match &object.kind {
                ObjectKind::Point { position } => Some(*position),
                ObjectKind::Midpoint { a, b } => match (at(a), at(b)) {
                    (Some(a), Some(b)) => plane.midpoint(a, b),
                    _ => None,
                },
                ObjectKind::Center { of } => {
                    ring_of(plane, &index, *of, &positions).map(|r| r.center)
                }
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                    ..
                } => match (
                    shape(plane, &index, *first, &positions),
                    shape(plane, &index, *second, &positions),
                ) {
                    (Some(a), Some(b)) => meeting(plane, &a, &b, *which),
                    _ => None,
                },
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => match shape(plane, &index, *curve, &positions) {
                    Some(Shape::Line(line)) => {
                        let t = (parameter * line.span).clamp(line.lo, line.hi);
                        Some(line.point(plane, t))
                    }
                    Some(Shape::Ring(ring)) => Some(ring.point(plane, *parameter)),
                    None => None,
                },
                ObjectKind::Reflect { point, mirror } => {
                    match (at(point), line_of(plane, &index, *mirror, &positions)) {
                        (Some(p), Some(m)) => {
                            let seen = conj(plane.to(m.start, p));
                            Some(plane.from(m.start, times(times(m.u, m.u), seen)))
                        }
                        _ => None,
                    }
                }
                ObjectKind::Rotate {
                    point,
                    center,
                    degrees,
                } => match (at(point), at(center)) {
                    (Some(p), Some(c)) => {
                        let seen = times(turned(degrees.to_radians()), plane.to(c, p));
                        Some(plane.from(c, seen))
                    }
                    _ => None,
                },
                // The shift that takes `from` to `to` along their line: two half turns.
                ObjectKind::Translate { point, from, to } => match (at(point), at(from), at(to)) {
                    (Some(p), Some(a), Some(b)) => plane
                        .midpoint(a, b)
                        .map(|m| plane.about(m, plane.about(a, p))),
                    _ => None,
                },
                _ => None,
            };
            if let Some(p) = found.filter(|p| plane.inside(*p)) {
                positions.insert(object.id, p);
            }
        }
        positions
    }

    fn kappa_parts(&self) -> (Kappa, Positions, Index<'_>) {
        (
            self.kappa(),
            self.kappa_positions(),
            self.objects.iter().map(|o| (o.id, o)).collect(),
        )
    }

    pub(crate) fn kappa_admit(&self, position: Vec2) -> Option<Vec2> {
        self.kappa().inside(position).then_some(position)
    }

    pub(crate) fn kappa_curve_defined(&self, id: ObjectId) -> bool {
        let (plane, positions, index) = self.kappa_parts();
        line_of(plane, &index, id, &positions).is_some()
    }

    /// Whether the geometry of the object `id` exists with the current points. Other kinds always do.
    pub(crate) fn kappa_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        if !Self::kappa_kind_supported(&object.kind) {
            return false;
        }
        let (plane, positions, index) = self.kappa_parts();
        match &object.kind {
            ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::Perpendicular { .. }
            | ObjectKind::PerpendicularBisector { .. }
            | ObjectKind::AngleBisector { .. }
            | ObjectKind::Circle { .. }
            | ObjectKind::CircleRadius { .. }
            | ObjectKind::CircleCompass { .. }
            | ObjectKind::CircleThroughThree { .. } => {
                shape(plane, &index, id, &positions).is_some()
            }
            ObjectKind::Polygon { vertices } => polygon(plane, &positions, vertices).is_some(),
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                angle_at(plane, &index, &positions, &object.kind).is_some()
            }
            _ => true,
        }
    }

    pub(crate) fn kappa_curves_meet(&self, first: ObjectId, second: ObjectId, which: u8) -> bool {
        let (plane, positions, index) = self.kappa_parts();
        match (
            shape(plane, &index, first, &positions),
            shape(plane, &index, second, &positions),
        ) {
            (Some(a), Some(b)) => meeting(plane, &a, &b, which).is_some(),
            _ => false,
        }
    }

    /// The parameter of the point of `curve` nearest to `near`.
    pub(crate) fn kappa_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let (plane, positions, index) = self.kappa_parts();
        if !plane.inside(near) {
            return None;
        }
        match shape(plane, &index, curve, &positions)? {
            Shape::Line(line) => Some(line.clamp(plane, line.parameter(plane, near)) / line.span),
            Shape::Ring(ring) => Some(ring.parameter(plane, near)),
        }
    }

    pub(crate) fn kappa_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let (plane, positions, index) = self.kappa_parts();
        Some(match shape(plane, &index, id, &positions)? {
            Shape::Line(line) => (
                line.lo.max(-10.0) / line.span,
                line.hi.min(10.0) / line.span,
            ),
            Shape::Ring(_) => (0.0, TAU),
        })
    }

    /// Every angle as `(id, vertex, first, sweep)`.
    pub fn kappa_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64)> {
        let (plane, positions, index) = self.kappa_parts();
        self.objects
            .iter()
            .filter_map(|o| {
                let (vertex, first, second) = angle_at(plane, &index, &positions, &o.kind)?;
                let (first, sweep) = o.kind.arc(first, second);
                Some((o.id, vertex, first, sweep))
            })
            .collect()
    }

    /// Every line, segment, ray, circle and polygon as a polyline `(id, [x0, y0, ...])`, NaN between two
    /// pieces.
    pub fn kappa_curves(&self, ppu: f64, tol: f64) -> Vec<(ObjectId, Vec<f64>)> {
        let (plane, positions, index) = self.kappa_parts();
        let tolerance = tol / ppu.max(f64::MIN_POSITIVE);
        self.objects
            .iter()
            .filter_map(|object| {
                let points = if let ObjectKind::Polygon { vertices } = &object.kind {
                    let (_, sides) = polygon(plane, &positions, vertices)?;
                    let mut out = Vec::new();
                    for side in &sides {
                        let run = outline(plane, &Shape::Line(*side), tolerance);
                        // The next side starts where this one ends.
                        out.extend_from_slice(&run[if out.is_empty() { 0 } else { 2 }..]);
                    }
                    out
                } else {
                    outline(
                        plane,
                        &shape(plane, &index, object.id, &positions)?,
                        tolerance,
                    )
                };
                (points.len() >= 4).then_some((object.id, points))
            })
            .collect()
    }

    /// The grid of the plane, as polylines with how strongly each is drawn: the lines crossing each axis
    /// squarely at distances a power of two apart, which at `K = 0` is the square grid. Lines come in and go
    /// out gradually as the picture is scaled, and fade where they crowd against the boundary. `extent` is how
    /// far from the origin the picture reaches. In another model, and on the way there, the same lines are drawn as
    /// `map` shows them, so that the grid turns with the figure.
    pub fn kappa_grid(&self, map: ViewMap, extent: f64, ppu: f64) -> Vec<(f64, Vec<f64>)> {
        const MOST: f64 = 60.0;
        // Lines closer on screen than this are not drawn; they are at full strength twice as far apart.
        const FADE_PX: f64 = 34.0;
        // Lines crowding against the boundary fade over this range of pixels.
        const CROWDED_PX: f64 = 6.0;
        const CLEAR_PX: f64 = 24.0;
        // A bent plane counts its curvature in its own unit.
        let unit = self.geometry.unit.unwrap_or(1.0);
        let plane = Kappa(self.bend_curvature() / (unit * unit));
        let extent = if extent.is_finite() {
            extent.clamp(1.0, REACH)
        } else {
            1.0
        };
        let ppu = ppu.max(f64::MIN_POSITIVE);
        let step = (FADE_PX / ppu).log2().ceil().exp2().clamp(1.0, REACH);
        let finer = ((step * ppu - FADE_PX) / FADE_PX).clamp(0.0, 1.0);
        // On the sphere the lines a half turn apart are one; in the hyperbolic plane those far out crowd
        // together against the boundary.
        let farthest = if plane.0 > 0.0 {
            plane.half_turn() / 2.0
        } else if plane.0 < 0.0 {
            5.0 / plane.root()
        } else {
            extent
        };
        let count = (farthest / step).min(MOST).floor() as i32;
        let rim = self.scales().0;
        let tolerance = 0.5 / (ppu * map.strain());
        let seen = |p: Vec2| map.carried_point(p, rim);
        // The half plane shows places near the boundary anywhere on the screen.
        let whole = map.weights()[2] > 0.0;
        // The farthest a point of the screen is from the origin, as a length of the plane, and how far from the foot
        // of a line `d` out along an axis such a point can lie; `None` when the screen takes in the whole plane.
        let screen = extent * plane.root() / 2.0;
        let reach = |d: f64| -> Option<f64> {
            let far = 2.0 * plane.atn(extent / 2.0);
            if whole {
                None
            } else if plane.0 < 0.0 {
                (screen < 0.99).then_some(far)
            } else {
                let (s, e) = (plane.root(), far);
                let bound = (s * e).cos() / (s * d).cos();
                (s * e < PI / 2.0 && bound.is_finite() && bound < 1.0).then(|| bound.acos() / s)
            }
        };
        let mut out = Vec::new();
        for (axis, across) in [
            (Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)),
            (Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)),
        ] {
            for n in -count..=count {
                let distance = f64::from(n) * step;
                let at = plane.along(Vec2::ZERO, axis, distance);
                // A line whose nearest point is past the screen has nothing on it; near K = 0 that is most of them.
                if !whole && at.length() > extent * 1.05 {
                    continue;
                }
                let mut weight = if n % 2 == 0 { 1.0 } else { finer };
                if n != 0 {
                    let before = plane.along(Vec2::ZERO, axis, distance - step.copysign(distance));
                    let gap = seen(at).distance(seen(before)) * ppu;
                    weight *= ((gap - CROWDED_PX) / (CLEAR_PX - CROWDED_PX)).clamp(0.0, 1.0);
                }
                if weight.is_nan() || weight <= 0.02 {
                    continue;
                }
                let Some(mut line) = Line::new(plane, at, across, 1.0) else {
                    continue;
                };
                if plane.0 == 0.0 {
                    (line.lo, line.hi) = (-extent, extent);
                } else if let Some(reach) = reach(distance.abs()) {
                    // Only as far along the line as the screen can hold; a line near K = 0 is otherwise
                    // traced out to a distance of hundreds of screens.
                    (line.lo, line.hi) = (-reach, reach);
                }
                let run = outline(plane, &Shape::Line(line), tolerance);
                out.push((weight, map.carried(run, rim, ppu)));
            }
        }
        out
    }

    /// The polar grid of the plane: circles about the origin a power of two apart and the lines through it every
    /// thirty degrees, in the same form as [`Self::kappa_grid`]. It is what the positive curvature is drawn with:
    /// the circles are the parallels and the lines the meridians of the sphere, whose south pole is the
    /// antipode of the origin.
    pub fn kappa_polar_grid(&self, map: ViewMap, extent: f64, ppu: f64) -> Vec<(f64, Vec<f64>)> {
        const MOST: f64 = 60.0;
        const FADE_PX: f64 = 34.0;
        const CROWDED_PX: f64 = 6.0;
        const CLEAR_PX: f64 = 24.0;
        let unit = self.geometry.unit.unwrap_or(1.0);
        let plane = Kappa(self.bend_curvature() / (unit * unit));
        let extent = if extent.is_finite() {
            extent.clamp(1.0, REACH)
        } else {
            1.0
        };
        let ppu = ppu.max(f64::MIN_POSITIVE);
        let step = (FADE_PX / ppu).log2().ceil().exp2().clamp(1.0, REACH);
        let finer = ((step * ppu - FADE_PX) / FADE_PX).clamp(0.0, 1.0);
        let rim = self.scales().0;
        let tolerance = 0.5 / (ppu * map.strain());
        let seen = |p: Vec2| map.carried_point(p, rim);
        let axis = Vec2::new(1.0, 0.0);
        let farthest = if plane.0 > 0.0 {
            plane.half_turn()
        } else if plane.0 < 0.0 {
            5.0 / plane.root()
        } else {
            extent
        };
        let mut out = Vec::new();
        for n in 1..=(farthest / step).min(MOST).floor() as i32 {
            let radius = f64::from(n) * step;
            let at = plane.along(Vec2::ZERO, axis, radius);
            // A circle whose nearest point is past the screen has nothing on it.
            if seen(at).length() > extent * 1.05 {
                continue;
            }
            let mut weight = if n % 2 == 0 { 1.0 } else { finer };
            let before = plane.along(Vec2::ZERO, axis, radius - step);
            let gap = seen(at).distance(seen(before)) * ppu;
            weight *= ((gap - CROWDED_PX) / (CLEAR_PX - CROWDED_PX)).clamp(0.0, 1.0);
            if weight.is_nan() || weight <= 0.02 {
                continue;
            }
            if let Some(ring) = Ring::new(plane, Vec2::ZERO, radius) {
                let run = outline(plane, &Shape::Ring(ring), tolerance);
                out.push((weight, map.carried(run, rim, ppu)));
            }
        }
        // Only as far along a line as the screen reaches.
        let screen = extent * plane.root() / 2.0;
        let far = if plane.0 < 0.0 && screen >= 0.99 {
            REACH
        } else {
            2.0 * plane.atn(extent / 2.0)
        };
        for k in 0..6 {
            let angle = f64::from(k) * PI / 6.0;
            let Some(mut line) = Line::new(plane, Vec2::ZERO, turned(angle), 1.0) else {
                continue;
            };
            (line.lo, line.hi) = (-far.min(plane.half_turn()), far.min(plane.half_turn()));
            let run = outline(plane, &Shape::Line(line), tolerance);
            out.push((1.0, map.carried(run, rim, ppu)));
        }
        out
    }

    /// Current value and label position of every measurement. Lengths are in the plane's own measure, which at
    /// `K = 0` is the world unit.
    pub(crate) fn kappa_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let (plane, positions, index) = self.kappa_parts();
        let at = |id: &ObjectId| positions.get(id).copied();
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let ring = ring_of(plane, &index, target, &positions);
            let region = match kind {
                Some(ObjectKind::Polygon { vertices }) => polygon(plane, &positions, vertices),
                _ => None,
            };
            let centre_of = |corners: &[Vec2]| {
                let sum = corners.iter().fold(Vec2::new(0.0, 0.0), |sum, c| sum + *c);
                sum * (1.0 / corners.len() as f64)
            };
            let mut dimension = None;
            let mut between = |a: Option<Vec2>, b: Option<Vec2>| match (a, b) {
                (Some(a), Some(b)) => {
                    dimension = kappa_dimension(plane, a, b, offset);
                    (Some(plane.distance(a, b)), plane.midpoint(a, b))
                }
                _ => (None, None),
            };
            let (value, anchor): (Option<f64>, Option<Vec2>) = match quantity {
                Quantity::Distance => between(at(&targets[0]), at(&targets[1])),
                Quantity::Length => match (kind, &ring) {
                    (Some(ObjectKind::Segment { start, end }), _)
                        if line_of(plane, &index, target, &positions).is_some() =>
                    {
                        between(at(start), at(end))
                    }
                    (_, Some(r)) => (
                        Some(TAU * plane.sn(r.radius)),
                        Some(r.point(plane, PI / 2.0)),
                    ),
                    _ => (None, None),
                },
                Quantity::Perimeter => match &region {
                    Some((corners, sides)) => (
                        Some(sides.iter().map(|s| s.span).sum()),
                        Some(centre_of(corners)),
                    ),
                    None => (None, None),
                },
                Quantity::Area => match (&region, &ring) {
                    (Some((corners, _)), _) => {
                        (Some(area(plane, corners)), Some(centre_of(corners)))
                    }
                    (_, Some(r)) => {
                        let h = plane.sn(r.radius / 2.0);
                        (Some(4.0 * PI * h * h), Some(r.center))
                    }
                    _ => (None, None),
                },
                Quantity::Radius => match &ring {
                    Some(r) => (
                        Some(r.radius),
                        plane.midpoint(r.center, r.point(plane, 0.0)),
                    ),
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
            let anchor = dimension.as_ref().map(|d: &Dimension| d.middle).or(anchor);
            out.push(Measurement {
                id: object.id,
                value: value.filter(|v| !v.is_nan()),
                anchor: anchor.unwrap_or(Vec2::ZERO),
                dimension,
            });
        }
        out
    }
}

/// The dimension line of the segment `ab`, standing `offset` world units off it towards the bottom of the
/// screen: everywhere the same distance away.
fn kappa_dimension(plane: Kappa, a: Vec2, b: Vec2, offset: f64) -> Option<Dimension> {
    let line = line_between(plane, a, b)?;
    let length = line.span;
    let middle = line.point(plane, length / 2.0);
    let side = (offset / plane.factor(middle)).min(MAX_OFFSET);
    let beside = |t: f64, side: f64| {
        let p = line.point(plane, t);
        let ahead = plane.to(p, line.point(plane, t + 1.0));
        let across = Vec2::new(-ahead.y, ahead.x) * (1.0 / ahead.length());
        plane.along(p, across, side)
    };
    let side = if lower_side(middle, beside(length / 2.0, side)) {
        side
    } else {
        -side
    };
    let run = adaptive_line(&|t| Some(beside(length * t, side)), 0.0, 1.0)?;
    let foot = |t: f64| -> Vec<Vec2> {
        (0..=4)
            .map(|i| beside(t, side * 1.15 * f64::from(i) / 4.0))
            .collect()
    };
    Some(Dimension {
        line: run,
        feet: [foot(0.0), foot(length)],
        middle: beside(length / 2.0, side),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Quantity::{Area, Distance, Length, Perimeter, Radius};

    const CURVATURES: [f64; 7] = [-1.0, -0.5, -0.01, 0.0, 0.01, 0.5, 1.0];
    const SPOTS: [(f64, f64); 5] = [
        (0.2, 0.3),
        (-0.9, 0.4),
        (1.1, -0.3),
        (-0.4, -1.0),
        (0.5, 0.9),
    ];

    fn at(p: (f64, f64)) -> Vec2 {
        Vec2::new(p.0, p.1)
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn value(c: &Construction, id: ObjectId) -> Option<f64> {
        let all = c.measurements(100.0);
        all.iter().find(|m| m.id == id).unwrap().value
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn at_the_three_named_curvatures_distances_are_the_known_ones() {
        let (p, q) = (at(SPOTS[0]), at(SPOTS[1]));
        assert!(close(Kappa(0.0).distance(p, q), p.distance(q)));
        // Doubled coordinates of the Poincaré disk and of the stereographic picture of the sphere.
        let (a, b) = (p * 0.5, q * 0.5);
        let d2 = inner(a - b, a - b);
        let hyperbolic = (1.0 + 2.0 * d2 / ((1.0 - inner(a, a)) * (1.0 - inner(b, b)))).acosh();
        assert!(close(Kappa(-1.0).distance(p, q), hyperbolic));
        let spherical = (1.0 - 2.0 * d2 / ((1.0 + inner(a, a)) * (1.0 + inner(b, b)))).acos();
        assert!(close(Kappa(1.0).distance(p, q), spherical));
    }

    #[test]
    fn distances_change_continuously_through_flatness() {
        for p in SPOTS {
            for q in SPOTS {
                let flat = Kappa(0.0).distance(at(p), at(q));
                for k in [-1e-9, 1e-9] {
                    assert!((Kappa(k).distance(at(p), at(q)) - flat).abs() < 1e-7);
                }
            }
        }
    }

    #[test]
    fn isometries_keep_every_distance() {
        for k in CURVATURES {
            let plane = Kappa(k);
            let (v, p, q) = (at(SPOTS[0]), at(SPOTS[1]), at(SPOTS[2]));
            let moved = |z| plane.to(v, z);
            assert!(close(
                plane.distance(moved(p), moved(q)),
                plane.distance(p, q)
            ));
            assert!(plane.from(v, moved(q)).distance(q) < 1e-9);
        }
    }

    #[test]
    fn a_line_holds_its_points_and_a_midpoint_and_a_circle_keep_their_distances() {
        for k in CURVATURES {
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, b] = [SPOTS[0], SPOTS[1]].map(|(x, y)| point(&mut c, x, y));
            let line = c.add_line(a, b).unwrap();
            let middle = c.add_midpoint(a, b).unwrap();
            let on = c.add_point_on(line, at(SPOTS[2])).unwrap();
            let circle = c.add_circle(a, b).unwrap();
            let third = point(&mut c, SPOTS[3].0, SPOTS[3].1);
            let plane = Kappa(k);
            let positions = c.positions();
            let form = line_between(plane, positions[&a], positions[&b])
                .unwrap()
                .form;
            for p in [a, b, middle, on] {
                assert!(form.value(positions[&p]).abs() < 1e-9, "K = {k}");
            }
            assert!(close(
                plane.distance(positions[&a], positions[&middle]),
                plane.distance(positions[&middle], positions[&b])
            ));
            // The perpendicular from a third point crosses squarely.
            let drop = c.add_perpendicular(third, line).unwrap();
            let foot = c.add_intersection(line, drop, 0).unwrap();
            let angle = c.add_angle(third, foot, a).unwrap();
            let sweep = c
                .kappa_angles()
                .into_iter()
                .find(|(id, ..)| *id == angle)
                .unwrap()
                .3;
            assert!(close(sweep.min(TAU - sweep), PI / 2.0), "K = {k}: {sweep}");
            // Every point of the circle is as far from its centre as `b` is.
            let run = &c
                .kappa_curves(100.0, 0.25)
                .into_iter()
                .find(|(id, _)| *id == circle)
                .unwrap()
                .1;
            let radius = plane.distance(positions[&a], positions[&b]);
            for p in run.chunks(2).filter(|p| p[0].is_finite()) {
                assert!(
                    (plane.distance(positions[&a], Vec2::new(p[0], p[1])) - radius).abs() < 1e-7,
                    "K = {k}"
                );
            }
        }
    }

    #[test]
    fn the_bisectors_are_where_they_should_be() {
        for k in CURVATURES {
            let plane = Kappa(k);
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, v, b] = [SPOTS[0], SPOTS[1], SPOTS[2]].map(|(x, y)| point(&mut c, x, y));
            let side = c.add_perpendicular_bisector(a, b).unwrap();
            let split = c.add_angle_bisector(a, v, b).unwrap();
            let on_side = c.add_point_on(side, at(SPOTS[3])).unwrap();
            let on_split = c.add_point_on(split, at(SPOTS[4])).unwrap();
            let positions = c.positions();
            assert!(close(
                plane.distance(positions[&on_side], positions[&a]),
                plane.distance(positions[&on_side], positions[&b])
            ));
            let angle = |p: ObjectId, q: ObjectId| {
                let (u, _) = plane.way(positions[&v], positions[&p]).unwrap();
                let (w, _) = plane.way(positions[&v], positions[&q]).unwrap();
                inner(u, w).clamp(-1.0, 1.0).acos()
            };
            let (first, second) = (angle(a, on_split), angle(b, on_split));
            assert!(
                (first - second).abs() < 1e-7 || (first - second).abs() > 3.0,
                "K = {k}: {first} {second}"
            );
        }
    }

    #[test]
    fn a_triangle_has_more_or_less_than_a_half_turn_by_its_curvature_times_its_area() {
        for k in CURVATURES {
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, b, d] = [(0.0, 0.0), (1.2, 0.0), (0.0, 0.9)].map(|(x, y)| point(&mut c, x, y));
            let triangle = c.add_polygon(&[a, b, d]).unwrap();
            let measured = c.add_measure(Area, vec![triangle]).unwrap();
            let around = c.add_measure(Perimeter, vec![triangle]).unwrap();
            for (p, v, q) in [(b, a, d), (d, b, a), (a, d, b)] {
                c.add_angle(p, v, q).unwrap();
            }
            let sum: f64 = c
                .kappa_angles()
                .iter()
                .map(|(.., sweep)| sweep.min(TAU - sweep))
                .sum();
            let surface = value(&c, measured).unwrap();
            assert!((sum - PI - k * surface).abs() < 1e-9, "K = {k}");
            if k == 0.0 {
                assert!(close(surface, 0.54));
                assert!(close(value(&c, around).unwrap(), 3.6));
            }
        }
    }

    #[test]
    fn circles_meet_lines_and_each_other_where_both_are() {
        for k in CURVATURES {
            let plane = Kappa(k);
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, b] = [(-0.4, 0.0), (0.5, 0.1)].map(|(x, y)| point(&mut c, x, y));
            let one = c.add_circle_radius(a, 0.8).unwrap();
            let two = c.add_circle_radius(b, 0.6).unwrap();
            let line = c.add_line(a, b).unwrap();
            for index in 0..2 {
                let x = c.add_intersection(one, two, index).unwrap();
                let y = c.add_intersection(line, one, index).unwrap();
                let positions = c.positions();
                assert!(close(plane.distance(positions[&a], positions[&x]), 0.8));
                assert!(close(plane.distance(positions[&b], positions[&x]), 0.6));
                assert!(close(plane.distance(positions[&a], positions[&y]), 0.8));
            }
        }
    }

    #[test]
    fn the_circle_through_three_points_of_a_circle_is_that_circle() {
        for k in CURVATURES {
            let plane = Kappa(k);
            let centre = Vec2::new(0.3, -0.2);
            let ring = Ring::new(plane, centre, 0.7).unwrap();
            let [a, b, c] = [0.2, 2.0, 4.5].map(|t| ring.point(plane, t));
            let found = Ring::through(plane, a, b, c).unwrap();
            assert!(found.center.distance(centre) < 1e-8, "K = {k}");
            assert!(close(found.radius, 0.7), "K = {k}");
        }
        // Three points in a row are on no circle of the flat plane.
        let row = [-0.5, 0.1, 0.4].map(|x| Vec2::new(x, 0.2));
        assert!(Ring::through(Kappa(0.0), row[0], row[1], row[2]).is_none());
        assert!(Ring::through(Kappa(1.0), row[0], row[1], row[2]).is_some());
    }

    #[test]
    fn reflections_rotations_and_translations_are_isometries() {
        for k in CURVATURES {
            let plane = Kappa(k);
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, b, m, n] = [SPOTS[0], SPOTS[1], SPOTS[2], SPOTS[3]]
                .map(|(x, y)| point(&mut c, x * 0.7, y * 0.7));
            let mirror = c.add_line(m, n).unwrap();
            let images = [
                [c.add_reflection(a, mirror), c.add_reflection(b, mirror)],
                [c.add_rotation(a, m, 75.0), c.add_rotation(b, m, 75.0)],
                [c.add_translation(a, m, n), c.add_translation(b, m, n)],
            ]
            .map(|pair| pair.map(Result::unwrap));
            let carried = c.add_translation(m, m, n).unwrap();
            let positions = c.positions();
            let apart = plane.distance(positions[&a], positions[&b]);
            for [x, y] in images {
                assert!(
                    close(plane.distance(positions[&x], positions[&y]), apart),
                    "K = {k}"
                );
            }
            assert!(positions[&carried].distance(positions[&n]) < 1e-9);
        }
    }

    #[test]
    fn a_point_outside_the_plane_is_undefined_until_the_curvature_lets_it_back() {
        let mut c = Construction::new_curvature(0.0).unwrap();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 2.5, 0.0));
        let segment = c.add_segment(a, b).unwrap();
        let length = c.add_measure(Length, vec![segment]).unwrap();
        assert!(close(value(&c, length).unwrap(), 2.5));
        c.set_curvature(-1.0).unwrap();
        assert!(!c.positions().contains_key(&b));
        assert!(value(&c, length).is_none());
        assert!(c.add_point(Vec2::new(3.0, 0.0)).is_err());
        c.set_curvature(-0.25).unwrap();
        assert!(c.positions().contains_key(&b));
        assert!(value(&c, length).unwrap() > 2.5);
        c.set_curvature(1.0).unwrap();
        assert!(value(&c, length).unwrap() < 2.5);
        assert!(c.set_curvature(1.5).is_err());
    }

    #[test]
    fn a_circle_radius_is_measured_in_the_planes_own_length() {
        for k in CURVATURES {
            let mut c = Construction::new_curvature(k).unwrap();
            let a = point(&mut c, 0.4, 0.1);
            let circle = c.add_circle_radius(a, 0.9).unwrap();
            let radius = c.add_measure(Radius, vec![circle]).unwrap();
            let round = c.add_measure(Length, vec![circle]).unwrap();
            assert!(close(value(&c, radius).unwrap(), 0.9));
            let expected = TAU * Kappa(k).sn(0.9);
            assert!(close(value(&c, round).unwrap(), expected), "K = {k}");
        }
    }

    #[test]
    fn an_outline_stays_in_reach_and_near_its_line() {
        for k in CURVATURES {
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, b] = [SPOTS[0], SPOTS[1]].map(|(x, y)| point(&mut c, x, y));
            let line = c.add_line(a, b).unwrap();
            let segment = c.add_segment(a, b).unwrap();
            let form = line_between(Kappa(k), at(SPOTS[0]), at(SPOTS[1]))
                .unwrap()
                .form;
            for (id, run) in c.kappa_curves(100.0, 0.25) {
                assert!(id == line || id == segment);
                assert!(run.len() < 8000, "K = {k}: {}", run.len());
                for p in run.chunks(2).filter(|p| p[0].is_finite()) {
                    let p = Vec2::new(p[0], p[1]);
                    assert!(p.length() <= REACH);
                    let size = (2.0 * form.a * p.length()).abs() + 1.0;
                    assert!(form.value(p).abs() < 1e-6 * size, "K = {k}: {p:?}");
                }
            }
            let measured = c.add_measure(Distance, vec![a, b]).unwrap();
            let found = c.measurements(100.0);
            let dimension = found[0].dimension.as_ref().unwrap();
            assert!(dimension.line.iter().all(|p| p.is_finite()));
            assert!(value(&c, measured).unwrap() > 0.0);
        }
    }

    #[test]
    fn a_nearly_flat_grid_stops_at_the_edge_of_the_screen() {
        // Close to K = 0 the lines used to run on for hundreds of screens, which made the bend into and out of
        // a flat plane stutter.
        for k in [-0.003, -0.01, 0.003, 0.01] {
            let c = Construction::new_curvature(k).unwrap();
            let lines = c.kappa_grid(c.view_map(), 8.0, 100.0);
            let points: usize = lines.iter().map(|(_, run)| run.len() / 2).sum();
            assert!(points < 6000, "K {k}: {points} points");
            // The line through the origin still crosses the whole screen.
            let reach = lines
                .iter()
                .flat_map(|(_, run)| run.chunks(2))
                .filter(|p| p[0].abs() < 1e-9)
                .map(|p| p[1].abs())
                .fold(0.0, f64::max);
            assert!(reach >= 8.0 - 1e-9, "K {k}: reach {reach}");
        }
    }

    #[test]
    fn the_polar_grid_is_circles_about_the_origin_and_lines_through_it() {
        for k in [0.2, 0.6, 1.0] {
            let c = Construction::new_curvature(k).unwrap();
            let plane = Kappa(k);
            let lines = c.kappa_polar_grid(c.view_map(), 6.0, 100.0);
            assert!(!lines.is_empty(), "K {k}");
            let (mut circles, mut rays) = (0, 0);
            for (strength, run) in &lines {
                assert!(*strength > 0.0 && *strength <= 1.0 && run.iter().all(|v| v.is_finite()));
                let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
                let first = plane.distance(Vec2::ZERO, points[0]);
                let same = points
                    .iter()
                    .all(|p| (plane.distance(Vec2::ZERO, *p) - first).abs() < 1e-6 * (1.0 + first));
                // A circle keeps its distance from the origin; a line through the origin keeps its direction.
                let straight = points.iter().all(|p| {
                    (p.x * points[points.len() / 2].y - p.y * points[points.len() / 2].x).abs()
                        < 1e-6
                });
                if same {
                    circles += 1;
                } else if straight {
                    rays += 1;
                } else {
                    panic!("K {k}: neither a circle about the origin nor a line through it");
                }
            }
            assert!(circles > 0, "K {k}");
            assert_eq!(rays, 6, "K {k}");
        }
    }

    #[test]
    fn the_grid_of_the_klein_disk_is_of_straight_lines_as_far_out_as_the_disk() {
        let mut c = crate::Construction::new().bent(-1.0, false).unwrap();
        c.set_model(crate::geometry::GeometryModel::KleinDisk)
            .unwrap();
        let lines = c.kappa_grid(c.view_map(), 3.0, 100.0);
        assert!(lines.len() > 6);
        for (_, run) in &lines {
            let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            let (first, last) = (points[0], *points.last().unwrap());
            for p in &points {
                let (a, b) = (last - first, *p - first);
                assert!((a.x * b.y - a.y * b.x).abs() < 1e-6 * a.length().max(1.0));
                assert!(p.length() < 2.0 + 1e-9);
            }
            assert!(first.length() > 1.99 && last.length() > 1.99);
        }
    }

    #[test]
    fn the_grid_turns_from_one_model_into_the_next() {
        use crate::geometry::GeometryModel::{
            EllipticDisk, Gnomonic, KleinDisk, PoincareDisk, Sphere, UpperHalfPlane,
        };
        type Grid = Vec<(f64, Vec<f64>)>;
        // How far the grid `to` has a point from the nearest line of `from`, in the middle of the picture.
        let apart = |from: &Grid, to: &Grid| {
            let points = |run: &[f64]| -> Vec<Vec2> {
                run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect()
            };
            let from: Vec<Vec<Vec2>> = from.iter().map(|(_, run)| points(run)).collect();
            to.iter()
                // A line may come in or go out on the way, faint as it is then.
                .filter(|(strength, _)| *strength > 0.1)
                .flat_map(|(_, run)| points(run))
                .filter(|p| p.length() < 1.9)
                .map(|p| {
                    from.iter()
                        .flat_map(|run| run.windows(2))
                        .map(|w| crate::view::off_chord(p, w[0], w[1]))
                        .fold(f64::MAX, f64::min)
                })
                .fold(0.0, f64::max)
        };
        for (k, elliptic, here, there) in [
            (-1.0, false, PoincareDisk, KleinDisk),
            (-1.0, false, PoincareDisk, UpperHalfPlane),
            (-1.0, false, UpperHalfPlane, KleinDisk),
            (1.0, false, Sphere, Gnomonic),
            (1.0, true, EllipticDisk, Gnomonic),
        ] {
            let c = crate::Construction::new().bent(k, elliptic).unwrap();
            let at = |t: f64| -> Grid {
                let map = c.view_between(here, there, t);
                if k > 0.0 {
                    c.kappa_polar_grid(map, 6.0, 400.0)
                } else {
                    c.kappa_grid(map, 6.0, 400.0)
                }
            };
            // It leaves the one model and comes to the other without a jump, and does move on the way.
            assert!(apart(&at(0.0), &at(1e-3)) < 0.01, "{here:?} {there:?}");
            assert!(
                apart(&at(1.0), &at(1.0 - 1e-3)) < 0.01,
                "{here:?} {there:?}"
            );
            assert!(apart(&at(1.0), &at(0.0)) > 0.1, "{here:?} {there:?}");
        }
    }

    #[test]
    fn the_flat_grid_is_square_and_bends_with_the_plane() {
        let c = Construction::new_curvature(0.0).unwrap();
        let lines = c.kappa_grid(c.view_map(), 3.0, 100.0);
        // At 100 px a unit every line is a full one.
        assert_eq!(lines.len(), 14);
        assert!(lines.iter().all(|(strength, _)| *strength == 1.0));
        for (_, run) in &lines[..7] {
            let x = run[0];
            assert!((x - x.round()).abs() < 1e-9);
            assert!(run.chunks(2).all(|p| (p[0] - x).abs() < 1e-9));
        }
        for k in [-1.0, 1.0] {
            let c = Construction::new_curvature(k).unwrap();
            let lines = c.kappa_grid(c.view_map(), 3.0, 100.0);
            assert!(!lines.is_empty() && lines.iter().all(|(_, run)| run.len() >= 4));
        }
        // Zoomed far out, lines are dropped rather than packed: the ones kept are a power of two apart, and
        // the ones between them come in gradually.
        let spaced = c.kappa_grid(c.view_map(), 40.0, 10.0);
        let near: Vec<(f64, f64)> = spaced
            .iter()
            .take_while(|(_, run)| (run[0] - run[2]).abs() < 1e-9)
            .map(|(strength, run)| (run[0], *strength))
            .collect();
        assert!(near
            .windows(2)
            .all(|w| (w[1].0 - w[0].0 - 4.0).abs() < 1e-9));
        assert!(near.iter().any(|(_, strength)| *strength < 1.0));
        assert!(near
            .iter()
            .all(|(x, strength)| (x / 8.0).fract() != 0.0 || *strength == 1.0));
    }

    #[test]
    fn a_picture_of_the_plane_can_be_exported_at_every_curvature() {
        use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
        for k in CURVATURES {
            let mut c = Construction::new_curvature(k).unwrap();
            let [a, b, d] = [SPOTS[0], SPOTS[1], SPOTS[2]].map(|(x, y)| point(&mut c, x, y));
            c.add_line(a, b).unwrap();
            c.add_circle(a, b).unwrap();
            c.add_polygon(&[a, b, d]).unwrap();
            c.add_angle(a, b, d).unwrap();
            c.add_measure(Distance, vec![a, d]).unwrap();
            let options = ExportOptions::default();
            let svg = to_svg(&c, &options).unwrap();
            assert!(!svg.contains("NaN") && !svg.contains("inf "), "K = {k}");
            assert!(!to_tikz(&c, &options).unwrap().contains("NaN"));
            assert!(to_pdf(&c, &options).unwrap().starts_with(b"%PDF"));
        }
    }

    #[test]
    fn a_project_keeps_its_curvature() {
        let mut c = Construction::new_curvature(-0.3).unwrap();
        let (a, b) = (point(&mut c, 0.1, 0.2), point(&mut c, 0.5, -0.3));
        c.add_line(a, b).unwrap();
        let json = c.to_json().unwrap();
        assert!(json.contains("curvature"));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        assert!(c.add_antipode(a).is_err());
        assert!(Construction::from_json(&json.replace("-0.3", "-3.0")).is_err());
    }
}
