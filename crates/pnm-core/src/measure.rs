//! Measurements: lengths, areas and slopes as ordinary objects of a construction.
//!
//! A measurement is an `ObjectKind::Measure` that names the objects it measures, so it
//! has an id, can be hidden, styled, undone and saved, and is deleted with what it
//! measures. Its value is recomputed from the current positions whenever it is asked for,
//! so it follows a dragged point. The value is computed here, per geometry family; the
//! frontend only formats and places it.

use crate::geometry::GeometryFamily;
use crate::hconstruct::polygon_values;
use crate::hyperbolic::{DiskPoint, HPoint};
use crate::planes::Built;
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, RELATIVE_TOLERANCE,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    /// Distance between two points.
    Distance,
    /// Length of a segment, an arc or a circle (its circumference).
    Length,
    /// Perimeter of a polygon.
    Perimeter,
    /// Area of a polygon, a circle or a sector.
    Area,
    /// Radius of a circle.
    Radius,
    /// Slope `dy/dx` of a straight object.
    Slope,
    /// The cross-ratio `(A, B; C, D)` of four collinear points of the projective plane, or of any four of the inversive
    /// plane (see [`Construction::cross_ratio`]).
    CrossRatio,
    /// Hyperbolic only: the angle of parallelism of a point and a line, in degrees.
    ParallelAngle,
    /// Euclidean only: the dot product of two vectors.
    Dot,
    /// Finite planes only: `(Δx)² + (Δy)²` between two points, from 0 to `p - 1`.
    Quadrance,
    /// Affine only: how a point parts the way from one to another, `AC : CB` for the points A, B and C of a line; or how two
    /// parallel segments or two polygons compare.
    Ratio,
    /// Origami only: the sum of every other angle round a corner of the crease pattern, in degrees.
    Corner,
    /// By how much an arrow carried once round a polygon, without being turned on the way, has turned when it is back, in
    /// degrees: the curvature inside (see `carry`).
    Turn,
    /// Signals between two clocks: how many times as slow as they are sent they arrive, which is `1 + z`.
    Redshift,
}

impl Quantity {
    /// The short name written before the number (`d = 5`), the same as the plane view's.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Distance => "d",
            Self::Length => "ℓ",
            Self::Perimeter => "P",
            Self::Area => "A",
            Self::Radius => "r",
            Self::Slope => "m",
            Self::CrossRatio => "λ",
            Self::ParallelAngle => "Π",
            Self::Dot => "·",
            Self::Quadrance => "Q",
            Self::Ratio => "ratio",
            Self::Corner => "α₁+α₃",
            Self::Turn => "turn",
            Self::Redshift => "1+z",
        }
    }

    /// What is written of it in a picture in space: `d = 5.000`, an angle with its sign.
    pub(crate) fn written(self, value: Option<f64>) -> String {
        let angle = matches!(self, Self::ParallelAngle | Self::Turn) && value.is_some();
        let number = value.map_or("undefined".into(), crate::sconstruct::measure_number);
        format!(
            "{} = {number}{}",
            self.symbol(),
            if angle { "°" } else { "" }
        )
    }

    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "distance" => Self::Distance,
            "length" => Self::Length,
            "perimeter" => Self::Perimeter,
            "area" => Self::Area,
            "radius" => Self::Radius,
            "slope" => Self::Slope,
            "cross_ratio" => Self::CrossRatio,
            "parallel_angle" => Self::ParallelAngle,
            "dot" => Self::Dot,
            "quadrance" => Self::Quadrance,
            "ratio" => Self::Ratio,
            "corner" => Self::Corner,
            "turn" => Self::Turn,
            "redshift" => Self::Redshift,
            _ => return None,
        })
    }

    /// Whether this quantity means something in a geometry family.
    pub fn supported_in(self, family: GeometryFamily) -> bool {
        if self == Self::Dot {
            return family.is_euclidean();
        }
        if self == Self::Quadrance {
            return family == GeometryFamily::Finite;
        }
        if self == Self::Corner {
            return family == GeometryFamily::Origami;
        }
        if self == Self::Ratio {
            return family == GeometryFamily::Affine;
        }
        if self == Self::Turn {
            return matches!(
                family,
                GeometryFamily::Euclidean
                    | GeometryFamily::Hyperbolic
                    | GeometryFamily::Spherical
                    | GeometryFamily::Curvature
                    | GeometryFamily::Riemannian
            );
        }
        match family {
            GeometryFamily::Euclidean | GeometryFamily::Origami => {
                !matches!(self, Self::CrossRatio | Self::ParallelAngle)
            }
            // Intervals and areas; a perimeter would add times to distances.
            GeometryFamily::Minkowski | GeometryFamily::CayleyKlein => matches!(
                self,
                Self::Distance | Self::Length | Self::Area | Self::Radius
            ),
            // A flat surface, but with no direction a slope could be taken against.
            GeometryFamily::Torus | GeometryFamily::Mobius | GeometryFamily::KleinBottle => {
                !matches!(self, Self::Slope | Self::CrossRatio | Self::ParallelAngle)
            }
            // Everything but a slope: a length to a point on the boundary circle is infinite, and so is
            // the perimeter of a polygon with a vertex there.
            GeometryFamily::Hyperbolic => !matches!(self, Self::Slope | Self::CrossRatio),
            // Angles in radians on the unit sphere; no slope.
            GeometryFamily::Spherical | GeometryFamily::Elliptic => {
                !matches!(self, Self::Slope | Self::CrossRatio | Self::ParallelAngle)
            }
            GeometryFamily::Curvature => {
                !matches!(self, Self::Slope | Self::CrossRatio | Self::ParallelAngle)
            }
            // Incidence only: distances, angles and areas need a metric; the cross-ratio does not.
            GeometryFamily::Projective | GeometryFamily::Inversive => self == Self::CrossRatio,
            GeometryFamily::Finite => false,
            // A norm measures lengths; its areas are those of the coordinates, and slopes are as drawn.
            GeometryFamily::Normed => matches!(
                self,
                Self::Distance
                    | Self::Length
                    | Self::Perimeter
                    | Self::Radius
                    | Self::Area
                    | Self::Slope
            ),
            GeometryFamily::Hilbert => matches!(
                self,
                Self::Distance | Self::Length | Self::Perimeter | Self::Radius
            ),
            GeometryFamily::Riemannian => {
                !matches!(self, Self::Slope | Self::CrossRatio | Self::ParallelAngle)
            }
            GeometryFamily::Polyhedral => matches!(
                self,
                Self::Distance | Self::Length | Self::Radius | Self::Area
            ),
            _ => crate::planes::PlaneConfig::usual(family)
                .is_some_and(|config| config.plane().measures(self)),
        }
    }
}

