#![allow(clippy::needless_range_loop)]
//! A small, deterministic geometric constraint solver.
//!
//! Constraints name points, which may be free or derived (a midpoint, an intersection, a point on a
//! curve...). Solving moves the **free points** they depend on (Levenberg–Marquardt with
//! central finite differences, fixed iteration limits, no randomness) to the nearest configuration
//! that satisfies every constraint, and then *explains* the outcome from the rank of the Jacobian:
//!
//! * `Inconsistent` – no configuration satisfies all constraints; nothing is moved.
//! * `OverConstrained` – consistent, but some constraints are redundant.
//! * `UnderConstrained` – consistent; the listed degrees of freedom remain.
//! * `FullyConstrained` – consistent and rigid (no freedom left).
//!
//! Degrees of freedom count every coordinate of the constrained points, including rigid motion
//! of the whole figure, so a single distance between two points reports 3 remaining.

use crate::geometry::GeometryFamily;
use crate::hyperbolic::DiskPoint;
use crate::quotient::Glue;
use crate::space::Vec3;
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

/// Most constraints in one document.
pub const MAX_CONSTRAINTS: usize = 2_000;
const MAX_ITERATIONS: usize = 200;
/// A constraint is satisfied when its residual is below this.
pub const SOLVE_TOLERANCE: f64 = 1e-7;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Constraint {
    /// Pins a point to coordinates.
    Fixed { point: ObjectId, x: f64, y: f64 },
    /// `a` and `b` have the same y.
    Horizontal { a: ObjectId, b: ObjectId },
    /// `a` and `b` have the same x.
    Vertical { a: ObjectId, b: ObjectId },
    /// The distance between `a` and `b` equals `value`.
    Distance {
        a: ObjectId,
        b: ObjectId,
        value: f64,
    },
    /// Segment `a`-`b` is parallel to segment `c`-`d`.
    Parallel {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
        d: ObjectId,
    },
    /// Segment `a`-`b` is perpendicular to segment `c`-`d`.
    Perpendicular {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
        d: ObjectId,
    },
    /// Segments `a`-`b` and `c`-`d` have equal length.
    EqualLength {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
        d: ObjectId,
    },
    /// `point` lies on the ellipse with foci `f1`, `f2` through `through`.
    OnEllipse {
        point: ObjectId,
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
    },
    /// `point` lies on the hyperbola with foci `f1`, `f2` through `through`.
    OnHyperbola {
        point: ObjectId,
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
    },
    /// `point` lies on the parabola with `focus` and the directrix through `a`, `b`.
    OnParabola {
        point: ObjectId,
        focus: ObjectId,
        a: ObjectId,
        b: ObjectId,
    },
    /// `point` lies on the conic through the five points `through`.
    OnConic5 {
        point: ObjectId,
        through: [ObjectId; 5],
    },
}

impl Constraint {
    pub fn points(&self) -> Vec<ObjectId> {
        match self {
            Self::Fixed { point, .. } => vec![*point],
            Self::Horizontal { a, b } | Self::Vertical { a, b } | Self::Distance { a, b, .. } => {
                vec![*a, *b]
            }
            Self::Parallel { a, b, c, d }
            | Self::Perpendicular { a, b, c, d }
            | Self::EqualLength { a, b, c, d } => {
                vec![*a, *b, *c, *d]
            }
            Self::OnEllipse {
                point,
                f1,
                f2,
                through,
            }
            | Self::OnHyperbola {
                point,
                f1,
                f2,
                through,
            } => vec![*point, *f1, *f2, *through],
            Self::OnParabola { point, focus, a, b } => vec![*point, *focus, *a, *b],
            Self::OnConic5 { point, through } => {
                let mut all = vec![*point];
                all.extend(through);
                all
            }
        }
    }

    /// Short human description, used in explanations.
    pub fn describe(&self) -> String {
        match self {
            Self::Fixed { point, x, y } => format!("P{point} fixed at ({x}, {y})"),
            Self::Horizontal { a, b } => format!("P{a}–P{b} horizontal"),
            Self::Vertical { a, b } => format!("P{a}–P{b} vertical"),
            Self::Distance { a, b, value } => format!("|P{a}P{b}| = {value}"),
            Self::Parallel { a, b, c, d } => format!("P{a}P{b} ∥ P{c}P{d}"),
            Self::Perpendicular { a, b, c, d } => format!("P{a}P{b} ⊥ P{c}P{d}"),
            Self::EqualLength { a, b, c, d } => format!("|P{a}P{b}| = |P{c}P{d}|"),
            Self::OnEllipse { point, f1, f2, .. } => {
                format!("P{point} on the ellipse with foci P{f1}, P{f2}")
            }
            Self::OnHyperbola { point, f1, f2, .. } => {
                format!("P{point} on the hyperbola with foci P{f1}, P{f2}")
            }
            Self::OnParabola { point, focus, .. } => {
                format!("P{point} on the parabola with focus P{focus}")
            }
            Self::OnConic5 { point, .. } => format!("P{point} on the five-point conic"),
        }
    }

    /// Whether the constraint means something in `family`. The hyperbolic plane has no horizontal or
    /// vertical direction, no single parallel and no Euclidean conic through five points, and neither has the
    /// sphere or the elliptic plane; the glued surfaces have no conics; the projective plane has no solver.
    pub(crate) fn applies_in(&self, family: GeometryFamily) -> bool {
        match family {
            GeometryFamily::Euclidean => true,
            GeometryFamily::Hyperbolic => !matches!(
                self,
                Self::Horizontal { .. }
                    | Self::Vertical { .. }
                    | Self::Parallel { .. }
                    | Self::OnConic5 { .. }
            ),
            GeometryFamily::Spherical | GeometryFamily::Elliptic => !matches!(
                self,
                Self::Horizontal { .. }
                    | Self::Vertical { .. }
                    | Self::Parallel { .. }
                    | Self::OnConic5 { .. }
            ),
            GeometryFamily::Projective
            | GeometryFamily::Curvature
            | GeometryFamily::Minkowski
            | GeometryFamily::CayleyKlein
            | GeometryFamily::Normed
            | GeometryFamily::Hilbert
            | GeometryFamily::Riemannian
            | GeometryFamily::Inversive => false,
            // Flat, and gluing keeps what is level and what is upright. They have no conics.
            GeometryFamily::Torus | GeometryFamily::Mobius | GeometryFamily::KleinBottle => {
                !matches!(
                    self,
                    Self::OnEllipse { .. }
                        | Self::OnHyperbola { .. }
                        | Self::OnParabola { .. }
                        | Self::OnConic5 { .. }
                )
            }
        }
    }

