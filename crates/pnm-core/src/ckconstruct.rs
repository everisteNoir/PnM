//! Constructions in a Cayley–Klein document (see `ck`).
//!
//! The plane is drawn in its projective chart, so every line is the straight line of the chart through its
//! points and a point is where it is stored, whatever the signature: moving the two sliders bends the
//! measures, not the picture. What needs the metric is computed by `ck`: midpoints, perpendiculars,
//! reflections, circles (a conic of the chart, or at `k2 = 0` two lines of simultaneous events), angles and
//! measures. A point outside the absolute (`Q ≤ 0`) is still a point of the chart, joined and met like any
//! other, but has no metric: what would measure from it is undefined.

use crate::bend::LengthPlan;
use crate::ck::{Kind, Ring, Separation, Signature};
use crate::conic::{Conic, ConicKind};
use crate::export_marks::{interval_text, number};
use crate::geometry::{GeometryConfig, GeometryFamily, SignatureConfig};
use crate::hyperbolic::MAX_TESSELLATION_SEGMENTS;
use crate::measure::{Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::space::{Item, ItemKind, Vec3};
use crate::{
    curve_of, Construction, Curve, Figure, GeometryError, GeometryObject, ObjectId, ObjectKind,
    StraightGeometry, Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{PI, TAU};

/// How far an endless line is drawn from its origin, in world units.
const REACH: f64 = 1.0e4;

/// The least number of steps an arc is drawn with.
const ARC_STEPS: f64 = 48.0;

#[derive(Debug, Clone, Copy)]
struct Straight {
    origin: Vec2,
    direction: Vec2,
    min: f64,
    max: f64,
}

impl Straight {
    fn holds(self, t: f64) -> bool {
        t >= self.min - PARAMETER_TOLERANCE && t <= self.max + PARAMETER_TOLERANCE
    }

    fn at(self, t: f64) -> Vec2 {
        self.origin + self.direction * t
    }
}

#[derive(Debug, Clone, Copy)]
enum Round {
    Conic(Conic),
    /// The lines `y = y0` and `y = y1`.
    Pair(f64, f64),
}

#[derive(Debug, Clone, Copy)]
struct Circle {
    center: Vec2,
    round: Round,
    radius: Separation,
}

/// The arc or sector about `center` from `start`, turned by `sweep` (see [`Signature::sweep`]).
#[derive(Debug, Clone, Copy)]
struct Arc {
    center: Vec2,
    start: Vec2,
    sweep: f64,
    sector: bool,
}

impl Arc {
    /// The arc as a polyline with a NaN point where it runs through infinity, closed through its centre when
    /// it is a sector's; none for a sector that runs through infinity, which has no inside in the chart.
    fn run(self, plane: Signature, pixels_per_unit: f64, tolerance_px: f64) -> Option<Vec<f64>> {
        let turn = self.sweep.abs() * plane.k2.abs().sqrt();
        let size = (self.start - self.center).length() * pixels_per_unit;
        let steps = (turn * (size / tolerance_px).sqrt()).ceil();
        let steps = steps.clamp(ARC_STEPS, MAX_TESSELLATION_SEGMENTS as f64) as usize;
        let mut out = Vec::with_capacity(2 * steps + 6);
        if self.sector {
            out.extend([self.center.x, self.center.y]);
        }
        let mut last: Option<Vec2> = None;
        for i in 0..=steps {
            let angle = self.sweep * i as f64 / steps as f64;
            let at = plane
                .rotate(self.start, self.center, angle)
                .filter(|p| p.length() <= REACH);
            let joined = match (last, at) {
                (Some(a), Some(b)) => plane.same_side(self.center, a, b),
                (None, Some(_)) => i == 0,
                _ => false,
            };
            if !joined {
                if self.sector {
                    return None;
                }
                out.extend([f64::NAN, f64::NAN]);
            }
            if let Some(p) = at {
                out.extend([p.x, p.y]);
            }
            last = at;
        }
        if self.sector {
            out.extend([self.center.x, self.center.y]);
        }
        Some(out)
    }
}

/// Everything a Cayley–Klein document evaluates to, computed in ID order.
#[derive(Default)]
struct Solution {
    points: HashMap<ObjectId, Vec2>,
    lines: HashMap<ObjectId, Straight>,
    circles: HashMap<ObjectId, Circle>,
    /// Conics through five points (the chart is a projective one, so they are the conics of the plane it is drawn
    /// on), and ellipses and hyperbolas, which are measured from their foci like a circle from its centre.
    conics: HashMap<ObjectId, Round>,
    arcs: HashMap<ObjectId, Arc>,
}

/// Where the line `origin + t direction` meets the horizontal line `y = y`.
fn meet_level(line: Straight, y: f64) -> Option<f64> {
    let t = (y - line.origin.y) / line.direction.y;
    (t.is_finite() && line.holds(t)).then_some(t)
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

impl Round {
    fn of(ring: Ring) -> Option<Self> {
        match ring {
            Ring::Conic(co) => Conic::from_coefficients(co).map(Self::Conic),
            Ring::Pair(y0, y1) => Some(Self::Pair(y0, y1)),
        }
    }

    /// The curve as `[x0, y0, ...]`, NaN between two pieces.
    fn run(self, samples: impl Fn(Conic) -> Vec<Vec2>) -> Vec<f64> {
        let points = match self {
            Self::Conic(c) => samples(c),
            Self::Pair(y0, y1) => vec![
                Vec2::new(-REACH, y0),
                Vec2::new(REACH, y0),
                Vec2::new(f64::NAN, f64::NAN),
                Vec2::new(-REACH, y1),
                Vec2::new(REACH, y1),
            ],
        };
        points.iter().flat_map(|p| [p.x, p.y]).collect()
    }
}

impl Solution {
    /// The circle or conic `id`.
    fn round(&self, id: &ObjectId) -> Option<Round> {
        let circle = self.circles.get(id).map(|c| c.round);
        circle.or_else(|| self.conics.get(id).copied())
    }

    /// The `index`-th meet of two curves: one for two lines, two for a line and a circle, four for two circles.
    fn meet(&self, first: ObjectId, second: ObjectId, index: u8) -> Option<Vec2> {
        let index = usize::from(index);
        match (self.lines.get(&first), self.lines.get(&second)) {
            (Some(a), Some(b)) => {
                let det = cross(a.direction, b.direction);
                let size = a.direction.length() * b.direction.length();
                if index != 0 || det.abs() <= RELATIVE_TOLERANCE * size {
                    return None;
                }
                let gap = b.origin - a.origin;
                let (s, t) = (cross(gap, b.direction) / det, cross(gap, a.direction) / det);
                (a.holds(s) && b.holds(t)).then(|| a.at(s))
            }
            (Some(line), None) => self.line_meets(*line, self.round(&second)?, index),
            (None, Some(line)) => self.line_meets(*line, self.round(&first)?, index),
            (None, None) => {
                let found = match (self.round(&first)?, self.round(&second)?) {
                    (Round::Conic(p), Round::Conic(q)) => p.cross(&|x| q.value(x), &|_| true),
                    (Round::Pair(y0, y1), Round::Conic(c))
                    | (Round::Conic(c), Round::Pair(y0, y1)) => {
                        let mut out = Vec::new();
                        for y in [y0, y1] {
                            let level = Straight {
                                origin: Vec2::new(0.0, y),
                                direction: Vec2::new(1.0, 0.0),
                                min: f64::NEG_INFINITY,
                                max: f64::INFINITY,
                            };
                            let hits = c.line_hits(level.origin, level.direction);
                            out.extend(hits.into_iter().map(|t| level.at(t)));
                        }
                        out
                    }
                    (Round::Pair(..), Round::Pair(..)) => Vec::new(),
                };
                found.get(index).copied()
            }
        }
    }

    fn line_meets(&self, line: Straight, round: Round, index: usize) -> Option<Vec2> {
        let t = match round {
            Round::Conic(c) => {
                let hits = c.line_hits(line.origin, line.direction);
                // A tangent touches once.
                if hits.len() == 2 && index == 1 && (hits[1] - hits[0]).abs() <= PARAMETER_TOLERANCE
                {
                    return None;
                }
                *hits.get(index)?
            }
            Round::Pair(y0, y1) => meet_level(line, [y0, y1][index.min(1)])?,
        };
        (index <= 1 && line.holds(t)).then(|| line.at(t))
    }

    fn solve(construction: &Construction, plane: Signature) -> Self {
        let mut ordered: Vec<&GeometryObject> = construction.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut solved = Self::default();
        for object in ordered {
            let at = |id: &ObjectId| solved.points.get(id).copied();
            let mut line = None;
            let found: Option<Vec2> = match &object.kind {
                ObjectKind::Point { position } => Some(*position),
                ObjectKind::Line { start, end }
                | ObjectKind::Segment { start, end }
                | ObjectKind::Ray {
                    start,
                    through: end,
                } => {
                    let (min, max) = match object.kind {
                        ObjectKind::Line { .. } => (f64::NEG_INFINITY, f64::INFINITY),
                        ObjectKind::Segment { .. } => (0.0, 1.0),
                        _ => (0.0, f64::INFINITY),
                    };
                    if let (Some(a), Some(b)) = (at(start), at(end)) {
                        if (b - a).length() > 0.0 {
                            line = Some(Straight {
                                origin: a,
                                direction: b - a,
                                min,
                                max,
                            });
                        }
                    }
                    None
                }
                ObjectKind::Perpendicular { through, reference } => {
                    if let (Some(p), Some(r)) = (at(through), solved.lines.get(reference)) {
                        line = plane
                            .perpendicular(p, r.origin, r.direction)
                            .map(|direction| Straight {
                                origin: p,
                                direction,
                                min: f64::NEG_INFINITY,
                                max: f64::INFINITY,
                            });
                    }
                    None
                }
                ObjectKind::Circle { center, through } => {
                    if let (Some(c), Some(t)) = (at(center), at(through)) {
                        let round = plane.circle(c, t).and_then(Round::of);
                        if let (Some(round), Some(radius)) = (round, plane.separation(c, t)) {
                            solved.circles.insert(
                                object.id,
                                Circle {
                                    center: c,
                                    round,
                                    radius,
                                },
                            );
                        }
                    }
                    None
                }
                ObjectKind::Arc { center, start, end }
                | ObjectKind::Sector { center, start, end } => {
                    if let (Some(c), Some(s), Some(e)) = (at(center), at(start), at(end)) {
                        if let Some(sweep) = plane.sweep(c, s, e) {
                            let sector = matches!(object.kind, ObjectKind::Sector { .. });
                            let arc = Arc {
                                center: c,
                                start: s,
                                sweep,
                                sector,
                            };
                            if arc.run(plane, 1.0, 1.0).is_some() {
                                solved.arcs.insert(object.id, arc);
                            }
                        }
                    }
                    None
                }
                ObjectKind::Midpoint { a, b } => match (at(a), at(b)) {
                    (Some(a), Some(b)) => plane.midpoint(a, b),
                    _ => None,
                },
                ObjectKind::ConicFive { points } => {
                    let corners: Option<Vec<Vec2>> = points.iter().map(at).collect();
                    if let Some(conic) = corners.and_then(|c| Conic::through_points(&c)) {
                        solved.conics.insert(object.id, Round::Conic(conic));
                    }
                    None
                }
                ObjectKind::Ellipse { f1, f2, through }
                | ObjectKind::Hyperbola { f1, f2, through } => {
                    let sum = matches!(object.kind, ObjectKind::Ellipse { .. });
                    if let (Some(f1), Some(f2), Some(p)) = (at(f1), at(f2), at(through)) {
                        if let Some(round) = plane.focal(f1, f2, p, sum).and_then(Round::of) {
                            solved.conics.insert(object.id, round);
                        }
                    }
                    None
                }
                ObjectKind::Center { of } => solved.circles.get(of).map(|c| c.center),
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                    ..
                } => solved.meet(*first, *second, *index),
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => {
                    if let Some(l) = solved.lines.get(curve) {
                        Some(l.at(parameter.clamp(l.min, l.max)))
                    } else {
                        match solved.round(curve) {
                            Some(Round::Conic(c)) => Some(c.point(*parameter)),
                            _ => None,
                        }
                    }
                }
                ObjectKind::Reflect { point, mirror } => {
                    match (at(point), solved.lines.get(mirror)) {
                        (Some(p), Some(m)) => plane.reflect(p, m.origin, m.direction),
                        _ => None,
                    }
                }
                ObjectKind::Translate { point, from, to } => match (at(point), at(from), at(to)) {
                    (Some(p), Some(a), Some(b)) => plane.translate(p, a, b),
                    _ => None,
                },
                ObjectKind::Rotate {
                    point,
                    center,
                    degrees,
                } => match (at(point), at(center)) {
                    (Some(p), Some(c)) => plane.rotate(p, c, degrees.to_radians()),
                    _ => None,
                },
                ObjectKind::Parallel { through, reference }
                | ObjectKind::LimitingParallel {
                    through, reference, ..
                } => {
                    // Through the point and a point of the absolute on the line: at K = 0 that point is at
                    // infinity and the line is the parallel; elsewhere one of the two limiting parallels.
                    let index = match object.kind {
                        ObjectKind::LimitingParallel { index, .. } => {
                            Some(usize::from(index.min(1)))
                        }
                        _ => None,
                    };
                    if let (Some(p), Some(r)) = (at(through), solved.lines.get(reference)) {
                        let direction = match (index, plane.k1 == 0.0) {
                            (None, true) => Some(r.direction),
                            (Some(i), false) => plane
                                .absolute_meets(r.origin, r.direction)
                                .map(|t| r.at(t[i]) - p),
                            _ => None,
                        };
                        if let Some(d) = direction.filter(|d| d.length() > 0.0) {
                            line = Some(Straight {
                                origin: p,
                                direction: d,
                                min: f64::NEG_INFINITY,
                                max: f64::INFINITY,
                            });
                        }
                    }
                    None
                }
                _ => None,
            };
            if let Some(l) = line.filter(|l| l.origin.is_valid() && l.direction.is_finite()) {
                solved.lines.insert(object.id, l);
            }
            if let Some(p) = found.filter(|p| p.is_valid()) {
                solved.points.insert(object.id, p);
            }
        }
        solved
    }
}

/// The arc drawn for an angle from `u` to `v` (less than a half turn, either way) as `(first, sweep)`.
fn arc(u: Vec2, v: Vec2) -> (f64, f64) {
    let (from, to) = (u.y.atan2(u.x), v.y.atan2(v.x));
    let sweep = (to - from).rem_euclid(TAU);
    if sweep > PI {
        (to, TAU - sweep)
    } else {
        (from, sweep)
    }
}

/// The area of a polygon of the chart: the integral of `dx dy / Q^(3/2)` over it, which is the coordinate area
/// at K = 0, that of the Klein disk in the hyperbolic cell and that of the sphere seen from its centre in the
/// elliptic one. Taken as a fan of triangles from the first corner, each integrated until halving it changes
/// nothing; `None` where the polygon reaches the absolute or beyond, where there is no area.
fn polygon_area(plane: Signature, corners: &[Vec2]) -> Option<f64> {
    let n = corners.len();
    if n < 3 {
        return None;
    }
    let twice: f64 = (0..n)
        .map(|i| cross(corners[i], corners[(i + 1) % n]))
        .sum();
    if plane.k1 == 0.0 {
        return Some(twice.abs() / 2.0);
    }
    let density = |p: Vec2| {
        let q = plane.q(p);
        (q > 0.0).then(|| q.powf(-1.5))
    };
    let mut total = 0.0;
    for i in 1..n - 1 {
        total += triangle_integral(&density, [corners[0], corners[i], corners[i + 1]], 0)?;
    }
    let area = total.abs();
    area.is_finite().then_some(area)
}

/// Seven-point rule of degree 5 on a triangle (signed by its orientation), split in four until the halves agree.
fn triangle_integral(f: &dyn Fn(Vec2) -> Option<f64>, t: [Vec2; 3], depth: usize) -> Option<f64> {
    const MAX_DEPTH: usize = 7;
    let rule = |t: [Vec2; 3]| -> Option<f64> {
        let signed = cross(t[1] - t[0], t[2] - t[0]) / 2.0;
        let at = |l: [f64; 3]| f(t[0] * l[0] + t[1] * l[1] + t[2] * l[2]);
        let (a1, b1) = (0.059_715_871_789_77, 0.470_142_064_105_115);
        let (a2, b2) = (0.797_426_985_353_087, 0.101_286_507_323_456);
        let (w0, w1, w2) = (0.225, 0.132_394_152_788_506, 0.125_939_180_544_827);
        let mut sum = w0 * at([1.0 / 3.0; 3])?;
        for l in [[a1, b1, b1], [b1, a1, b1], [b1, b1, a1]] {
            sum += w1 * at(l)?;
        }
        for l in [[a2, b2, b2], [b2, a2, b2], [b2, b2, a2]] {
            sum += w2 * at(l)?;
        }
        Some(sum * signed)
    };
    let whole = rule(t)?;
    let mid = [
        (t[0] + t[1]) * 0.5,
        (t[1] + t[2]) * 0.5,
        (t[2] + t[0]) * 0.5,
    ];
    let parts = [
        [t[0], mid[0], mid[2]],
        [mid[0], t[1], mid[1]],
        [mid[2], mid[1], t[2]],
        [mid[0], mid[1], mid[2]],
    ];
    let mut halves = 0.0;
    for part in parts {
        halves += rule(part)?;
    }
    if (halves - whole).abs() <= RELATIVE_TOLERANCE.sqrt() * halves.abs() || depth >= MAX_DEPTH {
        return Some(halves);
    }
    let mut sum = 0.0;
    for part in parts {
        sum += triangle_integral(f, part, depth + 1)?;
    }
    Some(sum)
}

impl Construction {
    pub fn is_ck(&self) -> bool {
        self.geometry.family == GeometryFamily::CayleyKlein
    }

    /// The signature of a Cayley–Klein document.
    pub fn signature(&self) -> Option<Signature> {
        let s = self.geometry.signature?;
        Signature::new(s.k1, s.k2)
    }

    fn plane(&self) -> Signature {
        self.signature().unwrap_or(Signature { k1: 0.0, k2: 0.0 })
    }

    /// An empty Cayley–Klein document with the signature `(k1, k2)`.
    pub fn new_cayley_klein(k1: f64, k2: f64) -> Result<Self, GeometryError> {
        let mut c = Self::new();
        c.geometry = GeometryConfig::new(GeometryFamily::CayleyKlein);
        c.set_signature(k1, k2)?;
        Ok(c)
    }

    /// Chooses another of the nine planes. Free points keep their place in the chart; what is built on them
    /// follows, and what has no meaning at the new signature is undefined until it has one again.
    pub fn set_signature(&mut self, k1: f64, k2: f64) -> Result<(), GeometryError> {
        if !self.is_ck() || Signature::new(k1, k2).is_none() {
            return Err(GeometryError::InvalidProject(
                "a Cayley–Klein signature has two numbers between -1 and 1".into(),
            ));
        }
        self.geometry.signature = Some(SignatureConfig { k1, k2 });
        Ok(())
    }

    /// `self` at another of the nine planes, with the lengths drawn moving as little as they must to measure
    /// as they did here (see `keep_lengths`): a change of K or of Time bends the picture, not the measures.
    /// Every frame of a drag starts from where it began, so one signature always gives one figure; what the
    /// first frame decides to keep is left in `plan` for the others. Returns how many lengths could not be
    /// kept.
    pub fn resigned_planned(
        &self,
        k1: f64,
        k2: f64,
        plan: &mut Option<LengthPlan>,
    ) -> Result<(Self, usize), GeometryError> {
        let mut out = self.clone();
        out.set_signature(k1, k2)?;
        if out.geometry == self.geometry {
            return Ok((out, 0));
        }
        let loosened = out.keep_lengths(self, plan);
        out.validate()?;
        Ok((out, loosened))
    }

    pub(crate) fn ck_kind_supported(kind: &ObjectKind) -> bool {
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
                | ObjectKind::Circle { .. }
                | ObjectKind::Arc { .. }
                | ObjectKind::Sector { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::Ellipse { .. }
                | ObjectKind::Hyperbola { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::Translate { .. }
                | ObjectKind::Rotate { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::LimitingParallel { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        )
    }

    pub(crate) fn validate_ck(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in a Cayley–Klein plane"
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
            .all(|o| Self::ck_kind_supported(&o.kind))
        {
            return unsupported("some of these objects");
        }
        Ok(())
    }

    fn ck_solution(&self) -> Solution {
        Solution::solve(self, self.plane())
    }

    pub(crate) fn ck_positions(&self) -> HashMap<ObjectId, Vec2> {
        self.ck_solution().points
    }

    /// The points that are outside the absolute, where there is no metric.
    pub fn ck_outside(&self) -> Vec<ObjectId> {
        let plane = self.plane();
        let mut out: Vec<ObjectId> = self
            .ck_positions()
            .into_iter()
            .filter(|(_, p)| !plane.inside(*p))
            .map(|(id, _)| id)
            .collect();
        out.sort_unstable();
        out
    }

    pub(crate) fn ck_curve_defined(&self, id: ObjectId) -> bool {
        let solved = self.ck_solution();
        solved.lines.contains_key(&id)
            || solved.circles.contains_key(&id)
            || solved.conics.contains_key(&id)
    }

    /// Whether the geometry of the object `id` exists with the current points. Other kinds always do.
    pub(crate) fn ck_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        if !Self::ck_kind_supported(&object.kind) {
            return false;
        }
        let solved = self.ck_solution();
        match &object.kind {
            ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::Perpendicular { .. }
            | ObjectKind::Parallel { .. }
            | ObjectKind::LimitingParallel { .. } => solved.lines.contains_key(&id),
            ObjectKind::Circle { .. } => solved.circles.contains_key(&id),
            ObjectKind::Arc { .. } | ObjectKind::Sector { .. } => solved.arcs.contains_key(&id),
            ObjectKind::ConicFive { .. }
            | ObjectKind::Ellipse { .. }
            | ObjectKind::Hyperbola { .. } => solved.conics.contains_key(&id),
            ObjectKind::Polygon { vertices } => {
                vertices.iter().all(|v| solved.points.contains_key(v))
            }
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                self.ck_angles().iter().any(|a| a.0 == id)
            }
            kind if kind.is_point() => solved.points.contains_key(&id),
            _ => true,
        }
    }

    pub(crate) fn ck_curves_meet(&self, first: ObjectId, second: ObjectId, index: u8) -> bool {
        self.ck_solution().meet(first, second, index).is_some()
    }

    /// The parameter of the point of `curve` nearest to `near`.
    pub(crate) fn ck_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let solved = self.ck_solution();
        if let Some(l) = solved.lines.get(&curve) {
            let d = l.direction;
            let t =
                ((near - l.origin).x * d.x + (near - l.origin).y * d.y) / (d.x * d.x + d.y * d.y);
            return t.is_finite().then(|| t.clamp(l.min, l.max));
        }
        match solved.round(&curve)? {
            Round::Conic(c) => Some(c.nearest_param(near)),
            Round::Pair(..) => None,
        }
    }

    pub(crate) fn ck_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let solved = self.ck_solution();
        if let Some(l) = solved.lines.get(&id) {
            return Some((l.min.max(-10.0), l.max.min(10.0)));
        }
        match solved.round(&id)? {
            Round::Conic(c) if c.kind == ConicKind::Ellipse => Some((-PI, PI)),
            Round::Conic(_) => Some((-6.0, 6.0)),
            Round::Pair(..) => None,
        }
    }

    /// Every angle as `(id, vertex, arc start, arc sweep, size)`.
    pub fn ck_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let plane = self.plane();
        let solved = self.ck_solution();
        self.objects
            .iter()
            .filter_map(|object| {
                let (vertex, u, mut v) = match &object.kind {
                    ObjectKind::Angle { a, vertex, b } => {
                        let at = *solved.points.get(vertex)?;
                        (at, *solved.points.get(a)? - at, *solved.points.get(b)? - at)
                    }
                    ObjectKind::LineAngle { first, second } => {
                        let (f, g) = (solved.lines.get(first)?, solved.lines.get(second)?);
                        let det = cross(f.direction, g.direction);
                        let t = cross(g.origin - f.origin, g.direction) / det;
                        if !t.is_finite() {
                            return None;
                        }
                        (f.at(t), f.direction, g.direction)
                    }
                    _ => return None,
                };
                if matches!(object.kind, ObjectKind::LineAngle { .. }) && plane.k2 <= 0.0 {
                    // A line points both ways: take the end of the second on the side of the first.
                    if plane.angle(vertex, u, v).is_none()
                        && plane.angle(vertex, u, v * -1.0).is_some()
                    {
                        v = v * -1.0;
                    }
                }
                let size = plane.angle(vertex, u, v)?;
                let (first, sweep) = arc(u, v);
                Some((object.id, vertex, first, sweep, size))
            })
            .collect()
    }

    /// Every line, segment, ray, circle and polygon as a polyline `(id, [x0, y0, ...])`, NaN between two
    /// pieces.
    /// Lines, segments and rays as straights of the chart, endless ends unbounded, for a canvas that draws
    /// them only as far as it shows (the polylines of [`Self::ck_curves`] reach far past any screen).
    pub fn ck_straights(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        self.ck_solution()
            .lines
            .into_iter()
            .map(|(id, l)| {
                let straight = StraightGeometry {
                    origin: l.origin,
                    direction: l.direction,
                    min: l.min,
                    max: l.max,
                };
                (id, straight)
            })
            .collect()
    }

    pub fn ck_curves(&self, pixels_per_unit: f64, tolerance_px: f64) -> Vec<(ObjectId, Vec<f64>)> {
        let plane = self.plane();
        let solved = self.ck_solution();
        let flat = |points: &[Vec2]| points.iter().flat_map(|p| [p.x, p.y]).collect::<Vec<f64>>();
        self.objects
            .iter()
            .filter_map(|object| {
                let points = if let Some(l) = solved.lines.get(&object.id) {
                    let unit = REACH / l.direction.length();
                    let (lo, hi) = (l.min.max(-unit), l.max.min(unit));
                    flat(&[l.at(lo), l.at(hi)])
                } else if let Some(round) = solved.round(&object.id) {
                    round.run(|c| c.samples_at(pixels_per_unit, tolerance_px))
                } else if let Some(arc) = solved.arcs.get(&object.id) {
                    arc.run(plane, pixels_per_unit, tolerance_px)?
                } else if let ObjectKind::Polygon { vertices } = &object.kind {
                    let corners: Option<Vec<Vec2>> = vertices
                        .iter()
                        .map(|v| solved.points.get(v).copied())
                        .collect();
                    let mut corners = corners?;
                    corners.push(corners[0]);
                    flat(&corners)
                } else {
                    return None;
                };
                (points.len() >= 4).then_some((object.id, points))
            })
            .collect()
    }

    /// The absolute of the plane as polylines, NaN between two pieces; empty at `k1 = 0`, where it is the
    /// line at infinity, and where it has no real point.
    pub fn ck_absolute(&self) -> Vec<f64> {
        let plane = self.plane();
        let Some(co) = plane.absolute() else {
            return Vec::new();
        };
        if plane.k2 == 0.0 {
            // 1 + k1 y² = 0: two lines of simultaneous events, real when k1 < 0.
            if plane.k1 >= 0.0 {
                return Vec::new();
            }
            let y = 1.0 / (-plane.k1).sqrt();
            return vec![
                -REACH,
                -y,
                REACH,
                -y,
                f64::NAN,
                f64::NAN,
                -REACH,
                y,
                REACH,
                y,
            ];
        }
        Conic::from_coefficients(co).map_or_else(Vec::new, |c| {
            c.samples().into_iter().flat_map(|p| [p.x, p.y]).collect()
        })
    }

    pub(crate) fn ck_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let plane = self.plane();
        let solved = self.ck_solution();
        let at = |id: &ObjectId| solved.points.get(id).copied();
        let index: HashMap<ObjectId, &GeometryObject> =
            self.objects.iter().map(|o| (o.id, o)).collect();
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let ends = match (quantity, kind) {
                (Quantity::Distance, _) => targets.get(1).and_then(|b| at(&target).zip(at(b))),
                (Quantity::Length, Some(ObjectKind::Segment { start, end })) => {
                    at(start).zip(at(end))
                }
                _ => None,
            };
            let mut dimension = None;
            let (value, anchor) = match quantity {
                Quantity::Distance | Quantity::Length => match ends {
                    Some((a, b)) => {
                        dimension = self.flat_dimension(a, b, offset);
                        (
                            plane.separation(a, b).map(Separation::signed),
                            Some((a + b) * 0.5),
                        )
                    }
                    None => (None, None),
                },
                Quantity::Radius => match solved.circles.get(&target) {
                    Some(c) => (Some(c.radius.signed()), Some(c.center)),
                    None => (None, None),
                },
                // The area of a flat plane is the area of the chart: shears and boosts have determinant one.
                Quantity::Area => match kind {
                    Some(ObjectKind::Polygon { vertices }) => {
                        let corners: Option<Vec<Vec2>> = vertices.iter().map(at).collect();
                        match corners {
                            Some(corners) => {
                                let sum = corners.iter().fold(Vec2::ZERO, |sum, c| sum + *c);
                                (
                                    polygon_area(plane, &corners),
                                    Some(sum * (1.0 / corners.len() as f64)),
                                )
                            }
                            None => (None, None),
                        }
                    }
                    _ => (None, None),
                },
                _ => (None, None),
            };
            let anchor = dimension
                .as_ref()
                .map(|d: &crate::measure::Dimension| d.middle)
                .or(anchor);
            out.push(Measurement {
                id: object.id,
                value,
                anchor: anchor.unwrap_or(Vec2::ZERO),
                dimension,
            });
        }
        out
    }

    /// Whether lengths here come in kinds, written as a proper distance `σ` or a proper time `τ`, and angles
    /// are rapidities or speeds rather than turns.
    pub(crate) fn ck_spacetime(&self) -> bool {
        self.is_ck() && self.plane().k2 <= 0.0
    }

    /// The circle a circle would be with its centre and a point on it where they are given, as a polyline with
    /// a NaN point between two pieces; empty where there is none.
    pub fn ck_circle_preview(&self, center: Vec2, through: Vec2) -> Vec<f64> {
        let round = self.plane().circle(center, through).and_then(Round::of);
        round.map_or_else(Vec::new, |round| round.run(|c| c.samples()))
    }

    /// The two light directions at `p` in a Cayley–Klein spacetime; `None` where there are none.
    pub fn ck_light(&self, p: Vec2) -> Option<[Vec2; 2]> {
        if !self.is_ck() {
            return None;
        }
        self.plane().light(p)
    }

    /// The kind of the distance from `a` to `b`, for the status line; `None` without a metric.
    pub fn ck_kind(&self, a: Vec2, b: Vec2) -> Option<Kind> {
        self.plane().separation(a, b).map(|s| s.kind)
    }
}