/// How far, in screen pixels, a dimension line stands off the thing it measures.
pub const DIMENSION_OFFSET_PX: f64 = 28.0;
/// How far, in screen pixels, the ratio in which a point parts a segment is written below that point.
const RATIO_PX: f64 = 22.0;
/// Most the hyperbolic offset may reach, so a dimension near the boundary stays readable.
const MAX_HYPERBOLIC_OFFSET: f64 = 3.0;
/// Number of straight pieces a curved dimension line is drawn with.
pub(crate) const DIMENSION_SAMPLES: usize = 32;

/// A dimension line as in technical drawing: a line standing off the measured segment, with a short
/// gauge line ("foot") from each end of the segment up to it. Both are polylines so that a curved space
/// can bend them: the line stays everywhere the same distance from the segment, which is a straight
/// parallel in the plane and a hypercycle (`DiskPoint::beside`) in the hyperbolic disk. An end at infinity has no
/// gauge line (its `feet` entry is empty): the line is open there.
#[derive(Debug, Clone, PartialEq)]
pub struct Dimension {
    pub line: Vec<Vec2>,
    pub feet: [Vec<Vec2>; 2],
    /// The middle of the line, where the number is written. It is a point of its own, because a curved line is
    /// drawn with more pieces where it bends, so its middle vertex is not its middle.
    pub middle: Vec2,
}

/// How sharply (cosine of the turn) two neighbouring pieces of a dimension line may meet before they are split.
const MAX_BEND_COS: f64 = 0.995;
/// The most points a refined dimension line may have.
const MAX_LINE_POINTS: usize = 400;

/// The middle vertex of a line drawn with evenly spread pieces.
fn middle_of(line: &[Vec2]) -> Vec2 {
    let n = line.len();
    if n.is_multiple_of(2) {
        (line[n / 2 - 1] + line[n / 2]) * 0.5
    } else {
        line[n / 2]
    }
}

/// `f` sampled at `DIMENSION_SAMPLES + 1` evenly spread parameters from `t0` to `t1`, then again, halving the
/// pieces on either side of every vertex where the line turns sharply, so a curve that bends fast (a hypercycle
/// near the boundary circle) still looks round and not like a polygon.
pub(crate) fn adaptive_line(
    f: &dyn Fn(f64) -> Option<Vec2>,
    t0: f64,
    t1: f64,
) -> Option<Vec<Vec2>> {
    let mut ts: Vec<f64> = (0..=DIMENSION_SAMPLES)
        .map(|i| t0 + (t1 - t0) * i as f64 / DIMENSION_SAMPLES as f64)
        .collect();
    let mut points = ts.iter().map(|&t| f(t)).collect::<Option<Vec<_>>>()?;
    for _ in 0..6 {
        if points.len() >= MAX_LINE_POINTS {
            break;
        }
        let mut split = vec![false; ts.len() - 1];
        for i in 1..points.len() - 1 {
            let (u, v) = (points[i] - points[i - 1], points[i + 1] - points[i]);
            let denominator = u.length() * v.length();
            if denominator > 0.0 && (u.x * v.x + u.y * v.y) / denominator < MAX_BEND_COS {
                split[i - 1] = true;
                split[i] = true;
            }
        }
        if !split.contains(&true) {
            break;
        }
        let (mut next_ts, mut next_points) = (vec![ts[0]], vec![points[0]]);
        for i in 0..split.len() {
            if split[i] {
                let t = (ts[i] + ts[i + 1]) / 2.0;
                next_ts.push(t);
                next_points.push(f(t)?);
            }
            next_ts.push(ts[i + 1]);
            next_points.push(points[i + 1]);
        }
        (ts, points) = (next_ts, next_points);
    }
    Some(points)
}

/// The current value of one measurement and where its label belongs.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    pub id: ObjectId,
    /// `None` when an object it depends on is currently undefined (or the slope is vertical).
    pub value: Option<f64>,
    pub anchor: Vec2,
    /// Present for the distance between two points and the length of a segment.
    pub dimension: Option<Dimension>,
}

/// How far towards a point at infinity a dimension line is drawn, as a fraction of the way to the boundary in
/// the frame of the end that is inside. It stops a hair short, where the line has faded out.
const OPEN_REACH: f64 = 0.999;

/// How far, in hyperbolic length, a dimension line stands off a geodesic whose nearest point is `p`: `offset`
/// world units turned into hyperbolic length there, never more than `MAX_HYPERBOLIC_OFFSET`.
fn hyperbolic_offset(p: Vec2, offset: f64) -> f64 {
    (2.0 * offset / (1.0 - p.x * p.x - p.y * p.y)).min(MAX_HYPERBOLIC_OFFSET)
}

/// Which way to stand off (`1` to the left of the way from `from` to `towards`, `-1` to the right) so that the
/// dimension line lies towards the bottom of the screen, judged `along` from `from`.
fn lower_sign(from: DiskPoint, towards: HPoint, along: f64, side: f64) -> Option<f64> {
    let on = from.beside(towards, along, 0.0).ok()?.position();
    let probe = from.beside(towards, along, side).ok()?.position();
    Some(if lower_side(on, probe) { 1.0 } else { -1.0 })
}

/// A short gauge line from `from` out to 1.15 times the stand-off, at `along`.
fn gauge(from: DiskPoint, towards: HPoint, along: f64, side: f64) -> Option<Vec<Vec2>> {
    (0..=4)
        .map(|i| {
            let k = 1.15 * f64::from(i) / 4.0;
            Some(from.beside(towards, along, side * k).ok()?.position())
        })
        .collect()
}

/// The dimension line of the segment between two points of the Poincaré disk: a hypercycle, the curve everywhere
/// the same hyperbolic distance from the segment. `offset` is a distance in world units at the nearest point,
/// turned into hyperbolic length there.
///
/// An end on the boundary circle is at infinity: the segment is a ray, or a whole line, and its dimension line
/// runs on to the boundary with no gauge line at that end, which is how the drawing knows to leave it open.
fn hyperbolic_dimension(pa: Vec2, pb: Vec2, offset: f64) -> Option<Dimension> {
    let (a, b) = (HPoint::new(pa).ok()?, HPoint::new(pb).ok()?);
    match (a.inside(), b.inside()) {
        (Some(da), Some(db)) => {
            let length = da.distance(db);
            let side = hyperbolic_offset(da.midpoint(db).position(), offset);
            let sign = lower_sign(da, b, length / 2.0, side)? * side;
            let line = adaptive_line(
                &|along| Some(da.beside(db, along, sign).ok()?.position()),
                0.0,
                length,
            )?;
            Some(Dimension {
                line,
                feet: [gauge(da, b, 0.0, sign)?, gauge(da, b, length, sign)?],
                middle: da.beside(db, length / 2.0, sign).ok()?.position(),
            })
        }
        (Some(from), None) | (None, Some(from)) => {
            let rim = if a.is_ideal() { a } else { b };
            let side = hyperbolic_offset(from.position(), offset);
            let sign = lower_sign(from, rim, 1.0, side)? * side;
            let mut line = open_half(from, rim, sign)?;
            let mut feet = [gauge(from, rim, 0.0, sign)?, Vec::new()];
            // Keep the order of the two points: the open end comes first when the first point is the ideal one.
            if a.is_ideal() {
                line.reverse();
                feet.reverse();
            }
            let middle = middle_of(&line);
            Some(Dimension { line, feet, middle })
        }
        (None, None) => {
            // A whole line: stand off from the middle of it (the point nearest the origin), both ways.
            let middle = DiskPoint::new(a.geodesic_to(b).ok()?.nearest_to_origin()).ok()?;
            let side = hyperbolic_offset(middle.position(), offset);
            let sign = lower_sign(middle, b, 1.0, side)? * side;
            // Seen from the middle, towards `a` left and right swap, so the same stand-off is `-sign` there.
            let mut line = open_half(middle, a, -sign)?;
            line.reverse();
            line.extend(open_half(middle, b, sign)?.into_iter().skip(1));
            let middle = middle_of(&line);
            Some(Dimension {
                line,
                feet: [Vec::new(), Vec::new()],
                middle,
            })
        }
    }
}