    pub fn validate(&self, construction: &Construction) -> Result<(), GeometryError> {
        if !self.applies_in(construction.geometry.family) {
            return Err(GeometryError::InvalidProject(format!(
                "this constraint does not apply in this geometry: {}",
                self.describe()
            )));
        }
        for id in self.points() {
            match construction.get(id).map(|o| &o.kind) {
                Some(kind) if kind.is_point() => {}
                Some(_) => return Err(GeometryError::ExpectedPoint(id)),
                None => return Err(GeometryError::UnknownObject(id)),
            }
        }
        let distinct = |ids: &[ObjectId]| {
            ids.iter().collect::<std::collections::BTreeSet<_>>().len() == ids.len()
        };
        let pts = self.points();
        let ok = match self {
            Self::Fixed { x, y, .. } => Vec2::new(*x, *y).is_valid(),
            Self::Distance { value, .. } => {
                value.is_finite() && *value > 0.0 && *value <= crate::MAX_ABS_COORDINATE
            }
            // Two segments may share an endpoint (a polygon corner), but each needs two different points.
            Self::Parallel { .. } | Self::Perpendicular { .. } | Self::EqualLength { .. } => {
                pts[0] != pts[1] && pts[2] != pts[3] && !(pts[0] == pts[2] && pts[1] == pts[3])
            }
            Self::OnParabola { .. } | Self::OnConic5 { .. } => distinct(&pts),
            Self::OnEllipse {
                f1,
                f2,
                through,
                point,
            } => {
                distinct(&[*point, *f1, *through]) && distinct(&[*point, *f2, *through]) && f1 != f2
            }
            Self::OnHyperbola {
                f1,
                f2,
                through,
                point,
            } => {
                distinct(&[*point, *f1, *through]) && distinct(&[*point, *f2, *through]) && f1 != f2
            }
            _ => distinct(&pts),
        };
        if ok {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "invalid constraint arguments".into(),
            ))
        }
    }

    /// The residuals in the Poincaré disk, with hyperbolic lengths, angles and loci. A position outside
    /// the disk is as wrong as can be, so the solver turns back from it.
    fn hyperbolic_residuals(&self, at: &dyn Fn(ObjectId) -> Vec2, out: &mut Vec<f64>) {
        if let Self::Fixed { .. } = self {
            self.residuals(at, out);
            return;
        }
        let points: Option<Vec<DiskPoint>> = self
            .points()
            .into_iter()
            .map(|id| DiskPoint::new(at(id)).ok())
            .collect();
        let Some(p) = points else {
            out.push(1e6);
            return;
        };
        let d = |i: usize, j: usize| p[i].distance(p[j]);
        let value = match self {
            Self::Distance { value, .. } => d(0, 1) - value,
            Self::EqualLength { .. } => d(0, 1) - d(2, 3),
            // Lines are perpendicular when the normals of their planes in the hyperboloid model are.
            Self::Perpendicular { .. } => {
                let (m, n) = (line_normal(p[0], p[1]), line_normal(p[2], p[3]));
                lorentz(m, n)
                    / (lorentz(m, m).abs() * lorentz(n, n).abs())
                        .sqrt()
                        .max(1e-12)
            }
            // The points are listed as point, focus, focus, through.
            Self::OnEllipse { .. } => d(0, 1) + d(0, 2) - d(3, 1) - d(3, 2),
            Self::OnHyperbola { .. } => (d(0, 1) - d(0, 2)).abs() - (d(3, 1) - d(3, 2)).abs(),
            // Point, focus and the two points of the directrix.
            Self::OnParabola { .. } => {
                let n = line_normal(p[2], p[3]);
                let to_line = (lorentz(hyperboloid(p[0]), n)
                    / lorentz(n, n).abs().sqrt().max(1e-12))
                .abs()
                .asinh();
                d(0, 1) - to_line
            }
            Self::Fixed { .. }
            | Self::Horizontal { .. }
            | Self::Vertical { .. }
            | Self::Parallel { .. }
            | Self::OnConic5 { .. } => 1e6,
        };
        out.push(value);
    }

    /// The residuals in a Cayley–Klein plane, which holds only the constraints a change of its signature asks
    /// for: a point held in place, and a distance as [`crate::ck::Signature::interval`] measures it (so minus
    /// for a space-like one). A point outside the absolute is as wrong as can be.
    fn ck_residuals(
        &self,
        plane: crate::ck::Signature,
        at: &dyn Fn(ObjectId) -> Vec2,
        out: &mut Vec<f64>,
    ) {
        match self {
            Self::Fixed { .. } => self.residuals(at, out),
            Self::Distance { a, b, value } => {
                out.push(plane.interval(at(*a), at(*b)).map_or(1e6, |d| d - value))
            }
            _ => out.push(1e6),
        }
    }

    /// The residuals in a normed plane or Hilbert geometry, which hold only what a change of its metric asks
    /// for: a point held in place, and a distance as the metric measures it.
    fn metric_residuals(
        &self,
        metric: &crate::nconstruct::Metric,
        at: &dyn Fn(ObjectId) -> Vec2,
        out: &mut Vec<f64>,
    ) {
        match self {
            Self::Fixed { .. } => self.residuals(at, out),
            Self::Distance { a, b, value } => {
                out.push(metric.distance(at(*a), at(*b)).map_or(1e6, |d| d - value))
            }
            _ => out.push(1e6),
        }
    }

    /// The residuals on the sphere, or in the elliptic plane where opposite points are one and no two are more
    /// than a right angle apart. Points are the unit vectors the stereographic positions stand for.
    fn spherical_residuals(
        &self,
        elliptic: bool,
        at: &dyn Fn(ObjectId) -> Vec2,
        out: &mut Vec<f64>,
    ) {
        if let Self::Fixed { .. } = self {
            self.residuals(at, out);
            return;
        }
        let points: Option<Vec<Vec3>> = self
            .points()
            .into_iter()
            .map(|id| crate::sconstruct::from_plane(at(id)).map(|p| p.vector()))
            .collect();
        let Some(p) = points else {
            out.push(1e6);
            return;
        };
        let angle = |a: Vec3, b: Vec3| a.cross(b).length().atan2(a.dot(b));
        let d = |i: usize, j: usize| {
            let far = angle(p[i], p[j]);
            if elliptic {
                far.min(PI - far)
            } else {
                far
            }
        };
        let value = match self {
            Self::Distance { value, .. } => d(0, 1) - value,
            Self::EqualLength { .. } => d(0, 1) - d(2, 3),
            // Great circles are perpendicular when the normals of their planes are.
            Self::Perpendicular { .. } => {
                let (m, n) = (p[0].cross(p[1]), p[2].cross(p[3]));
                m.dot(n) / (m.length() * n.length()).max(1e-12)
            }
            // The points are listed as point, focus, focus, through.
            Self::OnEllipse { .. } => d(0, 1) + d(0, 2) - d(3, 1) - d(3, 2),
            Self::OnHyperbola { .. } => (d(0, 1) - d(0, 2)).abs() - (d(3, 1) - d(3, 2)).abs(),
            // Point, focus and the two points of the directrix: as far from the focus as from the great circle.
            Self::OnParabola { .. } => {
                let n = p[2].cross(p[3]);
                let to_line = (p[0].dot(n) / n.length().max(1e-12)).abs().min(1.0).asin();
                d(0, 1) - to_line
            }
            Self::Fixed { .. }
            | Self::Horizontal { .. }
            | Self::Vertical { .. }
            | Self::Parallel { .. }
            | Self::OnConic5 { .. } => 1e6,
        };
        out.push(value);
    }

    /// The residuals on a glued surface: every step from one point to another takes the shortest way, and two directions
    /// are compared where the points they start from are nearest.
    fn glued_residuals(&self, glue: Glue, at: &dyn Fn(ObjectId) -> Vec2, out: &mut Vec<f64>) {
        let step = |p: ObjectId, q: ObjectId| glue.nearest(at(q), at(p)).0 - at(p);
        match self {
            Self::Fixed { point, x, y } => {
                let off = at(*point) - glue.nearest(Vec2::new(*x, *y), at(*point)).0;
                out.extend([off.x, off.y]);
            }
            Self::Horizontal { a, b } => out.push(step(*a, *b).y),
            Self::Vertical { a, b } => out.push(step(*a, *b).x),
            Self::Distance { a, b, value } => out.push(step(*a, *b).length() - value),
            Self::EqualLength { a, b, c, d } => {
                out.push(step(*a, *b).length() - step(*c, *d).length())
            }
            Self::Parallel { a, b, c, d } | Self::Perpendicular { a, b, c, d } => {
                let (_, deck) = glue.nearest(at(*c), at(*a));
                let (u, v) = (step(*a, *b), glue.turn(deck, step(*c, *d)));
                let size = (u.length() * v.length()).max(1e-12);
                out.push(if matches!(self, Self::Parallel { .. }) {
                    (u.x * v.y - u.y * v.x) / size
                } else {
                    (u.x * v.x + u.y * v.y) / size
                });
            }
            Self::OnEllipse { .. }
            | Self::OnHyperbola { .. }
            | Self::OnParabola { .. }
            | Self::OnConic5 { .. } => out.push(1e6),
        }
    }

    /// Residuals (all zero when satisfied) for the given point positions.
    fn residuals(&self, at: &dyn Fn(ObjectId) -> Vec2, out: &mut Vec<f64>) {
        let seg = |p: ObjectId, q: ObjectId| at(q) - at(p);
        let unit_cross =
            |u: Vec2, v: Vec2| (u.x * v.y - u.y * v.x) / (u.length() * v.length()).max(1e-12);
        let unit_dot =
            |u: Vec2, v: Vec2| (u.x * v.x + u.y * v.y) / (u.length() * v.length()).max(1e-12);
        match self {
            Self::Fixed { point, x, y } => {
                out.push(at(*point).x - x);
                out.push(at(*point).y - y);
            }
            Self::Horizontal { a, b } => out.push(at(*a).y - at(*b).y),
            Self::Vertical { a, b } => out.push(at(*a).x - at(*b).x),
            Self::Distance { a, b, value } => out.push(seg(*a, *b).length() - value),
            Self::Parallel { a, b, c, d } => out.push(unit_cross(seg(*a, *b), seg(*c, *d))),
            Self::Perpendicular { a, b, c, d } => out.push(unit_dot(seg(*a, *b), seg(*c, *d))),
            Self::EqualLength { a, b, c, d } => {
                out.push(seg(*a, *b).length() - seg(*c, *d).length())
            }
            // The focal sum (or difference) at the point equals the one at the defining point.
            Self::OnEllipse {
                point,
                f1,
                f2,
                through,
            } => out.push(
                (at(*point) - at(*f1)).length() + (at(*point) - at(*f2)).length()
                    - (at(*through) - at(*f1)).length()
                    - (at(*through) - at(*f2)).length(),
            ),
            Self::OnHyperbola {
                point,
                f1,
                f2,
                through,
            } => out.push(
                ((at(*point) - at(*f1)).length() - (at(*point) - at(*f2)).length()).abs()
                    - ((at(*through) - at(*f1)).length() - (at(*through) - at(*f2)).length()).abs(),
            ),
            // Distance to the focus equals distance to the directrix.
            Self::OnParabola { point, focus, a, b } => {
                let (p, d) = (at(*point), seg(*a, *b));
                let to_focus = (p - at(*focus)).length();
                let to_line =
                    ((p - at(*a)).x * d.y - (p - at(*a)).y * d.x).abs() / d.length().max(1e-12);
                out.push(to_focus - to_line);
            }
            Self::OnConic5 { point, through } => {
                let corners: Vec<Vec2> = through.iter().map(|id| at(*id)).collect();
                out.push(
                    crate::conic::Conic::through_points(&corners)
                        .map_or(1.0, |conic| conic.value(at(*point))),
                );
            }
        }
    }
}