/// The quadric runs on without end: it is all there up to the first distance from the centre of space, and has
/// dissolved at the second.
const QUADRIC_FADE: (f64, f64) = (3.0, 8.0);
/// How far a chord of a line on the quadric may be from it, for each unit it is away from the centre (at least one).
const QUADRIC_SAG: f64 = 6.0e-4;
/// How often a step of a line on the quadric is halved at most, to follow it or to find where it ends.
const QUADRIC_HALVINGS: u32 = 12;
/// The steps a line of the grid on the quadric is first cut into, and those of a whole projective line, of which
/// only a short piece may be there.
const QUADRIC_STEPS: usize = 12;
const LINE_STEPS: usize = 180;
/// The distance between two lines of the grid on the quadric, along it.
const QUADRIC_GRID: f64 = 0.4;
/// The radius of the arc of an angle on the quadric, how much further out its size is written, the steps the arc is
/// drawn with, and how far a dimension line stands off what it measures.
const ANGLE_ARC: f64 = 0.24;
const ANGLE_WORDS: f64 = 1.7;
const ANGLE_STEPS: u32 = 24;
const DIMENSION_OFFSET: f64 = 0.18;

/// The coefficients of `X², Y², W²` in the quadric of the plane, `k1 k2 X² + k1 Y² + W² = 1`, and which of the
/// three is shown upright: the one whose sign is not that of the other two (the axis of a hyperboloid), or
/// the one that is zero (that of a cylinder); `W` when all three agree.
fn quadric_axes(plane: Signature) -> ([f64; 3], usize) {
    let c = [plane.k1 * plane.k2, plane.k1, 1.0];
    let sign = |x: f64| {
        if x > 0.0 {
            1
        } else if x < 0.0 {
            -1
        } else {
            0
        }
    };
    let up = (0..3)
        .find(|&i| {
            let (a, b) = (sign(c[(i + 1) % 3]), sign(c[(i + 2) % 3]));
            a == b && a != 0 && sign(c[i]) != a
        })
        .unwrap_or(2);
    (c, up)
}

