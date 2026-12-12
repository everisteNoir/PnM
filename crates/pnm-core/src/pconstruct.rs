//! Constructions in a projective document.
//!
//! The plane is the real projective plane; every point is stored and computed as a homogeneous triple
//! ([`HPoint`]) and every line as another ([`HLine`]), so a point at infinity is as good as any other and two
//! parallel lines meet in one. Incidence is all there is: there is no distance, angle, circle or order, so a
//! projective document holds points, lines (the join of two points), intersections (the meet of two lines),
//! points on a line, the point at infinity of a line, harmonic conjugates, images under the projectivity fixed
//! by four pairs of points, the cross-ratio of four collinear points, conics through five points and the
//! pole and polar of a point or a line with respect to a conic. Ellipse, parabola and hyperbola are one
//! curve here, told apart only by how the chart sees it.
//!
//! The canvas shows an affine chart, `(x : y : 1)`. A free point is always placed in the chart, so it is a
//! finite `Point`; a derived point may land at infinity. Such a point has no chart position, so its position
//! is reported as its direction at [`INFINITE_REACH`] from the origin, which no view reaches and which the
//! renderer takes as the sign to draw it on the rim of the view. The exact triple is what dependent
//! objects use, so nothing is lost by this.
//!
//! A line is drawn as the straight line of the chart through its two points. The line at infinity (the join
//! of two points at infinity) exists and can be intersected, but has no chart image and is not drawn.

use crate::conic::Conic;
use crate::geometry::GeometryFamily;
use crate::measure::{Measurement, DIMENSION_OFFSET_PX};
use crate::projective::{HConic, HLine, HPoint, Matrix3};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, StraightGeometry, Vec2,
};
use std::collections::{BTreeMap, HashMap};

/// How far from the origin a point at infinity is reported. The frontend takes a position this far out
/// as "at infinity" (its own copy of this number lives in `renderer.ts`).
pub const INFINITE_REACH: f64 = 1.0e8;

/// Where a line runs in the chart: `origin + t * direction`.
#[derive(Debug, Clone, Copy)]
struct Frame {
    origin: Vec2,
    direction: Vec2,
}

/// Everything a projective document evaluates to, computed in ID order.
#[derive(Default)]
struct Solution {
    points: HashMap<ObjectId, HPoint>,
    lines: HashMap<ObjectId, HLine>,
    frames: HashMap<ObjectId, Frame>,
    conics: HashMap<ObjectId, HConic>,
}

/// How far from the centre of the chart a click on the sphere model may land: a click closer to the equator than
/// this would be a point too far out to place (the equator itself is the line at infinity).
const SPHERE_CLICK_REACH: f64 = 1.0e3;

/// Where the line `a x + b y + c z = 0` runs in the chart; none for the line at infinity.
fn frame_of_line(line: HLine) -> Option<Frame> {
    let [a, b, c] = line.coords();
    let n2 = a * a + b * b;
    (!line.is_at_infinity() && n2 > 0.0).then(|| {
        let n = n2.sqrt();
        Frame {
            origin: Vec2::new(-a * c / n2, -b * c / n2),
            direction: Vec2::new(b / n, -a / n),
        }
    })
}

/// The conic's chart curve, which the drawing and the sliding of points on it use; none when the chart
/// has no proper conic to show.
fn chart_conic(conic: HConic) -> Option<Conic> {
    Conic::from_coefficients(conic.chart_coefficients())
}