/// The distance between two stored positions as the engine of `family` measures it (before the document's
/// unit): `None` where a position is not a point of the plane.
/// The distance from `a` to `b` in the engine of `construction`: [`engine_distance`], or in a Cayley–Klein
/// plane its signed interval (see [`Constraint::ck_residuals`]).
pub(crate) fn plane_distance(construction: &Construction, a: Vec2, b: Vec2) -> Option<f64> {
    match construction.signature() {
        Some(plane) if construction.is_ck() => plane.interval(a, b),
        _ if construction.is_metric_plane() => construction.metric()?.distance(a, b),
        _ if construction.is_riemannian() => construction.riemann_distance(a, b),
        _ => engine_distance(construction.geometry.family, a, b),
    }
}

pub(crate) fn engine_distance(family: GeometryFamily, a: Vec2, b: Vec2) -> Option<f64> {
    match family {
        GeometryFamily::Hyperbolic => {
            Some(DiskPoint::new(a).ok()?.distance(DiskPoint::new(b).ok()?))
        }
        GeometryFamily::Spherical | GeometryFamily::Elliptic => {
            let (a, b) = (
                crate::sconstruct::from_plane(a)?.vector(),
                crate::sconstruct::from_plane(b)?.vector(),
            );
            let far = a.cross(b).length().atan2(a.dot(b));
            Some(if family == GeometryFamily::Elliptic {
                far.min(PI - far)
            } else {
                far
            })
        }
        _ => Some(Glue::of(family).map_or(a.distance(b), |g| g.distance(a, b))),
    }
}

