//! Constructions in a normed plane (see `norm`) and in a Hilbert or Funk geometry (see `hilbert`).
//!
//! Both are drawn as they are: a point is where it is stored and a line is a straight line (in a Hilbert
//! geometry, the chord of its domain). What differs from the Euclidean plane is measured by the metric: the
//! circle, the distance, the midpoint of a Hilbert geometry, Birkhoff's perpendicular and the perpendicular
//! bisector of a normed plane. An angle has no meaning in either, and is refused.

use crate::bend::LengthPlan;
use crate::geometry::{DomainConfig, GaugeConfig, GeometryConfig, GeometryFamily, Passing};
use crate::hilbert::{reach, ring, Domain, FUNK, HILBERT};
use crate::measure::{Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::norm::{polygon_area, Gauge};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, StraightGeometry, Vec2,
    PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{PI, TAU};

/// How far an endless line of a normed plane is drawn from its origin, in world units.
const REACH: f64 = 1.0e4;
/// Steps of the searches along a line or round a circle.
const STEPS: usize = 80;
/// Samples round a circle when two circles are met.
const ROUND: usize = 360;

/// The metric of a normed plane or of a Hilbert geometry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Metric {
    Norm(Gauge),
    /// A domain, and which distance: Hilbert's, Funk's, or one between them while it changes.
    Hilbert {
        domain: Domain,
        forward: f64,
    },
}

/// Most rings, those between included, and how near one another in pixels two of them may come.
const MOST_RINGS: u32 = 400;
/// Places of a ring of a Hilbert geometry where it is curved, and rays along which the gaps between rings are measured.
const RING_RAYS: usize = 180;
const PROBES: u32 = 24;

/// The part of the plane between `low` and `high` that is ruled with rings and lines: `step` apart in the metric, those half
/// a step on as strong as `finer`, for a picture `pixels` to the unit.
#[derive(Debug, Clone, Copy)]
pub struct Ruling {
    pub low: Vec2,
    pub high: Vec2,
    pub step: f64,
    pub finer: f64,
    pub pixels: f64,
}

impl Ruling {
    fn holds(&self, p: Vec2) -> bool {
        (self.low.x..=self.high.x).contains(&p.x) && (self.low.y..=self.high.y).contains(&p.y)
    }

    /// Places round its border, the corners among them.
    fn border(&self) -> impl Iterator<Item = Vec2> {
        let (a, c) = (self.low, self.high);
        let corners = [a, Vec2::new(c.x, a.y), c, Vec2::new(a.x, c.y), a];
        (0..64).map(move |i| {
            let (from, to) = (corners[i / 16], corners[i / 16 + 1]);
            from + (to - from) * ((i % 16) as f64 / 16.0)
        })
    }
}
const LEAST_GAP_PX: f64 = 3.0;

/// How strongly lines `gap` pixels apart are drawn, so that they fade where they crowd.
fn crowded(gap: f64) -> f64 {
    ((gap - LEAST_GAP_PX) / 18.0).clamp(0.0, 1.0)
}