/// `(X, Y, W)` turned so that the upright axis of the quadric is the third: a cyclic turn of the axes, so
/// the picture is not mirrored.
fn upright(plane: Signature, p: [f64; 3]) -> Vec3 {
    let (_, up) = quadric_axes(plane);
    Vec3::new(p[(up + 1) % 3], p[(up + 2) % 3], p[up])
}

/// The homogeneous point `(x0, x, y)` of the chart on the quadric `W² + k1 (k2 X² + Y²) = 1` of the plane:
/// `(x, y, x0) / √Q`, turned upright. Its opposite is the same point of the plane. `None` where `Q ≤ 0` (on or
/// past the absolute) or out of reach.
fn lifted(plane: Signature, h: [f64; 3]) -> Option<Vec3> {
    let q = h[0] * h[0] + plane.k1 * (plane.k2 * h[1] * h[1] + h[2] * h[2]);
    if q.is_nan() || q <= 0.0 {
        return None;
    }
    let s = 1.0 / q.sqrt();
    let out = upright(plane, [h[1] * s, h[2] * s, h[0] * s]);
    in_reach(out)
}

/// The direction on the quadric, of length 1 there, in which a point of the chart sets out along `u`; and how fast it
/// goes. `None` where the point is not on it.
fn lifted_direction(plane: Signature, at: Vec2, u: Vec2) -> Option<(Vec3, f64)> {
    let q = 1.0 + plane.k1 * (plane.k2 * at.x * at.x + at.y * at.y);
    if q.is_nan() || q <= 0.0 {
        return None;
    }
    let s = 1.0 / q.sqrt();
    let turn = plane.k1 * (plane.k2 * at.x * u.x + at.y * u.y) * s * s * s;
    let along = upright(plane, [u.x * s - at.x * turn, u.y * s - at.y * turn, -turn]);
    let speed = along.length();
    (speed > 0.0 && speed.is_finite()).then(|| (along.scale(1.0 / speed), speed))
}

/// A point of space, where the quadric has not dissolved yet.
fn in_reach(p: Vec3) -> Option<Vec3> {
    (p.is_valid() && p.length() <= QUADRIC_FADE.1).then_some(p)
}

/// A curve in space over `from..to` as polylines, cut where it has no point: as few corners as follow it, and
/// its ends found by halving.
fn traced(from: f64, to: f64, steps: usize, at: &dyn Fn(f64) -> Option<Vec3>) -> Vec<Vec<Vec3>> {
    type End = (f64, Option<Vec3>);
    fn add(runs: &mut Vec<Vec<Vec3>>, a: End, b: End, left: u32, at: &dyn Fn(f64) -> Option<Vec3>) {
        if a.1.is_none() && b.1.is_none() {
            return;
        }
        let middle = 0.5 * (a.0 + b.0);
        let m = (middle, at(middle));
        let follows = match (a.1, m.1, b.1) {
            (Some(p), Some(q), Some(r)) => {
                off_chord(p, q, r).is_some_and(|off| off <= QUADRIC_SAG * q.length().max(1.0))
                    || r.sub(p).length() <= RELATIVE_TOLERANCE
            }
            _ => false,
        };
        if !follows && left > 0 {
            add(runs, a, m, left - 1, at);
            add(runs, m, b, left - 1, at);
            return;
        }
        // Two places that no halving brings together are not joined: the curve went on from the opposite point.
        match (a.1, b.1) {
            (Some(p), Some(q)) if follows => match runs.last_mut() {
                Some(run) if run.last() == Some(&p) => run.push(q),
                _ => runs.push(vec![p, q]),
            },
            _ => runs.push(Vec::new()),
        }
    }
    let mut runs = Vec::new();
    let mut a = (from, at(from));
    for i in 1..=steps {
        let t = from + (to - from) * i as f64 / steps as f64;
        let b = (t, at(t));
        add(&mut runs, a, b, QUADRIC_HALVINGS, at);
        a = b;
    }
    runs.retain(|r| r.len() > 1);
    runs.iter().map(|r| without_spare_corners(r)).collect()
}

/// How far the middle place `q` is from the chord `p r`, if it is between its ends.
fn off_chord(p: Vec3, q: Vec3, r: Vec3) -> Option<f64> {
    let (chord, to) = (r.sub(p), q.sub(p));
    let s = to.dot(chord) / chord.dot(chord);
    (0.0..=1.0)
        .contains(&s)
        .then(|| to.sub(chord.scale(s)).length())
}

/// The run without the corners that are on the chord of their neighbours, as far as [`QUADRIC_SAG`] tells.
fn without_spare_corners(run: &[Vec3]) -> Vec<Vec3> {
    let mut out = vec![run[0]];
    let mut open = vec![(0, run.len() - 1)];
    while let Some((a, b)) = open.pop() {
        // The corner furthest from the chord, for what is allowed there; one that is not between the ends comes first.
        let worst = (a + 1..b)
            .map(|i| {
                let off = off_chord(run[a], run[i], run[b]).unwrap_or(f64::INFINITY);
                (i, off / run[i].length().max(1.0))
            })
            .max_by(|x, y| x.1.total_cmp(&y.1));
        match worst {
            Some((_, off)) if off.is_infinite() => {
                let i = (a + b) / 2;
                open.extend([(i, b), (a, i)]);
            }
            Some((i, off)) if off > QUADRIC_SAG => open.extend([(i, b), (a, i)]),
            _ => out.push(run[b]),
        }
    }
    out
}