/// A disk point on the hyperboloid `t² − x² − y² = 1`.
fn hyperboloid(p: DiskPoint) -> [f64; 3] {
    let u = p.position();
    let square = u.x * u.x + u.y * u.y;
    let gap = 1.0 - square;
    [2.0 * u.x / gap, 2.0 * u.y / gap, (1.0 + square) / gap]
}

fn lorentz(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] - a[2] * b[2]
}

/// The normal of the plane through the origin that cuts the line `ab` out of the hyperboloid.
fn line_normal(a: DiskPoint, b: DiskPoint) -> [f64; 3] {
    let (a, b) = (hyperboloid(a), hyperboloid(b));
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        -(a[0] * b[1] - a[1] * b[0]),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SolveStatus {
    FullyConstrained,
    UnderConstrained,
    OverConstrained,
    Inconsistent,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SolveReport {
    pub status: SolveStatus,
    /// Coordinates of the constrained points that can still change (rigid motion included).
    pub degrees_of_freedom: usize,
    /// Constraint equations that follow from the others.
    pub redundant: usize,
    pub iterations: usize,
    /// Largest remaining residual.
    pub residual: f64,
    /// Constraints (indices) that could not be satisfied, for `Inconsistent`.
    pub failing: Vec<usize>,
    /// One plain-language sentence for the UI.
    pub message: String,
    /// Points whose position changed: id, new position.
    #[serde(skip)]
    pub moved: Vec<(ObjectId, Vec2)>,
}

/// The unknowns and the residuals of a list of constraints on a construction.
struct Setup {
    /// The points the constraints name.
    named: Vec<ObjectId>,
    /// The free points the named points depend on: the unknowns, two coordinates each.
    ids: Vec<ObjectId>,
    start: Vec<Vec2>,
    index: BTreeMap<ObjectId, usize>,
    /// A copy to move the unknowns in when some named point is derived from them.
    work: RefCell<Option<Construction>>,
    constraints: Vec<Constraint>,
    family: GeometryFamily,
    /// The plane of a Cayley–Klein document.
    signature: Option<crate::ck::Signature>,
    /// The metric of a normed plane or Hilbert geometry.
    metric: Option<crate::nconstruct::Metric>,
}

impl Setup {
    /// `None` when there is nothing to solve.
    fn new(construction: &Construction, constraints: Vec<Constraint>) -> Option<Self> {
        let mut named: Vec<ObjectId> = constraints.iter().flat_map(Constraint::points).collect();
        named.sort();
        named.dedup();
        if constraints.is_empty() || named.is_empty() {
            return None;
        }
        let mut free: BTreeSet<ObjectId> = BTreeSet::new();
        let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
        let mut stack = named.clone();
        let mut derived = false;
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            match construction.get(id).map(|o| &o.kind) {
                Some(ObjectKind::Point { .. }) => {
                    free.insert(id);
                }
                Some(kind) => {
                    derived = true;
                    stack.extend(kind.dependencies());
                }
                None => {}
            }
        }
        let ids: Vec<ObjectId> = free.into_iter().collect();
        let start: Vec<Vec2> = ids
            .iter()
            .map(|id| match construction.get(*id).map(|o| &o.kind) {
                Some(ObjectKind::Point { position }) => *position,
                _ => Vec2::ZERO,
            })
            .collect();
        let index = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        Some(Self {
            named,
            ids,
            start,
            index,
            work: RefCell::new(derived.then(|| construction.clone())),
            constraints,
            family: construction.geometry.family,
            signature: construction.signature(),
            metric: construction.metric(),
        })
    }

    /// Where the `i`-th free point is for the given unknowns: on the strip no farther out than its edge.
    fn place(&self, x: &[f64], i: usize) -> Vec2 {
        let p = Vec2::new(x[2 * i], x[2 * i + 1]);
        match Glue::of(self.family).filter(|g| g.strip) {
            Some(g) => Vec2::new(p.x, p.y.clamp(-g.height / 2.0, g.height / 2.0)),
            None => p,
        }
    }

    /// Where every named point lies for the given unknowns.
    fn lookup(&self, x: &[f64]) -> BTreeMap<ObjectId, Vec2> {
        let mut out = BTreeMap::new();
        let mut guard = self.work.borrow_mut();
        let derived_positions = guard.as_mut().map(|w| {
            for (id, i) in &self.index {
                let _ = w.move_point(*id, self.place(x, *i));
            }
            w.positions()
        });
        for id in &self.named {
            let position = match (self.index.get(id), &derived_positions) {
                (Some(i), _) => self.place(x, *i),
                (None, Some(map)) => map.get(id).copied().unwrap_or(Vec2::ZERO),
                (None, None) => Vec2::ZERO,
            };
            out.insert(*id, position);
        }
        out
    }

    fn residuals(
        &self,
        constraint: &Constraint,
        at: &dyn Fn(ObjectId) -> Vec2,
        out: &mut Vec<f64>,
    ) {
        match self.family {
            GeometryFamily::Hyperbolic => constraint.hyperbolic_residuals(at, out),
            GeometryFamily::Spherical => constraint.spherical_residuals(false, at, out),
            GeometryFamily::Elliptic => constraint.spherical_residuals(true, at, out),
            GeometryFamily::CayleyKlein => match self.signature {
                Some(plane) => constraint.ck_residuals(plane, at, out),
                None => out.push(1e6),
            },
            GeometryFamily::Normed | GeometryFamily::Hilbert => match &self.metric {
                Some(metric) => constraint.metric_residuals(metric, at, out),
                None => out.push(1e6),
            },
            family => match Glue::of(family) {
                Some(glue) => constraint.glued_residuals(glue, at, out),
                None => constraint.residuals(at, out),
            },
        }
    }

    fn evaluate(&self, x: &[f64]) -> Vec<f64> {
        let map = self.lookup(x);
        let at = |id: ObjectId| map[&id];
        let mut out = Vec::new();
        for constraint in &self.constraints {
            self.residuals(constraint, &at, &mut out);
        }
        out
    }

    fn jacobian(&self, x: &[f64]) -> Vec<Vec<f64>> {
        let n = self.ids.len() * 2;
        let m = self.evaluate(x).len();
        let mut j = vec![vec![0.0; n]; m];
        let mut probe = x.to_vec();
        for col in 0..n {
            let h = 1e-6 * (1.0 + x[col].abs());
            probe[col] = x[col] + h;
            let plus = self.evaluate(&probe);
            probe[col] = x[col] - h;
            let minus = self.evaluate(&probe);
            probe[col] = x[col];
            for row in 0..m {
                j[row][col] = (plus[row] - minus[row]) / (2.0 * h);
            }
        }
        j
    }
}

/// Which of `constraints`, taken in order, are not implied by the ones before them at the points' positions
/// now: each is `true` when its equations add something (to first order). Lets a caller pick the constraints
/// that can all hold without trying them one at a time.
pub(crate) fn independent(construction: &Construction, constraints: &[Constraint]) -> Vec<bool> {
    let Some(setup) = Setup::new(construction, constraints.to_vec()) else {
        return vec![false; constraints.len()];
    };
    let x: Vec<f64> = setup.start.iter().flat_map(|p| [p.x, p.y]).collect();
    let rows = setup.jacobian(&x);
    let at = {
        let map = setup.lookup(&x);
        move |id: ObjectId| map[&id]
    };
    let mut basis: Vec<Vec<f64>> = Vec::new();
    let mut row = 0;
    let mut out = Vec::new();
    for constraint in constraints {
        let mut count = Vec::new();
        setup.residuals(constraint, &at, &mut count);
        let mut adds = false;
        for r in &rows[row..row + count.len()] {
            let mut v = r.clone();
            let norm = v.iter().map(|a| a * a).sum::<f64>().sqrt();
            if norm <= 1e-12 {
                continue;
            }
            v.iter_mut().for_each(|a| *a /= norm);
            for b in &basis {
                let dot: f64 = v.iter().zip(b).map(|(a, b)| a * b).sum();
                v.iter_mut().zip(b).for_each(|(a, b)| *a -= dot * b);
            }
            let rest = v.iter().map(|a| a * a).sum::<f64>().sqrt();
            if rest > 1e-6 {
                v.iter_mut().for_each(|a| *a /= rest);
                basis.push(v);
                adds = true;
            }
        }
        row += count.len();
        out.push(adds);
    }
    out
}

/// The largest residual of `constraints` at the points' positions now.
pub(crate) fn largest_residual(construction: &Construction, constraints: &[Constraint]) -> f64 {
    let Some(setup) = Setup::new(construction, constraints.to_vec()) else {
        return 0.0;
    };
    let x: Vec<f64> = setup.start.iter().flat_map(|p| [p.x, p.y]).collect();
    setup
        .evaluate(&x)
        .iter()
        .fold(0.0f64, |a, v| a.max(v.abs()))
}

/// Solves the construction's constraints and moves points accordingly. The construction is left
/// untouched when the system is inconsistent.
pub fn solve(construction: &mut Construction) -> SolveReport {
    solve_within(construction, MAX_ITERATIONS)
}

/// [`solve`] with at most `turns` iterations: for asking quickly whether a system holds from where the points are.
pub(crate) fn solve_within(construction: &mut Construction, turns: usize) -> SolveReport {
    let Some(setup) = Setup::new(construction, construction.constraints.clone()) else {
        return SolveReport {
            status: SolveStatus::UnderConstrained,
            degrees_of_freedom: 0,
            redundant: 0,
            iterations: 0,
            residual: 0.0,
            failing: Vec::new(),
            message: "No constraints yet.".into(),
            moved: Vec::new(),
        };
    };
    let (ids, start, constraints) = (&setup.ids, &setup.start, &setup.constraints);
    let lookup = |x: &[f64]| setup.lookup(x);
    let residuals = |constraint: &Constraint, at: &dyn Fn(ObjectId) -> Vec2, out: &mut Vec<f64>| {
        setup.residuals(constraint, at, out)
    };
    let n = ids.len() * 2;
    let evaluate = |x: &[f64]| setup.evaluate(x);
    let jacobian = |x: &[f64]| setup.jacobian(x);

    let mut x: Vec<f64> = start.iter().flat_map(|p| [p.x, p.y]).collect();
    let norm = |r: &[f64]| r.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    let mut r = evaluate(&x);
    let mut lambda = 1e-3;
    let mut iterations = 0;
    while iterations < turns && norm(&r) > 1e-12 {
        iterations += 1;
        let j = jacobian(&x);
        // Normal equations (JᵀJ + λI) δ = −Jᵀ r.
        let mut a = vec![vec![0.0; n]; n];
        let mut b = vec![0.0; n];
        for (row, residual) in j.iter().zip(&r) {
            for p in 0..n {
                b[p] -= row[p] * residual;
                for q in 0..n {
                    a[p][q] += row[p] * row[q];
                }
            }
        }
        let mut improved = false;
        for _ in 0..12 {
            let mut damped = a.clone();
            for (p, row) in damped.iter_mut().enumerate() {
                row[p] += lambda;
            }
            let Some(delta) = solve_linear(damped, b.clone()) else {
                lambda *= 10.0;
                continue;
            };
            let candidate: Vec<f64> = x.iter().zip(&delta).map(|(v, d)| v + d).collect();
            let next = evaluate(&candidate);
            if next.iter().map(|v| v * v).sum::<f64>() < r.iter().map(|v| v * v).sum::<f64>() {
                x = candidate;
                r = next;
                lambda = (lambda * 0.3).max(1e-12);
                improved = true;
                break;
            }
            lambda *= 10.0;
        }
        if !improved {
            break;
        }
    }

    let residual = norm(&r);
    let failing: Vec<usize> = if residual > SOLVE_TOLERANCE {
        let mut row = 0;
        let mut bad = Vec::new();
        for (i, constraint) in constraints.iter().enumerate() {
            let mut local = Vec::new();
            let map = lookup(&x);
            let at = |id: ObjectId| map[&id];
            residuals(constraint, &at, &mut local);
            if local.iter().any(|v| v.abs() > SOLVE_TOLERANCE) {
                bad.push(i);
            }
            row += local.len();
        }
        debug_assert_eq!(row, r.len());
        bad
    } else {
        Vec::new()
    };

    if residual > SOLVE_TOLERANCE {
        let list: Vec<String> = failing
            .iter()
            .take(4)
            .map(|i| constraints[*i].describe())
            .collect();
        return SolveReport {
            status: SolveStatus::Inconsistent,
            degrees_of_freedom: 0,
            redundant: 0,
            iterations,
            residual,
            message: format!(
                "These constraints cannot all hold: {}. Nothing was moved.",
                list.join("; ")
            ),
            failing,
            moved: Vec::new(),
        };
    }

    let rank = matrix_rank(jacobian(&x));
    let rows = r.len();
    let (dof, redundant) = (n - rank.min(n), rows - rank.min(rows));
    let mut moved = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let position = setup.place(&x, i);
        if position != start[i] && position.is_valid() {
            moved.push((*id, position));
        }
    }
    for (id, position) in &moved {
        let _ = construction.move_point(*id, *position);
    }
    let (status, message) = if redundant > 0 {
        (
            SolveStatus::OverConstrained,
            format!("Over-constrained: {redundant} constraint equation{} redundant (they follow from the others).", if redundant == 1 { " is" } else { "s are" }),
        )
    } else if dof > 0 {
        (
            SolveStatus::UnderConstrained,
            format!("Under-constrained: {dof} degree{} of freedom remain{} (including moving or turning the whole figure).", if dof == 1 { "" } else { "s" }, if dof == 1 { "s" } else { "" }),
        )
    } else {
        (
            SolveStatus::FullyConstrained,
            "Fully constrained.".to_string(),
        )
    };
    SolveReport {
        status,
        degrees_of_freedom: dof,
        redundant,
        iterations,
        residual,
        failing,
        message,
        moved,
    }
}

