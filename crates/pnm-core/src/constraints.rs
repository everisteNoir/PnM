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
use crate::sparse::{independent, Normal, Row, REST};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f64::consts::PI;

/// Most constraints in one document.
pub const MAX_CONSTRAINTS: usize = 2_000;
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
            GeometryFamily::Euclidean | GeometryFamily::Origami => true,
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
            | GeometryFamily::Inversive
            | GeometryFamily::Polyhedral
            | GeometryFamily::Finite => false,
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
            _ => false,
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

/// A list of constraints on a construction, and where its free points are while they are being solved.
pub(crate) struct System {
    /// The free points the constraints depend on: the unknowns, two coordinates each. One held in place by a
    /// constraint, and already there, is none.
    ids: Vec<ObjectId>,
    start: Vec<Vec2>,
    /// The points held in place.
    held: HashSet<ObjectId>,
    /// The unknowns now.
    x: Vec<f64>,
    parts: Vec<Part>,
    /// How much has been computed so far, about one for each time a distance was measured.
    pub(crate) work: Cell<usize>,
    family: GeometryFamily,
    /// The plane of a Cayley–Klein document.
    signature: Option<crate::ck::Signature>,
    /// The metric of a normed plane or Hilbert geometry.
    metric: Option<crate::nconstruct::Metric>,
}

/// One constraint of a [`System`].
struct Part {
    constraint: Constraint,
    /// The points it names, and where each is taken from.
    named: Vec<(ObjectId, Source)>,
    /// The unknown points it depends on.
    points: Vec<usize>,
    /// When it names a point built from others: a copy of what that point is built from, to move them in.
    work: Option<RefCell<Construction>>,
}

#[derive(Clone, Copy)]
enum Source {
    Unknown(usize),
    Held(Vec2),
    Built,
}

/// How long a [`System`] is worked on: at most so many turns, and no more once the last `patience` of them have not
/// halved the sum of the squares left.
#[derive(Clone, Copy)]
struct Pace {
    turns: usize,
    patience: usize,
}

/// For the constraints a document was given.
const THOROUGH: Pace = Pace {
    turns: 200,
    patience: 200,
};
/// For asking, in every frame of a drag, whether a system holds from where the points are: what can be kept is found in a
/// few turns from there.
const QUICK: Pace = Pace {
    turns: 24,
    patience: 5,
};

/// Constraints that share no unknown point with the others, and the points they share among themselves.
#[derive(Default)]
struct Piece {
    points: Vec<usize>,
    parts: Vec<usize>,
}

impl System {
    pub(crate) fn new(construction: &Construction, constraints: Vec<Constraint>) -> Self {
        let objects: HashMap<ObjectId, &GeometryObject> =
            construction.objects.iter().map(|o| (o.id, o)).collect();
        let free = |id: ObjectId| match objects.get(&id).map(|o| &o.kind) {
            Some(ObjectKind::Point { position }) => Some(*position),
            _ => None,
        };
        let mut system = Self {
            ids: Vec::new(),
            start: Vec::new(),
            held: HashSet::new(),
            x: Vec::new(),
            parts: Vec::with_capacity(constraints.len()),
            work: Cell::new(0),
            family: construction.geometry.family,
            signature: construction.signature(),
            metric: construction.metric(),
        };
        for constraint in &constraints {
            if let Constraint::Fixed { point, .. } = constraint {
                if let Some(at) = free(*point) {
                    let mut off = Vec::new();
                    system.measure(constraint, &|_| at, &mut off);
                    if off.iter().all(|v| *v == 0.0) {
                        system.held.insert(*point);
                    }
                }
            }
        }
        let mut sources: HashMap<ObjectId, Source> = HashMap::new();
        for constraint in constraints {
            let mut source = |id: ObjectId| {
                let Some(at) = free(id) else {
                    return Source::Built;
                };
                *sources.entry(id).or_insert_with(|| {
                    if system.held.contains(&id) {
                        return Source::Held(at);
                    }
                    system.ids.push(id);
                    system.start.push(at);
                    system.x.extend([at.x, at.y]);
                    Source::Unknown(system.ids.len() - 1)
                })
            };
            let mut named = constraint.points();
            named.sort_unstable();
            named.dedup();
            let named: Vec<(ObjectId, Source)> =
                named.into_iter().map(|id| (id, source(id))).collect();
            let mut from: Vec<Source> = named.iter().map(|(_, source)| *source).collect();
            let mut work = None;
            if from.iter().any(|source| matches!(source, Source::Built)) {
                let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
                let mut stack: Vec<ObjectId> = named.iter().map(|(id, _)| *id).collect();
                while let Some(id) = stack.pop() {
                    if let Some(object) = objects.get(&id).filter(|_| seen.insert(id)) {
                        stack.extend(object.kind.dependencies());
                    }
                }
                from = seen.iter().map(|id| source(*id)).collect();
                // In the order of the document, where each object comes after what it is built from.
                let kept = construction.objects.iter().filter(|o| seen.contains(&o.id));
                let mut copy = Construction::new();
                copy.next_id = construction.next_id;
                copy.geometry = construction.geometry;
                copy.parameters.clone_from(&construction.parameters);
                copy.locked_layers = construction.locked_layers;
                copy.objects = kept.cloned().collect();
                work = Some(RefCell::new(copy));
            }
            system.parts.push(Part {
                constraint,
                named,
                points: from
                    .into_iter()
                    .filter_map(|source| match source {
                        Source::Unknown(i) => Some(i),
                        _ => None,
                    })
                    .collect(),
                work,
            });
        }
        system
    }