/// The hypercycle `side` away from the geodesic from `from` to the point at infinity `rim`, `DIMENSION_SAMPLES + 1`
/// points from `from` out to where it fades into the boundary. The samples are spread evenly in the frame that
/// puts `from` at the origin, so they stay evenly spaced on the screen.
fn open_half(from: DiskPoint, rim: HPoint, side: f64) -> Option<Vec<Vec2>> {
    (0..=DIMENSION_SAMPLES)
        .map(|i| {
            let u = OPEN_REACH * i as f64 / DIMENSION_SAMPLES as f64;
            Some(from.beside(rim, 2.0 * u.atanh(), side).ok()?.position())
        })
        .collect()
}

/// Where the label of a hyperbolic distance goes when the segment is infinite (an end is ideal):
/// one hyperbolic unit from the end that is inside, else the middle of the line as drawn.
fn infinite_anchor(pa: Vec2, pb: Vec2) -> Option<Vec2> {
    let (a, b) = (HPoint::new(pa).ok()?, HPoint::new(pb).ok()?);
    match (a.inside(), b.inside()) {
        (Some(a), _) => Some(a.beside(b, 1.0, 0.0).ok()?.position()),
        (None, Some(b)) => Some(b.beside(a, 1.0, 0.0).ok()?.position()),
        (None, None) => Some(a.geodesic_to(b).ok()?.nearest_to_origin()),
    }
}

/// Which way a dimension line stands off: towards the bottom of the screen, or to the right of a vertical segment.
pub(crate) fn lower_side(from: Vec2, to: Vec2) -> bool {
    let (dy, dx) = (to.y - from.y, to.x - from.x);
    dy < -RELATIVE_TOLERANCE * dy.abs().max(dx.abs())
        || (dy.abs() <= RELATIVE_TOLERANCE && dx > 0.0)
}

fn mismatch(target: ObjectId) -> GeometryError {
    GeometryError::InvalidProject(format!("object {target} cannot be measured this way"))
}

impl Construction {
    /// Adds a measurement of `targets`.
    pub fn add_measure(
        &mut self,
        quantity: Quantity,
        targets: Vec<ObjectId>,
    ) -> Result<ObjectId, GeometryError> {
        self.check_measure(quantity, &targets)?;
        let id = self.push_object(ObjectKind::Measure {
            quantity,
            targets: targets.clone(),
        })?;
        // A ratio is there only on one line or on parallel ones, and is refused in the same way.
        // A cross-ratio of points that are not on one line means nothing; points may leave the line later
        // (the label then reads "undefined"), but one is not made that way.
        if matches!(quantity, Quantity::CrossRatio | Quantity::Ratio)
            && self
                .measurements(1.0)
                .iter()
                .find(|m| m.id == id)
                .and_then(|m| m.value)
                .is_none()
        {
            self.objects.pop();
            self.next_id -= 1;
            return Err(GeometryError::InvalidProject(
                if quantity == Quantity::Ratio {
                    "only on one line, or on parallel ones, can lengths be compared here".into()
                } else if self.is_inversive() {
                    "the third point must be another place than the second, and the fourth than the first".into()
                } else {
                    "the four points must lie on one line, with the third different from the second and the fourth from the first"
                    .into()
                },
            ));
        }
        Ok(id)
    }

    /// What is written before the number of the measurement `id`: `d`, or `u·v` for a dot product.
    pub fn measure_name(&self, id: ObjectId) -> String {
        match self.get(id).map(|o| &o.kind) {
            Some(ObjectKind::Measure {
                quantity: Quantity::Dot,
                targets,
            }) => targets
                .iter()
                .map(|v| self.vector_name(*v))
                .collect::<Vec<_>>()
                .join("·"),
            Some(ObjectKind::Measure {
                quantity: Quantity::Ratio,
                targets,
            }) => match targets[..] {
                [a, b, c] => {
                    let [a, b, c] = [a, b, c].map(|p| self.vector_name(p));
                    format!("{a}{c} : {c}{b}")
                }
                [a, b] => format!("{} : {}", self.vector_name(a), self.vector_name(b)),
                _ => String::new(),
            },
            Some(ObjectKind::Measure { quantity, .. }) => quantity.symbol().into(),
            Some(ObjectKind::GraphArea(area)) => self.graph_area_name(id, area),
            _ => String::new(),
        }
    }