/// Gaussian elimination with partial pivoting; `None` for a singular system.
fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&p, &q| a[p][col].abs().total_cmp(&a[q][col].abs()))?;
        if a[pivot][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            for k in col..n {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let tail: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - tail) / a[row][row];
        if !x[row].is_finite() {
            return None;
        }
    }
    Some(x)
}

/// Numerical rank by elimination with full pivoting and a relative tolerance.
fn matrix_rank(mut m: Vec<Vec<f64>>) -> usize {
    let rows = m.len();
    let cols = m.first().map_or(0, Vec::len);
    let scale = m
        .iter()
        .flatten()
        .fold(0.0f64, |a, v| a.max(v.abs()))
        .max(1e-12);
    let tolerance = 1e-6 * scale;
    let mut rank = 0;
    for _ in 0..rows.min(cols) {
        let mut best = (0.0, rank, rank);
        for r in rank..rows {
            for c in rank..cols {
                if m[r][c].abs() > best.0 {
                    best = (m[r][c].abs(), r, c);
                }
            }
        }
        if best.0 <= tolerance {
            break;
        }
        m.swap(rank, best.1);
        for row in m.iter_mut() {
            row.swap(rank, best.2);
        }
        for r in rank + 1..rows {
            let factor = m[r][rank] / m[rank][rank];
            for c in rank..cols {
                m[r][c] -= factor * m[rank][c];
            }
        }
        rank += 1;
    }
    rank
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square_setup() -> (Construction, [ObjectId; 4]) {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.2, 0.4)).unwrap();
        let d = c.add_point(Vec2::new(3.0, 2.9)).unwrap();
        let e = c.add_point(Vec2::new(-0.3, 3.1)).unwrap();
        (c, [a, b, d, e])
    }

    #[test]
    fn a_rectangle_of_constraints_is_solved_and_explained() {
        let (mut c, [a, b, d, e]) = square_setup();
        c.add_constraint(Constraint::Fixed {
            point: a,
            x: 0.0,
            y: 0.0,
        })
        .unwrap();
        c.add_constraint(Constraint::Horizontal { a, b }).unwrap();
        c.add_constraint(Constraint::Vertical { a: b, b: d })
            .unwrap();
        c.add_constraint(Constraint::Horizontal { a: e, b: d })
            .unwrap();
        c.add_constraint(Constraint::Vertical { a, b: e }).unwrap();
        let report = c.solve_constraints();
        assert_eq!(report.status, SolveStatus::UnderConstrained, "{report:?}");
        // Width and height are still free: two degrees of freedom.
        assert_eq!(report.degrees_of_freedom, 2);
        let (pb, pd, pe) = (
            c.point_position(b).unwrap(),
            c.point_position(d).unwrap(),
            c.point_position(e).unwrap(),
        );
        assert!(
            pb.y.abs() < 1e-9
                && (pd.x - pb.x).abs() < 1e-9
                && (pe.y - pd.y).abs() < 1e-9
                && pe.x.abs() < 1e-9
        );
        // Fixing both sizes makes it rigid.
        c.add_constraint(Constraint::Distance { a, b, value: 4.0 })
            .unwrap();
        let report = c
            .add_constraint(Constraint::Distance {
                a,
                b: e,
                value: 3.0,
            })
            .unwrap();
        assert_eq!(report.status, SolveStatus::FullyConstrained, "{report:?}");
        assert!(
            (c.point_position(d).unwrap().x - 4.0).abs() < 1e-6
                && (c.point_position(d).unwrap().y - 3.0).abs() < 1e-6
        );
    }

    #[test]
    fn redundant_constraints_are_reported_as_over_constrained() {
        let (mut c, [a, b, d, e]) = square_setup();
        c.add_constraint(Constraint::Horizontal { a, b }).unwrap();
        c.add_constraint(Constraint::Horizontal { a: e, b: d })
            .unwrap();
        c.add_constraint(Constraint::Parallel { a, b, c: e, d })
            .unwrap(); // follows from the two above
        let report = c.solve_constraints();
        assert_eq!(report.status, SolveStatus::OverConstrained, "{report:?}");
        assert_eq!(report.redundant, 1);
    }

    #[test]
    fn contradictory_constraints_are_rejected_and_nothing_moves() {
        let (mut c, [a, b, ..]) = square_setup();
        c.add_constraint(Constraint::Distance { a, b, value: 2.0 })
            .unwrap();
        let before = c.clone();
        let report = c
            .add_constraint(Constraint::Distance { a, b, value: 5.0 })
            .unwrap();
        assert_eq!(report.status, SolveStatus::Inconsistent);
        assert_eq!(report.failing.len(), 2);
        assert_eq!(
            c, before,
            "a rejected constraint must leave the document unchanged"
        );
    }

    #[test]
    fn solving_is_deterministic() {
        let run = || {
            let (mut c, [a, b, d, _]) = square_setup();
            c.add_constraint(Constraint::Distance { a, b, value: 4.0 })
                .unwrap();
            c.add_constraint(Constraint::Perpendicular { a, b, c: b, d })
                .unwrap();
            c.add_constraint(Constraint::EqualLength { a, b, c: b, d })
                .unwrap();
            c.positions()
                .into_iter()
                .collect::<BTreeMap<_, _>>()
                .values()
                .map(|p| (p.x.to_bits(), p.y.to_bits()))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn constraints_only_accept_points() {
        let (mut c, [a, b, ..]) = square_setup();
        let line = c.add_line(a, b).unwrap();
        assert_eq!(
            c.add_constraint(Constraint::Horizontal { a, b: line })
                .unwrap_err(),
            GeometryError::ExpectedPoint(line)
        );
        assert!(c
            .add_constraint(Constraint::Distance { a, b, value: -1.0 })
            .is_err());
    }

    #[test]
    fn deleting_a_point_removes_its_constraints_and_documents_round_trip() {
        let (mut c, [a, b, d, _]) = square_setup();
        c.add_constraint(Constraint::Horizontal { a, b }).unwrap();
        c.add_constraint(Constraint::Vertical { a: b, b: d })
            .unwrap();
        let decoded = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(c, decoded);
        c.remove_object(d).unwrap();
        assert_eq!(c.constraints.len(), 1);
    }

    #[test]
    fn constraints_reach_derived_points_and_five_point_conics() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let m = c.add_midpoint(a, b).unwrap();
        let t = c.add_point(Vec2::new(2.0, 3.0)).unwrap();
        // The midpoint is pinned: the free points it depends on must move to keep it there.
        c.add_constraint(Constraint::Fixed {
            point: m,
            x: 1.0,
            y: 1.0,
        })
        .unwrap();
        let mid = c.point_position(m).unwrap();
        assert!(
            (mid.x - 1.0).abs() < 1e-6 && (mid.y - 1.0).abs() < 1e-6,
            "{mid:?}"
        );
        // Five points on the unit circle; a free point is pulled onto that conic.
        let ring: Vec<ObjectId> = [0.0f64, 1.2, 2.5, 3.9, 5.1]
            .iter()
            .map(|angle| {
                c.add_point(Vec2::new(angle.cos() * 5.0, angle.sin() * 5.0))
                    .unwrap()
            })
            .collect();
        let p = c.add_point(Vec2::new(7.0, 1.0)).unwrap();
        c.add_constraint(Constraint::OnConic5 {
            point: p,
            through: [ring[0], ring[1], ring[2], ring[3], ring[4]],
        })
        .unwrap();
        let q = c.point_position(p).unwrap();
        // The ring points move too, so test against the conic they define now.
        let corners: Vec<Vec2> = ring
            .iter()
            .map(|id| c.point_position(*id).unwrap())
            .collect();
        let conic = crate::conic::Conic::through_points(&corners).unwrap();
        assert!(conic.value(q).abs() < 1e-6, "{q:?}");
        assert!(c.point_position(t).is_some());
    }

    #[test]
    fn points_can_be_forced_onto_conics() {
        let mut c = Construction::new();
        let f1 = c.add_point(Vec2::new(-3.0, 0.0)).unwrap();
        let f2 = c.add_point(Vec2::new(3.0, 0.0)).unwrap();
        let t = c.add_point(Vec2::new(0.0, 4.0)).unwrap();
        let p = c.add_point(Vec2::new(4.0, 2.0)).unwrap();
        c.add_constraint(Constraint::OnEllipse {
            point: p,
            f1,
            f2,
            through: t,
        })
        .unwrap();
        let q = c.point_position(p).unwrap();
        let (g1, g2, gt) = (
            c.point_position(f1).unwrap(),
            c.point_position(f2).unwrap(),
            c.point_position(t).unwrap(),
        );
        let sum = q.distance(g1) + q.distance(g2);
        assert!(
            (sum - (gt.distance(g1) + gt.distance(g2))).abs() < 1e-6,
            "{sum}"
        );
        let focus = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let a = c.add_point(Vec2::new(-2.0, -1.0)).unwrap();
        let b = c.add_point(Vec2::new(2.0, -1.0)).unwrap();
        let r = c.add_point(Vec2::new(3.0, 5.0)).unwrap();
        c.add_constraint(Constraint::OnParabola {
            point: r,
            focus,
            a,
            b,
        })
        .unwrap();
        let w = c.point_position(r).unwrap();
        let (gf, ga, gb) = (
            c.point_position(focus).unwrap(),
            c.point_position(a).unwrap(),
            c.point_position(b).unwrap(),
        );
        let d = gb - ga;
        let to_line = ((w - ga).x * d.y - (w - ga).y * d.x).abs() / d.length();
        assert!((w.distance(gf) - to_line).abs() < 1e-6);
        assert!(c
            .add_constraint(Constraint::OnEllipse {
                point: f1,
                f1,
                f2,
                through: t
            })
            .is_err());
    }

    #[test]
    fn hyperbolic_constraints_use_hyperbolic_lengths_and_angles() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.05)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        let d = c.add_point(Vec2::new(0.2, 0.45)).unwrap();
        for constraint in [
            Constraint::Fixed {
                point: a,
                x: 0.1,
                y: 0.05,
            },
            Constraint::Distance { a, b, value: 1.2 },
            Constraint::EqualLength { a, b, c: a, d },
            Constraint::Perpendicular { a, b, c: a, d },
        ] {
            let report = c.add_constraint(constraint).unwrap();
            assert_ne!(report.status, SolveStatus::Inconsistent, "{report:?}");
        }
        let at = |c: &Construction, id| DiskPoint::new(c.positions()[&id]).unwrap();
        let (pa, pb, pd) = (at(&c, a), at(&c, b), at(&c, d));
        assert!((pa.distance(pb) - 1.2).abs() < 1e-6);
        assert!((pa.distance(pd) - 1.2).abs() < 1e-6);
        assert!((pa.angle(pb, pd).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(c.add_constraint(Constraint::Horizontal { a, b }).is_err());
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.constraints.len(), 4);
    }

    #[test]
    fn sphere_and_elliptic_constraints_use_their_own_lengths_and_angles() {
        for elliptic in [false, true] {
            let mut c = if elliptic {
                Construction::new_elliptic()
            } else {
                Construction::new_spherical()
            };
            let a = c.add_point(Vec2::new(0.1, 0.05)).unwrap();
            let b = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
            let d = c.add_point(Vec2::new(0.2, 0.45)).unwrap();
            for constraint in [
                Constraint::Fixed {
                    point: a,
                    x: 0.1,
                    y: 0.05,
                },
                Constraint::Distance { a, b, value: 0.9 },
                Constraint::EqualLength { a, b, c: a, d },
                Constraint::Perpendicular { a, b, c: a, d },
            ] {
                let report = c.add_constraint(constraint).unwrap();
                assert_ne!(report.status, SolveStatus::Inconsistent, "{report:?}");
            }
            let at = |id| {
                crate::sconstruct::from_plane(c.positions()[&id])
                    .unwrap()
                    .vector()
            };
            let angle = |p: Vec3, q: Vec3| p.cross(q).length().atan2(p.dot(q));
            let (pa, pb, pd) = (at(a), at(b), at(d));
            assert!((angle(pa, pb) - 0.9).abs() < 1e-6);
            assert!((angle(pa, pd) - 0.9).abs() < 1e-6);
            assert!(pa.cross(pb).dot(pa.cross(pd)).abs() < 1e-6);
            // No direction in the plane, no single parallel.
            assert!(c.add_constraint(Constraint::Horizontal { a, b }).is_err());
            let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(back.constraints.len(), 4);
        }
    }

    #[test]
    fn sphere_points_can_be_forced_onto_loci() {
        let mut c = Construction::new_spherical();
        let f1 = c.add_point(Vec2::new(-0.3, 0.0)).unwrap();
        let f2 = c.add_point(Vec2::new(0.3, 0.0)).unwrap();
        let through = c.add_point(Vec2::new(0.0, 0.4)).unwrap();
        let p = c.add_point(Vec2::new(0.5, 0.35)).unwrap();
        let report = c
            .add_constraint(Constraint::OnEllipse {
                point: p,
                f1,
                f2,
                through,
            })
            .unwrap();
        assert_ne!(report.status, SolveStatus::Inconsistent, "{report:?}");
        let at = |id| {
            crate::sconstruct::from_plane(c.positions()[&id])
                .unwrap()
                .vector()
        };
        let angle = |a: Vec3, b: Vec3| a.cross(b).length().atan2(a.dot(b));
        let sum = |q: Vec3| angle(q, at(f1)) + angle(q, at(f2));
        assert!((sum(at(p)) - sum(at(through))).abs() < 1e-6);
    }

    #[test]
    fn hyperbolic_points_can_be_forced_onto_loci() {
        let mut c = Construction::new_hyperbolic();
        let ids: Vec<ObjectId> = [(-0.4, 0.0), (0.4, 0.0), (0.0, 0.5), (0.3, -0.2)]
            .iter()
            .map(|(x, y)| c.add_point(Vec2::new(*x, *y)).unwrap())
            .collect();
        let (f1, f2, through, point) = (ids[0], ids[1], ids[2], ids[3]);
        for (id, p) in [(f1, (-0.4, 0.0)), (f2, (0.4, 0.0)), (through, (0.0, 0.5))] {
            c.add_constraint(Constraint::Fixed {
                point: id,
                x: p.0,
                y: p.1,
            })
            .unwrap();
        }
        let report = c
            .add_constraint(Constraint::OnEllipse {
                point,
                f1,
                f2,
                through,
            })
            .unwrap();
        assert_ne!(report.status, SolveStatus::Inconsistent, "{report:?}");
        let at = |id| DiskPoint::new(c.positions()[&id]).unwrap();
        let sum = |p: DiskPoint| p.distance(at(f1)) + p.distance(at(f2));
        assert!((sum(at(point)) - sum(at(through))).abs() < 1e-6);
    }
}
