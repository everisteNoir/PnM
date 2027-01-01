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
use crate::geometry::{GeometryFamily, GeometryModel};
use crate::measure::{Measurement, DIMENSION_OFFSET_PX};
use crate::projective::{HConic, HLine, HPoint, Matrix3};
use crate::RELATIVE_TOLERANCE;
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
    /// The first defining point of each conic, from which its meets with another are counted.
    anchors: HashMap<ObjectId, HPoint>,
}

/// How many samples a conic of the disk view is drawn with.
const DISK_CONIC_STEPS: usize = 480;

/// How many points of the line at infinity the chart is given: the view draws them along its edge, whose corners
/// must not look cut.
const INFINITY_STEPS: usize = 1920;

/// The colour of the dual figure on the hemisphere, and how strong it is beside the figure itself.
const DUAL_COLOR: &str = "#f07a8c";
const DUAL_OPACITY: f64 = 0.75;

/// How many steps an arc of the disk view is drawn with.
const DISK_STEPS: usize = 160;

/// How far from the centre of the chart a click on the sphere model may land: a click closer to the equator than
/// this would be a point too far out to place (the equator itself is the line at infinity).
const SPHERE_CLICK_REACH: f64 = 1.0e3;

/// The projective plane as the closed upper hemisphere `z >= 0` of the unit sphere, opposite points of its rim
/// counted as one: every line through the centre of the sphere meets the closed hemisphere in one point, or on
/// the rim in two opposite ones. The disk view is that hemisphere seen from above (orthographic projection to
/// `z = 0`), so the rim is the line at infinity and a line is half of an ellipse between two opposite rim points.
fn disk_of_sphere(v: [f64; 3]) -> Vec2 {
    Vec2::new(v[0], v[1])
}

/// The point of the upper hemisphere that is drawn at `p` in the disk; none outside the disk.
fn sphere_of_plane(p: Vec2) -> Option<[f64; 3]> {
    let r2 = p.x * p.x + p.y * p.y;
    (r2 <= 1.0).then(|| [p.x, p.y, (1.0 - r2).sqrt()])
}

/// A homogeneous point as its point of the upper hemisphere (on the rim, either of the two it has).
fn upper_of_point(p: HPoint) -> [f64; 3] {
    let [x, y, z] = p.coords();
    if z < 0.0 {
        [-x, -y, -z]
    } else {
        [x, y, z]
    }
}

/// A point of the disk picture of a homogeneous point.
fn disk_of_point(p: HPoint) -> Vec2 {
    disk_of_sphere(upper_of_point(p))
}

/// The part of a line in the upper hemisphere: a half great circle from one point of the rim to the opposite
/// one. The line at infinity is the rim itself, all the way round.
fn upper_arc(line: HLine, steps: usize) -> Vec<[f64; 3]> {
    let n = line.coords();
    if line.is_at_infinity() {
        return (0..=steps)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / steps as f64;
                [t.cos(), t.sin(), 0.0]
            })
            .collect();
    }
    let h = n[0].hypot(n[1]);
    // `a` runs along the equator in the plane of the circle, `k` climbs from it.
    let a = [n[1] / h, -n[0] / h, 0.0];
    let mut k = [
        n[1] * a[2] - n[2] * a[1],
        n[2] * a[0] - n[0] * a[2],
        n[0] * a[1] - n[1] * a[0],
    ];
    if k[2] < 0.0 {
        k = [-k[0], -k[1], -k[2]];
    }
    (0..=steps)
        .map(|i| {
            let t = std::f64::consts::PI * i as f64 / steps as f64;
            let (c, s) = (t.cos(), t.sin());
            [
                c * a[0] + s * k[0],
                c * a[1] + s * k[1],
                c * a[2] + s * k[2],
            ]
        })
        .collect()
}

/// The disk picture of the part of a line in the upper hemisphere.
fn disk_arc(line: HLine, steps: usize) -> Vec<Vec2> {
    upper_arc(line, steps)
        .into_iter()
        .map(disk_of_sphere)
        .collect()
}