/// The points where a conic meets a line, ordered along the line (a point at infinity last).
fn conic_meets(conic: HConic, frame: Option<Frame>) -> Option<[HPoint; 2]> {
    let (p0, p1, along) = match frame {
        Some(f) => (
            HPoint::from_affine(f.origin).ok()?,
            HPoint::at_infinity(f.direction.x, f.direction.y).ok()?,
            Some(f),
        ),
        None => (
            HPoint::at_infinity(1.0, 0.0).ok()?,
            HPoint::at_infinity(0.0, 1.0).ok()?,
            None,
        ),
    };
    let weights = conic.meet_weights(p0, p1)?;
    let [x0, x1] = [p0.coords(), p1.coords()];
    let mut found = Vec::with_capacity(2);
    for (s, t) in weights {
        let at = HPoint::new(
            s * x0[0] + t * x1[0],
            s * x0[1] + t * x1[1],
            s * x0[2] + t * x1[2],
        )
        .ok()?;
        let order = match (along, at.to_affine()) {
            (Some(f), Some(p)) => {
                let d = p - f.origin;
                (d.x * f.direction.x + d.y * f.direction.y)
                    / (f.direction.x * f.direction.x + f.direction.y * f.direction.y)
            }
            (Some(_), None) => f64::INFINITY,
            (None, _) => at.coords()[0] + 1e-3 * at.coords()[1],
        };
        found.push((order, at));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some([found[0].1, found[1].1])
}

/// The chart position of a point; one at infinity (or beyond [`INFINITE_REACH`]) is put at that distance
/// along its direction.
fn display(p: HPoint) -> Vec2 {
    if let Some(at) = p.to_affine().filter(|at| at.length() <= INFINITE_REACH) {
        return at;
    }
    let [x, y, _] = p.coords();
    let length = x.hypot(y);
    Vec2::new(x / length, y / length) * INFINITE_REACH
}

/// The unit direction of a point at infinity.
fn direction_of(p: HPoint) -> Option<Vec2> {
    let [x, y, _] = p.coords();
    let length = x.hypot(y);
    (length > 0.0).then(|| Vec2::new(x / length, y / length))
}

/// Where the line through two points runs in the chart; none when both are at infinity.
fn frame_of(a: HPoint, b: HPoint) -> Option<Frame> {
    match (a.to_affine(), b.to_affine()) {
        (Some(from), Some(to)) => {
            let direction = to - from;
            (direction.length() > 0.0).then_some(Frame {
                origin: from,
                direction,
            })
        }
        (Some(origin), None) => Some(Frame {
            origin,
            direction: direction_of(b)?,
        }),
        (None, Some(origin)) => Some(Frame {
            origin,
            direction: direction_of(a)?,
        }),
        (None, None) => None,
    }
}

impl Solution {
    fn four(&self, ids: &[ObjectId]) -> Option<[HPoint; 4]> {
        let [a, b, c, d] = ids else {
            return None;
        };
        Some([
            *self.points.get(a)?,
            *self.points.get(b)?,
            *self.points.get(c)?,
            *self.points.get(d)?,
        ])
    }

    /// The meet of two lines, or the `index`-th meet of a line and a conic.
    fn meet(&self, first: ObjectId, second: ObjectId, index: u8) -> Option<HPoint> {
        for (line, conic) in [(first, second), (second, first)] {
            if let (Some(_), Some(c)) = (self.lines.get(&line), self.conics.get(&conic)) {
                let found = conic_meets(*c, self.frames.get(&line).copied())?;
                // A tangent touches the conic once: its second meet is the first again, not another point.
                if index == 1 && found[0].same_as(found[1]) {
                    return None;
                }
                return found.get(usize::from(index)).copied();
            }
        }
        match (self.lines.get(&first), self.lines.get(&second)) {
            (Some(a), Some(b)) if index == 0 => a.meet(*b).ok(),
            _ => None,
        }
    }

    fn solve(construction: &Construction) -> Self {
        let mut ordered: Vec<&GeometryObject> = construction.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut solved = Self::default();
        for object in ordered {
            let found: Option<HPoint> = match &object.kind {
                ObjectKind::Point { position } => HPoint::from_affine(*position).ok(),
                ObjectKind::Line { start, end } => {
                    if let (Some(a), Some(b)) = (solved.points.get(start), solved.points.get(end)) {
                        if let Ok(line) = a.join(*b) {
                            solved.lines.insert(object.id, line);
                            if let Some(frame) = frame_of(*a, *b) {
                                solved.frames.insert(object.id, frame);
                            }
                        }
                    }
                    None
                }
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                } => solved.meet(*first, *second, *index),
                ObjectKind::PointOn { curve, parameter } => {
                    if let Some(conic) = solved.conics.get(curve).copied().and_then(chart_conic) {
                        HPoint::from_affine(conic.point(*parameter)).ok()
                    } else {
                        solved.frames.get(curve).and_then(|frame| {
                            HPoint::from_affine(frame.origin + frame.direction * *parameter).ok()
                        })
                    }
                }
                ObjectKind::ConicFive { points } => {
                    let found: Option<Vec<HPoint>> = points
                        .iter()
                        .map(|id| solved.points.get(id).copied())
                        .collect();
                    if let Some(conic) = found
                        .and_then(|p| <[HPoint; 5]>::try_from(p).ok())
                        .and_then(|p| HConic::through(p).ok())
                        .filter(|conic| chart_conic(*conic).is_some())
                    {
                        solved.conics.insert(object.id, conic);
                    }
                    None
                }
                ObjectKind::ConicPolar { point, conic } => {
                    if let (Some(point), Some(conic)) =
                        (solved.points.get(point), solved.conics.get(conic))
                    {
                        if let Ok(line) = conic.polar(*point) {
                            solved.lines.insert(object.id, line);
                            if let Some(frame) = frame_of_line(line) {
                                solved.frames.insert(object.id, frame);
                            }
                        }
                    }
                    None
                }
                ObjectKind::ConicPole { line, conic } => {
                    match (solved.lines.get(line), solved.conics.get(conic)) {
                        (Some(line), Some(conic)) => conic.pole(*line).ok(),
                        _ => None,
                    }
                }
                ObjectKind::PointAtInfinity { of } => solved
                    .lines
                    .get(of)
                    .and_then(|line| HLine::at_infinity().meet(*line).ok()),
                ObjectKind::HarmonicConjugate { a, b, c } => {
                    match (
                        solved.points.get(a),
                        solved.points.get(b),
                        solved.points.get(c),
                    ) {
                        (Some(a), Some(b), Some(c)) => a.harmonic_conjugate(*b, *c).ok(),
                        _ => None,
                    }
                }
                ObjectKind::ProjectiveImage { point, from, to } => {
                    match (solved.points.get(point), solved.four(from), solved.four(to)) {
                        (Some(point), Some(from), Some(to)) => {
                            Matrix3::taking(from, to).and_then(|h| h.apply(*point)).ok()
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(point) = found {
                solved.points.insert(object.id, point);
            }
        }
        solved
    }
}

impl Construction {
    pub(crate) fn is_projective(&self) -> bool {
        self.geometry.family == GeometryFamily::Projective
    }

    /// An empty projective document: the real projective plane, shown in an affine chart.
    pub fn new_projective() -> Self {
        let mut c = Self::new();
        c.geometry = crate::geometry::GeometryConfig::new(GeometryFamily::Projective);
        c
    }

    pub(crate) fn projective_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::PointAtInfinity { .. }
                | ObjectKind::HarmonicConjugate { .. }
                | ObjectKind::ProjectiveImage { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::ConicPolar { .. }
                | ObjectKind::ConicPole { .. }
                | ObjectKind::Measure { .. }
        )
    }

    pub(crate) fn validate_projective(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in projective geometry"
            )))
        };
        if !self.constraints.is_empty() {
            return unsupported("constraints");
        }
        if !self.space.is_empty() || !self.solids.is_empty() {
            return unsupported("3D objects");
        }
        if self
            .objects
            .iter()
            .any(|object| !Self::projective_kind_supported(&object.kind))
        {
            return unsupported("some of these objects");
        }
        Ok(())
    }

    /// The chart position of every defined point (see the module notes for points at infinity), in ID order.
    pub(crate) fn projective_positions(&self) -> HashMap<ObjectId, Vec2> {
        Solution::solve(self)
            .points
            .into_iter()
            .map(|(id, p)| (id, display(p)))
            .collect()
    }

    /// Every line that has a chart image, as the straight object it is drawn as.
    pub(crate) fn projective_straights(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        Solution::solve(self)
            .frames
            .into_iter()
            .map(|(id, frame)| {
                (
                    id,
                    StraightGeometry {
                        origin: frame.origin,
                        direction: frame.direction,
                        min: f64::NEG_INFINITY,
                        max: f64::INFINITY,
                    },
                )
            })
            .collect()
    }

    /// The conics of the document as the chart curves they are drawn as (a hyperbola has both its branches).
    pub(crate) fn projective_conics(&self) -> BTreeMap<ObjectId, Vec<Vec2>> {
        Solution::solve(self)
            .conics
            .into_iter()
            .filter_map(|(id, conic)| Some((id, chart_conic(conic)?.samples())))
            .collect()
    }

    /// Whether `id` is a line with a defined join (the line at infinity counts) or a conic.
    pub(crate) fn projective_curve_defined(&self, id: ObjectId) -> bool {
        let solved = Solution::solve(self);
        solved.lines.contains_key(&id) || solved.conics.contains_key(&id)
    }

    /// Whether the geometry of the object `id` exists with the current points. Other kinds always do.
    pub(crate) fn projective_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let solved = Solution::solve(self);
        match &object.kind {
            ObjectKind::Line { .. } | ObjectKind::ConicPolar { .. } => {
                solved.lines.contains_key(&id)
            }
            ObjectKind::ConicFive { .. } => solved.conics.contains_key(&id),
            kind if kind.is_point() => solved.points.contains_key(&id),
            _ => true,
        }
    }

    /// Whether the two curves have an `index`-th common point (two different lines meet in one; a line
    /// meets a conic in up to two).
    pub(crate) fn projective_curves_meet(
        &self,
        first: ObjectId,
        second: ObjectId,
        index: u8,
    ) -> bool {
        Solution::solve(self).meet(first, second, index).is_some()
    }

    /// The parameter of the point of the line `curve` nearest to `near`: where a point placed or dragged
    /// there goes. A line at infinity has none.
    pub(crate) fn projective_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let solved = Solution::solve(self);
        if let Some(conic) = solved.conics.get(&curve).copied().and_then(chart_conic) {
            return Some(conic.nearest_param(near));
        }
        let frame = solved.frames.get(&curve).copied()?;
        let along = (near - frame.origin).x * frame.direction.x
            + (near - frame.origin).y * frame.direction.y;
        let t =
            along / (frame.direction.x * frame.direction.x + frame.direction.y * frame.direction.y);
        t.is_finite().then_some(t)
    }

    /// Value and label position of every measurement of a projective document (cross-ratios).
    pub(crate) fn projective_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        // The label stands a little above the targets so it does not cover their own labels.
        let lift = Vec2::new(
            0.0,
            DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE),
        );
        let solved = Solution::solve(self);
        self.objects
            .iter()
            .filter_map(|object| {
                let ObjectKind::Measure { targets, .. } = &object.kind else {
                    return None;
                };
                let points: Option<Vec<HPoint>> = targets
                    .iter()
                    .map(|id| solved.points.get(id).copied())
                    .collect();
                let value = points
                    .as_deref()
                    .and_then(|p| <&[HPoint; 4]>::try_from(p).ok())
                    .and_then(|[a, b, c, d]| a.cross_ratio(*b, *c, *d).ok());
                // The label stands at the middle of the targets that are in the chart.
                let finite: Vec<Vec2> = points
                    .iter()
                    .flatten()
                    .filter_map(|p| p.to_affine())
                    .collect();
                let anchor = finite.iter().fold(Vec2::ZERO, |sum, p| sum + *p)
                    * (1.0 / finite.len().max(1) as f64)
                    + lift;
                Some(Measurement {
                    id: object.id,
                    value: value.filter(|v| v.is_finite()),
                    anchor,
                    dimension: None,
                })
            })
            .collect()
    }

    /// The point at infinity of a line: its direction.
    pub fn add_point_at_infinity(&mut self, of: ObjectId) -> Result<ObjectId, GeometryError> {
        self.expect_projective()?;
        if !self
            .get(of)
            .ok_or(GeometryError::UnknownObject(of))?
            .kind
            .is_straight()
        {
            return Err(GeometryError::ExpectedStraight(of));
        }
        self.push_derived_point(ObjectKind::PointAtInfinity { of })
    }

    /// The point `d` on the line `ab` with cross-ratio `(a, b; c, d) = -1`; `c` must be on that line.
    pub fn add_harmonic_conjugate(
        &mut self,
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.expect_projective()?;
        for id in [a, b, c] {
            self.expect_point(id)?;
        }
        if a == b {
            return Err(GeometryError::IdenticalPoints);
        }
        self.push_derived_point(ObjectKind::HarmonicConjugate { a, b, c })
    }

    /// The chart position of the point of the sphere model in direction `(x, y, z)`: a point of the projective
    /// plane is a pair of opposite points of the sphere, so both give the same one. Nothing for the equator
    /// (the line at infinity) and a click too near it.
    pub fn sphere_click_to_chart(x: f64, y: f64, z: f64) -> Option<(f64, f64)> {
        let length = (x * x + y * y + z * z).sqrt();
        if !length.is_finite() || length <= 0.0 || (z / length).abs() * SPHERE_CLICK_REACH < 1.0 {
            return None;
        }
        Some((x / z, y / z))
    }

    /// The projective document as 3D items on the unit sphere, the model in which a point is a pair of
    /// opposite points and a line a great circle: the chart is the upper hemisphere seen from the centre and
    /// the equator is the line at infinity. It is a view of the document, which is still built in the chart.
    pub fn projective_items(&self) -> Vec<crate::space::Item> {
        use crate::space::{Item, Vec3};
        let solved = Solution::solve(self);
        let sphere = |v: [f64; 3]| Vec3::new(v[0], v[1], v[2]);
        let negated = |v: [f64; 3]| Vec3::new(-v[0], -v[1], -v[2]);
        let ring = |u: [f64; 3], v: [f64; 3]| -> Vec<Vec3> {
            (0..=120)
                .map(|i| {
                    let t = std::f64::consts::TAU * i as f64 / 120.0;
                    let (c, s) = (t.cos(), t.sin());
                    Vec3::new(
                        c * u[0] + s * v[0],
                        c * u[1] + s * v[1],
                        c * u[2] + s * v[2],
                    )
                })
                .collect()
        };
        let mut out = Vec::new();
        // Meridians every 30° and the parallels between them; the equator is drawn on its own.
        let mut graticule = Vec::new();
        for k in 0..6 {
            let lon = std::f64::consts::PI * k as f64 / 6.0;
            graticule.push(ring([lon.cos(), lon.sin(), 0.0], [0.0, 0.0, 1.0]));
        }
        for k in [-2.0, -1.0, 1.0, 2.0] {
            let lat = std::f64::consts::FRAC_PI_2 * k / 3.0;
            let mut parallel = ring([lat.cos(), 0.0, 0.0], [0.0, lat.cos(), 0.0]);
            for p in &mut parallel {
                p.z = lat.sin();
            }
            graticule.push(parallel);
        }
        let mut grid = Item::polyline(None, graticule);
        grid.opacity = 0.22;
        grid.color = Some("#8aa0b8".into());
        out.push(grid);
        // The line at infinity: the equator, whether or not a line of the document is on it.
        let mut equator = Item::polyline(
            Some("line at infinity".into()),
            vec![ring([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])],
        );
        equator.opacity = 0.5;
        equator.color = Some("#d9a441".into());
        out.push(equator);
        for object in &self.objects {
            if object.hidden {
                continue;
            }
            let runs: Option<Vec<Vec<Vec3>>> = match &object.kind {
                ObjectKind::Line { .. } | ObjectKind::ConicPolar { .. } => {
                    solved.lines.get(&object.id).map(|line| {
                        let n = line.coords();
                        // Two unit vectors perpendicular to the normal span the great circle.
                        let helper = if n[0].abs() < 0.9 {
                            [1.0, 0.0, 0.0]
                        } else {
                            [0.0, 1.0, 0.0]
                        };
                        let cross = |a: [f64; 3], b: [f64; 3]| {
                            [
                                a[1] * b[2] - a[2] * b[1],
                                a[2] * b[0] - a[0] * b[2],
                                a[0] * b[1] - a[1] * b[0],
                            ]
                        };
                        let unit = |a: [f64; 3]| {
                            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
                            [a[0] / l, a[1] / l, a[2] / l]
                        };
                        let u = unit(cross(n, helper));
                        let v = unit(cross(n, u));
                        vec![ring(u, v)]
                    })
                }
                ObjectKind::ConicFive { .. } => solved
                    .conics
                    .get(&object.id)
                    .and_then(|conic| conic.on_sphere(240))
                    .map(|curve| {
                        let close = |mut run: Vec<Vec3>| {
                            run.push(run[0]);
                            run
                        };
                        vec![
                            close(curve.iter().map(|p| sphere(*p)).collect()),
                            close(curve.iter().map(|p| negated(*p)).collect()),
                        ]
                    }),
                _ => None,
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            let opacity = object.style.as_ref().and_then(|s| s.opacity);
            if let Some(runs) = runs {
                let mut item = Item::polyline(None, runs);
                item.id = Some(object.id.0);
                item.color = color;
                if let Some(opacity) = opacity {
                    item.opacity = opacity;
                }
                out.push(item);
            } else if let Some(p) = solved.points.get(&object.id) {
                // The two opposite points of the sphere are one point of the plane.
                for v in [sphere(p.coords()), negated(p.coords())] {
                    let mut point = Item::point(Some(format!("P{}", object.id.0)), v);
                    point.label = object.label.clone().or(point.label);
                    point.id = Some(object.id.0);
                    point.color = color.clone();
                    if let Some(opacity) = opacity {
                        point.opacity = opacity;
                    }
                    out.push(point);
                }
            }
        }
        out
    }

    /// The polar line of `point` with respect to `conic`: the tangent when the point is on the conic.
    pub fn add_conic_polar(
        &mut self,
        point: ObjectId,
        conic: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.expect_projective()?;
        self.expect_point(point)?;
        self.expect_conic(conic)?;
        self.push_object(ObjectKind::ConicPolar { point, conic })
    }

    /// The pole of `line` with respect to `conic`.
    pub fn add_conic_pole(
        &mut self,
        line: ObjectId,
        conic: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.expect_projective()?;
        if !self
            .get(line)
            .ok_or(GeometryError::UnknownObject(line))?
            .kind
            .is_straight()
        {
            return Err(GeometryError::ExpectedStraight(line));
        }
        self.expect_conic(conic)?;
        self.push_derived_point(ObjectKind::ConicPole { line, conic })
    }

    fn expect_conic(&self, id: ObjectId) -> Result<(), GeometryError> {
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        if matches!(object.kind, ObjectKind::ConicFive { .. }) {
            Ok(())
        } else {
            Err(GeometryError::ExpectedCurve(id))
        }
    }

    /// The image of `point` under the projectivity that takes the four points `from` to the four points
    /// `to`, in order; neither four may have three collinear points.
    pub fn add_projective_image(
        &mut self,
        point: ObjectId,
        from: Vec<ObjectId>,
        to: Vec<ObjectId>,
    ) -> Result<ObjectId, GeometryError> {
        self.expect_projective()?;
        if from.len() != 4 || to.len() != 4 {
            return Err(GeometryError::InvalidProject(
                "a projectivity needs four points and their four images".into(),
            ));
        }
        for id in std::iter::once(&point).chain(&from).chain(&to) {
            self.expect_point(*id)?;
        }
        self.push_derived_point(ObjectKind::ProjectiveImage { point, from, to })
    }

    fn expect_projective(&self) -> Result<(), GeometryError> {
        if self.is_projective() {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "this exists only in projective geometry".into(),
            ))
        }
    }

    fn expect_point(&self, id: ObjectId) -> Result<(), GeometryError> {
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        if object.kind.is_point() {
            Ok(())
        } else {
            Err(GeometryError::ExpectedPoint(id))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Quantity;

    fn doc() -> Construction {
        Construction::new_projective()
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    #[test]
    fn two_points_join_in_a_line_and_two_lines_meet_in_a_point() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 2.0, 2.0));
        let (p, q) = (point(&mut c, 0.0, 2.0), point(&mut c, 2.0, 0.0));
        let (l1, l2) = (c.add_line(a, b).unwrap(), c.add_line(p, q).unwrap());
        let x = c.add_intersection(l1, l2, 0).unwrap();
        let at = c.positions()[&x];
        assert!((at.x - 1.0).abs() < 1e-9 && (at.y - 1.0).abs() < 1e-9);
        assert_eq!(c.straight_geometries().len(), 2);
    }

    #[test]
    fn parallel_lines_meet_at_a_point_at_infinity() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.0));
        let (p, q) = (point(&mut c, 0.0, 1.0), point(&mut c, 1.0, 1.0));
        let (l1, l2) = (c.add_line(a, b).unwrap(), c.add_line(p, q).unwrap());
        let x = c.add_intersection(l1, l2, 0).unwrap();
        let at = c.positions()[&x];
        assert!((at.length() - INFINITE_REACH).abs() < 1.0, "{at:?}");
        assert!(
            at.y.abs() < 1e-6 * at.x.abs(),
            "in the direction of the lines"
        );
        // Moving a point so the lines tilt brings the meeting point back into the chart.
        c.move_point(q, Vec2::new(1.0, 2.0)).unwrap();
        let at = c.positions()[&x];
        assert!(at.length() < 1e3, "{at:?}");
    }

    #[test]
    fn a_point_at_infinity_joins_with_a_finite_point_to_a_line_of_that_direction() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 1.0));
        let line = c.add_line(a, b).unwrap();
        let infinity = c.add_point_at_infinity(line).unwrap();
        let through = point(&mut c, 3.0, 0.0);
        let parallel = c.add_line(through, infinity).unwrap();
        let g = c.straight_geometries()[&parallel];
        assert!((g.origin.x - 3.0).abs() < 1e-12 && g.origin.y.abs() < 1e-12);
        // Parallel to y = x.
        assert!((g.direction.x - g.direction.y).abs() < 1e-9);
        // Two points at infinity span the line at infinity: defined, but with no chart image.
        let other = point(&mut c, 0.0, 1.0);
        let beyond = point_pair(&mut c, other);
        let second = c.add_line(other, beyond).unwrap();
        let second_infinity = c.add_point_at_infinity(second).unwrap();
        let at_infinity = c.add_line(infinity, second_infinity).unwrap();
        assert!(!c.straight_geometries().contains_key(&at_infinity));
        assert!(c.projective_curve_defined(at_infinity));
    }

    fn point_pair(c: &mut Construction, near: ObjectId) -> ObjectId {
        let at = c.positions()[&near];
        c.add_point(Vec2::new(at.x + 2.0, at.y + 1.0)).unwrap()
    }

    #[test]
    fn a_point_on_a_line_slides_along_it_and_follows_the_line() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 4.0, 0.0));
        let line = c.add_line(a, b).unwrap();
        let on = c.add_point_on(line, Vec2::new(1.0, 5.0)).unwrap();
        assert!((c.positions()[&on].x - 1.0).abs() < 1e-9);
        assert!(c.positions()[&on].y.abs() < 1e-9);
        c.move_point(on, Vec2::new(-3.0, 1.0)).unwrap();
        assert!((c.positions()[&on].x + 3.0).abs() < 1e-9);
        // Tilting the line carries the point with it: it keeps its place along the line.
        c.move_point(b, Vec2::new(4.0, 4.0)).unwrap();
        let moved = c.positions()[&on];
        assert!(
            (moved.x + 3.0).abs() < 1e-9 && (moved.y + 3.0).abs() < 1e-9,
            "{moved:?}"
        );
    }

    #[test]
    fn the_harmonic_conjugate_follows_its_points_and_is_undefined_off_the_line() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 4.0, 0.0));
        let line = c.add_line(a, b).unwrap();
        let on = c.add_point_on(line, Vec2::new(1.0, 0.0)).unwrap();
        let conjugate = c.add_harmonic_conjugate(a, b, on).unwrap();
        // 0 and 4 with 1 give 4 / 3 · ... : (a, b; c, d) = -1 with c = 1 gives d = 8 / 3... check by ratio.
        let d = c.positions()[&conjugate];
        let ratio = ((1.0 - 0.0) * (d.x - 4.0)) / ((1.0 - 4.0) * (d.x - 0.0));
        assert!((ratio + 1.0).abs() < 1e-9, "{d:?}");
        // The midpoint's conjugate is the point at infinity.
        c.move_point(on, Vec2::new(2.0, 0.0)).unwrap();
        assert!((c.positions()[&conjugate].length() - INFINITE_REACH).abs() < 1.0);
        // A point off the line has no conjugate.
        let off = point(&mut c, 1.0, 1.0);
        assert!(c.add_harmonic_conjugate(a, b, off).is_err());
        assert_eq!(c.objects().len(), 6, "a refused point is not kept");
    }

    #[test]
    fn the_cross_ratio_is_measured_in_rust_and_follows_the_points() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.0));
        let line = c.add_line(a, b).unwrap();
        let p = c.add_point_on(line, Vec2::new(2.0, 0.0)).unwrap();
        let q = c.add_point_on(line, Vec2::new(3.0, 0.0)).unwrap();
        let id = c
            .add_measure(Quantity::CrossRatio, vec![a, b, p, q])
            .unwrap();
        let value = c
            .measurements(50.0)
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .value;
        // (0, 1; 2, 3) = (2 · 2) / (1 · 3).
        assert!((value.unwrap() - 4.0 / 3.0).abs() < 1e-9);
        c.move_point(q, Vec2::new(5.0, 0.0)).unwrap();
        let value = c
            .measurements(50.0)
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .value;
        assert!((value.unwrap() - 2.0 * 4.0 / (1.0 * 5.0)).abs() < 1e-9);
        // A measurement of the wrong shape, or of points off the line, is refused and leaves nothing behind.
        assert!(c.add_measure(Quantity::CrossRatio, vec![a, b, p]).is_err());
        let off = point(&mut c, 5.0, 5.0);
        let before = c.objects().len();
        assert!(c
            .add_measure(Quantity::CrossRatio, vec![a, b, p, off])
            .is_err());
        assert_eq!(c.objects().len(), before);
        assert!(c.add_measure(Quantity::Distance, vec![a, b]).is_err());
    }

    #[test]
    fn the_image_under_four_pairs_of_points_moves_with_every_one_of_them() {
        let mut c = doc();
        let from: Vec<_> = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .iter()
            .map(|(x, y)| point(&mut c, *x, *y))
            .collect();
        let to: Vec<_> = [(0.0, 0.0), (2.0, 0.0), (3.0, 2.0), (0.0, 1.0)]
            .iter()
            .map(|(x, y)| point(&mut c, *x, *y))
            .collect();
        let subject = point(&mut c, 1.0, 0.0);
        let image = c
            .add_projective_image(subject, from.clone(), to.clone())
            .unwrap();
        let at = c.positions()[&image];
        assert!((at.x - 2.0).abs() < 1e-9 && at.y.abs() < 1e-9, "{at:?}");
        c.move_point(to[1], Vec2::new(5.0, 0.0)).unwrap();
        assert!((c.positions()[&image].x - 5.0).abs() < 1e-9);
        // Three collinear source points have no transformation.
        let line_point = point(&mut c, 2.0, 0.0);
        let bad = vec![from[0], from[1], line_point, from[3]];
        assert!(c.add_projective_image(subject, bad, to.clone()).is_err());
        assert!(c
            .add_projective_image(subject, from[..3].to_vec(), to)
            .is_err());
    }

    #[test]
    fn deleting_a_point_takes_its_lines_and_measures_with_it() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.0));
        let line = c.add_line(a, b).unwrap();
        let p = c.add_point_on(line, Vec2::new(2.0, 0.0)).unwrap();
        let q = c.add_point_on(line, Vec2::new(3.0, 0.0)).unwrap();
        let m = c
            .add_measure(Quantity::CrossRatio, vec![a, b, p, q])
            .unwrap();
        let removed = c.remove_object(a).unwrap();
        for id in [a, line, p, q, m] {
            assert!(removed.contains(&id));
        }
    }

    #[test]
    fn a_projective_document_round_trips_and_euclidean_kinds_are_refused() {
        let mut c = doc();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.0));
        let line = c.add_line(a, b).unwrap();
        c.add_point_at_infinity(line).unwrap();
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        assert!(!c.kind_supported(&ObjectKind::Segment { start: a, end: b }));
        assert!(!c.kind_supported(&ObjectKind::Midpoint { a, b }));
        assert!(!Construction::new().kind_supported(&ObjectKind::PointAtInfinity { of: line }));
        // A Euclidean kind in a projective document is rejected on load.
        let mut bad = c.clone();
        bad.objects.push(GeometryObject {
            id: ObjectId(99),
            kind: ObjectKind::Midpoint { a, b },
            label: None,
            hidden: false,
            layer: 0,
            style: None,
        });
        bad.next_id = 100;
        assert!(Construction::from_json(&bad.to_json().unwrap()).is_err());
        // Projective-only kinds are rejected in a Euclidean document.
        let mut euclid = Construction::new();
        let (p, q) = (
            euclid.add_point(Vec2::new(0.0, 0.0)).unwrap(),
            euclid.add_point(Vec2::new(1.0, 0.0)).unwrap(),
        );
        let l = euclid.add_line(p, q).unwrap();
        assert!(euclid.add_point_at_infinity(l).is_err());
    }
    /// Five points of the unit circle, the circle through them and a few helpers.
    fn circle(c: &mut Construction) -> (Vec<ObjectId>, ObjectId) {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let points: Vec<ObjectId> = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (s, s)]
            .iter()
            .map(|(x, y)| point(c, *x, *y))
            .collect();
        let conic = c.add_conic_through(&points).unwrap();
        (points, conic)
    }

    #[test]
    fn a_conic_through_five_points_is_drawn_and_degenerate_ones_are_refused() {
        let mut c = doc();
        let (_, conic) = circle(&mut c);
        let samples = &c.conic_geometries()[&conic];
        assert!(samples.len() > 50);
        assert!(samples.iter().all(|p| (p.length() - 1.0).abs() < 1e-6));
        // Three of the five in line: not a conic.
        let line: Vec<ObjectId> = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .iter()
            .map(|(x, y)| point(&mut c, *x, *y))
            .collect();
        assert!(c.add_conic_through(&line).is_err());
    }

    #[test]
    fn a_line_meets_a_conic_in_two_points_one_or_none() {
        let mut c = doc();
        let (_, conic) = circle(&mut c);
        let (a, b) = (point(&mut c, -2.0, 0.5), point(&mut c, 2.0, 0.5));
        let secant = c.add_line(a, b).unwrap();
        let (u, v) = (
            c.add_intersection(secant, conic, 0).unwrap(),
            c.add_intersection(secant, conic, 1).unwrap(),
        );
        let positions = c.positions();
        let root = (1.0f64 - 0.25).sqrt();
        // Ordered along the line from its first point.
        assert!((positions[&u].x + root).abs() < 1e-9 && (positions[&u].y - 0.5).abs() < 1e-9);
        assert!((positions[&v].x - root).abs() < 1e-9);
        assert!(c.add_intersection(secant, conic, 2).is_err());
        // A line that misses the circle has no meet; a tangent has one.
        let (m, n) = (point(&mut c, -2.0, 3.0), point(&mut c, 2.0, 3.0));
        let outside = c.add_line(m, n).unwrap();
        assert!(c.add_intersection(outside, conic, 0).is_err());
        let (t, w) = (point(&mut c, -2.0, 1.0), point(&mut c, 2.0, 1.0));
        let tangent = c.add_line(t, w).unwrap();
        let touch = c.add_intersection(tangent, conic, 0).unwrap();
        assert!((c.positions()[&touch].length() - 1.0).abs() < 1e-6);
        assert!(c.add_intersection(tangent, conic, 1).is_err());
    }

    #[test]
    fn a_parallel_line_meets_a_parabola_once_in_the_chart_and_once_at_infinity() {
        // y = x² passes through the point at infinity (0:1:0).
        let mut c = doc();
        let at = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let others: Vec<ObjectId> = [(1.0, 1.0), (-1.0, 1.0), (2.0, 4.0)]
            .iter()
            .map(|(x, y)| point(&mut c, *x, *y))
            .collect();
        let (p, q) = (point(&mut c, 3.0, 0.0), point(&mut c, 3.0, 1.0));
        let vertical = c.add_line(p, q).unwrap();
        let infinity = c.add_point_at_infinity(vertical).unwrap();
        let parabola = c
            .add_conic_through(&[at, others[0], others[1], others[2], infinity])
            .unwrap();
        let ids: Vec<ObjectId> = (0..2)
            .map(|i| c.add_intersection(vertical, parabola, i).unwrap())
            .collect();
        let positions = c.positions();
        let hits: Vec<Vec2> = ids.iter().map(|id| positions[id]).collect();
        // x = 3 meets y = x² at (3, 9) and at infinity.
        assert!(hits
            .iter()
            .any(|h| (h.x - 3.0).abs() < 1e-6 && (h.y - 9.0).abs() < 1e-6));
        assert!(hits.iter().any(|h| h.length() >= INFINITE_REACH * 0.99));
    }

    #[test]
    fn polar_and_pole_follow_the_conic_and_the_points() {
        let mut c = doc();
        let (points, conic) = circle(&mut c);
        let outside = point(&mut c, 2.0, 0.0);
        let polar = c.add_conic_polar(outside, conic).unwrap();
        let line = c.straight_geometries()[&polar];
        // The polar of (2, 0) is x = 1/2.
        assert!((line.origin.x - 0.5).abs() < 1e-9 && line.direction.x.abs() < 1e-9);
        let pole = c.add_conic_pole(polar, conic).unwrap();
        assert!((c.positions()[&pole] - Vec2::new(2.0, 0.0)).length() < 1e-9);
        // The polar of a point on the conic is its tangent: it touches the circle once.
        let tangent = c.add_conic_polar(points[1], conic).unwrap();
        let touch = c.add_intersection(tangent, conic, 0).unwrap();
        assert!((c.positions()[&touch] - Vec2::new(0.0, 1.0)).length() < 1e-6);
        // Moving a point of the conic moves the polar of the outside point.
        c.move_point(points[4], Vec2::new(0.6, 0.8)).unwrap();
        assert!(c.straight_geometries().contains_key(&polar));
        // Deleting a point of the conic takes the conic and everything built on it.
        let removed = c.remove_object(points[0]).unwrap();
        for id in [conic, polar, pole, tangent, touch] {
            assert!(removed.contains(&id), "{id:?}");
        }
    }

    #[test]
    fn a_point_on_a_conic_slides_along_it() {
        let mut c = doc();
        let (_, conic) = circle(&mut c);
        let on = c.add_point_on(conic, Vec2::new(0.6, 0.8)).unwrap();
        assert!((c.positions()[&on].length() - 1.0).abs() < 1e-6);
        c.move_point(on, Vec2::new(-3.0, 0.0)).unwrap();
        assert!((c.positions()[&on] - Vec2::new(-1.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn conic_kinds_are_refused_outside_projective_geometry() {
        let mut euclid = Construction::new();
        let a = euclid.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let line = {
            let b = euclid.add_point(Vec2::new(1.0, 0.0)).unwrap();
            euclid.add_line(a, b).unwrap()
        };
        let conic = ObjectId(1);
        assert!(euclid.add_conic_polar(a, conic).is_err());
        assert!(euclid.add_conic_pole(line, conic).is_err());
        assert!(!euclid.kind_supported(&ObjectKind::ConicPolar { point: a, conic }));
    }
}