    /// Where the `i`-th free point is for the given unknowns: on the strip no farther out than its edge.
    fn place(&self, x: &[f64], i: usize) -> Vec2 {
        let p = Vec2::new(x[2 * i], x[2 * i + 1]);
        match Glue::of(self.family).filter(|g| g.strip) {
            Some(g) => Vec2::new(p.x, p.y.clamp(-g.height / 2.0, g.height / 2.0)),
            None => p,
        }
    }

    /// The residuals of a constraint whose points are where `at` says.
    fn measure(&self, constraint: &Constraint, at: &dyn Fn(ObjectId) -> Vec2, out: &mut Vec<f64>) {
        match self.family {
            // What a bend asks for, of every length drawn and in every frame.
            GeometryFamily::Hyperbolic | GeometryFamily::Spherical | GeometryFamily::Elliptic
                if matches!(constraint, Constraint::Distance { .. }) =>
            {
                if let Constraint::Distance { a, b, value } = constraint {
                    let d = engine_distance(self.family, at(*a), at(*b));
                    out.push(d.map_or(1e6, |d| d - value));
                }
            }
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

    /// The residuals of a part for the given unknowns.
    fn residuals(&self, part: usize, x: &[f64], out: &mut Vec<f64>) {
        let part = &self.parts[part];
        self.work.set(self.work.get() + 1);
        let built = part.work.as_ref().map(|work| {
            let mut work = work.borrow_mut();
            self.work.set(self.work.get() + 2 * work.objects.len());
            for i in &part.points {
                let _ = work.move_point(self.ids[*i], self.place(x, *i));
            }
            work.positions()
        });
        let at = |id: ObjectId| match part.named.iter().find(|(named, _)| *named == id) {
            Some((_, Source::Unknown(i))) => self.place(x, *i),
            Some((_, Source::Held(at))) => *at,
            _ => built
                .as_ref()
                .and_then(|map| map.get(&id).copied())
                .unwrap_or(Vec2::ZERO),
        };
        self.measure(&part.constraint, &at, out);
    }

    /// The largest residual of a constraint where the points are now.
    pub(crate) fn residual(&self, part: usize) -> f64 {
        let mut out = Vec::new();
        self.residuals(part, &self.x, &mut out);
        largest(&out)
    }

    fn evaluate(&self, piece: &Piece, x: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(piece.parts.len());
        for part in &piece.parts {
            self.residuals(*part, x, &mut out);
        }
        out
    }

    /// The row of a distance between two points of a Cayley–Klein plane, which a bend asks for of every length drawn and in
    /// every frame; `None` for any other constraint.
    fn slopes(&self, part: &Part, slot: &[usize], x: &[f64]) -> Option<Row> {
        let (Some(plane), Constraint::Distance { a, b, .. }) = (self.signature, &part.constraint)
        else {
            return None;
        };
        let at = |id: &ObjectId| match part.named.iter().find(|(named, _)| named == id)?.1 {
            Source::Unknown(i) => Some(self.place(x, i)),
            Source::Held(at) => Some(at),
            Source::Built => None,
        };
        let slopes = plane.slopes(at(a)?, at(b)?)?;
        self.work.set(self.work.get() + 1);
        let of = |i: &usize| slopes[usize::from(self.ids[*i] == *b)];
        let row = part.points.iter().flat_map(|i| {
            let (at, slope) = (2 * slot[*i], of(i));
            [(at, slope.x), (at + 1, slope.y)]
        });
        Some(row.collect())
    }

    /// The rows of the Jacobian of a piece, by central differences, with the part each belongs to. The unknowns are
    /// numbered by the points of the piece, among which `slot` has the place of each point.
    fn jacobian(&self, piece: &Piece, slot: &[usize], x: &mut [f64]) -> Vec<(usize, Row)> {
        let mut rows: Vec<(usize, Row)> = Vec::new();
        let (mut plus, mut minus) = (Vec::new(), Vec::new());
        for part in &piece.parts {
            if let Some(row) = self.slopes(&self.parts[*part], slot, x) {
                rows.push((*part, row));
                continue;
            }
            let first = rows.len();
            for i in &self.parts[*part].points {
                for axis in 0..2 {
                    let was = x[2 * i + axis];
                    let h = 1e-6 * (1.0 + was.abs());
                    plus.clear();
                    minus.clear();
                    x[2 * i + axis] = was + h;
                    self.residuals(*part, x, &mut plus);
                    x[2 * i + axis] = was - h;
                    self.residuals(*part, x, &mut minus);
                    x[2 * i + axis] = was;
                    rows.resize(first + plus.len(), (*part, Vec::new()));
                    for (row, (p, m)) in rows[first..].iter_mut().zip(plus.iter().zip(&minus)) {
                        row.1.push((2 * slot[*i] + axis, (p - m) / (2.0 * h)));
                    }
                }
            }
        }
        rows
    }

    /// The pieces that the parts for which `asked` is true fall into, and the place of each point in its piece.
    fn pieces(&self, asked: &[bool]) -> (Vec<Piece>, Vec<usize>) {
        let mut parent: Vec<usize> = (0..self.ids.len()).collect();
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        let mut pieces: Vec<Piece> = Vec::new();
        let asked = (0..self.parts.len()).filter(|part| asked[*part]);
        for part in asked.clone() {
            for pair in self.parts[part].points.windows(2) {
                let (a, b) = (root(&mut parent, pair[0]), root(&mut parent, pair[1]));
                parent[a.max(b)] = a.min(b);
            }
        }
        let mut of: HashMap<usize, usize> = HashMap::new();
        let mut slot = vec![usize::MAX; self.ids.len()];
        for part in asked {
            let points = &self.parts[part].points;
            // Constraints between points that are held stand alone.
            let at = match points.first() {
                Some(i) => *of.entry(root(&mut parent, *i)).or_insert(pieces.len()),
                None => pieces.len(),
            };
            if at == pieces.len() {
                pieces.push(Piece::default());
            }
            pieces[at].parts.push(part);
            for i in points {
                if slot[*i] == usize::MAX {
                    slot[*i] = pieces[at].points.len();
                    pieces[at].points.push(*i);
                }
            }
        }
        (pieces, slot)
    }

    /// Moves the unknowns of one piece in `x` until its constraints hold, by Levenberg–Marquardt steps. Returns how
    /// many it took and the largest residual left.
    fn settle(&self, piece: &Piece, slot: &[usize], x: &mut [f64], pace: Pace) -> (usize, f64) {
        let square = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
        let mut r = self.evaluate(piece, x);
        let mut normal = None;
        // Near a solution the damping falls with the square of what is left, and so does the error.
        let mut lambda = square(&r).clamp(1e-12, 1e-3);
        let mut iterations = 0;
        let mut left = vec![square(&r)];
        while iterations < pace.turns && largest(&r) > 1e-12 {
            let before = left.len().checked_sub(pace.patience + 1);
            if before.is_some_and(|at| square(&r) > 0.5 * left[at]) {
                break;
            }
            iterations += 1;
            let rows = self.jacobian(piece, slot, x);
            // Normal equations (JᵀJ + λI) δ = −Jᵀ r.
            let normal = normal.get_or_insert_with(|| {
                let joined = piece.parts.iter().map(|part| {
                    let points = self.parts[*part].points.iter();
                    points.map(|i| slot[*i]).collect()
                });
                Normal::new(piece.points.len(), 2, &joined.collect::<Vec<_>>())
            });
            normal.set(rows.iter().map(|(_, row)| row));
            let mut b = vec![0.0; 2 * piece.points.len()];
            for ((_, row), residual) in rows.iter().zip(&r) {
                for (p, value) in row {
                    b[*p] -= value * residual;
                }
            }
            let from: Vec<f64> = piece
                .points
                .iter()
                .flat_map(|i| [x[2 * i], x[2 * i + 1]])
                .collect();
            let step = |x: &mut [f64], delta: &[f64]| {
                for (at, i) in piece.points.iter().enumerate() {
                    x[2 * i] = from[2 * at] + delta[2 * at];
                    x[2 * i + 1] = from[2 * at + 1] + delta[2 * at + 1];
                }
            };
            let mut improved = false;
            for _ in 0..12 {
                let Some(delta) = normal.solve(lambda, &b) else {
                    lambda *= 10.0;
                    continue;
                };
                step(x, &delta);
                let next = self.evaluate(piece, x);
                if square(&next) < square(&r) {
                    r = next;
                    lambda = (lambda * 0.3).min(square(&r)).max(1e-12);
                    left.push(square(&r));
                    improved = true;
                    break;
                }
                lambda *= 10.0;
            }
            if !improved {
                step(x, &vec![0.0; 2 * piece.points.len()]);
                break;
            }
        }
        (iterations, largest(&r))
    }

    /// Moves the points so that the constraints for which `asked` is true hold, in every piece where they can. Returns
    /// for each constraint whether the pieces it reaches are such.
    pub(crate) fn hold(&mut self, asked: &[bool]) -> Vec<bool> {
        let (pieces, slot) = self.pieces(asked);
        let mut holds = vec![true; self.parts.len()];
        let mut stuck = vec![false; self.ids.len()];
        let mut x = self.x.clone();
        for piece in &pieces {
            let kept = self.settle(piece, &slot, &mut x, QUICK).1 <= SOLVE_TOLERANCE;
            for part in &piece.parts {
                holds[*part] = kept;
            }
            for i in &piece.points {
                stuck[*i] = !kept;
                if !kept {
                    x[2 * i] = self.x[2 * i];
                    x[2 * i + 1] = self.x[2 * i + 1];
                }
            }
        }
        for (held, part) in holds.iter_mut().zip(&self.parts) {
            *held = *held && part.points.iter().all(|i| !stuck[*i]);
        }
        self.x = x;
        holds
    }

    /// Whether a constraint could hold if it were the only one.
    pub(crate) fn alone(&self, part: usize) -> bool {
        let piece = Piece {
            points: self.parts[part].points.clone(),
            parts: vec![part],
        };
        let mut slot = vec![0; self.ids.len()];
        for (at, i) in piece.points.iter().enumerate() {
            slot[*i] = at;
        }
        self.settle(&piece, &slot, &mut self.x.clone(), QUICK).1 <= SOLVE_TOLERANCE
    }

    /// Which of the constraints for which `among` is true, taken in order, are not implied by the ones before them where
    /// the points are now: each is `true` when its equations add something (to first order). Lets a caller pick the
    /// constraints that can all hold without trying them one at a time. One for which `well` is true must add a good part
    /// of its own, since one that nearly follows from the others is what a system is slow to solve for.
    pub(crate) fn independent(&self, among: &[bool], well: impl Fn(usize) -> bool) -> Vec<bool> {
        const GOOD_PART: f64 = 0.1;
        let (pieces, slot) = self.pieces(among);
        let mut x = self.x.clone();
        let mut adds = vec![false; self.parts.len()];
        for piece in &pieces {
            let rows = self.jacobian(piece, &slot, &mut x);
            let asked = rows
                .iter()
                .map(|(part, row)| (row, if well(*part) { GOOD_PART } else { REST }));
            let new = independent(asked, 2 * piece.points.len(), 1e-12);
            for ((part, _), new) in rows.iter().zip(new) {
                adds[*part] |= new;
            }
        }
        // What holds a point where it is adds that, the first time.
        let mut held: HashSet<ObjectId> = HashSet::new();
        for (part, adds) in self.parts.iter().zip(&mut adds) {
            if let Constraint::Fixed { point, .. } = part.constraint {
                *adds |= self.held.contains(&point) && held.insert(point);
            }
        }
        adds
    }

    /// The points that are not where they were at first.
    pub(crate) fn moved(&self) -> impl Iterator<Item = (ObjectId, Vec2)> + '_ {
        self.ids.iter().enumerate().filter_map(|(i, id)| {
            let position = self.place(&self.x, i);
            (position != self.start[i] && position.is_valid()).then_some((*id, position))
        })
    }
}

fn largest(residuals: &[f64]) -> f64 {
    residuals.iter().fold(0.0, |a, v| a.max(v.abs()))
}

/// Solves the construction's constraints and moves points accordingly. The construction is left
/// untouched when the system is inconsistent.
pub fn solve(construction: &mut Construction) -> SolveReport {
    if construction.constraints.is_empty() {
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
    }
    let mut system = System::new(construction, construction.constraints.clone());
    let (pieces, slot) = system.pieces(&vec![true; system.parts.len()]);
    let mut x = system.x.clone();
    let (mut iterations, mut residual) = (0, 0.0f64);
    for piece in &pieces {
        let (took, left) = system.settle(piece, &slot, &mut x, THOROUGH);
        iterations = iterations.max(took);
        residual = residual.max(left);
    }
    system.x = x;
    if residual > SOLVE_TOLERANCE {
        let failing: Vec<usize> = (0..system.parts.len())
            .filter(|i| system.residual(*i) > SOLVE_TOLERANCE)
            .collect();
        let list: Vec<String> = failing
            .iter()
            .take(4)
            .map(|i| construction.constraints[*i].describe())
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

    // Points held in place have no freedom, and take the two equations that hold them.
    let (mut dof, mut redundant) = (0, 0);
    let mut x = system.x.clone();
    for piece in &pieces {
        let rows = system.jacobian(piece, &slot, &mut x);
        let scale = rows
            .iter()
            .flat_map(|(_, row)| row)
            .fold(1e-12f64, |a, (_, v)| a.max(v.abs()));
        let unknowns = 2 * piece.points.len();
        let rank = independent(rows.iter().map(|r| (&r.1, REST)), unknowns, REST * scale)
            .into_iter()
            .filter(|adds| *adds)
            .count();
        dof += unknowns - rank;
        redundant += system.evaluate(piece, &x).len() - rank;
    }
    redundant -= 2 * system.held.len();
    let moved: Vec<(ObjectId, Vec2)> = system.moved().collect();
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
        failing: Vec::new(),
        message,
        moved,
    }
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
    fn a_long_frame_of_bars_is_solved_and_its_freedom_counted() {
        // Eighty points in a strip of triangles whose sides are all to be 1, two loose bars beside it.
        let mut c = Construction::new();
        let ids: Vec<ObjectId> = (0..80)
            .map(|i| {
                let (x, y) = (0.52 * f64::from(i), 0.8 * f64::from(i % 2));
                c.add_point(Vec2::new(x, y)).unwrap()
            })
            .collect();
        let loose: Vec<ObjectId> = (0..4)
            .map(|i| c.add_point(Vec2::new(f64::from(i), 5.0)).unwrap())
            .collect();
        let bar = |a: ObjectId, b: ObjectId| Constraint::Distance { a, b, value: 1.0 };
        for step in [1, 2] {
            for (a, b) in ids.iter().zip(&ids[step..]) {
                c.constraints.push(bar(*a, *b));
            }
        }
        c.constraints.push(bar(loose[0], loose[1]));
        c.constraints.push(bar(loose[2], loose[3]));
        let report = c.solve_constraints();
        assert_eq!(report.status, SolveStatus::UnderConstrained);
        // Each of the three pieces still moves and turns.
        assert_eq!((report.degrees_of_freedom, report.redundant), (9, 0));
        let at = c.positions();
        for (a, b) in ids.iter().zip(&ids[2..]) {
            assert!((at[a].distance(at[b]) - 1.0).abs() < 1e-7);
        }
        // One more bar than the strip has room for, at the length it has: it follows from the others.
        c.constraints.push(Constraint::Distance {
            a: ids[0],
            b: ids[79],
            value: at[&ids[0]].distance(at[&ids[79]]),
        });
        let report = c.solve_constraints();
        assert_eq!(report.status, SolveStatus::OverConstrained);
        assert_eq!((report.degrees_of_freedom, report.redundant), (9, 1));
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
                .collect::<std::collections::BTreeMap<_, _>>()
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