    /// Whether `targets` suit `quantity` in this document's geometry (used on creation and on load).
    pub(crate) fn check_measure(
        &self,
        quantity: Quantity,
        targets: &[ObjectId],
    ) -> Result<(), GeometryError> {
        if !quantity.supported_in(self.geometry.family) {
            return Err(GeometryError::InvalidProject(
                "this measurement is not available in the document's geometry".into(),
            ));
        }
        let kind_of = |id: ObjectId| {
            self.get(id)
                .map(|o| &o.kind)
                .ok_or(GeometryError::UnknownObject(id))
        };
        let wanted = match quantity {
            Quantity::Distance | Quantity::ParallelAngle | Quantity::Dot | Quantity::Quadrance => 2,
            Quantity::CrossRatio => 4,
            Quantity::Ratio if targets.len() != 2 => 3,
            Quantity::Ratio => 2,
            _ => 1,
        };
        if targets.len() != wanted {
            return Err(GeometryError::InvalidProject(format!(
                "this measurement needs {wanted} object{}",
                if wanted == 1 { "" } else { "s" }
            )));
        }
        let first = kind_of(targets[0])?;
        let suits = match quantity {
            Quantity::Distance | Quantity::Quadrance => {
                let second = kind_of(targets[1])?;
                if targets[0] == targets[1] {
                    return Err(GeometryError::IdenticalPoints);
                }
                first.is_point() && second.is_point()
            }
            Quantity::Ratio if targets.len() == 2 => {
                let second = kind_of(targets[1])?;
                if targets[0] == targets[1] {
                    return Err(GeometryError::IdenticalPoints);
                }
                matches!(
                    (first, second),
                    (ObjectKind::Segment { .. }, ObjectKind::Segment { .. })
                        | (ObjectKind::Polygon { .. }, ObjectKind::Polygon { .. })
                )
            }
            Quantity::CrossRatio | Quantity::Ratio => {
                let mut seen = Vec::new();
                for id in targets {
                    if seen.contains(id) {
                        return Err(GeometryError::IdenticalPoints);
                    }
                    seen.push(*id);
                }
                targets
                    .iter()
                    .all(|id| kind_of(*id).is_ok_and(ObjectKind::is_point))
            }
            Quantity::Length => {
                matches!(
                    first,
                    ObjectKind::Segment { .. }
                        | ObjectKind::PaperEdge { .. }
                        | ObjectKind::Arc { .. }
                        | ObjectKind::Semicircle { .. }
                        | ObjectKind::Built {
                            what: Built::Drive | Built::InReach,
                            ..
                        }
                ) || first.is_circle()
            }
            Quantity::Perimeter | Quantity::Turn => matches!(first, ObjectKind::Polygon { .. }),
            Quantity::Area => {
                matches!(
                    first,
                    ObjectKind::Polygon { .. } | ObjectKind::Sector { .. }
                ) || first.is_circle()
            }
            Quantity::Radius => {
                let horizon =
                    |what: &Built| matches!(what, Built::ParticleHorizon | Built::EventHorizon);
                first.is_circle()
                    || matches!(first, ObjectKind::Built { what, .. } if horizon(what))
            }
            Quantity::Redshift => {
                matches!(first, ObjectKind::Built { what, .. } if *what == Built::Signals)
            }
            Quantity::Slope => first.is_straight(),
            Quantity::Corner => first.is_point(),
            Quantity::ParallelAngle => first.is_point() && kind_of(targets[1])?.is_straight(),
            Quantity::Dot => {
                for id in targets {
                    self.vector_ends(*id)?;
                }
                true
            }
        };
        // A hyperbola has neither a length nor an area.
        let endless = self.is_minkowski()
            && first.is_circle()
            && matches!(quantity, Quantity::Length | Quantity::Area);
        if suits && !endless {
            Ok(())
        } else {
            Err(mismatch(targets[0]))
        }
    }

    /// How a point parts the way between two others, or how two parallel segments or two polygons compare, and where that is
    /// written.
    fn ratio(
        &self,
        targets: &[ObjectId],
        positions: &HashMap<ObjectId, Vec2>,
        pixels_per_unit: f64,
    ) -> Option<(f64, Vec2)> {
        let at = |id: &ObjectId| positions.get(id).copied();
        let along = |a: Vec2, b: Vec2| {
            let size = a.length() * b.length();
            (size > 0.0 && crate::cross(a, b).abs() <= crate::PARAMETER_TOLERANCE * size)
                .then(|| crate::dot(a, b) / crate::dot(b, b))
        };
        if let [a, b, c] = targets {
            let (a, b, c) = (at(a)?, at(b)?, at(c)?);
            let part = if a == c { 0.0 } else { along(c - a, b - a)? };
            // Below the point, which would be hidden by the number.
            let under = Vec2::new(c.x, c.y - RATIO_PX / pixels_per_unit);
            return (part != 1.0).then_some((part / (1.0 - part), under));
        }
        let corners = |id: &ObjectId| -> Option<Vec<Vec2>> {
            match &self.get(*id)?.kind {
                ObjectKind::Segment { start, end } => [start, end].into_iter().map(at).collect(),
                ObjectKind::Polygon { vertices } => vertices.iter().map(at).collect(),
                _ => None,
            }
        };
        let [first, second] = targets else {
            return None;
        };
        let (first, second) = (corners(first)?, corners(second)?);
        let middle = first.iter().fold(Vec2::ZERO, |sum, p| sum + *p) * (1.0 / first.len() as f64);
        if let ([a, b], [c, d]) = (&first[..], &second[..]) {
            return Some((along(*b - *a, *d - *c)?.abs(), middle));
        }
        let area = |of: &[Vec2]| {
            let next = of.iter().cycle().skip(1);
            let twice: f64 = of.iter().zip(next).map(|(a, b)| crate::cross(*a, *b)).sum();
            twice.abs()
        };
        let whole = area(&second);
        (whole > 0.0).then(|| (area(&first) / whole, middle))
    }

    /// The dimension line of a straight segment, drawn as in the Euclidean plane; where the way back is another it stands on
    /// the right of the way there, so that both can be seen.
    pub(crate) fn flat_dimension(&self, pa: Vec2, pb: Vec2, offset: f64) -> Option<Dimension> {
        let direction = (pb - pa) * (1.0 / pa.distance(pb));
        if !direction.x.is_finite() || !direction.y.is_finite() {
            return None;
        }
        let mut normal = Vec2::new(-direction.y, direction.x);
        if self.geometry.one_way() || !lower_side(Vec2::ZERO, normal) {
            normal = normal * -1.0;
        }
        let at = |p: Vec2, k: f64| p + normal * (offset * k);
        Some(Dimension {
            line: vec![at(pa, 1.0), at(pb, 1.0)],
            feet: [vec![pa, at(pa, 1.15)], vec![pb, at(pb, 1.15)]],
            middle: at((pa + pb) * 0.5, 1.0),
        })
    }

    /// The dimension line of the segment between two points, standing off by `DIMENSION_OFFSET_PX`
    /// at `pixels_per_unit`; `None` when the two points have no segment in this geometry.
    fn dimension_between(
        &self,
        positions: &HashMap<ObjectId, Vec2>,
        a: ObjectId,
        b: ObjectId,
        pixels_per_unit: f64,
    ) -> Option<Dimension> {
        let (pa, pb) = (*positions.get(&a)?, *positions.get(&b)?);
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        if self.is_hyperbolic() {
            return hyperbolic_dimension(pa, pb, offset);
        }
        self.flat_dimension(pa, pb, offset)
    }