/// A conic of the sphere (one nappe is all of it) as the runs it makes in the upper hemisphere: each sample is
/// put in the hemisphere, and the curve is cut where it crosses the rim and comes back on the opposite side.
fn upper_conic_runs(curve: &[[f64; 3]]) -> Vec<Vec<[f64; 3]>> {
    let mut runs: Vec<Vec<[f64; 3]>> = vec![Vec::new()];
    let mut was_up: Option<bool> = None;
    for p in curve.iter().chain(curve.first()) {
        let up = p[2] >= 0.0;
        if was_up.is_some_and(|before| before != up) {
            runs.push(Vec::new());
        }
        was_up = Some(up);
        let v = if up { *p } else { [-p[0], -p[1], -p[2]] };
        runs.last_mut().expect("a run is always open").push(v);
    }
    runs.retain(|run| run.len() > 1);
    runs
}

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
            (Some(a), Some(b)) => (index == 0).then(|| a.meet(*b).ok()).flatten(),
            _ => {
                let (a, b) = (self.conics.get(&first)?, self.conics.get(&second)?);
                a.meet_conic(*b, *self.anchors.get(&first)?)
                    .get(usize::from(index))
                    .copied()
            }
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
                    ..
                } => solved.meet(*first, *second, *index),
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => {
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
                    if let Some((conic, anchor)) = found
                        .and_then(|p| <[HPoint; 5]>::try_from(p).ok())
                        .and_then(|p| Some((HConic::through(p).ok()?, p[0])))
                        .filter(|(conic, _)| chart_conic(*conic).is_some())
                    {
                        solved.conics.insert(object.id, conic);
                        solved.anchors.insert(object.id, anchor);
                    }
                    None
                }
                ObjectKind::ConicTangents { lines } => {
                    let found: Option<Vec<HLine>> = lines
                        .iter()
                        .map(|id| solved.lines.get(id).copied())
                        .collect();
                    // Its meets with another conic are counted from where it touches the first line.
                    if let Some((conic, anchor)) = found
                        .and_then(|l| <[HLine; 5]>::try_from(l).ok())
                        .and_then(|l| {
                            let conic = HConic::touching(l).ok()?;
                            Some((conic, conic.pole(l[0]).ok()?))
                        })
                        .filter(|(conic, _)| chart_conic(*conic).is_some())
                    {
                        solved.conics.insert(object.id, conic);
                        solved.anchors.insert(object.id, anchor);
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
                ObjectKind::Perspectivity {
                    point,
                    center,
                    line,
                } => {
                    match (
                        solved.points.get(point),
                        solved.points.get(center),
                        solved.lines.get(line),
                    ) {
                        // The ray from the centre through the point, cut by the line.
                        (Some(p), Some(o), Some(line)) => {
                            o.join(*p).and_then(|ray| ray.meet(*line)).ok()
                        }
                        _ => None,
                    }
                }
                ObjectKind::Involution {
                    point,
                    center,
                    axis,
                } => {
                    match (
                        solved.points.get(point),
                        solved.points.get(center),
                        solved.lines.get(axis),
                    ) {
                        (Some(p), Some(o), Some(axis)) => p.involution(*o, *axis).ok(),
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

    /// The figure with every point turned into its line and every line into its point. Points on one line become lines through
    /// one point, and a conic becomes the conic its tangents make.
    fn dual(&self) -> Self {
        let lines: HashMap<_, _> = self.points.iter().map(|(id, p)| (*id, p.dual())).collect();
        let frame = |(id, line): (&ObjectId, &HLine)| Some((*id, frame_of_line(*line)?));
        let conic = |(id, conic): (&ObjectId, &HConic)| Some((*id, conic.dual().ok()?));
        Self {
            points: self.lines.iter().map(|(id, l)| (*id, l.dual())).collect(),
            frames: lines.iter().filter_map(frame).collect(),
            conics: self.conics.iter().filter_map(conic).collect(),
            anchors: HashMap::new(),
            lines,
        }
    }

    /// Where the points are drawn, in the disk or in the chart.
    fn positions(&self, disk: bool) -> HashMap<ObjectId, Vec2> {
        let place = |p: &HPoint| if disk { disk_of_point(*p) } else { display(*p) };
        self.points.iter().map(|(id, p)| (*id, place(p))).collect()
    }

    /// The lines of the chart.
    fn straights(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        let straight = |frame: &Frame| StraightGeometry {
            origin: frame.origin,
            direction: frame.direction,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        };
        let frames = self.frames.iter();
        frames.map(|(id, frame)| (*id, straight(frame))).collect()
    }

    /// The lines of the disk, each as the arc it is drawn as.
    fn arcs(&self) -> BTreeMap<ObjectId, Vec<f64>> {
        let run = |line: &HLine| {
            let arc = disk_arc(*line, DISK_STEPS).into_iter();
            arc.flat_map(|p| [p.x, p.y]).collect()
        };
        self.lines.iter().map(|(id, l)| (*id, run(l))).collect()
    }

    /// The conics as the curves they are drawn as, and the line at infinity where the chart has one.
    fn curves(&self, disk: bool) -> BTreeMap<ObjectId, Vec<Vec2>> {
        let at_infinity = self
            .lines
            .iter()
            .filter(|(_, line)| !disk && line.is_at_infinity())
            .map(|(id, _)| {
                let run = (0..=INFINITY_STEPS).map(|k| {
                    let t = std::f64::consts::TAU * k as f64 / INFINITY_STEPS as f64;
                    Vec2::new(t.cos(), t.sin()) * INFINITE_REACH
                });
                (*id, run.collect())
            });
        self.conics
            .iter()
            .filter_map(|(id, conic)| {
                let chart = chart_conic(*conic)?;
                if !disk {
                    return Some((*id, chart.samples()));
                }
                // One nappe of the cone is the whole conic: its runs in the upper hemisphere, seen from above,
                // with a NaN between two of them.
                let curve = conic.on_sphere(DISK_CONIC_STEPS)?;
                let mut run = Vec::with_capacity(curve.len() + 2);
                for piece in upper_conic_runs(&curve) {
                    if !run.is_empty() {
                        run.push(Vec2::new(f64::NAN, f64::NAN));
                    }
                    run.extend(piece.into_iter().map(disk_of_sphere));
                }
                Some((*id, run))
            })
            .chain(at_infinity)
            .collect()
    }

    /// The curve `id` on the upper hemisphere; `None` when it is not one.
    fn on_hemisphere(&self, id: ObjectId) -> Option<Vec<Vec<[f64; 3]>>> {
        if let Some(line) = self.lines.get(&id) {
            return Some(vec![upper_arc(*line, 120)]);
        }
        let curve = self.conics.get(&id)?.on_sphere(DISK_CONIC_STEPS)?;
        Some(upper_conic_runs(&curve))
    }

    /// The point `id` there: on the rim it is the pair of opposite points, one point of the plane that is shown twice.
    fn spots(&self, id: ObjectId) -> Vec<[f64; 3]> {
        let Some(p) = self.points.get(&id) else {
            return Vec::new();
        };
        let up = upper_of_point(*p);
        if p.is_at_infinity() {
            vec![up, [-up[0], -up[1], 0.0]]
        } else {
            vec![up]
        }
    }
}

/// The dual of a projective figure, as the plane shows it: its points, the straight lines of the chart, and the lines of the
/// disk with the conics.
#[derive(Debug, Clone, Default)]
pub struct DualFigure {
    pub points: BTreeMap<ObjectId, Vec2>,
    pub straights: BTreeMap<ObjectId, StraightGeometry>,
    pub curves: BTreeMap<ObjectId, Vec<Vec2>>,
}

impl Construction {
    /// The dual of a projective figure, under the numbers of the objects it is of. It is a way to look at the document, which
    /// holds nothing of it.
    pub fn projective_dual(&self) -> DualFigure {
        if !self.is_projective() {
            return DualFigure::default();
        }
        let (disk, dual) = (self.projective_disk(), Solution::solve(self).dual());
        let mut curves = dual.curves(disk);
        if disk {
            let pairs = |run: Vec<f64>| run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            curves.extend(dual.arcs().into_iter().map(|(id, run)| (id, pairs(run))));
        }
        DualFigure {
            points: dual.positions(disk).into_iter().collect(),
            straights: if disk {
                BTreeMap::new()
            } else {
                dual.straights()
            },
            curves,
        }
    }

    pub(crate) fn is_projective(&self) -> bool {
        self.geometry.family == GeometryFamily::Projective
    }

    /// An empty projective document: the real projective plane, shown in an affine chart.
    /// Whether the document is shown as the projective disk instead of the affine chart.
    pub(crate) fn projective_disk(&self) -> bool {
        self.is_projective() && self.geometry.model == GeometryModel::ProjectiveDisk
    }

    /// Chooses how a projective document is drawn and how positions given to it are read: in the affine chart,
    /// or as the unit disk with opposite rim points the same point. The document itself does not change.
    pub fn set_projective_view(&mut self, disk: bool) -> Result<(), GeometryError> {
        self.expect_projective()?;
        self.geometry.model = if disk {
            GeometryModel::ProjectiveDisk
        } else {
            GeometryModel::ProjectiveHomogeneous
        };
        Ok(())
    }

    /// The chart position of the point drawn at `p` in the disk; none when it is at infinity or so near the rim
    /// that its chart position is out of reach (a free point is a point of the chart).
    pub(crate) fn chart_from_disk(&self, p: Vec2) -> Option<Vec2> {
        let up = sphere_of_plane(p)?;
        (up[2] * SPHERE_CLICK_REACH >= 1.0).then(|| Vec2::new(up[0] / up[2], up[1] / up[2]))
    }

    /// The disk picture of the chart position `p`.
    fn disk_of_chart(p: Vec2) -> Option<Vec2> {
        HPoint::from_affine(p).ok().map(disk_of_point)
    }

    /// Where a click on the hemisphere model, in direction `(x, y, z)` with `z >= 0`, puts a point: the chart
    /// position, or in the disk view the disk position (which is what the plane view hands to the engine in that
    /// view). The lower half of the sphere is not part of the model.
    pub fn sphere_click_to_plane(&self, x: f64, y: f64, z: f64) -> Option<(f64, f64)> {
        let length = (x * x + y * y + z * z).sqrt();
        if !length.is_finite() || length <= 0.0 || z < 0.0 {
            return None;
        }
        if self.projective_disk() {
            return Some((x / length, y / length));
        }
        Self::sphere_click_to_chart(x, y, z)
    }

    /// The arc of the disk picture through two plane positions of the disk (for the rubber band of a line
    /// being drawn); empty when they are the same point.
    pub fn projective_disk_preview(a: Vec2, b: Vec2) -> Vec<f64> {
        let (Some(u), Some(v)) = (sphere_of_plane(a), sphere_of_plane(b)) else {
            return Vec::new();
        };
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if !length.is_finite() || length <= RELATIVE_TOLERANCE {
            return Vec::new();
        }
        match HLine::new(cross[0] / length, cross[1] / length, cross[2] / length) {
            Ok(line) => disk_arc(line, DISK_STEPS)
                .into_iter()
                .flat_map(|p| [p.x, p.y])
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    /// The lines of a projective document in the disk view, each as the arc it is drawn as.
    pub fn projective_disk_curves(&self) -> BTreeMap<ObjectId, Vec<f64>> {
        if !self.projective_disk() {
            return BTreeMap::new();
        }
        Solution::solve(self).arcs()
    }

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
                | ObjectKind::Perspectivity { .. }
                | ObjectKind::Involution { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::ConicTangents { .. }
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
        Solution::solve(self).positions(self.projective_disk())
    }

    /// Every line that has a chart image, as the straight object it is drawn as.
    pub(crate) fn projective_straights(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        if self.projective_disk() {
            // In the disk a line is an arc, handed over as a polyline (see `projective_disk_curves`).
            return BTreeMap::new();
        }
        Solution::solve(self).straights()
    }

    /// The conics of the document as the chart curves they are drawn as (a hyperbola has both its branches).
    /// The chart has no place for the line at infinity: a line there is handed over as all of its points, each
    /// reported as any point at infinity is ([`INFINITE_REACH`] away in its direction).
    pub(crate) fn projective_conics(&self) -> BTreeMap<ObjectId, Vec<Vec2>> {
        Solution::solve(self).curves(self.projective_disk())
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
            ObjectKind::ConicFive { .. } | ObjectKind::ConicTangents { .. } => {
                solved.conics.contains_key(&id)
            }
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
                let centre = finite.iter().fold(Vec2::ZERO, |sum, p| sum + *p)
                    * (1.0 / finite.len().max(1) as f64);
                let anchor = if self.projective_disk() {
                    Self::disk_of_chart(centre).unwrap_or(Vec2::ZERO)
                } else {
                    centre
                } + lift;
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

    /// The projective document as 3D items on the closed upper hemisphere, the model in which a point is a point of
    /// the hemisphere (or a pair of opposite points of its rim) and a line is a half great circle between two
    /// opposite rim points; the rim, the equator, is the line at infinity. It is a view of the document, which
    /// is still built in the plane. With `dual` the dual of the figure is there too.
    pub fn projective_items(&self, dual: bool) -> Vec<crate::space::Item> {
        use crate::space::{Item, Vec3};
        let solved = Solution::solve(self);
        let vec = |v: [f64; 3]| Vec3::new(v[0], v[1], v[2]);
        let mut out = Vec::new();
        // Meridians every 30°, from the rim to the pole, and two parallels; the rim is drawn on its own.
        let mut graticule = Vec::new();
        for k in 0..12 {
            let lon = std::f64::consts::TAU * k as f64 / 12.0;
            graticule.push(
                (0..=24)
                    .map(|i| {
                        let t = std::f64::consts::FRAC_PI_2 * i as f64 / 24.0;
                        Vec3::new(lon.cos() * t.cos(), lon.sin() * t.cos(), t.sin())
                    })
                    .collect::<Vec<_>>(),
            );
        }
        for k in [1.0, 2.0] {
            let lat = std::f64::consts::FRAC_PI_2 * k / 3.0;
            graticule.push(
                (0..=120)
                    .map(|i| {
                        let t = std::f64::consts::TAU * i as f64 / 120.0;
                        Vec3::new(lat.cos() * t.cos(), lat.cos() * t.sin(), lat.sin())
                    })
                    .collect::<Vec<_>>(),
            );
        }
        let mut grid = Item::polyline(None, graticule);
        grid.opacity = 0.22;
        grid.color = Some("#8aa0b8".into());
        out.push(grid);
        // The line at infinity: the rim, whether or not a line of the document is on it.
        let mut rim = Item::polyline(
            Some("line at infinity".into()),
            vec![upper_arc(HLine::at_infinity(), 120)
                .into_iter()
                .map(vec)
                .collect()],
        );
        rim.opacity = 0.5;
        rim.color = Some("#d9a441".into());
        out.push(rim);
        let runs_of = |runs: Vec<Vec<[f64; 3]>>| -> Vec<Vec<Vec3>> {
            let run = |run: Vec<[f64; 3]>| run.into_iter().map(vec).collect();
            runs.into_iter().map(run).collect()
        };
        let shown = || self.objects.iter().filter(|object| !object.hidden);
        if dual {
            let dual = solved.dual();
            for object in shown() {
                let mut items: Vec<Item> = dual
                    .spots(object.id)
                    .into_iter()
                    .map(|v| Item::point(None, vec(v)))
                    .collect();
                if let Some(runs) = dual.on_hemisphere(object.id) {
                    items.push(Item::polyline(None, runs_of(runs)));
                }
                for mut item in items {
                    // As what fades on a surface: not to be picked.
                    item.id = Some(object.id.0 + crate::hsurface::FADING_SOLIDS);
                    item.color = Some(DUAL_COLOR.into());
                    item.opacity = DUAL_OPACITY;
                    out.push(item);
                }
            }
        }
        for object in shown() {
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            let opacity = object.style.as_ref().and_then(|s| s.opacity);
            if let Some(runs) = solved.on_hemisphere(object.id) {
                let mut item = Item::polyline(None, runs_of(runs));
                item.id = Some(object.id.0);
                item.color = color;
                if let Some(opacity) = opacity {
                    item.opacity = opacity;
                }
                out.push(item);
                continue;
            }
            for v in solved.spots(object.id) {
                let mut point = Item::point(Some(format!("P{}", object.id.0)), vec(v));
                point.label = object.label.clone().or(point.label);
                point.id = Some(object.id.0);
                point.color = color.clone();
                if let Some(opacity) = opacity {
                    point.opacity = opacity;
                }
                out.push(point);
            }
        }
        out
    }

    /// The conic that touches five lines; one of them may be the line at infinity, which makes it a parabola.
    pub fn add_conic_touching(&mut self, lines: &[ObjectId]) -> Result<ObjectId, GeometryError> {
        self.expect_projective()?;
        crate::ensure_distinct(lines)?;
        if lines.len() != 5 {
            return Err(GeometryError::DegenerateDefinition);
        }
        for id in lines {
            let object = self.get(*id).ok_or(GeometryError::UnknownObject(*id))?;
            if !object.kind.is_straight() {
                return Err(GeometryError::ExpectedStraight(*id));
            }
        }
        self.push_conic(ObjectKind::ConicTangents {
            lines: lines.to_vec(),
        })
    }

    /// The polar line of `point` with respect to `conic`: the tangent when the point is on the conic.
    pub fn add_conic_polar(
        &mut self,
        point: ObjectId,
        conic: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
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
        // In the Euclidean plane circles have poles and polars too.
        let suits = match self.geometry.family {
            GeometryFamily::Projective => object.kind.is_conic(),
            GeometryFamily::Euclidean | GeometryFamily::Origami | GeometryFamily::Affine => {
                object.kind.is_conic() || object.kind.is_circle()
            }
            _ => {
                return Err(GeometryError::InvalidProject(
                    "poles and polars of conics belong to the plane and the projective plane"
                        .into(),
                ))
            }
        };
        if suits {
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

    /// The image of `point` under the perspectivity from `center` onto `line`: where the line through the
    /// centre and the point cuts it.
    pub fn add_perspectivity(
        &mut self,
        point: ObjectId,
        center: ObjectId,
        line: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.check_from_centre(point, center, line)?;
        self.push_derived_point(ObjectKind::Perspectivity {
            point,
            center,
            line,
        })
    }

    /// The image of `point` under the involution with this centre and axis (the harmonic homology): the
    /// point of the line through the centre and `point` that is its harmonic conjugate there. Applied
    /// twice it gives `point` back; the centre and every point of the axis stay put.
    pub fn add_involution(
        &mut self,
        point: ObjectId,
        center: ObjectId,
        axis: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.check_from_centre(point, center, axis)?;
        self.push_derived_point(ObjectKind::Involution {
            point,
            center,
            axis,
        })
    }

    fn check_from_centre(
        &self,
        point: ObjectId,
        center: ObjectId,
        line: ObjectId,
    ) -> Result<(), GeometryError> {
        self.expect_projective()?;
        self.expect_point(point)?;
        self.expect_point(center)?;
        if point == center {
            return Err(GeometryError::IdenticalPoints);
        }
        match self.get(line) {
            Some(object) if object.kind.is_straight() => Ok(()),
            Some(_) => Err(GeometryError::ExpectedStraight(line)),
            None => Err(GeometryError::UnknownObject(line)),
        }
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
    use crate::space::Vec3;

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
    fn the_diagonal_points_of_a_complete_quadrangle_are_harmonic() {
        // The line through two diagonal points cuts a side in the point harmonic to the third diagonal point.
        let mut c = doc();
        let [a, b, cc, d] =
            [(0.0, 0.0), (4.0, 0.3), (3.0, 3.5), (-0.5, 2.0)].map(|(x, y)| point(&mut c, x, y));
        let [ab, cd, ac, bd, ad, bc] = [(a, b), (cc, d), (a, cc), (b, d), (a, d), (b, cc)]
            .map(|(u, v)| c.add_line(u, v).unwrap());
        let p = c.add_intersection(ab, cd, 0).unwrap();
        let q = c.add_intersection(ac, bd, 0).unwrap();
        let r = c.add_intersection(ad, bc, 0).unwrap();
        let qr = c.add_line(q, r).unwrap();
        let x = c.add_intersection(ab, qr, 0).unwrap();
        let id = c
            .add_measure(Quantity::CrossRatio, vec![a, b, p, x])
            .unwrap();
        let value = c
            .measurements(50.0)
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .value;
        assert!((value.unwrap() + 1.0).abs() < 1e-9, "{value:?}");
        // The harmonic property survives dragging a vertex.
        c.move_point(d, Vec2::new(-1.5, 3.0)).unwrap();
        let value = c
            .measurements(50.0)
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .value;
        assert!((value.unwrap() + 1.0).abs() < 1e-9, "{value:?}");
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
            folds: Vec::new(),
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

    /// The line at infinity, as the join of the points at infinity of two lines.
    fn line_at_infinity(c: &mut Construction) -> ObjectId {
        let ends: Vec<ObjectId> = [(1.0, 0.0), (0.0, 1.0)]
            .iter()
            .map(|(x, y)| {
                let (a, b) = (point(c, 0.0, 0.0), point(c, *x, *y));
                let line = c.add_line(a, b).unwrap();
                c.add_point_at_infinity(line).unwrap()
            })
            .collect();
        c.add_line(ends[0], ends[1]).unwrap()
    }

    #[test]
    fn a_conic_touches_five_lines_and_follows_them() {
        let mut c = doc();
        // Tangents of the unit circle, each through two free points.
        let mut free = Vec::new();
        let lines: Vec<ObjectId> = [0.2f64, 1.4, 2.6, 3.9, 5.1]
            .iter()
            .map(|t| {
                let (x, y) = (t.cos(), t.sin());
                let a = point(&mut c, x - y, y + x);
                let b = point(&mut c, x + y, y - x);
                free.push((a, b));
                c.add_line(a, b).unwrap()
            })
            .collect();
        let conic = c.add_conic_touching(&lines).unwrap();
        let samples = &c.conic_geometries()[&conic];
        assert!(samples.len() > 50);
        assert!(samples.iter().all(|p| (p.length() - 1.0).abs() < 1e-6));
        // A line it touches meets it once, and its pole is that point.
        let touch = c.add_intersection(lines[0], conic, 0).unwrap();
        assert!(c.add_intersection(lines[0], conic, 1).is_err());
        let pole = c.add_conic_pole(lines[0], conic).unwrap();
        assert!(c.positions()[&touch].distance(c.positions()[&pole]) < 1e-5);
        // It holds a point, and moving a line carries the conic along.
        c.add_point_on(conic, Vec2::new(0.0, 1.0)).unwrap();
        c.move_point(free[0].0, Vec2::new(1.4, 1.1)).unwrap();
        let touch = c.positions()[&pole];
        assert!(c.conic_geometries()[&conic]
            .iter()
            .any(|p| p.distance(touch) < 0.05));
        // The file keeps it; fewer lines, a line twice and a point are refused.
        let text = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&text).unwrap(), c);
        assert!(c.add_conic_touching(&lines[..4]).is_err());
        let twice = [lines[0], lines[0], lines[1], lines[2], lines[3]];
        assert!(c.add_conic_touching(&twice).is_err());
        let with_point = [free[0].0, lines[1], lines[2], lines[3], lines[4]];
        assert!(c.add_conic_touching(&with_point).is_err());
        assert!(Construction::new().add_conic_touching(&lines).is_err());
        assert!(!Construction::new().kind_supported(&c.get(conic).unwrap().kind));
    }

    #[test]
    fn four_lines_and_the_line_at_infinity_touch_a_parabola() {
        let mut c = doc();
        let mut lines = vec![line_at_infinity(&mut c)];
        for t in [-1.0f64, 0.0, 0.5, 2.0] {
            // The tangent of y = x² at (t, t²).
            let (a, b) = (
                point(&mut c, t, t * t),
                point(&mut c, t + 1.0, t * t + 2.0 * t),
            );
            lines.push(c.add_line(a, b).unwrap());
        }
        let conic = c.add_conic_touching(&lines).unwrap();
        let near: Vec<Vec2> = c.conic_geometries()[&conic]
            .iter()
            .copied()
            .filter(|p| p.is_finite() && p.length() < 5.0)
            .collect();
        assert!(near.len() > 10);
        assert!(near.iter().all(|p| (p.y - p.x * p.x).abs() < 1e-6));
    }

    #[test]
    fn the_line_at_infinity_is_handed_to_the_chart_as_its_points() {
        let mut c = doc();
        let line = line_at_infinity(&mut c);
        assert!(!c.straight_geometries().contains_key(&line));
        let run = &c.conic_geometries()[&line];
        assert!(run
            .iter()
            .all(|p| (p.length() / INFINITE_REACH - 1.0).abs() < 1e-9));
        assert!(run[0].distance(run[run.len() - 1]) < 1e-3);
        // In the disk it is the rim, an ordinary curve there.
        c.set_projective_view(true).unwrap();
        assert!(!c.conic_geometries().contains_key(&line));
        assert!(c.projective_disk_curves().contains_key(&line));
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
    fn conic_kinds_are_refused_where_they_mean_nothing() {
        let mut euclid = Construction::new();
        let a = euclid.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let line = {
            let b = euclid.add_point(Vec2::new(1.0, 0.0)).unwrap();
            euclid.add_line(a, b).unwrap()
        };
        // A point is not a conic, and a curved plane has no poles of this kind.
        assert!(euclid.add_conic_polar(a, a).is_err());
        assert!(euclid.add_conic_pole(line, a).is_err());
        let kind = ObjectKind::ConicPolar { point: a, conic: a };
        assert!(!Construction::new_hyperbolic().kind_supported(&kind));
    }

    fn disk_doc() -> Construction {
        let mut c = doc();
        c.set_projective_view(true).unwrap();
        c
    }

    #[test]
    fn the_disk_view_reads_and_reports_positions_as_the_disk_shows_them() {
        let mut c = disk_doc();
        let p = c.add_point(Vec2::new(0.3, -0.4)).unwrap();
        assert!((c.positions()[&p] - Vec2::new(0.3, -0.4)).length() < 1e-12);
        // The same point in the chart view is the point at chart position p / z with z = sqrt(1 - |p|²).
        c.set_projective_view(false).unwrap();
        let k = 1.0 / (1.0 - 0.25_f64).sqrt();
        assert!((c.positions()[&p] - Vec2::new(0.3 * k, -0.4 * k)).length() < 1e-9);
        c.set_projective_view(true).unwrap();
        // Dragging works in the disk's own coordinates.
        c.move_point(p, Vec2::new(-0.5, 0.1)).unwrap();
        assert!((c.positions()[&p] - Vec2::new(-0.5, 0.1)).length() < 1e-9);
        // The rim is the line at infinity: no free point is placed there.
        assert!(c.add_point(Vec2::new(1.0, 0.0)).is_err());
    }

    #[test]
    fn a_position_outside_the_disk_or_on_its_rim_is_refused() {
        let mut c = disk_doc();
        assert!(c.add_point(Vec2::new(1.2, 0.0)).is_err());
        assert!(c.add_point(Vec2::new(0.0, 1.0)).is_err());
        // Just inside the rim is a point far out in the chart, along the same direction.
        let near = c.add_point(Vec2::new(0.0, 0.999)).unwrap();
        c.set_projective_view(false).unwrap();
        let at = c.positions()[&near];
        assert!(at.x.abs() < 1e-9 && at.y > 20.0);
    }

    #[test]
    fn a_line_is_an_arc_between_opposite_points_of_the_rim_through_its_points() {
        let mut c = disk_doc();
        let (a, b) = (
            c.add_point(Vec2::new(-0.3, 0.1)).unwrap(),
            c.add_point(Vec2::new(0.4, 0.3)).unwrap(),
        );
        let line = c.add_line(a, b).unwrap();
        let run = &c.projective_disk_curves()[&line];
        let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        let (first, last) = (points[0], points[points.len() - 1]);
        assert!((first.length() - 1.0).abs() < 1e-9 && (last.length() - 1.0).abs() < 1e-9);
        assert!((first + last).length() < 1e-9, "the ends are opposite");
        assert!(points.iter().all(|p| p.length() <= 1.0 + 1e-9));
        let positions = c.positions();
        for id in [a, b] {
            let near = points
                .iter()
                .map(|p| (*p - positions[&id]).length())
                .fold(f64::INFINITY, f64::min);
            assert!(near < 0.02, "{near}");
        }
        // No straight line is handed over in this view.
        assert!(c.straight_geometries().is_empty());
    }

    #[test]
    fn parallel_lines_meet_on_the_rim_and_the_line_at_infinity_is_the_rim() {
        let mut c = disk_doc();
        let ids: Vec<ObjectId> = [(-0.6, 0.0), (0.2, 0.0), (-0.6, 0.3), (0.2, 0.3)]
            .iter()
            .map(|(x, y)| c.add_point(Vec2::new(*x, *y)).unwrap())
            .collect();
        // Chart-parallel lines are not parallel in the disk, so build two lines with one point at infinity.
        let l1 = c.add_line(ids[0], ids[1]).unwrap();
        let at_infinity = c.add_point_at_infinity(l1).unwrap();
        let l2 = c.add_line(ids[2], at_infinity).unwrap();
        let meet = c.add_intersection(l1, l2, 0).unwrap();
        assert!((c.positions()[&meet].length() - 1.0).abs() < 1e-9);
        let l3 = c.add_line(ids[0], ids[3]).unwrap();
        let other = c.add_point_at_infinity(l3).unwrap();
        let rim = c.add_line(at_infinity, other);
        // The join of two points at infinity is the line at infinity, drawn round the whole rim.
        let rim = rim.unwrap();
        let run = &c.projective_disk_curves()[&rim];
        assert!(run.chunks(2).all(|p| (p[0].hypot(p[1]) - 1.0).abs() < 1e-9));
    }

    #[test]
    fn a_conic_is_drawn_inside_the_disk_and_a_view_switch_changes_nothing_else() {
        let mut c = disk_doc();
        let points: Vec<ObjectId> = [(0.6, 0.0), (0.0, 0.5), (-0.6, 0.0), (0.0, -0.5), (0.4, 0.3)]
            .iter()
            .map(|(x, y)| c.add_point(Vec2::new(*x, *y)).unwrap())
            .collect();
        let conic = c.add_conic_through(&points).unwrap();
        let run = c.conic_geometries()[&conic].clone();
        assert!(run
            .iter()
            .filter(|p| p.x.is_finite())
            .all(|p| p.length() <= 1.0 + 1e-9));
        assert!(run.len() > 100);
        let before = c.objects.clone();
        c.set_projective_view(false).unwrap();
        assert_eq!(c.objects, before);
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        // The disk view is saved with the document and read back.
        c.set_projective_view(true).unwrap();
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert!(back.projective_disk());
        assert!(Construction::new().set_projective_view(true).is_err());
    }

    #[test]
    fn a_click_on_the_hemisphere_model_follows_the_view_and_the_lower_half_is_not_part_of_it() {
        let c = doc();
        let (x, y) = c.sphere_click_to_plane(0.0, 0.6, 0.8).unwrap();
        assert!(x.abs() < 1e-12 && (y - 0.75).abs() < 1e-12, "{x} {y}");
        let d = disk_doc();
        let (x, y) = d.sphere_click_to_plane(0.0, 0.6, 0.8).unwrap();
        assert!(x.abs() < 1e-12 && (y - 0.6).abs() < 1e-12, "{x} {y}");
        assert!(c.sphere_click_to_plane(0.0, 0.6, -0.8).is_none());
        assert!(d.sphere_click_to_plane(0.0, 0.6, -0.8).is_none());
    }

    #[test]
    fn the_hemisphere_model_shows_each_point_once_and_a_rim_point_twice() {
        use crate::space::ItemKind;
        let mut c = doc();
        let ids: Vec<ObjectId> = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (2.0, 1.0)]
            .iter()
            .map(|(x, y)| point(&mut c, *x, *y))
            .collect();
        let line = c.add_line(ids[0], ids[1]).unwrap();
        let at_infinity = c.add_point_at_infinity(line).unwrap();
        let items = c.projective_items(false);
        let places = |id: ObjectId| {
            items
                .iter()
                .filter(|item| item.id == Some(id.0))
                .filter_map(|item| match &item.kind {
                    ItemKind::Point { position } => Some(*position),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(places(ids[3]).len(), 1);
        assert!(places(ids[3])[0].z > 0.0);
        let rim = places(at_infinity);
        assert_eq!(rim.len(), 2);
        assert!(rim.iter().all(|p| p.z.abs() < 1e-12));
        assert!((rim[0].x + rim[1].x).abs() < 1e-12 && (rim[0].y + rim[1].y).abs() < 1e-12);
        // Nothing of the lower half is drawn.
        for item in &items {
            let vertices: Vec<Vec3> = match &item.kind {
                ItemKind::Point { position } => vec![*position],
                ItemKind::Polyline { runs } => runs.iter().flatten().copied().collect(),
                _ => Vec::new(),
            };
            assert!(vertices.iter().all(|v| v.z >= -1e-12));
        }
        // The line is one half great circle, ending on the rim at opposite points.
        let line_item = items.iter().find(|item| item.id == Some(line.0)).unwrap();
        let ItemKind::Polyline { runs } = &line_item.kind else {
            panic!("a line is a polyline");
        };
        let (a, b) = (runs[0][0], runs[0][runs[0].len() - 1]);
        assert!(a.z.abs() < 1e-12 && b.z.abs() < 1e-12);
        assert!((a.x + b.x).abs() < 1e-9 && (a.y + b.y).abs() < 1e-9);
    }

    #[test]
    fn two_conics_meet_in_up_to_four_points_that_keep_their_numbers() {
        let mut c = doc();
        let conic = |c: &mut Construction, a: f64, b: f64| {
            let ids: Vec<ObjectId> = [0.3f64, 1.5, 2.6, 3.9, 5.2]
                .iter()
                .map(|t| c.add_point(Vec2::new(a * t.cos(), b * t.sin())).unwrap())
                .collect();
            c.add_conic_through(&ids).unwrap()
        };
        let wide = conic(&mut c, 2.0, 1.0);
        let tall = conic(&mut c, 1.0, 2.0);
        let meets: Vec<ObjectId> = (0..4)
            .map(|i| c.add_intersection(wide, tall, i).unwrap())
            .collect();
        assert!(c.add_intersection(wide, tall, 4).is_err());
        let at = c.positions();
        // x²/4 + y² = 1 and x² + y²/4 = 1 cross where x² = y² = 4/5.
        for id in &meets {
            let p = at[id];
            assert!(
                (p.x * p.x - 0.8).abs() < 1e-6 && (p.y * p.y - 0.8).abs() < 1e-6,
                "{p:?}"
            );
        }
        for (i, a) in meets.iter().enumerate() {
            for b in &meets[i + 1..] {
                assert!(at[a].distance(at[b]) > 1.0);
            }
        }
    }

    #[test]
    fn a_perspectivity_and_an_involution_are_what_their_definitions_say() {
        let mut c = doc();
        let point = |c: &mut Construction, x, y| c.add_point(Vec2::new(x, y)).unwrap();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.0));
        let line = c.add_line(a, b).unwrap();
        let centre = point(&mut c, 0.0, 2.0);
        let p = point(&mut c, 1.0, 1.0);
        let image = c.add_perspectivity(p, centre, line).unwrap();
        assert!(c.positions()[&image].distance(Vec2::new(2.0, 0.0)) < 1e-9);
        let once = c.add_involution(p, centre, line).unwrap();
        let twice = c.add_involution(once, centre, line).unwrap();
        assert!(c.positions()[&twice].distance(Vec2::new(1.0, 1.0)) < 1e-9);
        // (O, Q; P, P') is harmonic, Q being where the line OP meets the axis.
        let ratio = c
            .add_measure(
                crate::measure::Quantity::CrossRatio,
                vec![centre, image, p, once],
            )
            .unwrap();
        let value = c
            .measurements(300.0)
            .iter()
            .find(|m| m.id == ratio)
            .unwrap()
            .value;
        assert!((value.unwrap() + 1.0).abs() < 1e-9, "{value:?}");
        // A centre on the axis maps nothing.
        assert!(c.add_involution(p, a, line).is_err());
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn the_dual_turns_points_on_a_line_into_lines_through_a_point_and_back() {
        let mut c = doc();
        let (a, b) = (point(&mut c, -2.0, 1.0), point(&mut c, 1.0, 2.5));
        let line = c.add_line(a, b).unwrap();
        let on = c.add_point_on(line, Vec2::new(4.0, 4.0)).unwrap();
        let far = c.add_point_at_infinity(line).unwrap();
        let middle = point(&mut c, 0.0, 0.0);
        let (_, conic) = circle(&mut c);
        let solved = Solution::solve(&c);
        let dual = solved.dual();
        // What lies on what stays so, the other way round.
        let through = dual.points[&line];
        for id in [a, b, on, far] {
            assert!(through.lies_on(dual.lines[&id]));
        }
        assert!(dual.lines[&middle].is_at_infinity());
        assert!(dual.lines[&far].coords()[2].abs() < 1e-12);
        // A line touches the conic when its point is on the dual one, and the dual of the dual is the figure.
        for k in 0..12 {
            let at = f64::from(k);
            let touch = HPoint::from_affine(chart_conic(solved.conics[&conic]).unwrap().point(at));
            let tangent = solved.conics[&conic].polar(touch.unwrap()).unwrap();
            assert!(
                dual.conics[&conic]
                    .form(tangent.dual(), tangent.dual())
                    .abs()
                    < 1e-9
            );
        }
        let back = dual.dual();
        for (id, p) in &solved.points {
            assert!(back.points[id].same_as(*p));
        }
        for (id, l) in &solved.lines {
            assert!(back.lines[id].same_as(*l));
        }
        // It is drawn in both pictures and on the hemisphere, at right angles to what it is of, and nothing is added.
        let count = c.objects().len();
        let shown = c.projective_dual();
        assert!(shown.points.contains_key(&line) && shown.straights.contains_key(&a));
        assert!(shown.curves.contains_key(&middle) && shown.curves.contains_key(&conic));
        c.set_projective_view(true).unwrap();
        let shown = c.projective_dual();
        assert!(shown.straights.is_empty() && shown.curves.contains_key(&a));
        let pole = upper_of_point(solved.points[&a]);
        for p in upper_arc(dual.lines[&a], 24) {
            assert!((p[0] * pole[0] + p[1] * pole[1] + p[2] * pole[2]).abs() < 1e-12);
        }
        assert!(c.projective_items(true).len() > c.projective_items(false).len());
        assert_eq!(c.objects().len(), count);
    }
}