fn push_run(out: &mut Vec<f64>, strength: f64, run: &[Vec2]) {
    out.extend([run.len() as f64, strength]);
    out.extend(run.iter().flat_map(|p| [p.x, p.y]));
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

impl Metric {
    pub(crate) fn distance(&self, a: Vec2, b: Vec2) -> Option<f64> {
        match self {
            Self::Norm(g) => Some(g.distance(a, b)).filter(|d| d.is_finite()),
            Self::Hilbert { domain, forward } => {
                if domain.inside(a) {
                    domain.distance(a, b, *forward)
                } else {
                    None
                }
            }
        }
    }

    /// Where the plane is looked at from when no point is chosen.
    fn middle(&self) -> Vec2 {
        match self {
            Self::Norm(_) => Vec2::ZERO,
            Self::Hilbert { domain, .. } => domain.middle(),
        }
    }

    /// Whether a point has a metric here: every point of a normed plane, the inside of a domain.
    pub(crate) fn inside(&self, p: Vec2) -> bool {
        match self {
            Self::Norm(_) => p.is_finite(),
            Self::Hilbert { domain, .. } => domain.inside(p),
        }
    }

    /// The point at distance `r` from `c` in the direction of the angle `t`.
    fn around(&self, c: Vec2, r: f64, t: f64) -> Option<Vec2> {
        match self {
            Self::Norm(g) => Some(c + g.ray(t) * r),
            Self::Hilbert { domain, forward } => {
                domain.along(c, Vec2::new(t.cos(), t.sin()), r, *forward)
            }
        }
    }

    /// The metric a share of the way from this one to another of its kind.
    fn towards(&self, other: &Self, share: f64) -> Self {
        match (self, other) {
            (Self::Norm(a), Self::Norm(b)) => Self::Norm(a.towards(b, share)),
            (
                Self::Hilbert { domain, forward },
                Self::Hilbert {
                    domain: to,
                    forward: last,
                },
            ) => Self::Hilbert {
                domain: domain.towards(to, share),
                forward: forward + (last - forward) * share,
            },
            _ => other.clone(),
        }
    }

    fn midpoint(&self, a: Vec2, b: Vec2) -> Option<Vec2> {
        match self {
            Self::Norm(_) => Some((a + b) * 0.5),
            Self::Hilbert { domain, forward } => domain.midpoint(a, b, *forward),
        }
    }

    /// The circle about `c` of radius `r` as a closed polyline, fine enough for a radius drawn `pixels` long.
    fn outline(&self, c: Vec2, r: f64, pixels: f64, tolerance_px: f64) -> Option<Vec<Vec2>> {
        match self {
            Self::Norm(g) => Some(
                g.outline(r * pixels, tolerance_px)
                    .into_iter()
                    .map(|p| c + p * r)
                    .collect(),
            ),
            Self::Hilbert { domain, forward } => {
                let count = ((TAU * (r.min(4.0) * pixels / tolerance_px.max(0.05)).sqrt()).ceil()
                    as usize)
                    .clamp(48, 360);
                domain.circle(c, r, count, *forward)
            }
        }
    }
}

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
struct Circle {
    center: Vec2,
    radius: f64,
}

#[derive(Default)]
struct Solution {
    points: HashMap<ObjectId, Vec2>,
    lines: HashMap<ObjectId, Straight>,
    circles: HashMap<ObjectId, Circle>,
    /// Perpendicular bisectors, drawn but not met.
    bisectors: HashMap<ObjectId, Vec<Vec2>>,
}

/// The smallest of a function that falls and then rises on `[lo, hi]`, by golden sections.
fn lowest(f: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..STEPS {
        let (a, b) = (hi - g * (hi - lo), lo + g * (hi - lo));
        if f(a) <= f(b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    (lo + hi) * 0.5
}

/// Where `f` crosses zero on `[lo, hi]`, given that it changes sign there.
fn crossing(f: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let below = f(lo) < 0.0;
    for _ in 0..STEPS {
        let mid = (lo + hi) * 0.5;
        if (f(mid) < 0.0) == below {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

impl Solution {
    fn solve(construction: &Construction, metric: &Metric) -> Self {
        let mut ordered: Vec<&GeometryObject> = construction.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut solved = Self::default();
        let hilbert = matches!(metric, Metric::Hilbert { .. });
        for object in ordered {
            let at = |id: &ObjectId| solved.points.get(id).copied();
            let mut line: Option<Straight> = None;
            let mut circle: Option<Circle> = None;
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
                        line = solved.straight(metric, a, b - a, min, max);
                    }
                    None
                }
                ObjectKind::Perpendicular { through, reference }
                | ObjectKind::Parallel { through, reference } => {
                    if let (Some(p), Some(r), Metric::Norm(g)) =
                        (at(through), solved.lines.get(reference), metric)
                    {
                        let direction = if matches!(object.kind, ObjectKind::Parallel { .. }) {
                            Some(r.direction)
                        } else {
                            // In a wind the quickest way to the line is another from the other side of it.
                            g.way_across(r.direction, cross(r.direction, p - r.origin) > 0.0)
                        };
                        if let Some(d) = direction {
                            line = solved.straight(metric, p, d, f64::NEG_INFINITY, f64::INFINITY);
                        }
                    }
                    None
                }
                ObjectKind::PerpendicularBisector { a, b } => {
                    if let (Some(a), Some(b), Metric::Norm(g)) = (at(a), at(b), metric) {
                        // Dense near the segment, sparse far out, where the curve is nearly straight.
                        let far = (REACH / a.distance(b).max(1e-9)).min(1e6).cbrt();
                        let offsets: Vec<f64> = (-200..=200)
                            .map(|i| (f64::from(i) / 200.0 * far).powi(3))
                            .collect();
                        let curve = g.bisector(a, b, &offsets);
                        if curve.len() >= 2 {
                            solved.bisectors.insert(object.id, curve);
                        }
                    }
                    None
                }
                ObjectKind::Circle { center, through } => {
                    if let (Some(c), Some(t)) = (at(center), at(through)) {
                        circle = metric
                            .distance(c, t)
                            .map(|radius| Circle { center: c, radius });
                    }
                    None
                }
                ObjectKind::CircleRadius { center, radius } => {
                    circle = at(center)
                        .filter(|c| metric.inside(*c))
                        .map(|center| Circle {
                            center,
                            radius: *radius,
                        });
                    None
                }
                ObjectKind::CircleCompass { center, a, b } => {
                    if let (Some(c), Some(a), Some(b)) = (at(center), at(a), at(b)) {
                        circle = metric
                            .distance(a, b)
                            .filter(|_| metric.inside(c))
                            .map(|radius| Circle { center: c, radius });
                    }
                    None
                }
                ObjectKind::Midpoint { a, b } => match (at(a), at(b)) {
                    (Some(a), Some(b)) => metric.midpoint(a, b),
                    _ => None,
                },
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                } => at(from).filter(|c| metric.inside(*c)).and_then(|c| {
                    // A length below zero goes the other way.
                    let turn = if *length < 0.0 { PI } else { 0.0 };
                    metric.around(c, length.abs(), degrees.to_radians() + turn)
                }),
                ObjectKind::Center { of } => solved.circles.get(of).map(|c| c.center),
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                    ..
                } => solved.meet(metric, *first, *second, *index),
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => {
                    if let Some(l) = solved.lines.get(curve) {
                        Some(l.at(parameter.clamp(l.min, l.max)))
                    } else {
                        solved
                            .circles
                            .get(curve)
                            .and_then(|c| metric.around(c.center, c.radius, *parameter))
                    }
                }
                ObjectKind::Translate { point, from, to } if !hilbert => {
                    match (at(point), at(from), at(to)) {
                        (Some(p), Some(a), Some(b)) => Some(p + (b - a)),
                        _ => None,
                    }
                }
                ObjectKind::Dilate {
                    point,
                    center,
                    factor,
                    by,
                } if !hilbert => match (at(point), at(center)) {
                    (Some(p), Some(c)) => construction
                        .scale_factor(*factor, by.as_deref())
                        .map(|k| c + (p - c) * k),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = line.filter(|l| l.origin.is_valid() && l.direction.is_finite()) {
                solved.lines.insert(object.id, l);
            }
            if let Some(c) = circle.filter(|c| c.radius > 0.0 && c.radius.is_finite()) {
                solved.circles.insert(object.id, c);
            }
            if let Some(p) = found.filter(|p| p.is_valid()) {
                solved.points.insert(object.id, p);
            }
        }
        solved
    }

    /// The line from `a` in direction `d` over `[min, max]`; in a Hilbert geometry cut to its chord, and only
    /// from a point inside.
    fn straight(&self, metric: &Metric, a: Vec2, d: Vec2, min: f64, max: f64) -> Option<Straight> {
        if d.length().is_nan() || d.length() <= 0.0 {
            return None;
        }
        let (min, max) = match metric {
            Metric::Norm(_) => (min, max),
            Metric::Hilbert { domain, .. } => {
                let (lo, hi) = domain.exits(a, d)?;
                // A segment or ray must stay inside, where its points are points of the geometry.
                if max.is_finite() && max > hi {
                    return None;
                }
                (min.max(lo), max.min(hi))
            }
        };
        Some(Straight {
            origin: a,
            direction: d,
            min,
            max,
        })
    }

    fn meet(&self, metric: &Metric, first: ObjectId, second: ObjectId, index: u8) -> Option<Vec2> {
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
            (Some(line), None) => line_meets(metric, *line, self.circles.get(&second)?, index),
            (None, Some(line)) => line_meets(metric, *line, self.circles.get(&first)?, index),
            (None, None) => {
                let (a, b) = (self.circles.get(&first)?, self.circles.get(&second)?);
                circles_meet(metric, *a, *b).get(index).copied()
            }
        }
    }
}

/// The `index`-th point (0 the nearer the start of the line) where a line meets a circle. The distance from
/// the centre falls and then rises along any line, as circles here are convex.
fn line_meets(metric: &Metric, line: Straight, circle: &Circle, index: usize) -> Option<Vec2> {
    if index > 1 {
        return None;
    }
    let d = line.direction;
    let (lo, hi) = match metric {
        Metric::Norm(g) => {
            let t0 = ((circle.center - line.origin).x * d.x
                + (circle.center - line.origin).y * d.y)
                / (d.x * d.x + d.y * d.y);
            let span = (circle.radius * g.reach() * 1.01 + 1e-9) / d.length();
            (t0 - span, t0 + span)
        }
        Metric::Hilbert { .. } => (line.min, line.max),
    };
    if !(lo.is_finite() && hi.is_finite()) {
        return None;
    }
    let gap = |t: f64| {
        metric
            .distance(circle.center, line.at(t))
            .map_or(f64::INFINITY, |r| r - circle.radius)
    };
    let low = lowest(&gap, lo, hi);
    let depth = gap(low);
    let scale = circle.radius.max(1.0);
    if depth > RELATIVE_TOLERANCE.sqrt() * scale {
        return None;
    }
    // A tangent touches once.
    if depth >= -RELATIVE_TOLERANCE.sqrt() * scale && index == 1 {
        return None;
    }
    let t = if index == 0 {
        if gap(lo) <= 0.0 {
            return None;
        }
        crossing(&gap, lo, low)
    } else {
        if gap(hi) <= 0.0 {
            return None;
        }
        crossing(&gap, low, hi)
    };
    (line.holds(t)).then(|| line.at(t))
}

/// Where two circles meet, the one on the left of the way from the first centre to the second first.
fn circles_meet(metric: &Metric, a: Circle, b: Circle) -> Vec<Vec2> {
    let gap = |t: f64| {
        metric
            .around(a.center, a.radius, t)
            .and_then(|p| metric.distance(b.center, p))
            .map_or(f64::NAN, |r| r - b.radius)
    };
    let mut found: Vec<Vec2> = Vec::new();
    let step = TAU / ROUND as f64;
    for i in 0..ROUND {
        let (t0, t1) = (-PI + step * i as f64, -PI + step * (i + 1) as f64);
        let (g0, g1) = (gap(t0), gap(t1));
        if !(g0.is_finite() && g1.is_finite()) || (g0 < 0.0) == (g1 < 0.0) {
            continue;
        }
        let t = crossing(&gap, t0, t1);
        if let Some(p) = metric.around(a.center, a.radius, t) {
            if !found
                .iter()
                .any(|q| q.distance(p) <= 1e-9 * a.radius.max(1.0))
            {
                found.push(p);
            }
        }
    }
    let way = b.center - a.center;
    found.sort_by(|p, q| cross(way, *q - a.center).total_cmp(&cross(way, *p - a.center)));
    found.truncate(2);
    found
}

impl Construction {
    pub fn is_normed(&self) -> bool {
        self.geometry.family == GeometryFamily::Normed
    }

    pub fn is_hilbert(&self) -> bool {
        self.geometry.family == GeometryFamily::Hilbert
    }

    /// A normed plane or a Hilbert geometry: a plane of straight lines with a metric of its own.
    pub(crate) fn is_metric_plane(&self) -> bool {
        self.is_normed() || self.is_hilbert()
    }

    /// The metric of a normed plane or Hilbert geometry.
    pub(crate) fn metric(&self) -> Option<Metric> {
        let there = self.metric_of(self.geometry.gauge, self.geometry.domain)?;
        match self.geometry.passing {
            Some(p) => Some(self.metric_of(p.gauge, p.domain)?.towards(&there, p.share)),
            None => Some(there),
        }
    }

    fn metric_of(
        &self,
        gauge: Option<GaugeConfig>,
        domain: Option<DomainConfig>,
    ) -> Option<Metric> {
        match self.geometry.family {
            GeometryFamily::Normed => gauge?.gauge().map(Metric::Norm),
            GeometryFamily::Hilbert => {
                let d = domain?;
                Some(Metric::Hilbert {
                    domain: d.domain()?,
                    forward: if d.funk { FUNK } else { HILBERT },
                })
            }
            _ => None,
        }
    }

    pub fn new_normed(gauge: GaugeConfig) -> Result<Self, GeometryError> {
        let mut c = Self::new();
        c.geometry = GeometryConfig::new(GeometryFamily::Normed);
        c.set_gauge(gauge)?;
        Ok(c)
    }

    pub fn new_hilbert(domain: DomainConfig) -> Result<Self, GeometryError> {
        let mut c = Self::new();
        c.geometry = GeometryConfig::new(GeometryFamily::Hilbert);
        c.set_domain(domain)?;
        Ok(c)
    }

    /// Gives a normed plane another norm. Points keep their places.
    pub fn set_gauge(&mut self, gauge: GaugeConfig) -> Result<(), GeometryError> {
        if !self.is_normed() || gauge.gauge().is_none() {
            return Err(GeometryError::InvalidProject(
                "this is not a norm of a normed plane".into(),
            ));
        }
        self.geometry.gauge = Some(gauge);
        Ok(())
    }

    /// Gives a Hilbert geometry another domain, or the Funk distance. Points keep their places; those left
    /// outside have no metric until they are inside again.
    pub fn set_domain(&mut self, domain: DomainConfig) -> Result<(), GeometryError> {
        if !self.is_hilbert() || domain.domain().is_none() {
            return Err(GeometryError::InvalidProject(
                "this is not a convex domain".into(),
            ));
        }
        self.geometry.domain = Some(domain);
        Ok(())
    }

    /// `self` with another norm, or that `share` of the way to it, its lengths drawn moving as little as they must to
    /// measure as they did (see `keep_lengths`), as a change of K does in the curved planes. Returns how many could not be
    /// kept.
    pub fn regauged_planned(
        &self,
        gauge: GaugeConfig,
        share: f64,
        plan: &mut Option<LengthPlan>,
    ) -> Result<(Self, usize), GeometryError> {
        let mut out = self.clone();
        out.set_gauge(gauge)?;
        if out.geometry == self.geometry {
            // It is the one there is, or was on its way to.
            out.geometry.passing = None;
            return Ok((out, 0));
        }
        out.geometry.passing = Passing::from(&self.geometry, share);
        let loosened = out.keep_lengths(self, plan);
        out.validate()?;
        Ok((out, loosened))
    }

    pub(crate) fn metric_kind_supported(&self, kind: &ObjectKind) -> bool {
        let both = matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Offset { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Nearest { .. }
                | ObjectKind::Text { .. }
        );
        both || self.is_normed()
            && matches!(
                kind,
                ObjectKind::Perpendicular { .. }
                    | ObjectKind::Parallel { .. }
                    | ObjectKind::PerpendicularBisector { .. }
                    | ObjectKind::Translate { .. }
                    | ObjectKind::Dilate { .. }
            )
    }

    pub(crate) fn validate_metric(&self) -> Result<(), GeometryError> {
        if self.metric().is_none() {
            return Err(GeometryError::InvalidProject(
                "this geometry has no metric".into(),
            ));
        }
        if !self.solids.is_empty() || !self.constraints.is_empty() {
            return Err(GeometryError::InvalidProject(
                "solids and constraints are not supported in a normed plane or a Hilbert geometry"
                    .into(),
            ));
        }
        if !self
            .objects
            .iter()
            .all(|o| self.metric_kind_supported(&o.kind))
        {
            return Err(GeometryError::InvalidProject(
                "some of these objects are not supported in a normed plane or a Hilbert geometry"
                    .into(),
            ));
        }
        Ok(())
    }

    fn metric_solution(&self) -> Solution {
        match self.metric() {
            Some(metric) => Solution::solve(self, &metric),
            None => Solution::default(),
        }
    }

    pub(crate) fn metric_positions(&self) -> HashMap<ObjectId, Vec2> {
        self.metric_solution().points
    }

    /// The points that have no metric: outside the domain of a Hilbert geometry.
    pub fn metric_outside(&self) -> Vec<ObjectId> {
        let Some(metric) = self.metric() else {
            return Vec::new();
        };
        let mut out: Vec<ObjectId> = self
            .metric_positions()
            .into_iter()
            .filter(|(_, p)| !metric.inside(*p))
            .map(|(id, _)| id)
            .collect();
        out.sort_unstable();
        out
    }

    /// The edge of a Hilbert geometry's domain as a closed polyline; empty for a normed plane.
    pub fn metric_boundary(&self) -> Vec<f64> {
        match self.metric() {
            Some(Metric::Hilbert { domain, .. }) => domain
                .outline()
                .into_iter()
                .flat_map(|p| [p.x, p.y])
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn metric_curve_defined(&self, id: ObjectId) -> bool {
        let solved = self.metric_solution();
        solved.lines.contains_key(&id)
            || solved.circles.contains_key(&id)
            || solved.bisectors.contains_key(&id)
    }

    pub(crate) fn metric_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        if !self.metric_kind_supported(&object.kind) {
            return false;
        }
        let solved = self.metric_solution();
        match &object.kind {
            ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::Perpendicular { .. }
            | ObjectKind::Parallel { .. } => solved.lines.contains_key(&id),
            ObjectKind::PerpendicularBisector { .. } => solved.bisectors.contains_key(&id),
            kind if kind.is_circle() => solved.circles.contains_key(&id),
            ObjectKind::Polygon { vertices } => {
                vertices.iter().all(|v| solved.points.contains_key(v))
            }
            kind if kind.is_point() => solved.points.contains_key(&id),
            _ => true,
        }
    }

    pub(crate) fn metric_curves_meet(&self, first: ObjectId, second: ObjectId, index: u8) -> bool {
        match self.metric() {
            Some(metric) => self
                .metric_solution()
                .meet(&metric, first, second, index)
                .is_some(),
            None => false,
        }
    }

    /// The parameter of the point of `curve` nearest to `near`: along a line, or the angle round a circle.
    pub(crate) fn metric_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let solved = self.metric_solution();
        if let Some(l) = solved.lines.get(&curve) {
            let d = l.direction;
            let t =
                ((near - l.origin).x * d.x + (near - l.origin).y * d.y) / (d.x * d.x + d.y * d.y);
            return t.is_finite().then(|| t.clamp(l.min, l.max));
        }
        let c = solved.circles.get(&curve)?;
        let v = near - c.center;
        Some(v.y.atan2(v.x))
    }

    pub(crate) fn metric_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let solved = self.metric_solution();
        if let Some(l) = solved.lines.get(&id) {
            return Some((l.min.max(-10.0), l.max.min(10.0)));
        }
        solved.circles.contains_key(&id).then_some((-PI, PI))
    }

    /// Lines, segments and rays as straights, for a canvas that draws them only as far as it shows.
    pub fn metric_straights(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        self.metric_solution()
            .lines
            .into_iter()
            .map(|(id, l)| {
                (
                    id,
                    StraightGeometry {
                        origin: l.origin,
                        direction: l.direction,
                        min: l.min,
                        max: l.max,
                    },
                )
            })
            .collect()
    }

    /// Every line, circle, bisector and polygon as a polyline `(id, [x0, y0, ...])`.
    pub fn metric_curves(
        &self,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        let Some(metric) = self.metric() else {
            return Vec::new();
        };
        let solved = self.metric_solution();
        let flat = |points: &[Vec2]| points.iter().flat_map(|p| [p.x, p.y]).collect::<Vec<f64>>();
        self.objects
            .iter()
            .filter_map(|object| {
                let points = if let Some(l) = solved.lines.get(&object.id) {
                    let unit = REACH / l.direction.length();
                    flat(&[l.at(l.min.max(-unit)), l.at(l.max.min(unit))])
                } else if let Some(c) = solved.circles.get(&object.id) {
                    flat(&metric.outline(c.center, c.radius, pixels_per_unit, tolerance_px)?)
                } else if let Some(curve) = solved.bisectors.get(&object.id) {
                    flat(curve)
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
                Some((object.id, points))
            })
            .collect()
    }

    /// How many units of distance one unit of the picture is worth between `low` and `high`, where that is least: 1 in a
    /// normed plane, and without bound towards the edge of a domain. It sets the step of the rings and the net.
    pub fn metric_density(&self, low: Vec2, high: Vec2) -> f64 {
        let Some(Metric::Hilbert { domain, forward }) = self.metric() else {
            return 1.0;
        };
        let middle = domain.middle();
        let nearest = Vec2::new(
            middle.x.max(low.x).min(high.x),
            middle.y.max(low.y).min(high.y),
        );
        let place = if domain.inside(nearest) {
            nearest
        } else {
            middle
        };
        let ways = (0..8).filter_map(|i| domain.ray(place, TAU * f64::from(i) / 8.0));
        ways.map(|(_, behind, ahead)| forward / ahead + (1.0 - forward) / behind)
            .sum::<f64>()
            / 8.0
    }

    /// The circles at equal steps about a point, or about the middle: the shape of distance. As polylines
    /// `[count, strength, x, y, ...]`, those that come into the part of the plane that is ruled; every other one is half a step
    /// on. `share` of the way out from the centre while they spread. Where they crowd they fade.
    pub fn metric_rings(&self, about: Option<ObjectId>, ruling: &Ruling, share: f64) -> Vec<f64> {
        let Some(metric) = self.metric() else {
            return Vec::new();
        };
        let center = about
            .and_then(|id| self.metric_positions().get(&id).copied())
            .filter(|p| metric.inside(*p))
            .unwrap_or_else(|| metric.middle());
        let half = 0.5 * ruling.step * share;
        // How near and how far the part ruled is.
        let around: Vec<Option<f64>> = ruling
            .border()
            .map(|p| metric.distance(center, p))
            .collect();
        let near = if ruling.holds(center) {
            0.0
        } else {
            let least = around.iter().flatten().copied().fold(f64::MAX, f64::min);
            // Between two places on the border it may be a little nearer.
            (least - 2.0 * ruling.step).max(0.0)
        };
        let far = around
            .iter()
            .map(|d| d.unwrap_or(f64::INFINITY))
            .fold(0.0, f64::max);
        let mut out = Vec::new();
        if half <= 0.0 || near == f64::MAX {
            return out;
        }
        let first = (near / half).floor().max(1.0);
        let rings = (0..MOST_RINGS)
            .map(|i| first + f64::from(i))
            .take_while(|k| k * half <= far);
        let own = |k: f64| if k % 2.0 == 0.0 { 1.0 } else { ruling.finer };
        match &metric {
            Metric::Norm(_) => {
                let strength = crowded(2.0 * half * ruling.pixels);
                for k in rings.filter(|k| own(*k) * strength > 0.0) {
                    if let Some(ring) = metric.outline(center, k * half, ruling.pixels, 0.5) {
                        push_run(&mut out, own(k) * strength, &ring);
                    }
                }
            }
            Metric::Hilbert { domain, forward } => {
                // They share their rays. A few more show how near one another they are in the part ruled.
                let Some(rays) = domain.rays(center, RING_RAYS, *forward) else {
                    return out;
                };
                let probes: Vec<_> = (0..PROBES)
                    .filter_map(|i| domain.ray(center, TAU * f64::from(i) / f64::from(PROBES)))
                    .collect();
                let reached = |k: f64| -> Vec<f64> {
                    probes
                        .iter()
                        .map(|(_, behind, ahead)| reach(*behind, *ahead, k * half, *forward))
                        .collect()
                };
                let mut before = reached(first - 1.0);
                for k in rings {
                    let now = reached(k);
                    let gaps = |all: bool| {
                        let seen = probes.iter().zip(before.iter().zip(&now));
                        seen.filter(|((u, ..), (_, t))| all || ruling.holds(center + *u * **t))
                            .map(|(_, (last, t))| t - last)
                            .fold((0.0, 0.0), |(sum, n), gap| (sum + gap, n + 1.0))
                    };
                    let (sum, count) = match gaps(false) {
                        (_, 0.0) => gaps(true),
                        some => some,
                    };
                    before = now;
                    let strength = crowded(2.0 * sum / count * ruling.pixels);
                    if strength == 0.0 && !out.is_empty() {
                        break;
                    }
                    if own(k) * strength > 0.0 {
                        let Some(ring) = ring(center, &rays, k * half, *forward) else {
                            break;
                        };
                        push_run(&mut out, own(k) * strength, &ring);
                    }
                }
            }
        }
        out
    }

    /// The net of a Hilbert geometry: the lines across its domain that follow one another at equal distances, in the form
    /// of [`Self::metric_rings`]. They crowd towards the edge, which is infinitely far away. Empty in a normed plane.
    pub fn metric_grid(&self, ruling: &Ruling) -> Vec<f64> {
        let Some(Metric::Hilbert { domain, forward }) = self.metric() else {
            return Vec::new();
        };
        let least = 0.5 * LEAST_GAP_PX / ruling.pixels;
        let (low, high) = (ruling.low, ruling.high);
        let mut out = Vec::new();
        for (n, part) in [
            (Vec2::new(1.0, 0.0), (low.x, high.x)),
            (Vec2::new(0.0, 1.0), (low.y, high.y)),
        ] {
            for (k, gap, a, b) in domain.net(n, part, 0.5 * ruling.step, least, forward) {
                let own = if k % 2 == 0 { 1.0 } else { ruling.finer };
                let strength = own * crowded(2.0 * gap * ruling.pixels);
                if strength > 0.0 {
                    push_run(&mut out, strength, &[a, b]);
                }
            }
        }
        out
    }

    /// The circle about `center` through `through`, as a closed polyline; empty where there is none.
    pub fn metric_circle_preview(
        &self,
        center: Vec2,
        through: Vec2,
        pixels_per_unit: f64,
    ) -> Vec<f64> {
        let Some(metric) = self.metric() else {
            return Vec::new();
        };
        metric
            .distance(center, through)
            .and_then(|r| metric.outline(center, r, pixels_per_unit, 0.25))
            .map_or_else(Vec::new, |ring| {
                ring.into_iter().flat_map(|p| [p.x, p.y]).collect()
            })
    }

    pub(crate) fn metric_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let Some(metric) = self.metric() else {
            return Vec::new();
        };
        let solved = self.metric_solution();
        let at = |id: &ObjectId| solved.points.get(id).copied();
        let index: HashMap<ObjectId, &GeometryObject> =
            self.objects.iter().map(|o| (o.id, o)).collect();
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let corners = |kind: Option<&ObjectKind>| -> Option<Vec<Vec2>> {
            match kind {
                Some(ObjectKind::Polygon { vertices }) => vertices.iter().map(at).collect(),
                _ => None,
            }
        };
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let mut dimension = None;
            let (value, anchor) = match (quantity, kind) {
                (Quantity::Distance, _) | (Quantity::Length, Some(ObjectKind::Segment { .. })) => {
                    let ends = match (quantity, kind) {
                        (Quantity::Distance, _) => {
                            targets.get(1).and_then(|b| at(&target).zip(at(b)))
                        }
                        (_, Some(ObjectKind::Segment { start, end })) => at(start).zip(at(end)),
                        _ => None,
                    };
                    match ends {
                        Some((a, b)) => {
                            dimension = self.flat_dimension(a, b, offset);
                            (metric.distance(a, b), Some((a + b) * 0.5))
                        }
                        None => (None, None),
                    }
                }
                (Quantity::Length, _) => match solved.circles.get(&target) {
                    Some(c) => {
                        let length = match &metric {
                            Metric::Norm(g) => Some(c.radius * g.circumference()),
                            Metric::Hilbert { .. } => metric
                                .outline(c.center, c.radius, 400.0, 0.05)
                                .and_then(|ring| {
                                    ring.windows(2)
                                        .map(|w| metric.distance(w[0], w[1]))
                                        .sum::<Option<f64>>()
                                }),
                        };
                        (length, Some(c.center))
                    }
                    None => (None, None),
                },
                (Quantity::Radius, _) => match solved.circles.get(&target) {
                    Some(c) => (Some(c.radius), Some(c.center)),
                    None => (None, None),
                },
                (Quantity::Perimeter, _) => match corners(kind) {
                    Some(c) => {
                        let n = c.len();
                        let sum: Option<f64> =
                            (0..n).map(|i| metric.distance(c[i], c[(i + 1) % n])).sum();
                        let middle = c.iter().fold(Vec2::ZERO, |s, p| s + *p) * (1.0 / n as f64);
                        (sum, Some(middle))
                    }
                    None => (None, None),
                },
                // The area of a normed plane is counted in coordinate units: a norm gives no other scale.
                (Quantity::Area, _) => match (&metric, kind) {
                    (Metric::Norm(g), Some(k)) if k.is_circle() => {
                        match solved.circles.get(&target) {
                            Some(c) => (Some(c.radius * c.radius * g.area()), Some(c.center)),
                            None => (None, None),
                        }
                    }
                    (Metric::Norm(_), _) => match corners(kind) {
                        Some(c) => {
                            let middle =
                                c.iter().fold(Vec2::ZERO, |s, p| s + *p) * (1.0 / c.len() as f64);
                            (Some(polygon_area(&c)), Some(middle))
                        }
                        None => (None, None),
                    },
                    _ => (None, None),
                },
                (Quantity::Slope, _) => match solved.lines.get(&target) {
                    Some(l) => {
                        let slope = l.direction.y / l.direction.x;
                        (
                            slope.is_finite().then_some(slope),
                            Some(l.at(0.5_f64.clamp(l.min, l.max))),
                        )
                    }
                    None => (None, None),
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Corners, DomainKind, GaugeKind};
    use crate::history::History;

    fn distance_of(c: &Construction, measure: ObjectId) -> f64 {
        c.metric_measurements(50.0)
            .into_iter()
            .find(|m| m.id == measure)
            .and_then(|m| m.value)
            .unwrap()
    }

    #[test]
    fn a_taxicab_circle_is_a_diamond_and_its_points_measure_its_radius() {
        let mut c = Construction::new_normed(GaugeConfig::lp(1.0)).unwrap();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let t = c.add_point(Vec2::new(1.0, 1.0)).unwrap();
        let circle = c.add_circle(o, t).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        assert!((distance_of(&c, radius) - 2.0).abs() < 1e-12);
        let curves = c.metric_curves(50.0, 0.25);
        let (_, ring) = curves.iter().find(|(id, _)| *id == circle).unwrap();
        for p in ring.chunks(2) {
            assert!((p[0].abs() + p[1].abs() - 2.0).abs() < 1e-9);
        }
        // A line through the centre meets it at the two corners on the x axis.
        let e = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let axis = c.add_line(o, e).unwrap();
        let left = c.add_intersection(axis, circle, 0).unwrap();
        let p = c.point_position(left).unwrap();
        assert!((p.x + 2.0).abs() < 1e-6 && p.y.abs() < 1e-6, "{p:?}");
    }

    #[test]
    fn a_circle_by_its_radius_and_a_segment_by_its_length_are_as_long_as_they_say() {
        let funk = DomainConfig {
            funk: true,
            ..DomainConfig::of(DomainKind::Triangle)
        };
        for mut c in [
            Construction::new_normed(GaugeConfig::lp(1.0)).unwrap(),
            Construction::new_normed(GaugeConfig::lp(0.3)).unwrap(),
            Construction::new_hilbert(DomainConfig::of(DomainKind::Square)).unwrap(),
            Construction::new_hilbert(funk).unwrap(),
        ] {
            let o = c.add_point(Vec2::new(0.1, 0.05)).unwrap();
            let circle = c.add_circle_radius(o, 0.7).unwrap();
            let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
            assert_eq!(distance_of(&c, radius), 0.7);
            let rim = c.add_point_on(circle, Vec2::new(0.3, 0.4)).unwrap();
            let end = c.add_offset(o, 0.7, 35.0).unwrap();
            let back = c.add_offset(o, -0.7, 35.0).unwrap();
            let far = |c: &mut Construction, p: ObjectId| {
                let m = c.add_measure(Quantity::Distance, vec![o, p]).unwrap();
                distance_of(c, m)
            };
            for p in [rim, end, back] {
                assert!((far(&mut c, p) - 0.7).abs() < 1e-9);
            }
            let at = |c: &Construction, p: ObjectId| c.point_position(p).unwrap();
            let way = at(&c, end) - at(&c, o);
            assert!((way.y.atan2(way.x).to_degrees() - 35.0).abs() < 1e-9);
            // Dragged, it turns about its start and stays as long as it was.
            c.move_point(end, Vec2::new(0.1, -0.3)).unwrap();
            let way = at(&c, end) - at(&c, o);
            assert!(way.x.abs() < 1e-9 && way.y < 0.0);
            assert!((far(&mut c, end) - 0.7).abs() < 1e-9);
        }
        // From outside the domain there is no way to go.
        let mut c = Construction::new_hilbert(DomainConfig::of(DomainKind::Square)).unwrap();
        let out = c.add_point(Vec2::new(9.0, 0.0)).unwrap();
        assert!(c.add_offset(out, 1.0, 0.0).is_err());
    }

    #[test]
    fn two_chebyshev_circles_meet_on_the_left_first() {
        let mut c = Construction::new_normed(GaugeConfig::lp(0.0)).unwrap();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let ta = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.5, 0.3)).unwrap();
        let tb = c.add_point(Vec2::new(2.5, 0.3)).unwrap();
        let (p, q) = (c.add_circle(a, ta).unwrap(), c.add_circle(b, tb).unwrap());
        let first = c.add_intersection(p, q, 0).unwrap();
        let second = c.add_intersection(p, q, 1).unwrap();
        let (f, s) = (
            c.point_position(first).unwrap(),
            c.point_position(second).unwrap(),
        );
        assert!(f.y > s.y);
        for x in [f, s] {
            assert!((x.x.abs().max(x.y.abs()) - 1.0).abs() < 1e-6);
            assert!(((x.x - 1.5).abs().max((x.y - 0.3).abs()) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn birkhoff_perpendicular_and_bisector_in_a_hexagonal_plane() {
        let hexagon = GaugeConfig {
            kind: GaugeKind::Hexagon,
            q: 0.0,
            corners: Corners::default(),
            wind: Vec2::ZERO,
        };
        let mut c = Construction::new_normed(hexagon).unwrap();
        let a = c.add_point(Vec2::new(-1.0, -0.2)).unwrap();
        let b = c.add_point(Vec2::new(1.3, 0.5)).unwrap();
        let bisector = c.add_perpendicular_bisector(a, b).unwrap();
        assert!(c.metric_curve_defined(bisector));
        let line = c.add_line(a, b).unwrap();
        let p = c.add_point(Vec2::new(0.2, 2.0)).unwrap();
        assert!(c.add_perpendicular(p, line).is_ok());
        // An angle has no meaning here.
        assert!(c.add_angle(a, p, b).is_err());
    }

    #[test]
    fn hilbert_geometry_measures_inside_its_domain_only() {
        let mut c = Construction::new_hilbert(DomainConfig::of(DomainKind::Disk)).unwrap();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        // In the disk it is the Klein model: 0.5 is artanh(0.5) away from the centre.
        assert!((distance_of(&c, d) - 0.5f64.atanh()).abs() < 1e-9);
        let m = c.add_midpoint(a, b).unwrap();
        let mid = c.point_position(m).unwrap();
        assert!((mid.x.atanh() - 0.5f64.atanh() / 2.0).abs() < 1e-9);
        let far = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        assert_eq!(c.metric_outside(), vec![far]);
        assert!(c.add_segment(a, far).is_err());
        let funk = DomainConfig {
            funk: true,
            ..DomainConfig::of(DomainKind::Triangle)
        };
        c.set_domain(funk).unwrap();
        assert!(c.metric_boundary().len() == 8);
    }

    #[test]
    fn both_planes_export_as_pictures() {
        let mut normed = Construction::new_normed(GaugeConfig::lp(0.0)).unwrap();
        let o = normed.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let t = normed.add_point(Vec2::new(1.0, 0.5)).unwrap();
        normed.add_circle(o, t).unwrap();
        let scene = crate::export::build_scene(&normed).unwrap();
        assert_eq!(scene.paths.len(), 1);
        assert!(scene.max.x >= 1.0 && scene.min.x <= -1.0);
        let mut hilbert = Construction::new_hilbert(DomainConfig::of(DomainKind::Square)).unwrap();
        let o = hilbert.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let t = hilbert.add_point(Vec2::new(0.3, 0.1)).unwrap();
        hilbert.add_circle(o, t).unwrap();
        // The domain and the circle.
        assert_eq!(crate::export::build_scene(&hilbert).unwrap().paths.len(), 2);
    }

    #[test]
    fn moving_p_keeps_the_lengths_drawn() {
        let mut c = Construction::new_normed(GaugeConfig::lp(1.0)).unwrap();
        let a = c.add_point(Vec2::new(-1.0, -1.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.5)).unwrap();
        c.add_segment(a, b).unwrap();
        let before =
            Gauge::Lp(1.0).distance(c.point_position(a).unwrap(), c.point_position(b).unwrap());
        let (after, loosened) = c
            .regauged_planned(GaugeConfig::lp(0.5), 1.0, &mut None)
            .unwrap();
        assert_eq!(loosened, 0);
        let now = Gauge::Lp(0.5).distance(
            after.point_position(a).unwrap(),
            after.point_position(b).unwrap(),
        );
        assert!((now - before).abs() < 1e-6, "{before} {now}");
        let text = after.to_json().unwrap();
        assert_eq!(Construction::from_json(&text).unwrap(), after);
    }

    /// The runs of `metric_rings` and `metric_grid`, each with its strength.
    fn runs(flat: &[f64]) -> Vec<(f64, Vec<Vec2>)> {
        let (mut out, mut i) = (Vec::new(), 0);
        while i < flat.len() {
            let end = i + 2 + 2 * flat[i] as usize;
            let places = flat[i + 2..end].as_chunks::<2>().0.iter();
            out.push((flat[i + 1], places.map(|p| Vec2::new(p[0], p[1])).collect()));
            i = end;
        }
        out
    }

    #[test]
    fn the_rings_are_circles_at_equal_steps() {
        let whole = Ruling {
            low: Vec2::new(-6.0, -4.0),
            high: Vec2::new(6.0, 4.0),
            step: 0.5,
            finer: 1.0,
            pixels: 300.0,
        };
        for mut c in [
            Construction::new_normed(GaugeConfig {
                kind: GaugeKind::Hexagon,
                ..GaugeConfig::lp(0.0)
            })
            .unwrap(),
            Construction::new_hilbert(DomainConfig::of(DomainKind::Square)).unwrap(),
        ] {
            let at = Vec2::new(0.2, -0.1);
            let p = c.add_point(at).unwrap();
            let metric = c.metric().unwrap();
            for (about, center) in [(Some(p), at), (None, Vec2::ZERO)] {
                let rings = runs(&c.metric_rings(about, &whole, 1.0));
                assert!(rings.len() > 5);
                for (k, (strength, ring)) in rings.iter().enumerate() {
                    assert!((0.0..=1.0).contains(strength));
                    let r = 0.25 * (k + 1) as f64;
                    for q in ring {
                        assert!((metric.distance(center, *q).unwrap() - r).abs() < 1e-7);
                    }
                }
                // Halfway out they are half as wide.
                let half = runs(&c.metric_rings(about, &whole, 0.5));
                assert!((metric.distance(center, half[1].1[0]).unwrap() - 0.25).abs() < 1e-9);
            }
        }
        assert!(Construction::new()
            .metric_rings(None, &whole, 1.0)
            .is_empty());
    }

    #[test]
    fn far_from_the_middle_the_plane_is_ruled_too() {
        // Far out in a normed plane, and a small part near the edge of a domain.
        let normed = Construction::new_normed(GaugeConfig::lp(1.0)).unwrap();
        let hilbert = Construction::new_hilbert(DomainConfig::of(DomainKind::Square)).unwrap();
        for (c, low, size, pixels) in [
            (normed, Vec2::new(5000.0, -300.0), 24.0, 50.0),
            (hilbert, Vec2::new(0.6, 0.35), 0.012, 1e5),
        ] {
            let high = low + Vec2::new(size, size * 0.6);
            let ruling = Ruling {
                low,
                high,
                step: 60.0 / pixels * c.metric_density(low, high),
                finer: 1.0,
                pixels,
            };
            let rings = runs(&c.metric_rings(None, &ruling, 1.0));
            let metric = c.metric().unwrap();
            // Some place of the part ruled lies between any two rings that follow one another.
            let radius = |ring: &Vec<Vec2>| metric.distance(metric.middle(), ring[0]).unwrap();
            let (first, last) = (radius(&rings[0].1), radius(&rings[rings.len() - 1].1));
            let there: Vec<f64> = ruling
                .border()
                .filter_map(|p| metric.distance(metric.middle(), p))
                .collect();
            let least = there.iter().copied().fold(f64::MAX, f64::min);
            let most = there.iter().copied().fold(0.0, f64::max);
            assert!(first < least + 0.5 * ruling.step && last > most - 0.5 * ruling.step);
            assert!(rings.len() < 200, "{}", rings.len());
            if c.is_hilbert() {
                let lines = runs(&c.metric_grid(&ruling));
                assert!((4..200).contains(&lines.len()), "{}", lines.len());
            }
        }
    }

    #[test]
    fn a_domain_changes_shape_on_the_way_in_one_step_and_in_no_file() {
        let mut c = Construction::new_hilbert(DomainConfig::of(DomainKind::Triangle)).unwrap();
        let mut h = History::new();
        let (a, b) = (Vec2::new(0.1, 0.2), Vec2::new(-0.2, -0.3));
        let from = c.metric().unwrap().distance(a, b).unwrap();
        let start = c.clone();
        let square = DomainConfig {
            funk: true,
            ..DomainConfig::of(DomainKind::Square)
        };
        let mut seen = vec![from];
        for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
            h.set_domain(&mut c, square, share).unwrap();
            seen.push(c.metric().unwrap().distance(a, b).unwrap());
            let file = c.to_json().unwrap();
            assert!(!file.contains("passing"));
            assert_eq!(
                Construction::from_json(&file).unwrap().geometry.domain,
                Some(square)
            );
        }
        assert!((seen[1] - from).abs() < 1e-12);
        let mut there = start.clone();
        there.set_domain(square).unwrap();
        assert_eq!(c, there);
        assert_eq!(h.undo_len(), 1);
        // Something else was done on the way: chosen again, it has arrived, and that is no step.
        h.begin_gesture();
        let disk = DomainConfig::of(DomainKind::Disk);
        h.set_domain(&mut c, disk, 0.4).unwrap();
        h.begin_gesture();
        h.set_domain(&mut c, disk, 0.5).unwrap();
        assert!(c.geometry.passing.is_none());
        assert_eq!(h.undo_len(), 2);
        h.undo(&mut c);
        // Undone on the way, the shape has arrived where it came from.
        h.begin_gesture();
        h.set_domain(&mut c, DomainConfig::of(DomainKind::Disk), 0.4)
            .unwrap();
        assert!(c.geometry.passing.is_some());
        h.undo(&mut c);
        assert_eq!(c, there);
        h.redo(&mut c);
        assert!(c.geometry.passing.is_none());
        h.undo(&mut c);
        h.undo(&mut c);
        assert_eq!(c, start);
    }

    #[test]
    fn a_wind_stays_when_the_norm_changes_and_there_and_back_take_different_times() {
        let mut c = Construction::new_normed(GaugeConfig::lp(0.5)).unwrap();
        let a = c.add_point(Vec2::new(-1.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let there = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let back = c.add_measure(Quantity::Distance, vec![b, a]).unwrap();
        let line = c.add_line(a, b).unwrap();
        let mut history = History::new();
        let middle = c.shape_handles().len() - 1;
        history.drag_shape(&mut c, middle, Vec2::new(0.5, 0.0));
        history.begin_gesture();
        // Three long at speed one, with half as much with it or against it.
        assert!((distance_of(&c, there) - 2.0).abs() < 1e-9);
        assert!((distance_of(&c, back) - 6.0).abs() < 1e-9);
        // The two are drawn on either side of the way.
        let beside = |id| {
            let measured = c.metric_measurements(50.0);
            let of = measured.iter().find(|m| m.id == id).unwrap();
            of.dimension.as_ref().unwrap().middle.y
        };
        assert!(beside(there) < -0.1 && beside(back) > 0.1);
        // The quickest way to the line leads straight at it through the air, which carries one on.
        for (from, foot) in [(Vec2::new(0.0, 2.0), 1.0), (Vec2::new(0.0, -2.0), 1.0)] {
            let mut c = c.clone();
            let p = c.add_point(from).unwrap();
            let way = c.add_perpendicular(p, line).unwrap();
            let x = c.add_intersection(way, line, 0).unwrap();
            assert!((c.metric_positions()[&x].x - foot).abs() < 1e-9);
        }
        // Another norm has the same wind, and as much of it as there is room for while the slider is far out.
        let wind = |c: &Construction| c.geometry.gauge.unwrap().wind;
        history
            .set_gauge(&mut c, GaugeConfig::lp(0.9), 1.0)
            .unwrap();
        history
            .set_gauge(&mut c, GaugeConfig::lp(1.0), 1.0)
            .unwrap();
        assert_eq!(wind(&c), Vec2::new(0.5, 0.0));
        history.begin_gesture();
        for share in [0.3, 0.7, 1.0] {
            history.still_air(&mut c, share).unwrap();
            c.validate().unwrap();
        }
        assert_eq!(c.geometry.gauge, Some(GaugeConfig::lp(1.0)));
        assert!(history.undo(&mut c));
        assert_eq!(wind(&c), Vec2::new(0.5, 0.0));
        assert!(history.undo(&mut c));
        assert!(history.undo(&mut c));
        assert_eq!(c.geometry.gauge, Some(GaugeConfig::lp(0.5)));
        // It is kept in a file, which without one looks as it did.
        let text = c.to_json().unwrap();
        assert!(!text.contains("wind"));
        assert!(history.redo(&mut c));
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.geometry, c.geometry);
        let strong = c.to_json().unwrap().replace("0.5,", "1.5,");
        assert!(Construction::from_json(&strong).is_err());
    }

    #[test]
    fn a_drag_of_the_shape_is_one_undo_step_and_leaves_the_points_alone() {
        for start in [
            Construction::new_normed(GaugeConfig {
                kind: GaugeKind::Hexagon,
                ..GaugeConfig::lp(0.0)
            }),
            Construction::new_hilbert(DomainConfig {
                funk: true,
                ..DomainConfig::of(DomainKind::Hexagon)
            }),
        ] {
            let mut c = start.unwrap();
            let a = c.add_point(Vec2::new(0.1, 0.1)).unwrap();
            let b = c.add_point(Vec2::new(-0.3, 0.2)).unwrap();
            c.add_circle(a, b).unwrap();
            let began = c.clone();
            let mut h = History::new();
            let from = c.shape_handles()[0].at;
            h.begin_gesture();
            // On over the line between its neighbours, where it is gone, and out again: the same corner all the way.
            for share in [0.9, 0.5, 0.1, 0.7, 1.2] {
                let at = h.drag_shape(&mut c, 0, from * share).unwrap();
                assert!((at - from * share).length() < 1e-12 || share < 0.6);
                assert_eq!(c.positions(), began.positions());
                c.validate().unwrap();
            }
            assert_eq!(h.undo_len(), 1);
            assert_eq!(c.shape_handles()[0].at, from * 1.2);
            assert_eq!(c.geometry.domain.is_some_and(|d| d.funk), c.is_hilbert());
            let after = c.clone();
            h.undo(&mut c);
            assert_eq!(c, began);
            h.redo(&mut c);
            assert_eq!(c, after);
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
            // The next drag is another step.
            h.begin_gesture();
            assert!(h.drag_shape(&mut c, 99, from).is_none());
            h.drag_shape(&mut c, 1, from).unwrap();
            assert_eq!(h.undo_len(), 2);
        }
    }

    #[test]
    fn a_norm_on_its_way_to_another_keeps_the_lengths_drawn() {
        let mut c = Construction::new_normed(GaugeConfig::lp(1.0)).unwrap();
        let a = c.add_point(Vec2::ZERO).unwrap();
        let b = c.add_point(Vec2::new(1.0, 2.0)).unwrap();
        c.add_segment(a, b).unwrap();
        let length = |c: &Construction| {
            let at = |id| c.point_position(id).unwrap();
            c.metric().unwrap().distance(at(a), at(b)).unwrap()
        };
        let was = length(&c);
        let hexagon = GaugeConfig {
            kind: GaugeKind::Hexagon,
            ..GaugeConfig::lp(0.0)
        };
        let mut h = History::new();
        for share in [0.0, 0.5, 1.0] {
            h.set_gauge(&mut c, hexagon, share).unwrap();
            assert!((length(&c) - was).abs() < 1e-6, "{share}");
        }
        assert_eq!(h.undo_len(), 1);
        assert!(c.geometry.passing.is_none());
    }
}