/// `sin(√k t) / √k`, which is `t` at `k = 0` and `sinh(√−k t) / √−k` below.
fn sine(k: f64, t: f64) -> f64 {
    if k > 0.0 {
        (k.sqrt() * t).sin() / k.sqrt()
    } else if k < 0.0 {
        ((-k).sqrt() * t).sinh() / (-k).sqrt()
    } else {
        t
    }
}

/// A branch of a conic, over `-1..=1`.
type Branch = Box<dyn Fn(f64) -> (f64, f64)>;

/// The branches of `a u² + b v² = c`, each to about where the quadric has dissolved.
fn conic_branches(a: f64, b: f64, c: f64) -> Vec<Branch> {
    let far = QUADRIC_FADE.1;
    if a > 0.0 && b > 0.0 && c > 0.0 || a < 0.0 && b < 0.0 && c < 0.0 {
        let (p, q) = ((c / a).sqrt(), (c / b).sqrt());
        return vec![Box::new(move |t| (p * (t * PI).cos(), q * (t * PI).sin()))];
    }
    // The axis the branches cross is that of the coefficient with the sign of c.
    let swap = if a * b < 0.0 && c != 0.0 {
        a * c < 0.0
    } else if a == 0.0 && b * c > 0.0 || b == 0.0 && a * c > 0.0 {
        a == 0.0
    } else {
        return Vec::new();
    };
    let (k, m) = if swap { (b, a) } else { (a, b) };
    let p = (c / k).sqrt();
    [1.0, -1.0]
        .into_iter()
        .map(|side| -> Branch {
            Box::new(move |t| {
                // Even steps along v, closer together near the turn: `u² = (c − m v²) / k`.
                let v = far * t * t.abs();
                let u = side * (p * p - m / k * v * v).sqrt();
                if swap {
                    (v, u)
                } else {
                    (u, v)
                }
            })
        })
        .collect()
}

/// A grid on the quadric, upright, its lines evenly spaced along it: the rings across its axis and the meridians
/// through it, or the straight lines and the profiles of a cylinder that is open.
fn quadric_grid(plane: Signature) -> Vec<Vec<Vec3>> {
    let (c, up) = quadric_axes(plane);
    let (ci, cj, co) = (c[(up + 1) % 3], c[(up + 2) % 3], c[up]);
    let far = QUADRIC_FADE.1;
    let mut grid = Vec::new();
    let mut draw = |at: &dyn Fn(f64) -> Vec3| {
        grid.extend(traced(-1.0, 1.0, QUADRIC_STEPS, &|t| in_reach(at(t))));
    };
    // The distances along the quadric, and what they come to across it where its curvature is `k`.
    let steps = |k: f64, from: i32| {
        (from..)
            .map(move |i| QUADRIC_GRID * f64::from(i))
            .take_while(move |t| k <= 0.0 || k.sqrt() * t < PI / 2.0)
            .map(move |t| sine(k, t))
            .take_while(move |x| *x <= far)
    };
    let either_way = |x: f64| [x, -x].into_iter().take(if x == 0.0 { 1 } else { 2 });
    if ci == 0.0 && cj < 0.0 {
        for y in steps(cj, 0).flat_map(either_way) {
            for w in either_way((1.0 - cj * y * y).sqrt()) {
                draw(&|t| Vec3::new(far * t, y, w));
            }
        }
        for x in steps(0.0, 0) {
            for branch in conic_branches(cj, co, 1.0) {
                for x in either_way(x) {
                    draw(&|t| {
                        let (y, w) = branch(t);
                        Vec3::new(x, y, w)
                    });
                }
            }
        }
        return grid;
    }
    // Meridians: the plane through the axis at the angle φ, where ρ runs along (cos φ, sin φ).
    for k in 0..12 {
        let (sin, cos) = (PI * f64::from(k) / 12.0).sin_cos();
        for branch in conic_branches(ci * cos * cos + cj * sin * sin, co, 1.0) {
            draw(&|t| {
                let (r, w) = branch(t);
                Vec3::new(r * cos, r * sin, w)
            });
        }
    }
    if ci > 0.0 {
        // Rings: the sections at the heights ±h.
        for h in steps(co, 0) {
            for ring in conic_branches(ci, cj, 1.0 - co * h * h) {
                for h in either_way(h) {
                    draw(&|t| {
                        let (u, v) = ring(t);
                        Vec3::new(u, v, h)
                    });
                }
            }
        }
    } else {
        // Two bowls, or two flat sheets: rings round the top of each.
        let flat = if ci == 0.0 { 1.0 } else { (ci / cj).sqrt() };
        for r in steps(ci, 1) {
            let h = (1.0 - ci * r * r).sqrt();
            for h in either_way(h) {
                draw(&|t| Vec3::new(r * (t * PI).cos(), flat * r * (t * PI).sin(), h));
            }
        }
    }
    grid
}

/// The chart's polyline through the homogeneous points, on the quadric; cut where it has no place there.
fn lifted_run(plane: Signature, chart: &[[f64; 3]]) -> Vec<Vec<Vec3>> {
    let last = chart.len().saturating_sub(1);
    traced(0.0, last as f64, last, &|t| {
        let i = (t as usize).min(last.saturating_sub(1));
        let s = t - i as f64;
        lifted(
            plane,
            std::array::from_fn(|k| chart[i][k] * (1.0 - s) + chart[i + 1][k] * s),
        )
    })
}

/// Words at a place on the quadric and at its opposite, of which the view shows the one nearer the eye.
fn push_words(object: &GeometryObject, words: String, at: Option<Vec3>, out: &mut Vec<Item>) {
    let Some(at) = at else { return };
    for position in [at, at.scale(-1.0)] {
        out.push(Item {
            id: Some(object.id.0),
            label: Some(words.clone()),
            hidden: false,
            color: object.style.as_ref().and_then(|s| s.color.clone()),
            opacity: 1.0,
            detail: 0,
            kind: ItemKind::Label { position },
        });
    }
}

/// The two copies of a run on the quadric, one the opposite of the other.
fn both_ways(runs: Vec<Vec<Vec3>>) -> Vec<Vec<Vec3>> {
    let opposite: Vec<Vec<Vec3>> = runs
        .iter()
        .map(|r| r.iter().map(|p| p.scale(-1.0)).collect())
        .collect();
    runs.into_iter().chain(opposite).collect()
}

/// A straight piece of the chart from `t = min` to `max` as homogeneous points: `t = tan θ`, so a whole line,
/// through its point at infinity, is `θ` over half a turn.
fn straight_on_quadric(plane: Signature, l: &Straight) -> Vec<Vec<Vec3>> {
    let (from, to) = (l.min.atan(), l.max.atan());
    let steps = ((to - from) / PI * LINE_STEPS as f64).ceil().max(1.0) as usize;
    traced(from, to, steps, &|a| {
        let (s, c) = a.sin_cos();
        let p = l.origin * c + l.direction * s;
        lifted(plane, [c, p.x, p.y])
    })
}

/// A circle or conic on the quadric, whole: through the chart's line at infinity too.
fn round_on_quadric(plane: Signature, round: Round) -> Vec<Vec<Vec3>> {
    match round {
        Round::Conic(c) => traced(0.0, TAU, LINE_STEPS, &|a| lifted(plane, c.homogeneous(a))),
        Round::Pair(y0, y1) => [y0, y1]
            .into_iter()
            .flat_map(|y| {
                traced(0.0, PI, LINE_STEPS, &|a| {
                    lifted(plane, [a.sin(), a.cos(), y * a.sin()])
                })
            })
            .collect(),
    }
}

/// An arc on the quadric, with the two sides of a sector; none for a sector that has no inside in the chart.
fn arc_on_quadric(plane: Signature, arc: Arc) -> Option<Vec<Vec<Vec3>>> {
    let at = |angle: f64| {
        plane
            .rotate(arc.start, arc.center, angle)
            .map(|p| [1.0, p.x, p.y])
    };
    let mut runs = traced(0.0, 1.0, QUADRIC_STEPS, &|t| {
        lifted(plane, at(arc.sweep * t)?)
    });
    if arc.sector {
        arc.run(plane, 1.0, 1.0)?;
        let center = [1.0, arc.center.x, arc.center.y];
        for end in [Some([1.0, arc.start.x, arc.start.y]), at(arc.sweep)] {
            runs.extend(lifted_run(plane, &[center, end?]));
        }
    }
    Some(runs)
}

/// How far from the origin the free points are on the two flat sheets at most, in the unit they are shown in: well
/// inside what is all there of them.
const SHEET_FIGURE: f64 = 2.5;

impl Solution {
    /// The figure in a unit `unit` times as long.
    fn in_unit(mut self, unit: f64) -> Self {
        if unit == 1.0 {
            return self;
        }
        let s = 1.0 / unit;
        let round = |r: &mut Round| match r {
            Round::Conic(c) => (c.center, c.a, c.b) = (c.center * s, c.a * s, c.b * s),
            Round::Pair(y0, y1) => (*y0, *y1) = (*y0 * s, *y1 * s),
        };
        self.points.values_mut().for_each(|p| *p = *p * s);
        for l in self.lines.values_mut() {
            (l.origin, l.direction) = (l.origin * s, l.direction * s);
        }
        self.circles.values_mut().for_each(|c| round(&mut c.round));
        self.conics.values_mut().for_each(round);
        for a in self.arcs.values_mut() {
            (a.center, a.start) = (a.center * s, a.start * s);
        }
        self
    }
}

impl Construction {
    /// The plane whose quadric the 3D view shows: that of a Cayley–Klein document, or the one spacetime is.
    fn quadric_plane(&self) -> Option<Signature> {
        if self.is_minkowski() {
            Signature::new(0.0, -1.0)
        } else {
            self.signature().filter(|_| self.is_ck())
        }
    }

    /// Whether the 3D view of this document is its quadric.
    pub fn on_quadric(&self) -> bool {
        self.quadric_plane().is_some()
    }

    /// The figure as lines and conics of the chart.
    fn quadric_figure(&self) -> Solution {
        if !self.is_minkowski() {
            return self.ck_solution();
        }
        let mut out = Solution {
            points: self.positions(),
            lines: HashMap::new(),
            circles: HashMap::new(),
            conics: HashMap::new(),
            arcs: HashMap::new(),
        };
        let index = Figure::of(self);
        for object in &self.objects {
            match curve_of(&index, object.id, &out.points, true) {
                Some(Curve::Straight {
                    origin,
                    direction,
                    min,
                    max,
                }) => {
                    let line = Straight {
                        origin,
                        direction,
                        min,
                        max,
                    };
                    out.lines.insert(object.id, line);
                }
                Some(Curve::Conic(conic)) => {
                    out.conics.insert(object.id, Round::Conic(conic));
                }
                _ => {}
            }
        }
        out
    }

    /// The unit of length that shows the free points of the figure well inside what is all there of the quadric.
    /// Only a flat plane (K = 0) has no length of its own to go by; elsewhere it is 1.
    pub fn ck_surface_unit(&self) -> f64 {
        if self.quadric_plane().is_none_or(|plane| plane.k1 != 0.0) {
            return 1.0;
        }
        self.objects
            .iter()
            .filter(|o| !o.hidden)
            .filter_map(|o| match o.kind {
                ObjectKind::Point { position } => Some(position.length() / SHEET_FIGURE),
                _ => None,
            })
            .fold(1.0, f64::max)
    }

    /// The grid on the quadric of [`Self::ck_surface_items`], with the chart's line at infinity, where `W = 0`. It
    /// depends on the plane alone, so it is asked for only when the plane changes.
    pub fn ck_surface_grid(&self) -> Vec<Vec<Vec3>> {
        let Some(plane) = self.quadric_plane() else {
            return Vec::new();
        };
        let mut grid = quadric_grid(plane);
        grid.extend(both_ways(traced(0.0, PI, QUADRIC_STEPS, &|a| {
            lifted(plane, [0.0, a.cos(), a.sin()])
        })));
        grid
    }

    /// The distances from the centre of space between which the quadric dissolves, since it has no end.
    pub fn ck_surface_fade(&self) -> Option<(f64, f64)> {
        self.on_quadric().then_some(QUADRIC_FADE)
    }