    /// Current value and label position of every measurement, in ID order. `pixels_per_unit` is
    /// the view's scale, which sets how far dimension lines stand off.
    pub fn measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let mut measured =
            self.with_turns(self.engine_measurements(pixels_per_unit), pixels_per_unit);
        // A bent plane is measured in its own unit, not in that of the engine that computes on it.
        let l = self.length_scale();
        if l != 1.0 {
            for m in &mut measured {
                let by = match self.get(m.id).map(|o| &o.kind) {
                    Some(ObjectKind::Measure { quantity, .. }) => match quantity {
                        Quantity::Distance
                        | Quantity::Length
                        | Quantity::Perimeter
                        | Quantity::Radius => l,
                        Quantity::Area | Quantity::Dot => l * l,
                        Quantity::Slope
                        | Quantity::CrossRatio
                        | Quantity::ParallelAngle
                        | Quantity::Quadrance
                        | Quantity::Ratio
                        | Quantity::Corner
                        | Quantity::Turn
                        | Quantity::Redshift => 1.0,
                    },
                    _ => 1.0,
                };
                m.value = m.value.map(|v| v * by);
            }
        }
        measured
    }

    fn engine_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        if !self.objects.iter().any(|o| {
            matches!(
                o.kind,
                ObjectKind::Measure { .. } | ObjectKind::GraphArea(_)
            )
        }) {
            return Vec::new();
        }
        if self.glue().is_some() {
            return self.glued_measurements(pixels_per_unit);
        }
        if self.is_projective() {
            return self.projective_measurements(pixels_per_unit);
        }
        if self.is_elliptic() {
            return self.elliptic_measurements(pixels_per_unit);
        }
        if self.is_kappa() {
            return self.kappa_measurements(pixels_per_unit);
        }
        if self.is_minkowski() {
            return self.minkowski_measurements(pixels_per_unit);
        }
        if self.is_ck() {
            return self.ck_measurements(pixels_per_unit);
        }
        if self.is_riemannian() {
            return self.riemann_measurements(pixels_per_unit);
        }
        if self.is_polyhedral() {
            return self.polyhedron_measurements(pixels_per_unit);
        }
        if self.is_inversive() {
            return self.inversive_measurements(crate::inversive::Mobius::IDENTITY);
        }
        if self.is_finite_plane() {
            return self.finite_measurements();
        }
        if let Some(plane) = self.own_plane() {
            return plane.measurements(self, pixels_per_unit);
        }
        if self.is_metric_plane() {
            return self.metric_measurements(pixels_per_unit);
        }
        if self.is_spherical() {
            return self.spherical_measurements(pixels_per_unit);
        }
        let positions = self.positions();
        let circles = self.circle_geometries();
        let hyperbolic_circles = self.hyperbolic_circles();
        let arcs = self.arc_geometries();
        let hyperbolic_arcs = self.hyperbolic_arcs();
        // Where the middle of an arc is drawn (hyperbolic arcs are drawn as their Euclidean image).
        let arc_middle = |(c, r, from, sweep): (Vec2, f64, f64, f64), scale: f64| {
            let mid = from + sweep / 2.0;
            c + Vec2::new(mid.cos(), mid.sin()) * (r * scale)
        };
        let straights = self.straight_geometries();
        let by_id: HashMap<ObjectId, &GeometryObject> =
            self.objects.iter().map(|o| (o.id, o)).collect();
        let hyperbolic = self.is_hyperbolic();
        let distance = |a: ObjectId, b: ObjectId| -> Option<f64> {
            let (pa, pb) = (*positions.get(&a)?, *positions.get(&b)?);
            if hyperbolic {
                Some(HPoint::new(pa).ok()?.distance(HPoint::new(pb).ok()?))
            } else {
                Some(pa.distance(pb))
            }
        };
        let middle = |a: ObjectId, b: ObjectId| -> Option<Vec2> {
            let (pa, pb) = (*positions.get(&a)?, *positions.get(&b)?);
            if !hyperbolic {
                return Some((pa + pb) * 0.5);
            }
            match (DiskPoint::new(pa), DiskPoint::new(pb)) {
                (Ok(a), Ok(b)) => Some(a.midpoint(b).position()),
                _ => infinite_anchor(pa, pb),
            }
        };
        let centroid = |ids: &[ObjectId]| -> Option<Vec2> {
            let mut sum = Vec2::ZERO;
            for id in ids {
                sum = sum + *positions.get(id)?;
            }
            Some(sum * (1.0 / ids.len() as f64))
        };

        let mut out = Vec::new();
        for object in &self.objects {
            if let ObjectKind::GraphArea(area) = &object.kind {
                let (value, anchor) =
                    self.graph_area_value(object.id, area, &positions, pixels_per_unit);
                out.extend(anchor.map(|anchor| Measurement {
                    id: object.id,
                    value,
                    anchor,
                    dimension: None,
                }));
                continue;
            }
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = by_id.get(&target).map(|o| &o.kind);
            let (value, anchor): (Option<f64>, Option<Vec2>) = match quantity {
                Quantity::Distance => (
                    distance(targets[0], targets[1]),
                    middle(targets[0], targets[1]),
                ),
                Quantity::Length => match kind {
                    Some(k @ (ObjectKind::Segment { .. } | ObjectKind::PaperEdge { .. })) => {
                        match self.segment_ends(k) {
                            Some((start, end)) => (distance(start, end), middle(start, end)),
                            None => (None, None),
                        }
                    }
                    Some(k) if k.is_circle() => {
                        circles.get(&target).map_or((None, None), |(c, r)| {
                            let length = if hyperbolic {
                                hyperbolic_circles.get(&target).map(|h| h.circumference())
                            } else {
                                Some(std::f64::consts::TAU * r)
                            };
                            (length, Some(*c + Vec2::new(0.0, *r)))
                        })
                    }
                    _ if hyperbolic => hyperbolic_arcs.get(&target).map_or((None, None), |arc| {
                        (
                            Some(arc.circle.radius().sinh() * arc.sweep),
                            Some(arc_middle(arc.image, 1.0)),
                        )
                    }),
                    _ => arcs
                        .get(&target)
                        .map_or((None, None), |(c, r, from, sweep)| {
                            let mid = from + sweep / 2.0;
                            (
                                Some(r * sweep),
                                Some(*c + Vec2::new(mid.cos(), mid.sin()) * *r),
                            )
                        }),
                },
                Quantity::Perimeter => match kind {
                    Some(ObjectKind::Polygon { vertices }) => {
                        let mut total = Some(0.0);
                        for (i, v) in vertices.iter().enumerate() {
                            let next = vertices[(i + 1) % vertices.len()];
                            total = total.and_then(|t| distance(*v, next).map(|d| t + d));
                        }
                        (total, centroid(vertices))
                    }
                    _ => (None, None),
                },
                Quantity::Area => match kind {
                    Some(ObjectKind::Polygon { vertices }) => {
                        let area = if hyperbolic {
                            polygon_values(&positions, vertices).map(|(_, area)| area)
                        } else {
                            vertices
                                .iter()
                                .enumerate()
                                .try_fold(0.0, |sum, (i, v)| {
                                    let a = positions.get(v)?;
                                    let b = positions.get(&vertices[(i + 1) % vertices.len()])?;
                                    Some(sum + a.x * b.y - b.x * a.y)
                                })
                                .map(|twice| twice.abs() / 2.0)
                        };
                        (area, centroid(vertices))
                    }
                    Some(ObjectKind::Sector { .. }) if hyperbolic => {
                        hyperbolic_arcs.get(&target).map_or((None, None), |arc| {
                            (
                                // The sector is that part of the disk of its circle: (cosh r - 1) per radian.
                                Some((arc.circle.radius().cosh() - 1.0) * arc.sweep),
                                Some(arc_middle(arc.image, 0.5)),
                            )
                        })
                    }
                    Some(ObjectKind::Sector { .. }) => {
                        arcs.get(&target)
                            .map_or((None, None), |(c, r, from, sweep)| {
                                let mid = from + sweep / 2.0;
                                (
                                    Some(r * r * sweep / 2.0),
                                    Some(*c + Vec2::new(mid.cos(), mid.sin()) * (*r * 0.5)),
                                )
                            })
                    }
                    Some(k) if k.is_circle() => {
                        circles.get(&target).map_or((None, None), |(c, r)| {
                            let area = if hyperbolic {
                                hyperbolic_circles.get(&target).map(|h| h.area())
                            } else {
                                Some(std::f64::consts::PI * r * r)
                            };
                            // Below the middle, clear of a radius label and of the circumference above.
                            (area, Some(*c + Vec2::new(0.0, -r / 2.0)))
                        })
                    }
                    _ => (None, None),
                },
                Quantity::Radius => circles.get(&target).map_or((None, None), |(c, r)| {
                    let radius = if hyperbolic {
                        hyperbolic_circles.get(&target).map(|h| h.radius())
                    } else {
                        Some(*r)
                    };
                    (radius, Some(*c + Vec2::new(r / 2.0, 0.0)))
                }),
                Quantity::ParallelAngle => {
                    let at = positions.get(&target).copied();
                    match self.hyperbolic_parallelism(target, targets[1]) {
                        // The number stands just outside the arc drawn at the point.
                        Some((angle, towards)) => (
                            Some(angle.to_degrees()),
                            at.map(|p| {
                                p + towards * (46.0 / pixels_per_unit.max(f64::MIN_POSITIVE))
                            }),
                        ),
                        None => (None, at),
                    }
                }
                Quantity::Slope => straights.get(&target).map_or((None, None), |s| {
                    let vertical =
                        s.direction.x.abs() <= crate::RELATIVE_TOLERANCE * s.direction.length();
                    (
                        (!vertical).then_some(s.direction.y / s.direction.x),
                        Some(s.origin + s.direction * 0.5),
                    )
                }),
                // Worked out for every geometry alike in `measurements`.
                Quantity::Turn => (None, None),
                Quantity::Corner => (
                    self.fan_at(target).map(|fan| fan.sums()[0].to_degrees()),
                    positions.get(&target).copied(),
                ),
                // Between the middles of the two vectors.
                Quantity::Dot => match (self.vector_value(target), self.vector_value(targets[1])) {
                    (Some((p, u)), Some((q, v))) => (
                        Some(u.x * v.x + u.y * v.y),
                        Some((p + u * 0.5 + q + v * 0.5) * 0.5),
                    ),
                    _ => (None, None),
                },
                Quantity::Ratio => self.ratio(targets, &positions, pixels_per_unit).unzip(),
                // Only some geometries have these, and measure them themselves.
                Quantity::CrossRatio | Quantity::Quadrance | Quantity::Redshift => (None, None),
            };
            let ends = match (quantity, kind) {
                (Quantity::Distance, _) => Some((targets[0], targets[1])),
                (Quantity::Length, Some(kind)) => self.segment_ends(kind),
                _ => None,
            };
            let dimension =
                ends.and_then(|(a, b)| self.dimension_between(&positions, a, b, pixels_per_unit));
            // The number is written on its dimension line when it has one.
            let anchor = dimension.as_ref().map(|d| d.middle).or(anchor);
            out.push(Measurement {
                id: object.id,
                // Infinity is a value (a length to a point at infinity); only NaN is undefined.
                value: value.filter(|v| !v.is_nan()),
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
    use std::f64::consts::{PI, TAU};

    fn value(c: &Construction, id: ObjectId) -> f64 {
        c.measurements(100.0)
            .iter()
            .find(|m| m.id == id)
            .and_then(|m| m.value)
            .expect("defined measurement")
    }

    #[test]
    fn euclidean_distance_length_and_slope() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 4.0)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let l = c.add_measure(Quantity::Length, vec![s]).unwrap();
        let m = c.add_measure(Quantity::Slope, vec![s]).unwrap();
        assert_eq!(value(&c, d), 5.0);
        assert_eq!(value(&c, l), 5.0);
        assert!((value(&c, m) - 4.0 / 3.0).abs() < 1e-12);
        // The label sits on the dimension line, 28 px (0.28 units at 100 px/unit) below the segment's middle.
        let label = c
            .measurements(100.0)
            .iter()
            .find(|x| x.id == d)
            .unwrap()
            .anchor;
        assert!((label - Vec2::new(1.5 + 0.8 * 0.28, 2.0 - 0.6 * 0.28)).length() < 1e-12);
    }

    #[test]
    fn a_euclidean_dimension_line_is_a_parallel_with_gauge_lines() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let ms = c.measurements(100.0);
        let dim = ms
            .iter()
            .find(|m| m.id == d)
            .unwrap()
            .dimension
            .clone()
            .unwrap();
        // Below a horizontal segment, the same length, 0.28 away; the gauge lines are perpendicular.
        assert_eq!(dim.line, vec![Vec2::new(0.0, -0.28), Vec2::new(4.0, -0.28)]);
        assert_eq!(dim.feet[0][0], Vec2::new(0.0, 0.0));
        assert!((dim.feet[1][1] - Vec2::new(4.0, -0.28 * 1.15)).length() < 1e-12);
        // The offset is a screen distance: zooming in brings it closer in world units.
        let zoomed = c.measurements(200.0)[0].dimension.clone().unwrap();
        assert!((zoomed.line[0].y + 0.14).abs() < 1e-12);
        // A vertical segment is dimensioned on its right.
        let up = c.add_point(Vec2::new(0.0, 3.0)).unwrap();
        let v = c.add_measure(Quantity::Distance, vec![a, up]).unwrap();
        let vd = c
            .measurements(100.0)
            .into_iter()
            .find(|m| m.id == v)
            .unwrap()
            .dimension
            .unwrap();
        assert!(vd.line[0].x > 0.0);
        // Other quantities have no dimension line.
        let s = c.add_segment(a, b).unwrap();
        let slope = c.add_measure(Quantity::Slope, vec![s]).unwrap();
        assert!(c
            .measurements(100.0)
            .into_iter()
            .find(|m| m.id == slope)
            .unwrap()
            .dimension
            .is_none());
    }

    #[test]
    fn a_vertical_line_has_no_slope() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 5.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let m = c.add_measure(Quantity::Slope, vec![line]).unwrap();
        let measured = c
            .measurements(100.0)
            .into_iter()
            .find(|x| x.id == m)
            .unwrap();
        assert_eq!(measured.value, None);
    }

    #[test]
    fn circle_polygon_and_sector_measures() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let p = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let circle = c.add_circle(o, p).unwrap();
        let r = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        let circumference = c.add_measure(Quantity::Length, vec![circle]).unwrap();
        let disk = c.add_measure(Quantity::Area, vec![circle]).unwrap();
        assert_eq!(value(&c, r), 2.0);
        assert!((value(&c, circumference) - TAU * 2.0).abs() < 1e-12);
        assert!((value(&c, disk) - PI * 4.0).abs() < 1e-12);

        let a = c.add_point(Vec2::new(0.0, 5.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 5.0)).unwrap();
        let d = c.add_point(Vec2::new(4.0, 8.0)).unwrap();
        let triangle = c.add_polygon(&[a, b, d]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![triangle]).unwrap();
        let perimeter = c.add_measure(Quantity::Perimeter, vec![triangle]).unwrap();
        assert_eq!(value(&c, area), 6.0);
        assert_eq!(value(&c, perimeter), 12.0);

        let end = c.add_point(Vec2::new(0.0, 2.0)).unwrap();
        let sector = c.add_sector(o, p, end).unwrap();
        let sector_area = c.add_measure(Quantity::Area, vec![sector]).unwrap();
        assert!(
            (value(&c, sector_area) - PI).abs() < 1e-12,
            "a quarter of the disk"
        );
        let arc = c.add_arc(o, p, end).unwrap();
        let arc_length = c.add_measure(Quantity::Length, vec![arc]).unwrap();
        assert!((value(&c, arc_length) - PI).abs() < 1e-12);
    }

    #[test]
    fn a_measurement_follows_a_dragged_point_and_dies_with_its_target() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 4.0)).unwrap();
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        c.move_point(b, Vec2::new(6.0, 8.0)).unwrap();
        assert_eq!(value(&c, d), 10.0);
        let graph = c.dependency_graph();
        assert!(graph.descendants(b).contains(&d));
        c.remove_object(b).unwrap();
        assert!(c.get(d).is_none());
    }

    #[test]
    fn wrong_targets_are_rejected() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        assert!(c.add_measure(Quantity::Distance, vec![a]).is_err());
        assert!(c.add_measure(Quantity::Distance, vec![a, a]).is_err());
        assert!(c.add_measure(Quantity::Distance, vec![a, s]).is_err());
        assert!(c.add_measure(Quantity::Area, vec![s]).is_err());
        assert!(c.add_measure(Quantity::Radius, vec![s]).is_err());
        assert!(c.add_measure(Quantity::Slope, vec![a]).is_err());
        assert!(c.add_measure(Quantity::Length, vec![ObjectId(99)]).is_err());
    }

    #[test]
    fn measurements_round_trip_and_loading_checks_their_targets() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 4.0)).unwrap();
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let json = c.to_json().unwrap();
        assert!(json.contains("\"measure\""));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        let bad = json.replace("\"distance\"", "\"area\"");
        assert!(Construction::from_json(&bad).is_err());
    }

    #[test]
    fn hyperbolic_lengths_and_infinity() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let rim = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        let ray = c.add_segment(a, rim).unwrap();
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let l = c.add_measure(Quantity::Length, vec![s]).unwrap();
        let to_rim = c.add_measure(Quantity::Distance, vec![b, rim]).unwrap();
        let ray_length = c.add_measure(Quantity::Length, vec![ray]).unwrap();
        // d(0, r) = 2 atanh(r) = ln((1+r)/(1-r)).
        assert!((value(&c, d) - (1.5_f64 / 0.5).ln()).abs() < 1e-12);
        assert_eq!(value(&c, d), value(&c, l));
        // Everything that reaches the boundary circle is infinitely long, and has an open dimension line.
        assert_eq!(value(&c, to_rim), f64::INFINITY);
        assert_eq!(value(&c, ray_length), f64::INFINITY);
        let ms = c.measurements(200.0);
        for id in [to_rim, ray_length] {
            let m = ms.iter().find(|m| m.id == id).unwrap();
            let dim = m.dimension.as_ref().unwrap();
            assert!(m.anchor.length() < 1.0 && dim.line.contains(&m.anchor));
        }
        // Other quantities do not exist here.
        assert!(c.add_measure(Quantity::Slope, vec![s]).is_err());
        assert!(c.add_measure(Quantity::Area, vec![s]).is_err());
    }

    #[test]
    fn a_dimension_line_to_infinity_is_open_at_the_boundary() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.1)).unwrap();
        let rim = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let left = c.add_point(Vec2::new(-1.0, 0.0)).unwrap();
        let ray = c.add_measure(Quantity::Distance, vec![a, rim]).unwrap();
        let backwards = c.add_measure(Quantity::Distance, vec![rim, a]).unwrap();
        let whole = c.add_measure(Quantity::Distance, vec![rim, left]).unwrap();
        let ms = c.measurements(100.0);
        let dim = |id| {
            ms.iter()
                .find(|m| m.id == id)
                .unwrap()
                .dimension
                .clone()
                .unwrap()
        };
        let on = |p: Vec2| DiskPoint::new(p).unwrap();

        // A ray: a gauge line at the end that is inside, none at infinity, and the line runs out to the rim.
        let ray_dim = dim(ray);
        assert_eq!(ray_dim.line.len(), DIMENSION_SAMPLES + 1);
        assert_eq!((ray_dim.feet[0].len(), ray_dim.feet[1].len()), (5, 0));
        assert!(ray_dim.line.iter().all(|p| p.length() < 1.0));
        assert!(ray_dim.line.last().unwrap().length() > 0.99);
        // It stands off the ray by the same distance all the way: at the start, and ahead of it.
        let stand = on(ray_dim.feet[0][0]).distance(on(ray_dim.line[0]));
        assert!(stand > 0.0);
        let ahead = a_hypercycle_distance(&c, a, rim, &ray_dim.line);
        assert!(
            ahead.iter().all(|d| (d - stand).abs() < 1e-6),
            "{ahead:?} {stand}"
        );
        // It stands towards the bottom of the screen, the ray running down to the right.
        assert!(ray_dim.line[0].y < ray_dim.feet[0][0].y);

        // The same ray named the other way round is the same line with its ends swapped.
        let back = dim(backwards);
        assert_eq!((back.feet[0].len(), back.feet[1].len()), (0, 5));
        let mut reversed = back.line.clone();
        reversed.reverse();
        assert_eq!(reversed, ray_dim.line);

        // A whole line: open at both ends, symmetric about its middle, below the line.
        let full = dim(whole);
        assert_eq!(full.line.len(), 2 * DIMENSION_SAMPLES + 1);
        assert!(full.feet[0].is_empty() && full.feet[1].is_empty());
        let n = full.line.len();
        for i in 0..n {
            assert!((full.line[i].x + full.line[n - 1 - i].x).abs() < 1e-9);
            assert!((full.line[i].y - full.line[n - 1 - i].y).abs() < 1e-9);
        }
        assert!(full.line[n / 2].y < 0.0 && full.line[n / 2].x.abs() < 1e-9);
        let label = ms.iter().find(|m| m.id == whole).unwrap().anchor;
        assert_eq!(label, full.line[n / 2]);
    }

    /// Hyperbolic distance from each point of `line` to the geodesic through `a` and `rim`.
    fn a_hypercycle_distance(
        c: &Construction,
        a: ObjectId,
        rim: ObjectId,
        line: &[Vec2],
    ) -> Vec<f64> {
        let positions = c.positions();
        let geodesic = HPoint::new(positions[&a])
            .unwrap()
            .geodesic_to(HPoint::new(positions[&rim]).unwrap())
            .unwrap();
        line.iter()
            .map(|p| {
                let p = DiskPoint::new(*p).unwrap();
                let foot = geodesic
                    .intersect(p.perpendicular_to(geodesic).unwrap())
                    .unwrap();
                p.distance(foot)
            })
            .collect()
    }

    #[test]
    fn hyperbolic_circles_and_polygons_are_measured_hyperbolically() {
        let mut c = Construction::new_hyperbolic();
        let o = c.add_point(Vec2::ZERO).unwrap();
        let edge = c.add_point(Vec2::new(0.4621171572600098, 0.0)).unwrap(); // tanh(0.5): hyperbolic distance 1
        let ring = c.add_circle(o, edge).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![ring]).unwrap();
        let length = c.add_measure(Quantity::Length, vec![ring]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![ring]).unwrap();
        assert!((value(&c, radius) - 2.0 * 0.4621171572600098_f64.atanh()).abs() < 1e-12);
        let r = value(&c, radius);
        assert!((value(&c, length) - std::f64::consts::TAU * r.sinh()).abs() < 1e-12);
        assert!((value(&c, area) - std::f64::consts::TAU * (r.cosh() - 1.0)).abs() < 1e-12);
        // The same circle given by radius, and moving its centre does not change any of it.
        let again = c.add_circle_radius(edge, r).unwrap();
        let same = c.add_measure(Quantity::Area, vec![again]).unwrap();
        assert!((value(&c, same) - value(&c, area)).abs() < 1e-12);
        // Moving the centre of a circle of given radius carries it along without changing its size.
        let fixed = c.add_measure(Quantity::Radius, vec![again]).unwrap();
        c.move_point(edge, Vec2::new(-0.2, 0.3)).unwrap();
        assert!((value(&c, fixed) - r).abs() < 1e-12);

        // A triangle: perimeter is the sum of the hyperbolic sides and the area is π minus its angles.
        let (a, b, d) = (
            c.add_point(Vec2::new(-0.4, -0.3)).unwrap(),
            c.add_point(Vec2::new(0.5, -0.2)).unwrap(),
            c.add_point(Vec2::new(0.1, 0.55)).unwrap(),
        );
        let tri = c.add_polygon(&[a, b, d]).unwrap();
        let perimeter = c.add_measure(Quantity::Perimeter, vec![tri]).unwrap();
        let triangle_area = c.add_measure(Quantity::Area, vec![tri]).unwrap();
        let sides = c.hyperbolic_distance(a, b).unwrap()
            + c.hyperbolic_distance(b, d).unwrap()
            + c.hyperbolic_distance(d, a).unwrap();
        assert!((value(&c, perimeter) - sides).abs() < 1e-12);
        let angles = c.hyperbolic_angle(d, a, b).unwrap()
            + c.hyperbolic_angle(a, b, d).unwrap()
            + c.hyperbolic_angle(b, d, a).unwrap();
        assert!((value(&c, triangle_area) - (std::f64::consts::PI - angles)).abs() < 1e-9);
        // An ideal triangle is infinitely long and has area π, wherever its corners are.
        let ideal: Vec<ObjectId> = [0.3_f64, 2.2, 4.4]
            .iter()
            .map(|t| c.add_point(Vec2::new(t.cos(), t.sin())).unwrap())
            .collect();
        let big = c.add_polygon(&ideal).unwrap();
        let p = c.add_measure(Quantity::Perimeter, vec![big]).unwrap();
        let ar = c.add_measure(Quantity::Area, vec![big]).unwrap();
        assert_eq!(value(&c, p), f64::INFINITY);
        assert!((value(&c, ar) - std::f64::consts::PI).abs() < 1e-9);
        // Still no slopes in the disk.
        assert!(c.add_measure(Quantity::Slope, vec![ring]).is_err());
    }

    #[test]
    fn a_hyperbolic_dimension_line_is_a_curve_equidistant_from_its_segment() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.4, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.2)).unwrap();
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let dim = c
            .measurements(200.0)
            .into_iter()
            .find(|m| m.id == d)
            .unwrap()
            .dimension
            .unwrap();
        assert_eq!(dim.line.len(), DIMENSION_SAMPLES + 1);
        // Both ends stand off by the same hyperbolic distance, and the gauge lines overshoot by 15 %.
        let on = |p: Vec2| DiskPoint::new(p).unwrap();
        let stand = on(dim.feet[0][0]).distance(on(dim.line[0]));
        let stand_end = on(dim.feet[1][0]).distance(on(*dim.line.last().unwrap()));
        assert!(
            stand > 0.0 && (stand - stand_end).abs() < 1e-9,
            "{stand} {stand_end}"
        );
        let overshoot = on(dim.feet[0][0]).distance(on(*dim.feet[0].last().unwrap()));
        assert!((overshoot - 1.15 * stand).abs() < 1e-9);
        // A hypercycle is not a geodesic: its middle bulges away from the chord of its ends.
        let mid = on(dim.line[DIMENSION_SAMPLES / 2]);
        let chord = on(dim.line[0]).midpoint(on(dim.line[DIMENSION_SAMPLES]));
        assert!(mid.distance(chord) > 1e-4);
        let label = c
            .measurements(200.0)
            .into_iter()
            .find(|m| m.id == d)
            .unwrap()
            .anchor;
        assert_eq!(label, dim.line[DIMENSION_SAMPLES / 2]);
    }

    #[test]
    fn a_hyperbolic_dimension_line_stays_round_however_close_to_the_boundary() {
        // Points near the boundary circle make the line bend fast in the picture: it is split where it turns,
        // so no two neighbouring pieces meet at a visible corner.
        let mut worst = 0.0_f64;
        for ra in [0.3, 0.9, 0.99] {
            for rb in [0.9, 0.999, 0.99999] {
                for da in (0..36).step_by(5) {
                    let ta = f64::from(da) * 10.0_f64.to_radians();
                    let a = Vec2::new(ra * ta.cos(), ra * ta.sin());
                    for k in (0..360).step_by(3) {
                        let t = f64::from(k).to_radians();
                        let b = Vec2::new(rb * t.cos(), rb * t.sin());
                        let Some(d) = hyperbolic_dimension(a, b, 0.28) else {
                            continue;
                        };
                        for w in d.line.windows(3) {
                            let (u, v) = (w[1] - w[0], w[2] - w[1]);
                            let c = (u.x * v.x + u.y * v.y) / (u.length() * v.length());
                            if c.is_finite() {
                                worst = worst.max(c.clamp(-1.0, 1.0).acos());
                            }
                        }
                        // The number stays on the line it labels.
                        assert!(d.line.iter().any(|p| p.distance(d.middle) < 0.2));
                    }
                }
            }
        }
        assert!(worst < 0.2, "the sharpest corner is {worst} radians");
    }
}