    /// A Cayley–Klein document or one of spacetime as 3D items on its quadric `W² + k1 (k2 X² + Y²) = 1`: the sphere, the
    /// hyperboloids of de Sitter and anti-de Sitter, the bowl of the hyperbolic plane, or the two flat sheets
    /// `W = ±1` at K = 0. A point of the chart is a pair of opposite points on it, so both are shown, and a line
    /// is a whole closed curve: the time-like lines of anti-de Sitter go round. It is a view; the objects are
    /// built and dragged with the chart point under the pointer ([`Self::ck_under`]).
    /// At K = 0 it is shown in the given unit of length ([`Self::ck_surface_unit`]).
    pub fn ck_surface_items(&self, unit: f64) -> Vec<Item> {
        let Some(plane) = self.quadric_plane() else {
            return Vec::new();
        };
        let mut solved = self.quadric_figure();
        if plane.k1 == 0.0 {
            solved = solved.in_unit(unit);
        }
        let mut out = Vec::new();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            let opacity = object.style.as_ref().and_then(|s| s.opacity);
            let runs = if let Some(l) = solved.lines.get(&object.id) {
                Some(straight_on_quadric(plane, l))
            } else if let Some(round) = solved.round(&object.id) {
                Some(round_on_quadric(plane, round))
            } else if let Some(arc) = solved.arcs.get(&object.id) {
                arc_on_quadric(plane, *arc)
            } else if let ObjectKind::Polygon { vertices } = &object.kind {
                let corners: Option<Vec<[f64; 3]>> = vertices
                    .iter()
                    .chain(vertices.first())
                    .map(|v| solved.points.get(v).map(|p| [1.0, p.x, p.y]))
                    .collect();
                corners.map(|corners| lifted_run(plane, &corners))
            } else {
                None
            };
            let mut items = Vec::new();
            if let Some(runs) = runs {
                items.push(Item::polyline(None, both_ways(runs)));
            } else if let Some(p) = solved.points.get(&object.id) {
                if let Some(up) = lifted(plane, [1.0, p.x, p.y]) {
                    for at in [up, up.scale(-1.0)] {
                        let mut point = Item::point(Some(format!("P{}", object.id.0)), at);
                        point.label = object.label.clone().or(point.label);
                        items.push(point);
                    }
                }
            }
            for mut item in items {
                item.id = Some(object.id.0);
                item.color = color.clone();
                if let Some(opacity) = opacity {
                    item.opacity = opacity;
                }
                out.push(item);
            }
        }
        self.quadric_angle_items(plane, unit, &mut out);
        self.quadric_measure_items(plane, unit, &solved, &mut out);
        let live = self.live_texts();
        for (id, at) in self.text_positions() {
            let Some(object) = self.get(id).filter(|o| !o.hidden) else {
                continue;
            };
            if let ObjectKind::Text { content, .. } = &object.kind {
                let place = lifted(plane, [unit, at.x, at.y]);
                let shown = live.get(&id).map_or(content, |text| &text.shown);
                push_words(object, shown.clone(), place, &mut out);
            }
        }
        out
    }

    /// The arc of every angle about its vertex, the same size wherever it is on the quadric, and its size.
    fn quadric_angle_items(&self, plane: Signature, unit: f64, out: &mut Vec<Item>) {
        let angles = if self.is_minkowski() {
            self.minkowski_angles()
        } else {
            self.ck_angles()
        };
        for (id, vertex, first, sweep, size) in angles {
            let Some(object) = self.get(id).filter(|o| !o.hidden) else {
                continue;
            };
            let vertex = vertex * (1.0 / unit);
            let Some(middle) = lifted(plane, [1.0, vertex.x, vertex.y]) else {
                continue;
            };
            let at = |part: f64, radius: f64| {
                let (sin, cos) = (first + sweep * part).sin_cos();
                let (along, _) = lifted_direction(plane, vertex, Vec2::new(cos, sin))?;
                Some(middle.add(along.scale(radius)))
            };
            let arc: Vec<Vec3> = (0..=ANGLE_STEPS)
                .filter_map(|i| at(f64::from(i) / f64::from(ANGLE_STEPS), ANGLE_ARC))
                .collect();
            let mut line = Item::polyline(None, both_ways(vec![arc]));
            line.id = Some(id.0);
            line.color = object.style.as_ref().and_then(|s| s.color.clone());
            line.opacity = 0.85;
            out.push(line);
            let words = if self.is_minkowski() || self.ck_spacetime() {
                format!("φ = {}", number(size))
            } else {
                format!("{:.1}°", size.to_degrees())
            };
            push_words(object, words, at(0.5, ANGLE_ARC * ANGLE_WORDS), out);
        }
    }

    /// Every measurement's number where the chart writes it, with its dimension line standing off as far everywhere on
    /// the quadric. The figure in `solved` is in the unit shown.
    fn quadric_measure_items(
        &self,
        plane: Signature,
        unit: f64,
        solved: &Solution,
        out: &mut Vec<Item>,
    ) {
        let spacetime = self.is_minkowski() || self.ck_spacetime();
        for m in self.measurements(1.0) {
            let Some(object) = self.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let ends = match self.get(targets[0]).map(|o| &o.kind) {
                Some(ObjectKind::Segment { start, end }) => Some((*start, *end)),
                _ => targets.get(1).map(|b| (targets[0], *b)),
            }
            .filter(|_| m.dimension.is_some())
            .and_then(|(a, b)| solved.points.get(&a).zip(solved.points.get(&b)));
            let anchor = m.anchor * (1.0 / unit);
            let mut place = lifted(plane, [1.0, anchor.x, anchor.y]);
            if let Some((a, b)) = ends {
                // It is on the side the chart has it.
                let side = self
                    .flat_dimension(*a, *b, 1.0)
                    .map_or(Vec2::ZERO, |d| d.middle - (*a + *b) * 0.5);
                let off = |t: f64, by: f64| {
                    let at = *a + (*b - *a) * t;
                    let up = lifted(plane, [1.0, at.x, at.y])?;
                    let (along, _) = lifted_direction(plane, at, *b - *a)?;
                    let (toward, _) = lifted_direction(plane, at, side)?;
                    let across = toward.sub(along.scale(toward.dot(along))).normalized()?;
                    Some(up.add(across.scale(DIMENSION_OFFSET * by)))
                };
                let mut runs = traced(0.0, 1.0, QUADRIC_STEPS, &|t| off(t, 1.0));
                for end in [0.0, 1.0] {
                    runs.extend(off(end, 0.0).zip(off(end, 1.15)).map(|(p, q)| vec![p, q]));
                }
                let mut line = Item::polyline(None, both_ways(runs));
                line.id = Some(m.id.0);
                line.color = object.style.as_ref().and_then(|s| s.color.clone());
                line.opacity = 0.7;
                out.push(line);
                place = off(0.5, 1.0).or(place);
            }
            let words = match m.value {
                Some(value) if spacetime && *quantity != Quantity::Area => interval_text(value),
                value => format!(
                    "{} = {}",
                    quantity.symbol(),
                    value.map_or("undefined".into(), number)
                ),
            };
            push_words(object, words, place, out);
        }
    }

    /// The chart point under the ray from `origin` along `direction` on the quadric shown, the nearest place
    /// it meets that is well seen; `None` when it misses, or meets it where the chart has its line at infinity.
    pub fn ck_under(&self, origin: Vec3, direction: Vec3, unit: f64) -> Option<Vec2> {
        let plane = self.quadric_plane()?;
        let unit = if plane.k1 == 0.0 { unit } else { 1.0 };
        // Back from the upright picture to (X, Y, W).
        let (_, up) = quadric_axes(plane);
        let back = |v: Vec3| {
            let mut out = [0.0; 3];
            (out[(up + 1) % 3], out[(up + 2) % 3], out[up]) = (v.x, v.y, v.z);
            Vec3::new(out[0], out[1], out[2])
        };
        let (origin, direction) = (back(origin), back(direction));
        let form = |u: Vec3, v: Vec3| u.z * v.z + plane.k1 * (plane.k2 * u.x * v.x + u.y * v.y);
        let (a, b, c) = (
            form(direction, direction),
            form(origin, direction),
            form(origin, origin) - 1.0,
        );
        let roots: Vec<f64> = if a.abs() <= RELATIVE_TOLERANCE * direction.length().powi(2) {
            vec![-c / (2.0 * b)]
        } else {
            let disc = b * b - a * c;
            if disc.is_nan() || disc < 0.0 {
                return None;
            }
            let root = disc.sqrt();
            let mut both = vec![(-b - root) / a, (-b + root) / a];
            both.sort_by(f64::total_cmp);
            both
        };
        let places: Vec<Vec3> = roots
            .into_iter()
            .filter(|s| s.is_finite() && *s > 0.0)
            .map(|s| origin.add(direction.scale(s)))
            .collect();
        // What is all there comes before a fading part in front of it, and what is hardly seen is not clicked.
        [QUADRIC_FADE.0, 0.5 * (QUADRIC_FADE.0 + QUADRIC_FADE.1)]
            .iter()
            .find_map(|reach| places.iter().find(|p| p.length() <= *reach).copied())
            .and_then(|p| {
                let out = Vec2::new(p.x / p.z, p.y / p.z) * unit;
                out.is_valid().then_some(out)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
    use crate::space::ItemKind;

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn measured(c: &Construction) -> HashMap<ObjectId, Option<f64>> {
        c.measurements(50.0)
            .iter()
            .map(|m| (m.id, m.value))
            .collect()
    }

    #[test]
    fn on_the_quadric_a_time_like_line_of_anti_de_sitter_closes() {
        let mut c = Construction::new_cayley_klein(1.0, -1.0).unwrap();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 0.0, 0.3));
        let line = c.add_line(a, b).unwrap();
        let items = c.ck_surface_items(1.0);
        let item = items.iter().find(|i| i.id == Some(line.0)).unwrap();
        let ItemKind::Polyline { runs } = &item.kind else {
            panic!("a line is a polyline");
        };
        // One whole run and its opposite: the run ends where its opposite starts, so they close up.
        assert_eq!(runs.len(), 2);
        let (first, last) = (runs[0][0], *runs[0].last().unwrap());
        assert!(first.add(last).length() < 1e-9, "{first:?} {last:?}");
        // Every point is on the quadric W² − X² + Y² = 1, shown with X, its axis, upright: (Y, W, X).
        for p in &runs[0] {
            assert!((p.y * p.y - p.z * p.z + p.x * p.x - 1.0).abs() < 1e-9);
        }
        // A point is a pair, and a click on either is the point.
        let points: Vec<Vec3> = items
            .iter()
            .filter(|i| i.id == Some(b.0))
            .filter_map(|i| match i.kind {
                ItemKind::Point { position } => Some(position),
                _ => None,
            })
            .collect();
        assert_eq!(points.len(), 2);
        for p in points {
            let from = p.scale(5.0);
            let found = c.ck_under(from, p.sub(from), 1.0).unwrap();
            assert!(found.distance(Vec2::new(0.0, 0.3)) < 1e-9, "{found:?}");
        }
    }

    /// Whether every line on the quadric closes up, goes on in another from the same place, or runs on until
    /// nothing is seen of it.
    fn assert_no_loose_ends(runs: &[Vec<Vec3>], to: f64) {
        let ends: Vec<Vec3> = runs
            .iter()
            .flat_map(|r| [r[0], *r.last().unwrap()])
            .collect();
        for (i, a) in ends.iter().enumerate() {
            let met = ends
                .iter()
                .enumerate()
                .any(|(j, b)| i != j && a.sub(*b).length() < 1e-6);
            assert!(met || a.length() > 0.98 * to, "a loose end at {a:?}");
        }
    }

    #[test]
    fn the_grid_on_the_quadric_runs_on_until_it_has_dissolved() {
        for (k1, k2) in [
            (-1.0, 0.0),
            (0.0, 0.0),
            (1.0, 0.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (-0.4, 0.5),
            (0.3, -0.02),
        ] {
            let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
            let (from, to) = c.ck_surface_fade().unwrap();
            let grid = c.ck_surface_grid();
            let corners: usize = grid.iter().map(Vec::len).sum();
            assert!(corners > 200 && corners < 5000, "{k1} {k2}: {corners}");
            let up = quadric_axes(c.signature().unwrap()).1;
            for run in &grid {
                for p in run {
                    // Back from the upright picture: W² + K (Time·X² + Y²) = 1.
                    let mut q = [0.0; 3];
                    (q[(up + 1) % 3], q[(up + 2) % 3], q[up]) = (p.x, p.y, p.z);
                    let form = q[2] * q[2] + k1 * (k2 * q[0] * q[0] + q[1] * q[1]);
                    assert!((form - 1.0).abs() < 1e-8, "{k1} {k2}: {p:?}");
                }
            }
            assert_no_loose_ends(&grid, to);
            // So does a line of the figure that leaves the plane.
            let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 0.21, 0.4));
            let line = c.add_line(a, b).unwrap();
            let items = c.ck_surface_items(1.0);
            let item = items.iter().find(|i| i.id == Some(line.0)).unwrap();
            let ItemKind::Polyline { runs } = &item.kind else {
                panic!("a line is a polyline");
            };
            assert_no_loose_ends(runs, to);
            assert!(from < to);
        }
    }

    #[test]
    fn a_circle_on_the_quadric_has_no_gap_where_the_chart_is_infinite() {
        for (k1, k2) in [(-1.0, -1.0), (1.0, -1.0), (0.6, -0.4)] {
            let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
            let (to, plane) = (c.ck_surface_fade().unwrap().1, c.signature().unwrap());
            let (a, b) = (point(&mut c, 0.1, 0.0), point(&mut c, 0.1, 0.3));
            for id in [c.add_circle(a, b).unwrap(), {
                let d = point(&mut c, 0.35, 0.05);
                c.add_circle(a, d).unwrap()
            }] {
                let round = c.ck_solution().round(&id).unwrap();
                let Round::Conic(conic) = round else {
                    panic!("a conic");
                };
                let items = c.ck_surface_items(1.0);
                let item = items.iter().find(|i| i.id == Some(id.0)).unwrap();
                let ItemKind::Polyline { runs } = &item.kind else {
                    panic!("a circle is a polyline");
                };
                assert!(!runs.is_empty());
                assert_no_loose_ends(runs, to);
                let up = quadric_axes(plane).1;
                for run in runs {
                    for p in run {
                        let mut q = [0.0; 3];
                        (q[(up + 1) % 3], q[(up + 2) % 3], q[up]) = (p.x, p.y, p.z);
                        if q[2].abs() > 0.1 {
                            let at = Vec2::new(q[0] / q[2], q[1] / q[2]);
                            assert!(conic.value(at).abs() < 1e-6, "{k1} {k2}: {at:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn spacetime_is_two_flat_sheets_with_its_own_figure() {
        let mut c = Construction::new_minkowski();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 3.0, 10.0));
        let light = c.add_null_line(a, 0).unwrap();
        let circle = c.add_circle(a, b).unwrap();
        // The figure is larger than what is all there of the sheets, so it is shown in a longer unit.
        let unit = c.ck_surface_unit();
        assert!((unit - 109.0_f64.sqrt() / SHEET_FIGURE).abs() < 1e-12);
        let items = c.ck_surface_items(unit);
        let runs = |id: ObjectId| match &items.iter().find(|i| i.id == Some(id.0)).unwrap().kind {
            ItemKind::Polyline { runs } => runs.clone(),
            _ => panic!("a line is a polyline"),
        };
        let to = c.ck_surface_fade().unwrap().1;
        assert!(!c.ck_surface_grid().is_empty());
        for id in [light, circle] {
            let runs = runs(id);
            // On both sheets, and on until nothing is seen of it.
            assert!(runs.iter().any(|r| r[0].z > 0.0) && runs.iter().any(|r| r[0].z < 0.0));
            assert_no_loose_ends(&runs, to);
        }
        for p in runs(light).iter().flatten() {
            assert!((p.x - p.y).abs() < 1e-9 && (p.z.abs() - 1.0).abs() < 1e-9);
        }
        // Every event of the circle is at the interval of b from a: 9 − 100.
        for p in runs(circle).iter().flatten() {
            let s = (p.x * p.x - p.y * p.y) * unit * unit;
            assert!((s + 91.0).abs() < 1e-6 * unit * unit * to * to, "{p:?}");
        }
        // A click on either of its two places is the event.
        let places = items.iter().filter(|i| i.id == Some(b.0));
        let places: Vec<Vec3> = places
            .filter_map(|i| match i.kind {
                ItemKind::Point { position } => Some(position),
                _ => None,
            })
            .collect();
        assert_eq!(places.len(), 2);
        for p in places {
            assert!(p.length() < QUADRIC_FADE.0);
            let from = Vec3::new(p.x, p.y, 5.0 * p.z);
            let found = c.ck_under(from, p.sub(from), unit).unwrap();
            assert!(found.distance(Vec2::new(3.0, 10.0)) < 1e-9, "{found:?}");
        }
    }

    #[test]
    fn the_quadric_says_what_the_chart_says_in_all_nine_planes() {
        for k1 in [-1.0, 0.0, 1.0] {
            for k2 in [-1.0, 0.0, 1.0] {
                let mut c = if (k1, k2) == (0.0, -1.0) {
                    Construction::new_minkowski()
                } else {
                    Construction::new_cayley_klein(k1, k2).unwrap()
                };
                let a = point(&mut c, 0.1, 0.05);
                let b = point(&mut c, 0.5, 0.15);
                let d = point(&mut c, 0.6, -0.05);
                c.add_angle(b, a, d).unwrap();
                c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
                let triangle = c.add_polygon(&[a, b, d]).unwrap();
                c.add_measure(Quantity::Area, vec![triangle]).unwrap();
                c.add_text("two\nlines", Vec2::new(0.3, 0.3), None).unwrap();
                let items = c.ck_surface_items(c.ck_surface_unit());
                let words: Vec<(&str, Vec3)> = items
                    .iter()
                    .filter_map(|i| match i.kind {
                        ItemKind::Label { position } => Some((i.label.as_deref()?, position)),
                        _ => None,
                    })
                    .collect();
                // Each at two opposite places of the quadric.
                assert_eq!(words.len(), 8, "k1 = {k1}, k2 = {k2}: {words:?}");
                for pair in words.chunks(2) {
                    assert_eq!(pair[0].0, pair[1].0);
                    assert!(pair[0].1.add(pair[1].1).length() < 1e-12);
                }
                let svg = c.to_svg().unwrap();
                for (text, _) in words.iter().filter(|w| !w.0.contains('\n')) {
                    let number = text.rsplit(' ').next().unwrap();
                    assert!(number != "undefined" && svg.contains(number), "{text}");
                }
            }
        }
    }

    #[test]
    fn a_dimension_line_stands_off_as_far_next_to_the_absolute() {
        let mut c = Construction::new_cayley_klein(1.0, -1.0).unwrap();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 0.96, 0.0);
        let m = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let line = c
            .ck_surface_items(1.0)
            .into_iter()
            .find_map(|i| match i.kind {
                ItemKind::Polyline { runs } if i.id == Some(m.0) => Some(runs),
                _ => None,
            })
            .unwrap();
        let ends = [0.0, 0.96].map(|x| {
            let up = lifted(c.signature().unwrap(), [1.0, x, 0.0]).unwrap();
            (up, up.scale(-1.0))
        });
        for p in [line[0][0], *line[0].last().unwrap()] {
            let off = ends
                .iter()
                .flat_map(|(p, q)| [*p, *q])
                .map(|q| p.sub(q).length())
                .fold(f64::INFINITY, f64::min);
            assert!((off - DIMENSION_OFFSET).abs() < 1e-9, "{off}");
        }
        assert!(line.iter().flatten().all(|p| p.length() < 6.0));
    }

    #[test]
    fn an_angle_has_the_same_arc_wherever_it_is_on_the_quadric() {
        let plane = Signature::new(1.0, -1.0).unwrap();
        for at in [Vec2::ZERO, Vec2::new(0.6, 0.2), Vec2::new(-0.3, 2.0)] {
            for turn in [0.0f64, 0.4, 1.3, 2.9] {
                let u = Vec2::new(turn.cos(), turn.sin());
                let (along, speed) = lifted_direction(plane, at, u).unwrap();
                assert!((along.length() - 1.0).abs() < 1e-12);
                // It is the way the lifted point goes.
                let step = 1e-6;
                let from = lifted(plane, [1.0, at.x, at.y]).unwrap();
                let to = lifted(plane, [1.0, at.x + step * u.x, at.y + step * u.y]).unwrap();
                assert!(
                    to.sub(from)
                        .scale(1.0 / step)
                        .sub(along.scale(speed))
                        .length()
                        < 1e-4
                );
            }
        }
    }

    #[test]
    fn only_a_flat_plane_is_shown_in_another_unit() {
        let mut flat = Construction::new_cayley_klein(0.0, 0.0).unwrap();
        point(&mut flat, 5.0, 0.0);
        assert_eq!(flat.ck_surface_unit(), 5.0 / SHEET_FIGURE);
        let mut curved = Construction::new_cayley_klein(1.0, 0.0).unwrap();
        point(&mut curved, 5.0, 0.0);
        assert_eq!(curved.ck_surface_unit(), 1.0);
        assert_eq!(curved.ck_surface_items(1.0), curved.ck_surface_items(4.0));
        assert_eq!(Construction::new().ck_surface_unit(), 1.0);
    }

    #[test]
    fn a_large_figure_keeps_its_reach_when_the_plane_changes() {
        let mut c = Construction::new_cayley_klein(0.0, 1.0).unwrap();
        let ids: Vec<ObjectId> = (0..20)
            .map(|i| {
                let a = f64::from(i) * 0.31;
                point(
                    &mut c,
                    0.4 * a.cos() * (1.0 + 0.02 * f64::from(i)),
                    0.4 * a.sin(),
                )
            })
            .collect();
        for pair in ids.windows(2) {
            c.add_segment(pair[0], pair[1]).unwrap();
        }
        let plane = |c: &Construction| c.signature().unwrap();
        let reach = |c: &Construction, id: ObjectId| {
            plane(c).interval(Vec2::ZERO, c.positions()[&id]).unwrap()
        };
        let before: Vec<f64> = ids.iter().map(|id| reach(&c, *id)).collect();
        let (after, loosened) = c.resigned_planned(-0.6, 1.0, &mut None).unwrap();
        for (id, was) in ids.iter().zip(&before) {
            let now = reach(&after, *id);
            assert!((now - was).abs() < 1e-6, "{was} {now}");
        }
        // The sides themselves are not all kept, and that is said.
        assert!(loosened > 0 && loosened <= 19);
    }

    #[test]
    fn parallels_turns_and_translations_in_the_planes() {
        let mut c = Construction::new_cayley_klein(-1.0, 1.0).unwrap();
        let (a, b, p) = (
            point(&mut c, -0.4, 0.0),
            point(&mut c, 0.3, 0.0),
            point(&mut c, 0.0, 0.5),
        );
        let line = c.add_line(a, b).unwrap();
        // In the Klein disk the limiting parallels run to the ends of the line on the rim.
        let left = c.add_limiting_parallel(p, line, 0).unwrap();
        let right = c.add_limiting_parallel(p, line, 1).unwrap();
        let straights = c.ck_straights();
        let ends: Vec<f64> = [left, right]
            .iter()
            .map(|id| {
                let s = straights[id];
                // Where it crosses the x axis.
                let t = -s.origin.y / s.direction.y;
                s.origin.x + s.direction.x * t
            })
            .collect();
        assert!(
            (ends[0] + 1.0).abs() < 1e-9 && (ends[1] - 1.0).abs() < 1e-9,
            "{ends:?}"
        );
        assert!(c.add_parallel(p, line).is_err());
        // A translation and a turn keep the distance between two points.
        let moved = c.add_translation(a, p, b).unwrap();
        let turned = c.add_rotation(b, p, 40.0).unwrap();
        let d = c
            .add_measure(Quantity::Distance, vec![moved, turned])
            .unwrap();
        let before = c.add_measure(Quantity::Distance, vec![a, turned]).unwrap();
        let values = measured(&c);
        assert!(values[&d].is_some() && values[&before].is_some());
        // At K = 0 there is a single parallel.
        let mut g = Construction::new_cayley_klein(0.0, 0.0).unwrap();
        let (a, b, p) = (
            point(&mut g, -0.4, 0.1),
            point(&mut g, 0.3, 0.3),
            point(&mut g, 0.0, 0.5),
        );
        let line = g.add_line(a, b).unwrap();
        let parallel = g.add_parallel(p, line).unwrap();
        let s = g.ck_straights()[&parallel];
        assert!(cross(s.direction, Vec2::new(0.7, 0.2)).abs() < 1e-12);
    }

    #[test]
    fn a_conic_through_five_points_is_drawn_in_every_cell() {
        let mut c = Construction::new_cayley_klein(-1.0, -1.0).unwrap();
        let ids: Vec<ObjectId> = [
            (0.3, 0.0),
            (0.0, 0.2),
            (-0.3, 0.0),
            (0.0, -0.2),
            (0.2, 0.15),
        ]
        .iter()
        .map(|(x, y)| point(&mut c, *x, *y))
        .collect();
        let conic = c.add_conic_through(&ids).unwrap();
        let curves = c.ck_curves(50.0, 0.25);
        let (_, run) = curves.iter().find(|(id, _)| *id == conic).unwrap();
        assert!(run.len() > 40);
        // It does not change when the plane does: the chart is the same projective plane.
        c.set_signature(1.0, 1.0).unwrap();
        assert!(c.ck_object_defined(conic));
        let text = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&text).unwrap(), c);
    }

    #[test]
    fn five_points_of_a_circle_give_that_circle_in_every_plane_that_has_a_conic_for_one() {
        for (k1, k2) in [
            (-1.0, 1.0),
            (0.0, 1.0),
            (1.0, 1.0),
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (-0.5, 0.4),
            (0.7, -0.3),
        ] {
            let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
            let (o, t) = (point(&mut c, 0.1, 0.05), point(&mut c, 0.15, 0.4));
            let circle = c.add_circle(o, t).unwrap();
            let Round::Conic(round) = c.ck_solution().circles[&circle].round else {
                panic!("({k1}, {k2}) has a pair of lines")
            };
            let on: Vec<ObjectId> = [-1.1, -0.4, 0.2, 0.7, 1.3]
                .iter()
                .map(|u| c.add_point_on(circle, round.point(*u)).unwrap())
                .collect();
            let conic = c.add_conic_through(&on).unwrap();
            let solved = c.ck_solution();
            let Round::Conic(drawn) = solved.conics[&conic] else {
                panic!("({k1}, {k2}) has a pair of lines")
            };
            assert_eq!(drawn.kind, round.kind, "({k1}, {k2})");
            for i in 0..12 {
                let p = round.point(-1.5 + 0.25 * f64::from(i));
                let off = drawn.value(p).abs() / (1.0 + p.length().powi(2));
                assert!(off < 1e-6, "({k1}, {k2}): {p:?} is off by {off}");
            }
        }
    }

    #[test]
    fn an_ellipse_and_a_hyperbola_keep_the_sum_and_the_difference_of_the_distances() {
        for (k1, k2) in [
            (-1.0, 1.0),
            (0.0, 1.0),
            (1.0, 1.0),
            (-1.0, 0.0),
            (0.0, 0.0),
            (1.0, 0.0),
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (1e-9, 1.0),
            (-1e-7, -0.4),
            (0.6, 1e-6),
        ] {
            let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
            // The second point has space-like distances to its foci where the others have time-like ones; the
            // third lies between its foci in time.
            for (feet, through) in [
                ([(-0.05, -0.2), (0.08, 0.1)], (0.1, 0.45)),
                ([(-0.2, -0.05), (0.1, 0.08)], (0.45, 0.1)),
                ([(-0.05, -0.3), (0.08, 0.4)], (0.1, 0.1)),
            ] {
                let [f1, f2] = feet.map(|(x, y)| point(&mut c, x, y));
                let t = point(&mut c, through.0, through.1);
                let plane = c.plane();
                let to = |f: (f64, f64), p: Vec2| {
                    plane.separation(Vec2::new(f.0, f.1), p).map(|s| s.signed())
                };
                let at = Vec2::new(through.0, through.1);
                let (d1, d2) = (to(feet[0], at).unwrap(), to(feet[1], at).unwrap());
                let between = (feet[0].1 - at.y) * (feet[1].1 - at.y) < 0.0;
                for sum in [true, false] {
                    if k2 == 0.0 && sum == between {
                        // Only times count: they add up to one number everywhere between the foci, and differ by
                        // one everywhere else.
                        let none = if sum {
                            c.add_ellipse(f1, f2, t)
                        } else {
                            c.add_hyperbola(f1, f2, t)
                        };
                        assert!(none.is_err(), "({k1}, {k2}) {sum}");
                        continue;
                    }
                    let id = if sum {
                        c.add_ellipse(f1, f2, t).unwrap()
                    } else {
                        c.add_hyperbola(f1, f2, t).unwrap()
                    };
                    let run = &c
                        .ck_curves(60.0, 0.05)
                        .into_iter()
                        .find(|r| r.0 == id)
                        .unwrap()
                        .1;
                    let wanted = if sum {
                        (d1 + d2).abs()
                    } else {
                        (d1 - d2).abs()
                    };
                    let mut checked = 0;
                    for p in run.chunks(2).map(|p| {
                        // The lines of a Galilean row are given by their far ends; here, by their middle.
                        Vec2::new(if k2 == 0.0 { 0.0 } else { p[0] }, p[1])
                    }) {
                        // Beyond the absolute there are no distances, and far out little is left of them.
                        let (Some(a), Some(b)) = (to(feet[0], p), to(feet[1], p)) else {
                            continue;
                        };
                        if p.length() > 3.0 || a * b <= 0.0 {
                            continue;
                        }
                        // One conic can hold both: where it touches a light line of a focus, the sum turns into
                        // the difference.
                        let mut off = ((a + b).abs() - wanted).abs();
                        off = off.min(((a - b).abs() - wanted).abs());
                        if k1 > 0.0 && k2 >= 0.0 {
                            // Round a closed line the other way.
                            let whole = TAU / k1.sqrt();
                            off = off.min(((a + b).abs() - (whole - wanted)).abs());
                        }
                        assert!(
                            off < 1e-5,
                            "({k1}, {k2}) {sum} {p:?}: {a} {b}, not {wanted}"
                        );
                        checked += 1;
                    }
                    assert!(checked > 0, "({k1}, {k2}) {sum}: nothing to check");
                    let off = match c.ck_solution().conics[&id] {
                        Round::Conic(k) => (k.point(k.nearest_param(at)) - at).length(),
                        Round::Pair(y0, y1) => (at.y - y0).abs().min((at.y - y1).abs()),
                    };
                    assert!(off < 1e-6, "({k1}, {k2}) {sum}: {off} from its point");
                }
            }
        }
    }

    #[test]
    fn a_point_can_be_put_on_an_ellipse_and_a_line_meets_it() {
        let mut c = Construction::new_cayley_klein(-1.0, -1.0).unwrap();
        let (f1, f2) = (point(&mut c, -0.1, -0.2), point(&mut c, 0.1, 0.15));
        let t = point(&mut c, 0.05, 0.5);
        let ellipse = c.add_ellipse(f1, f2, t).unwrap();
        let on = c.add_point_on(ellipse, Vec2::new(0.3, 0.6)).unwrap();
        let line = c.add_line(f1, on).unwrap();
        let meet = c.add_intersection(line, ellipse, 0).unwrap();
        assert!(c.ck_positions().contains_key(&meet));
        // From a focus the line leaves the ellipse on either side, and another ellipse crosses it more than once.
        let other = c.add_intersection(line, ellipse, 1).unwrap();
        let apart = (c.ck_positions()[&meet] - c.ck_positions()[&other]).length();
        assert!(apart > 0.1, "{apart}");
        let round = c.add_circle(f1, t).unwrap();
        let met: Vec<_> = (0..4)
            .filter_map(|i| c.add_intersection(round, ellipse, i).ok())
            .collect();
        assert!(met.len() > 1, "{} points", met.len());
        let text = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&text).unwrap(), c);
        // Time-like from one focus and space-like from the other: there is nothing to add up.
        let side = point(&mut c, 0.45, 0.2);
        assert!(c.add_ellipse(f1, side, t).is_err());
        // As far from one focus as from the other: no hyperbola.
        let (a, b) = (point(&mut c, -0.1, 0.0), point(&mut c, 0.1, 0.0));
        let above = point(&mut c, 0.0, 0.4);
        assert!(c.add_hyperbola(a, b, above).is_err());
    }

    #[test]
    fn areas_of_the_curved_cells_are_those_of_the_disk_and_the_sphere() {
        let corners = [
            Vec2::new(-0.3, -0.2),
            Vec2::new(0.5, -0.1),
            Vec2::new(0.1, 0.6),
        ];
        // The hyperbolic cell is the Klein disk: the same triangle in the Poincaré disk, measured there.
        let hyperbolic = polygon_area(Signature::new(-1.0, 1.0).unwrap(), &corners).unwrap();
        let mut disk = Construction::new_hyperbolic();
        let poincare = |k: Vec2| k * (1.0 / (1.0 + (1.0 - k.x * k.x - k.y * k.y).sqrt()));
        let ids: Vec<ObjectId> = corners
            .iter()
            .map(|k| disk.add_point(poincare(*k)).unwrap())
            .collect();
        let triangle = disk.add_polygon(&ids).unwrap();
        let area = disk.add_measure(Quantity::Area, vec![triangle]).unwrap();
        let expected = measured(&disk)[&area].unwrap();
        assert!(
            (hyperbolic - expected).abs() < 1e-8,
            "{hyperbolic} {expected}"
        );
        // The elliptic cell is the sphere seen from its centre: the spherical excess of the unit vectors.
        let elliptic = polygon_area(Signature::new(1.0, 1.0).unwrap(), &corners).unwrap();
        let unit = |p: Vec2| {
            let v = [1.0, p.x, p.y];
            let n = (1.0 + p.x * p.x + p.y * p.y).sqrt();
            [v[0] / n, v[1] / n, v[2] / n]
        };
        let (a, b, c) = (unit(corners[0]), unit(corners[1]), unit(corners[2]));
        let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        let excess = 2.0 * det.abs().atan2(1.0 + dot(a, b) + dot(b, c) + dot(c, a));
        assert!((elliptic - excess).abs() < 1e-8, "{elliptic} {excess}");
        // A polygon that reaches past the absolute has no area.
        let far = [
            Vec2::new(-0.3, -0.2),
            Vec2::new(1.5, -0.1),
            Vec2::new(0.1, 0.6),
        ];
        assert!(polygon_area(Signature::new(-1.0, 1.0).unwrap(), &far).is_none());
    }

    const NINE: [(f64, f64); 9] = [
        (-1.0, 1.0),
        (0.0, 1.0),
        (1.0, 1.0),
        (-1.0, 0.0),
        (0.0, 0.0),
        (1.0, 0.0),
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
    ];

    #[test]
    fn a_triangle_is_built_and_measured_in_all_nine() {
        for (k1, k2) in NINE {
            let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
            let (a, b, t) = (
                point(&mut c, -0.3, -0.1),
                point(&mut c, 0.2, -0.2),
                point(&mut c, 0.05, 0.4),
            );
            let side = c.add_segment(a, b).unwrap();
            let triangle = c.add_polygon(&[a, b, t]).unwrap();
            let middle = c.add_midpoint(a, b).unwrap();
            let length = c.add_measure(Quantity::Length, vec![side]).unwrap();
            let half = c.add_measure(Quantity::Distance, vec![a, middle]).unwrap();
            let values = measured(&c);
            let (whole, part) = (values[&length].unwrap(), values[&half].unwrap());
            assert!((whole - 2.0 * part).abs() < 1e-9, "({k1}, {k2})");
            let perp = c.add_perpendicular(t, side);
            let ring = c.add_circle(a, t).unwrap();
            assert!(c.add_center(ring).is_ok());
            if k2 > 0.0 {
                // A line through the centre meets its circle twice (in spacetime only a line of the kind
                // of the radius does).
                let through = c.add_line(a, b).unwrap();
                for index in 0..2 {
                    let meet = c.add_intersection(through, ring, index).unwrap();
                    let p = c.positions()[&meet];
                    let r = c.plane().separation(Vec2::new(-0.3, -0.1), p).unwrap();
                    let radius = c
                        .plane()
                        .separation(Vec2::new(-0.3, -0.1), Vec2::new(0.05, 0.4));
                    assert!(
                        (r.value - radius.unwrap().value).abs() < 1e-8,
                        "({k1}, {k2})"
                    );
                }
            }
            if let Ok(perp) = perp {
                let foot = c.add_intersection(perp, side, 0);
                // In the Euclidean cell the foot is on the side; elsewhere it may be off it.
                assert!(foot.is_ok() || (k1, k2) != (0.0, 1.0));
            }
            assert!(c.add_angle(b, a, t).is_ok() || k2 <= 0.0);
            assert!(!c.ck_curves(50.0, 0.25).is_empty());
            assert!(c.ck_object_defined(triangle));
            let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(again, c);
            let options = ExportOptions::default();
            assert!(to_svg(&c, &options).unwrap().contains("<"), "({k1}, {k2})");
            assert!(
                to_tikz(&c, &options).unwrap().contains("\\draw"),
                "({k1}, {k2})"
            );
            assert!(to_pdf(&c, &options).unwrap().starts_with(b"%PDF"));
        }
    }

    #[test]
    fn the_flat_cells_agree_with_minkowski_and_euclid() {
        let mut c = Construction::new_cayley_klein(0.0, -1.0).unwrap();
        let (o, s, t) = (
            point(&mut c, 0.0, 0.0),
            point(&mut c, 5.0, 3.0),
            point(&mut c, 3.0, 5.0),
        );
        let space = c.add_measure(Quantity::Distance, vec![o, s]).unwrap();
        let time = c.add_measure(Quantity::Distance, vec![o, t]).unwrap();
        let triangle = c.add_polygon(&[o, s, t]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![triangle]).unwrap();
        let values = measured(&c);
        assert!((values[&space].unwrap() - 4.0).abs() < 1e-12);
        assert!((values[&time].unwrap() + 4.0).abs() < 1e-12);
        assert!((values[&area].unwrap() - 8.0).abs() < 1e-12);
        let svg = to_svg(&c, &ExportOptions::default()).unwrap();
        assert!(svg.contains("σ = 4") && svg.contains("τ = 4"), "{svg}");
        // The same figure in the Euclidean cell.
        c.set_signature(0.0, 1.0).unwrap();
        let values = measured(&c);
        assert!((values[&space].unwrap() - 34f64.sqrt()).abs() < 1e-12);
        assert!((values[&area].unwrap() - 8.0).abs() < 1e-12);
    }

    #[test]
    fn lines_reach_the_canvas_as_straights_of_the_chart() {
        let mut c = Construction::new_cayley_klein(-1.0, 0.0).unwrap();
        let (a, b) = (point(&mut c, 0.0, 0.2), point(&mut c, 2.0, 0.5));
        let line = c.add_line(a, b).unwrap();
        let side = c.add_segment(a, b).unwrap();
        let straights = c.ck_straights();
        let (l, s) = (straights[&line], straights[&side]);
        // A line is endless both ways and passes through its two points; a segment runs from one to the other.
        assert!(l.min == f64::NEG_INFINITY && l.max == f64::INFINITY);
        assert!((l.origin - Vec2::new(0.0, 0.2)).length() < 1e-12);
        assert!((l.origin + l.direction - Vec2::new(2.0, 0.5)).length() < 1e-12);
        assert!(s.min == 0.0 && s.max == 1.0);
        // The document itself is unchanged: exports still draw its lines as polylines.
        assert!(c.straight_geometries().is_empty());
        assert!(c.ck_curves(50.0, 0.25).iter().any(|(id, _)| *id == line));
    }

    #[test]
    fn galilean_circles_are_lines_of_simultaneous_events() {
        let mut c = Construction::new_cayley_klein(0.0, 0.0).unwrap();
        let (o, p) = (point(&mut c, 0.0, 1.0), point(&mut c, 3.0, 3.0));
        let ring = c.add_circle(o, p).unwrap();
        let (a, b) = (point(&mut c, 0.0, -5.0), point(&mut c, 1.0, 5.0));
        let line = c.add_line(a, b).unwrap();
        let low = c.add_intersection(line, ring, 0).unwrap();
        let high = c.add_intersection(line, ring, 1).unwrap();
        let at = c.positions();
        assert!((at[&low].y + 1.0).abs() < 1e-12 && (at[&high].y - 3.0).abs() < 1e-12);
        // A simultaneous radius has no circle.
        let beside = point(&mut c, 2.0, 1.0);
        assert!(c.add_circle(o, beside).is_err());
        let apart = c.add_measure(Quantity::Distance, vec![o, beside]).unwrap();
        assert!((measured(&c)[&apart].unwrap() - 2.0).abs() < 1e-12);
    }

    #[test]
    fn moving_the_signature_keeps_points_and_undefines_what_has_no_meaning() {
        let mut c = Construction::new_cayley_klein(0.0, 1.0).unwrap();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 0.5, 0.5));
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        c.set_signature(0.0, -1.0).unwrap();
        assert_eq!(c.positions()[&b], Vec2::new(0.5, 0.5));
        assert_eq!(measured(&c)[&d], Some(0.0));
        // Outside the disk of the hyperbolic cell there is no distance.
        let far = point(&mut c, 2.0, 0.0);
        let e = c.add_measure(Quantity::Distance, vec![a, far]).unwrap();
        c.set_signature(-1.0, 1.0).unwrap();
        assert_eq!(measured(&c)[&e], None);
        assert_eq!(c.ck_outside(), vec![far]);
        assert!(c.set_signature(2.0, 0.0).is_err());
        assert!(!c.ck_absolute().is_empty());
    }

    #[test]
    fn dragging_k_or_time_keeps_the_lengths_drawn() {
        use crate::history::History;
        let mut c = Construction::new_cayley_klein(0.0, 1.0).unwrap();
        let (a, b, p) = (
            point(&mut c, -0.3, 0.1),
            point(&mut c, 0.4, -0.2),
            point(&mut c, 0.1, 0.5),
        );
        c.add_segment(a, b).unwrap();
        c.add_segment(b, p).unwrap();
        let loose = point(&mut c, 0.6, 0.6);
        let start = c.clone();
        let sides = |c: &Construction| {
            let (plane, at) = (c.signature().unwrap(), c.positions());
            [(a, b), (b, p)].map(|(u, v)| plane.interval(at[&u], at[&v]).unwrap())
        };
        let before = sides(&c);
        let mut history = History::default();
        // One drag of Time down to the Galilean plane and into spacetime, then one of K.
        for step in 1..=20 {
            let k2 = 1.0 - 1.5 * f64::from(step) / 20.0;
            assert_eq!(history.set_signature(&mut c, 0.0, k2).unwrap(), 0);
        }
        for (now, was) in sides(&c).iter().zip(before) {
            assert!((now - was).abs() < 1e-6, "{now} against {was}");
        }
        // A point nothing joins keeps its place.
        assert_eq!(c.positions()[&loose], start.positions()[&loose]);
        history.begin_gesture();
        for step in 1..=10 {
            history
                .set_signature(&mut c, 0.6 * f64::from(step) / 10.0, -0.5)
                .unwrap();
        }
        for (now, was) in sides(&c).iter().zip(before) {
            assert!((now - was).abs() < 1e-6, "{now} against {was}");
        }
        // Each drag is one step, and undoing both gives the figure back.
        assert!(history.undo(&mut c));
        assert!(history.undo(&mut c));
        assert_eq!(c, start);
        // Back where a drag began, the figure is as it was.
        for k2 in [0.5, 0.0, 1.0] {
            history.set_signature(&mut c, 0.0, k2).unwrap();
        }
        assert_eq!(c, start);
        // Time is absolute in the Galilean plane: the times along the sides of a triangle add up, so one of
        // three that do not cannot be kept.
        c.add_segment(p, a).unwrap();
        history.begin_gesture();
        assert_eq!(history.set_signature(&mut c, 0.0, 0.0).unwrap(), 1);
    }

    /// Points of the first quadrant and one below: the plain way from `s` to `e` turns left.
    #[test]
    fn an_arc_keeps_its_radius_and_ends_on_the_side_it_is_drawn_to() {
        let vertical = [(0.05, 0.45), (-0.1, 0.3)];
        for (k1, k2) in [
            (1.0, 1.0),
            (0.0, 1.0),
            (-1.0, 1.0),
            (1.0, 0.0),
            (0.0, 0.0),
            (-1.0, 0.0),
            (1.0, -1.0),
            (0.0, -1.0),
            (-1.0, -1.0),
            (0.4, 0.3),
            (-0.5, -0.2),
        ] {
            let plane = Signature::new(k1, k2).unwrap();
            for centre in [(0.0, 0.0), (0.12, -0.1)] {
                let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
                let o = point(&mut c, centre.0, centre.1);
                let [s, e] = vertical.map(|(x, y)| point(&mut c, x, y));
                for (from, to) in [(s, e), (e, s)] {
                    let arc = c.add_arc(o, from, to).unwrap();
                    let sector = c.add_sector(o, from, to).unwrap();
                    let at = c.positions();
                    let curves: HashMap<_, _> = c.ck_curves(80.0, 0.1).into_iter().collect();
                    let run: Vec<Vec2> = curves[&arc]
                        .chunks(2)
                        .map(|p| Vec2::new(p[0], p[1]))
                        .collect();
                    let radius = plane.separation(at[&o], at[&from]).unwrap();
                    for p in &run {
                        let here = plane.separation(at[&o], *p).unwrap();
                        assert_eq!(here.kind, radius.kind);
                        assert!((here.value - radius.value).abs() < 1e-7, "{k1} {k2} {p:?}");
                    }
                    assert!(run[0].distance(at[&from]) < 1e-9);
                    let (last, end) = (run[run.len() - 1] - at[&o], at[&to] - at[&o]);
                    assert!(cross(last, end).abs() < 1e-7 * last.length() * end.length());
                    assert!(last.x * end.x + last.y * end.y > 0.0, "{k1} {k2}");
                    // The sector is the same arc closed through its centre.
                    let around = &curves[&sector];
                    assert_eq!(around.len(), 2 * run.len() + 4);
                    assert_eq!(around[..2], around[around.len() - 2..]);
                }
                // Where angles turn, the two arcs together are the whole circle; elsewhere they go one way.
                let there = plane.sweep(c.positions()[&o], c.positions()[&s], c.positions()[&e]);
                let back = plane.sweep(c.positions()[&o], c.positions()[&e], c.positions()[&s]);
                let whole = there.unwrap() + back.unwrap();
                let expected = if k2 > 0.0 { TAU / k2.sqrt() } else { 0.0 };
                assert!((whole - expected).abs() < 1e-9, "{k1} {k2}: {whole}");
                let text = c.to_json().unwrap();
                assert_eq!(Construction::from_json(&text).unwrap(), c);
            }
        }
    }

    #[test]
    fn no_arc_is_made_where_no_turn_reaches_its_end() {
        let mut c = Construction::new_cayley_klein(0.0, -1.0).unwrap();
        let o = point(&mut c, 0.0, 0.0);
        let up = point(&mut c, 0.1, 0.5);
        let across = point(&mut c, 0.5, 0.1);
        let below = point(&mut c, 0.1, -0.5);
        let beside = point(&mut c, 0.6, -0.2);
        for end in [across, below] {
            let before = c.objects.len();
            let error = c.add_arc(o, up, end).unwrap_err().to_string();
            assert!(error.contains("no turn"), "{error}");
            assert!(c.add_sector(o, up, end).is_err());
            assert_eq!(c.objects.len(), before);
        }
        // Two space-like directions on one side are joined by a boost, which goes round the other way.
        assert!(c.add_arc(o, across, beside).is_ok());
        // At another Time the three have an arc again, and with angles that turn every end is reached.
        c.set_signature(0.0, 1.0).unwrap();
        assert!(c.add_arc(o, up, below).is_ok());
    }

    #[test]
    fn an_arc_through_infinity_comes_in_two_pieces_and_is_no_sector() {
        // On the sphere seen from its centre, a circle round a point near the edge leaves the chart.
        let mut c = Construction::new_cayley_klein(1.0, 1.0).unwrap();
        let o = point(&mut c, 3.0, 0.0);
        let s = point(&mut c, 0.8, -0.5);
        let e = point(&mut c, 0.8, 0.5);
        let arc = c.add_arc(o, e, s).unwrap();
        let back = c.add_arc(o, s, e).unwrap();
        let sectors = [c.add_sector(o, e, s), c.add_sector(o, s, e)];
        let curves: HashMap<_, _> = c.ck_curves(50.0, 0.25).into_iter().collect();
        let broken = [arc, back].map(|id| curves[&id].iter().any(|v| v.is_nan()));
        assert_ne!(
            broken[0], broken[1],
            "one of the two ways round is all in the chart"
        );
        assert_eq!(broken, sectors.map(|sector| sector.is_err()));
    }

    #[test]
    fn other_kinds_are_refused() {
        let mut c = Construction::new_cayley_klein(1.0, -1.0).unwrap();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 0.5, 0.1));
        let line = c.add_line(a, b).unwrap();
        assert!(c.add_parallel(a, line).is_err());
        let flat = c
            .to_json()
            .unwrap()
            .replace("\"cayley_klein\"", "\"euclidean\"")
            .replace("\"cayley_klein_chart\"", "\"cartesian\"");
        assert!(Construction::from_json(&flat).is_err());
    }

    #[test]
    fn the_flat_plane_goes_to_a_cayley_klein_plane_and_back() {
        let mut flat = Construction::new_minkowski();
        let (a, b) = (point(&mut flat, 0.0, 0.0), point(&mut flat, 1.0, 2.0));
        flat.add_segment(a, b).unwrap();
        let mut ck = flat
            .switched(GeometryFamily::CayleyKlein, false)
            .unwrap()
            .unwrap();
        assert_eq!(ck.signature(), Signature::new(0.0, -1.0));
        assert_eq!(ck.positions()[&b], Vec2::new(1.0, 2.0));
        ck.set_signature(0.5, -1.0).unwrap();
        // Curved distances are not those of the flat plane: it is flattened first.
        assert!(ck.switched(GeometryFamily::Minkowski, false).is_err());
        ck.set_signature(0.0, 0.0).unwrap();
        let back = ck
            .switched(GeometryFamily::Euclidean, false)
            .unwrap()
            .unwrap();
        assert_eq!(back.geometry.family, GeometryFamily::Euclidean);
        assert_eq!(back.positions()[&b], Vec2::new(1.0, 2.0));
        // What has no meaning there is in the way.
        let mut euclid = Construction::new();
        let (p, q, r) = (
            point(&mut euclid, 0.0, 0.0),
            point(&mut euclid, 1.0, 0.0),
            point(&mut euclid, 0.0, 1.0),
        );
        let circle = euclid.add_circle_three(p, q, r).unwrap();
        let blockers = euclid.switch_blockers(GeometryFamily::CayleyKlein);
        assert_eq!(blockers.objects, vec![circle]);
    }
}
