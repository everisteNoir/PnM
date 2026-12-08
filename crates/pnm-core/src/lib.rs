//! PnM's small, deterministic 2D geometry model.
//!
//! The core is UI-independent and is shared directly by every PnM frontend.

pub mod history;

pub use history::History;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::fmt;

pub const PROJECT_FORMAT_VERSION: u32 = 1;
pub const MAX_PROJECT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_OBJECTS: usize = 100_000;
pub const MAX_ABS_COORDINATE: f64 = 1_000_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f64 {
        (self - other).length()
    }

    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// Rounds both coordinates to the nearest multiple of `step` (grid snapping).
    /// A non-positive or non-finite `step` returns the point unchanged, and
    /// negative zero is normalized to zero.
    pub fn snapped(self, step: f64) -> Self {
        if !(step.is_finite() && step > 0.0) {
            return self;
        }
        let snap = |value: f64| {
            let rounded = (value / step).round() * step;
            if rounded == 0.0 {
                0.0
            } else {
                rounded
            }
        };
        Self::new(snap(self.x), snap(self.y))
    }

    pub fn is_valid(self) -> bool {
        self.is_finite() && self.x.abs() <= MAX_ABS_COORDINATE && self.y.abs() <= MAX_ABS_COORDINATE
    }
}

impl std::ops::Add for Vec2 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl std::ops::Sub for Vec2 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl std::ops::Mul<f64> for Vec2 {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u32);

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryObject {
    pub id: ObjectId,
    pub kind: ObjectKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ObjectKind {
    Point {
        position: Vec2,
    },
    Line {
        start: ObjectId,
        end: ObjectId,
    },
    Circle {
        center: ObjectId,
        through: ObjectId,
    },
    /// Finite segment between two points.
    Segment {
        start: ObjectId,
        end: ObjectId,
    },
    /// Half-line starting at `start` and passing through `through`.
    Ray {
        start: ObjectId,
        through: ObjectId,
    },
    /// Infinite line through `through`, perpendicular to a straight `reference`
    /// (line, segment, ray, or another derived straight line).
    Perpendicular {
        through: ObjectId,
        reference: ObjectId,
    },
    /// Infinite line through `through`, parallel to a straight `reference`.
    Parallel {
        through: ObjectId,
        reference: ObjectId,
    },
    /// Derived point halfway between two points.
    Midpoint {
        a: ObjectId,
        b: ObjectId,
    },
    /// Derived point where two curves meet. `index` (0 or 1) selects one of two
    /// solutions. Line/segment/ray with circle: 0 is the smaller parameter along
    /// the line direction. Circle with circle: 0 is on the left of `first -> second`
    /// centre direction. Two straight curves have a single solution, index 0.
    Intersection {
        first: ObjectId,
        second: ObjectId,
        index: u8,
    },
}

impl ObjectKind {
    /// Objects this object is defined from.
    pub fn dependencies(&self) -> Vec<ObjectId> {
        match self {
            Self::Point { .. } => Vec::new(),
            Self::Line { start, end } | Self::Segment { start, end } => vec![*start, *end],
            Self::Circle { center, through } => vec![*center, *through],
            Self::Ray { start, through } => vec![*start, *through],
            Self::Midpoint { a, b } => vec![*a, *b],
            Self::Perpendicular { through, reference } | Self::Parallel { through, reference } => {
                vec![*through, *reference]
            }
            Self::Intersection { first, second, .. } => vec![*first, *second],
        }
    }

    /// True for lines, segments, rays, derived lines and circles.
    pub fn is_curve(&self) -> bool {
        self.is_straight() || matches!(self, Self::Circle { .. })
    }

    /// True for objects with a direction: lines, segments, rays and derived lines.
    pub fn is_straight(&self) -> bool {
        matches!(
            self,
            Self::Line { .. }
                | Self::Segment { .. }
                | Self::Ray { .. }
                | Self::Perpendicular { .. }
                | Self::Parallel { .. }
        )
    }

    /// True for objects that are points (free or derived).
    pub fn is_point(&self) -> bool {
        matches!(
            self,
            Self::Point { .. } | Self::Midpoint { .. } | Self::Intersection { .. }
        )
    }
}

/// Numeric policy (see docs/ARCHITECTURE.md): all geometry is `f64`, coordinates are
/// limited to `MAX_ABS_COORDINATE`, and decisions that would otherwise flip on
/// rounding noise use these two tolerances. Nothing is silently clamped: a result
/// outside the coordinate range is reported as undefined.
///
/// Relative tolerance for "parallel", "tangent", "concentric" and "touching circles"
/// decisions, scaled by the size of the operands.
pub const RELATIVE_TOLERANCE: f64 = 1e-12;
/// Absolute slack on the parameter of a segment or ray, so that an intersection
/// exactly at an end point is still found despite rounding.
pub const PARAMETER_TOLERANCE: f64 = 1e-9;
const EPSILON: f64 = RELATIVE_TOLERANCE;

/// The explicit "built from" relation between objects: an object's parents are
/// the objects it is defined from; its children are the objects defined from it.
/// Built in one pass, so queries are cheap even for very deep constructions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependencyGraph {
    parents: HashMap<ObjectId, Vec<ObjectId>>,
    children: HashMap<ObjectId, Vec<ObjectId>>,
}

impl DependencyGraph {
    /// Direct parents (what the object is built from), in definition order.
    pub fn parents(&self, id: ObjectId) -> &[ObjectId] {
        self.parents.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Direct children (objects built from this one), ordered by ID.
    pub fn children(&self, id: ObjectId) -> &[ObjectId] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Every object that depends on `id`, directly or indirectly, ordered by ID.
    /// Does not include `id` itself.
    pub fn descendants(&self, id: ObjectId) -> Vec<ObjectId> {
        self.reach(id, &self.children)
    }

    /// Every object `id` is built from, directly or indirectly, ordered by ID.
    /// Does not include `id` itself.
    pub fn ancestors(&self, id: ObjectId) -> Vec<ObjectId> {
        self.reach(id, &self.parents)
    }

    fn reach(&self, start: ObjectId, edges: &HashMap<ObjectId, Vec<ObjectId>>) -> Vec<ObjectId> {
        let mut seen = BTreeSet::new();
        let mut stack = vec![start];
        while let Some(current) = stack.pop() {
            for next in edges.get(&current).into_iter().flatten() {
                if *next != start && seen.insert(*next) {
                    stack.push(*next);
                }
            }
        }
        seen.into_iter().collect()
    }
}

/// A straight object as `origin + t * direction` for `t` in `min..=max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StraightGeometry {
    pub origin: Vec2,
    pub direction: Vec2,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Copy)]
enum Curve {
    /// Origin, direction, allowed parameter range for `origin + t * direction`.
    Straight {
        origin: Vec2,
        direction: Vec2,
        min: f64,
        max: f64,
    },
    Circle {
        center: Vec2,
        radius: f64,
    },
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn in_range(t: f64, min: f64, max: f64) -> bool {
    t >= min - PARAMETER_TOLERANCE && t <= max + PARAMETER_TOLERANCE
}

fn intersect_curves(first: Curve, second: Curve, index: u8) -> Option<Vec2> {
    let result = match (first, second) {
        (
            Curve::Straight {
                origin: p,
                direction: r,
                min: min1,
                max: max1,
            },
            Curve::Straight {
                origin: q,
                direction: s,
                min: min2,
                max: max2,
            },
        ) => {
            if index != 0 {
                return None;
            }
            let denominator = cross(r, s);
            if denominator.abs() <= EPSILON * r.length() * s.length() {
                return None;
            }
            let t = cross(q - p, s) / denominator;
            let u = cross(q - p, r) / denominator;
            if !in_range(t, min1, max1) || !in_range(u, min2, max2) {
                return None;
            }
            p + r * t
        }
        (
            Curve::Straight {
                origin,
                direction,
                min,
                max,
            },
            Curve::Circle { center, radius },
        )
        | (
            Curve::Circle { center, radius },
            Curve::Straight {
                origin,
                direction,
                min,
                max,
            },
        ) => {
            let f = origin - center;
            let a = dot(direction, direction);
            let b = 2.0 * dot(f, direction);
            let c = dot(f, f) - radius * radius;
            let mut discriminant = b * b - 4.0 * a * c;
            if discriminant < 0.0 {
                if discriminant < -EPSILON * (b * b).max(4.0 * a * c.abs()) {
                    return None;
                }
                discriminant = 0.0;
            }
            let root = discriminant.sqrt();
            let t = if index == 0 {
                (-b - root) / (2.0 * a)
            } else {
                (-b + root) / (2.0 * a)
            };
            if !in_range(t, min, max) {
                return None;
            }
            origin + direction * t
        }
        (
            Curve::Circle {
                center: c1,
                radius: r1,
            },
            Curve::Circle {
                center: c2,
                radius: r2,
            },
        ) => {
            let delta = c2 - c1;
            let d = delta.length();
            let scale = r1.max(r2).max(d);
            if d <= EPSILON * scale {
                return None;
            }
            if d > r1 + r2 + EPSILON * scale || d < (r1 - r2).abs() - EPSILON * scale {
                return None;
            }
            let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
            let h = (r1 * r1 - a * a).max(0.0).sqrt();
            let base = c1 + delta * (a / d);
            let left = Vec2::new(-delta.y, delta.x) * (h / d);
            if index == 0 {
                base + left
            } else {
                base - left
            }
        }
    };
    result.is_valid().then_some(result)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Construction {
    pub schema_version: u32,
    pub next_id: u32,
    pub objects: Vec<GeometryObject>,
}

impl Default for Construction {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    InvalidCoordinate,
    IdExhausted,
    UnknownObject(ObjectId),
    ExpectedPoint(ObjectId),
    ExpectedCurve(ObjectId),
    ExpectedStraight(ObjectId),
    /// A derived or referenced point has no position with the current inputs.
    UndefinedPoint(ObjectId),
    NoIntersection,
    InvalidIntersectionIndex,
    IdenticalPoints,
    UnsupportedFormatVersion(u32),
    InvalidProject(String),
    Serialization(String),
}

impl fmt::Display for GeometryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate => write!(
                f,
                "coordinates must be finite and within the supported range"
            ),
            Self::IdExhausted => write!(f, "the construction has exhausted its object IDs"),
            Self::UnknownObject(id) => write!(f, "object {id} does not exist"),
            Self::ExpectedPoint(id) => write!(f, "object {id} is not a point"),
            Self::ExpectedCurve(id) => {
                write!(f, "object {id} is not a line, segment, ray or circle")
            }
            Self::ExpectedStraight(id) => {
                write!(f, "object {id} is not a line, segment or ray")
            }
            Self::UndefinedPoint(id) => write!(f, "point {id} is currently undefined"),
            Self::NoIntersection => write!(f, "these objects do not intersect"),
            Self::InvalidIntersectionIndex => write!(f, "intersection index must be 0 or 1"),
            Self::IdenticalPoints => write!(f, "choose two different points"),
            Self::UnsupportedFormatVersion(version) => {
                write!(f, "project format version {version} is not supported")
            }
            Self::InvalidProject(message) => write!(f, "invalid project: {message}"),
            Self::Serialization(message) => write!(f, "project serialization failed: {message}"),
        }
    }
}

impl Error for GeometryError {}

impl Construction {
    pub fn new() -> Self {
        Self {
            schema_version: PROJECT_FORMAT_VERSION,
            next_id: 1,
            objects: Vec::new(),
        }
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    pub fn objects(&self) -> &[GeometryObject] {
        &self.objects
    }

    pub fn get(&self, id: ObjectId) -> Option<&GeometryObject> {
        self.objects.iter().find(|object| object.id == id)
    }

    pub fn add_point(&mut self, position: Vec2) -> Result<ObjectId, GeometryError> {
        if !position.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Point { position },
        });
        Ok(id)
    }

    pub fn add_line(&mut self, start: ObjectId, end: ObjectId) -> Result<ObjectId, GeometryError> {
        self.add_two_point_object(start, end, ObjectKind::Line { start, end })
    }

    pub fn add_segment(
        &mut self,
        start: ObjectId,
        end: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_two_point_object(start, end, ObjectKind::Segment { start, end })
    }

    pub fn add_ray(
        &mut self,
        start: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_two_point_object(start, through, ObjectKind::Ray { start, through })
    }

    /// Adds a line through `through` perpendicular to a straight object.
    pub fn add_perpendicular(
        &mut self,
        through: ObjectId,
        reference: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_derived_line(through, reference, |through, reference| {
            ObjectKind::Perpendicular { through, reference }
        })
    }

    /// Adds a line through `through` parallel to a straight object.
    pub fn add_parallel(
        &mut self,
        through: ObjectId,
        reference: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_derived_line(through, reference, |through, reference| {
            ObjectKind::Parallel { through, reference }
        })
    }

    pub fn add_midpoint(&mut self, a: ObjectId, b: ObjectId) -> Result<ObjectId, GeometryError> {
        self.defined_point(a)?;
        self.defined_point(b)?;
        if a == b {
            return Err(GeometryError::IdenticalPoints);
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Midpoint { a, b },
        });
        Ok(id)
    }

    /// Adds the point where two curves meet. Fails if they do not meet now.
    pub fn add_intersection(
        &mut self,
        first: ObjectId,
        second: ObjectId,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        if index > 1 {
            return Err(GeometryError::InvalidIntersectionIndex);
        }
        if first == second {
            return Err(GeometryError::NoIntersection);
        }
        let positions = self.positions();
        let a = self.curve(first, &positions)?;
        let b = self.curve(second, &positions)?;
        if intersect_curves(a, b, index).is_none() {
            return Err(GeometryError::NoIntersection);
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Intersection {
                first,
                second,
                index,
            },
        });
        Ok(id)
    }

    pub fn add_circle(
        &mut self,
        center: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_two_point_object(center, through, ObjectKind::Circle { center, through })
    }

    pub fn move_point(&mut self, id: ObjectId, position: Vec2) -> Result<(), GeometryError> {
        if !position.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        let object = self
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or(GeometryError::UnknownObject(id))?;
        match &mut object.kind {
            ObjectKind::Point { position: current } => {
                *current = position;
                Ok(())
            }
            _ => Err(GeometryError::ExpectedPoint(id)),
        }
    }

    /// Builds the dependency graph for the current construction.
    /// Nearest point on any line, segment, ray or circle within `tolerance` of
    /// `position` (world units), or `None`. Objects that are `exclude` or depend
    /// on it are skipped, so a point being dragged cannot snap to its own
    /// constructions.
    pub fn snap_to_object(
        &self,
        position: Vec2,
        tolerance: f64,
        exclude: Option<ObjectId>,
    ) -> Option<Vec2> {
        let positions = self.positions();
        let index: HashMap<ObjectId, &GeometryObject> = self
            .objects
            .iter()
            .map(|object| (object.id, object))
            .collect();
        let skipped = exclude.map_or_else(Vec::new, |id| {
            let mut ids = self.dependency_graph().descendants(id);
            ids.push(id);
            ids
        });
        let mut best: Option<(f64, Vec2)> = None;
        for object in &self.objects {
            if skipped.contains(&object.id) {
                continue;
            }
            let Some(curve) = curve_of(&index, object.id, &positions) else {
                continue;
            };
            let candidate = match curve {
                Curve::Straight {
                    origin,
                    direction,
                    min,
                    max,
                } => {
                    let along = (position.x - origin.x) * direction.x
                        + (position.y - origin.y) * direction.y;
                    let t = (along / (direction.x * direction.x + direction.y * direction.y))
                        .clamp(min, max);
                    Vec2::new(origin.x + t * direction.x, origin.y + t * direction.y)
                }
                Curve::Circle { center, radius } => {
                    let dx = position.x - center.x;
                    let dy = position.y - center.y;
                    let length = dx.hypot(dy);
                    if length == 0.0 {
                        continue;
                    }
                    Vec2::new(
                        center.x + dx / length * radius,
                        center.y + dy / length * radius,
                    )
                }
            };
            let distance = (candidate.x - position.x).hypot(candidate.y - position.y);
            if distance <= tolerance && best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, candidate));
            }
        }
        best.map(|(_, point)| point)
    }

    pub fn dependency_graph(&self) -> DependencyGraph {
        let mut graph = DependencyGraph::default();
        for object in &self.objects {
            let parents = object.kind.dependencies();
            for parent in &parents {
                graph.children.entry(*parent).or_default().push(object.id);
            }
            if !parents.is_empty() {
                graph.parents.insert(object.id, parents);
            }
        }
        for children in graph.children.values_mut() {
            children.sort();
            children.dedup();
        }
        graph
    }

    /// Removes an object and any objects that depend on it.
    pub fn remove_object(&mut self, id: ObjectId) -> Result<Vec<ObjectId>, GeometryError> {
        if self.get(id).is_none() {
            return Err(GeometryError::UnknownObject(id));
        }

        let mut removed: BTreeSet<ObjectId> = self
            .dependency_graph()
            .descendants(id)
            .into_iter()
            .collect();
        removed.insert(id);

        self.objects.retain(|object| !removed.contains(&object.id));
        Ok(removed.into_iter().collect())
    }

    /// Position of a free or derived point. `None` if the object is not a
    /// point or a derived point is currently undefined.
    pub fn point_position(&self, id: ObjectId) -> Option<Vec2> {
        self.positions().get(&id).copied()
    }

    /// Geometry of every straight object that is currently defined.
    pub fn straight_geometries(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        let positions = self.positions();
        let index: HashMap<ObjectId, &GeometryObject> = self
            .objects
            .iter()
            .map(|object| (object.id, object))
            .collect();
        self.objects
            .iter()
            .filter_map(|object| match curve_of(&index, object.id, &positions)? {
                Curve::Straight {
                    origin,
                    direction,
                    min,
                    max,
                } => Some((
                    object.id,
                    StraightGeometry {
                        origin,
                        direction,
                        min,
                        max,
                    },
                )),
                Curve::Circle { .. } => None,
            })
            .collect()
    }

    /// Current positions of every point that is defined, computed in ID order.
    /// Derived points that cannot be evaluated (for example an intersection of
    /// curves that no longer meet) are absent.
    pub fn positions(&self) -> HashMap<ObjectId, Vec2> {
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut positions: HashMap<ObjectId, Vec2> = HashMap::new();
        let index: HashMap<ObjectId, &GeometryObject> = self
            .objects
            .iter()
            .map(|object| (object.id, object))
            .collect();
        for object in ordered {
            let position = match &object.kind {
                ObjectKind::Point { position } => Some(*position),
                ObjectKind::Midpoint { a, b } => match (positions.get(a), positions.get(b)) {
                    (Some(a), Some(b)) => Some((*a + *b) * 0.5),
                    _ => None,
                },
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                } => match (
                    curve_of(&index, *first, &positions),
                    curve_of(&index, *second, &positions),
                ) {
                    (Some(a), Some(b)) => intersect_curves(a, b, *which),
                    _ => None,
                },
                _ => None,
            };
            if let Some(position) = position {
                positions.insert(object.id, position);
            }
        }
        positions
    }

    pub fn to_json(&self) -> Result<String, GeometryError> {
        serde_json::to_string_pretty(self)
            .map_err(|error| GeometryError::Serialization(error.to_string()))
    }

    pub fn from_json(source: &str) -> Result<Self, GeometryError> {
        if source.len() > MAX_PROJECT_BYTES {
            return Err(GeometryError::InvalidProject(format!(
                "project exceeds the {} MiB import limit",
                MAX_PROJECT_BYTES / (1024 * 1024)
            )));
        }
        let construction: Self = serde_json::from_str(source)
            .map_err(|error| GeometryError::InvalidProject(error.to_string()))?;
        construction.validate()?;
        Ok(construction)
    }

    /// Export a simple, vector-based SVG preview of the construction.
    /// The SVG is deliberately self-contained and uses only generated numeric
    /// values and stable object IDs; no user-provided markup is embedded.
    pub fn to_svg(&self) -> Result<String, GeometryError> {
        self.validate()?;
        const WIDTH: f64 = 1200.0;
        const HEIGHT: f64 = 760.0;
        const SCALE: f64 = 52.0;
        let ox = WIDTH / 2.0;
        let oy = HEIGHT / 2.0;
        let mut svg = String::from(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="760" viewBox="0 0 1200 760">
<rect width="1200" height="760" fill="#fbfaf7"/>
<g stroke="#eeece6" stroke-width="1">"##,
        );
        let mut x = 0.0;
        while x <= WIDTH {
            svg.push_str(&format!(
                r#"<line x1="{x:.1}" y1="0" x2="{x:.1}" y2="760"/>"#
            ));
            x += SCALE;
        }
        let mut y = 0.0;
        while y <= HEIGHT {
            svg.push_str(&format!(
                r#"<line x1="0" y1="{y:.1}" x2="1200" y2="{y:.1}"/>"#
            ));
            y += SCALE;
        }
        svg.push_str(r##"</g><g stroke="#c9c5bb" stroke-width="1.2"><line x1="0" y1="380" x2="1200" y2="380"/><line x1="600" y1="0" x2="600" y2="760"/></g>"##);

        let point_positions = self.positions();
        let straights = self.straight_geometries();
        let screen = |p: Vec2| (ox + p.x * SCALE, oy - p.y * SCALE);
        // Straight objects are clipped far outside the canvas; `min`/`max`
        // are the allowed parameters along start -> end.
        let straight = |svg: &mut String, a: Vec2, b: Vec2, min: f64, max: f64| {
            let (ax, ay) = screen(a);
            let (bx, by) = screen(b);
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx.hypot(dy);
            if length > f64::EPSILON {
                let extent = 2400.0 / length;
                let t0 = min.max(-extent);
                let t1 = max.min(extent);
                svg.push_str(&format!(
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#55788b" stroke-width="2"/>"##,
                    ax + dx * t0, ay + dy * t0, ax + dx * t1, ay + dy * t1
                ));
            }
        };

        for object in &self.objects {
            match &object.kind {
                ObjectKind::Point { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Intersection { .. } => {
                    if let Some(position) = point_positions.get(&object.id) {
                        let (px, py) = screen(*position);
                        svg.push_str(&format!(
                            r##"<circle cx="{px:.3}" cy="{py:.3}" r="5" fill="#bd704d" stroke="#ffffff" stroke-width="2"/><text x="{:.3}" y="{:.3}" font-family="sans-serif" font-size="13" fill="#55534d">P{}</text>"##,
                            px + 10.0, py - 10.0, object.id.0
                        ));
                    }
                }
                ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::Parallel { .. } => {
                    if let Some(g) = straights.get(&object.id) {
                        straight(&mut svg, g.origin, g.origin + g.direction, g.min, g.max);
                    }
                }
                ObjectKind::Circle { center, through } => {
                    if let (Some(c), Some(p)) = (
                        point_positions.get(center).copied(),
                        point_positions.get(through).copied(),
                    ) {
                        let (cx, cy) = screen(c);
                        let radius = c.distance(p) * SCALE;
                        svg.push_str(&format!(
                            r##"<circle cx="{cx:.3}" cy="{cy:.3}" r="{radius:.3}" fill="none" stroke="#bd704d" stroke-width="2"/>"##
                        ));
                    }
                }
            }
            svg.push('\n');
        }
        svg.push_str("</svg>");
        Ok(svg)
    }

    pub fn validate(&self) -> Result<(), GeometryError> {
        if self.objects.len() > MAX_OBJECTS {
            return Err(GeometryError::InvalidProject(format!(
                "project exceeds the {MAX_OBJECTS} object limit"
            )));
        }
        if self.schema_version != PROJECT_FORMAT_VERSION {
            return Err(GeometryError::UnsupportedFormatVersion(self.schema_version));
        }

        let mut ids = BTreeSet::new();
        let mut largest_id = 0;
        for object in &self.objects {
            if object.id.0 == 0 || !ids.insert(object.id) {
                return Err(GeometryError::InvalidProject(
                    "object IDs must be unique and non-zero".into(),
                ));
            }
            largest_id = largest_id.max(object.id.0);
            if let ObjectKind::Point { position } = &object.kind {
                if !position.is_valid() {
                    return Err(GeometryError::InvalidCoordinate);
                }
            }
        }

        if self.next_id == 0 || self.next_id <= largest_id {
            return Err(GeometryError::InvalidProject(
                "next_id must be greater than every existing object ID".into(),
            ));
        }

        let kinds: HashMap<ObjectId, &ObjectKind> = self
            .objects
            .iter()
            .map(|object| (object.id, &object.kind))
            .collect();
        let positions = self.positions();
        for object in &self.objects {
            // Referenced objects must exist, have the right type and be created
            // earlier (smaller ID). The ID order rules out dependency cycles.
            for (slot, dependency) in object.kind.dependencies().into_iter().enumerate() {
                let kind = kinds
                    .get(&dependency)
                    .ok_or(GeometryError::UnknownObject(dependency))?;
                match (&object.kind, slot) {
                    (ObjectKind::Intersection { .. }, _) if !kind.is_curve() => {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::Perpendicular { .. } | ObjectKind::Parallel { .. }, 1)
                        if !kind.is_straight() =>
                    {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (
                        ObjectKind::Intersection { .. }
                        | ObjectKind::Perpendicular { .. }
                        | ObjectKind::Parallel { .. },
                        _,
                    ) => {}
                    _ if !kind.is_point() => return Err(GeometryError::ExpectedPoint(dependency)),
                    _ => {}
                }
                if dependency >= object.id {
                    return Err(GeometryError::InvalidProject(
                        "an object may only reference objects with smaller IDs".into(),
                    ));
                }
            }
            let dependencies = object.kind.dependencies();
            match &object.kind {
                ObjectKind::Point { .. } => {}
                ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::Midpoint { .. } => {
                    if dependencies[0] == dependencies[1] {
                        return Err(GeometryError::InvalidProject(
                            "an object must reference two different points".into(),
                        ));
                    }
                    if !matches!(object.kind, ObjectKind::Midpoint { .. })
                        && positions.contains_key(&dependencies[0])
                        && positions.get(&dependencies[0]) == positions.get(&dependencies[1])
                    {
                        return Err(GeometryError::InvalidProject(
                            "an object cannot be defined by coincident points".into(),
                        ));
                    }
                }
                ObjectKind::Perpendicular { .. } | ObjectKind::Parallel { .. } => {}
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                } => {
                    if first == second {
                        return Err(GeometryError::InvalidProject(
                            "an intersection needs two different objects".into(),
                        ));
                    }
                    if *index > 1 {
                        return Err(GeometryError::InvalidIntersectionIndex);
                    }
                }
            }
        }
        Ok(())
    }

    fn add_two_point_object(
        &mut self,
        first: ObjectId,
        second: ObjectId,
        kind: ObjectKind,
    ) -> Result<ObjectId, GeometryError> {
        let a = self.defined_point(first)?;
        let b = self.defined_point(second)?;
        if first == second || a == b {
            return Err(GeometryError::IdenticalPoints);
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject { id, kind });
        Ok(id)
    }

    fn add_derived_line(
        &mut self,
        through: ObjectId,
        reference: ObjectId,
        make: impl FnOnce(ObjectId, ObjectId) -> ObjectKind,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(through)?;
        let object = self
            .get(reference)
            .ok_or(GeometryError::UnknownObject(reference))?;
        if !object.kind.is_straight() {
            return Err(GeometryError::ExpectedStraight(reference));
        }
        self.curve(reference, &self.positions())?;
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: make(through, reference),
        });
        Ok(id)
    }

    fn defined_point(&self, id: ObjectId) -> Result<Vec2, GeometryError> {
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        if !object.kind.is_point() {
            return Err(GeometryError::ExpectedPoint(id));
        }
        self.point_position(id)
            .ok_or(GeometryError::UndefinedPoint(id))
    }

    fn curve(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<Curve, GeometryError> {
        let index: HashMap<ObjectId, &GeometryObject> = self
            .objects
            .iter()
            .map(|object| (object.id, object))
            .collect();
        if !index.contains_key(&id) {
            return Err(GeometryError::UnknownObject(id));
        }
        match curve_of(&index, id, positions) {
            Some(curve) => Ok(curve),
            None => {
                // Distinguish "not a curve" from "curve with an undefined point".
                match index.get(&id).map(|object| &object.kind) {
                    Some(
                        ObjectKind::Line { .. }
                        | ObjectKind::Segment { .. }
                        | ObjectKind::Ray { .. }
                        | ObjectKind::Circle { .. },
                    ) => Err(GeometryError::UndefinedPoint(id)),
                    _ => Err(GeometryError::ExpectedCurve(id)),
                }
            }
        }
    }

    fn allocate_id(&mut self) -> Result<ObjectId, GeometryError> {
        if self.objects.len() >= MAX_OBJECTS {
            return Err(GeometryError::InvalidProject(format!(
                "construction exceeds the {MAX_OBJECTS} object limit"
            )));
        }
        let id = ObjectId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(GeometryError::IdExhausted)?;
        Ok(id)
    }
}

fn curve_of(
    index: &HashMap<ObjectId, &GeometryObject>,
    id: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
) -> Option<Curve> {
    let straight = |start: &ObjectId, end: &ObjectId, min: f64, max: f64| {
        let origin = *positions.get(start)?;
        let direction = *positions.get(end)? - origin;
        (direction.length() > 0.0).then_some(Curve::Straight {
            origin,
            direction,
            min,
            max,
        })
    };
    match &index.get(&id)?.kind {
        ObjectKind::Line { start, end } => straight(start, end, f64::NEG_INFINITY, f64::INFINITY),
        ObjectKind::Segment { start, end } => straight(start, end, 0.0, 1.0),
        ObjectKind::Ray { start, through } => straight(start, through, 0.0, f64::INFINITY),
        ObjectKind::Perpendicular { through, .. } | ObjectKind::Parallel { through, .. } => {
            let direction = straight_direction(index, id, positions)?;
            Some(Curve::Straight {
                origin: *positions.get(through)?,
                direction,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::Circle { center, through } => {
            let center = *positions.get(center)?;
            let radius = center.distance(*positions.get(through)?);
            (radius > 0.0).then_some(Curve::Circle { center, radius })
        }
        _ => None,
    }
}

/// Direction of a straight object. Derived lines follow their reference chain
/// iteratively (a perpendicular turns the direction by 90 degrees), so long
/// chains cannot overflow the stack.
fn straight_direction(
    index: &HashMap<ObjectId, &GeometryObject>,
    start: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
) -> Option<Vec2> {
    let mut id = start;
    let mut quarter_turns = 0u32;
    for _ in 0..=index.len() {
        match &index.get(&id)?.kind {
            ObjectKind::Line { start, end } | ObjectKind::Segment { start, end } => {
                return rotate(*positions.get(end)? - *positions.get(start)?, quarter_turns);
            }
            ObjectKind::Ray { start, through } => {
                return rotate(
                    *positions.get(through)? - *positions.get(start)?,
                    quarter_turns,
                );
            }
            ObjectKind::Parallel { reference, .. } => id = *reference,
            ObjectKind::Perpendicular { reference, .. } => {
                quarter_turns += 1;
                id = *reference;
            }
            _ => return None,
        }
    }
    None
}

fn rotate(direction: Vec2, quarter_turns: u32) -> Option<Vec2> {
    if direction.length() <= 0.0 {
        return None;
    }
    Some(if quarter_turns % 2 == 1 {
        Vec2::new(-direction.y, direction.x)
    } else {
        direction
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_points_with_stable_incrementing_ids() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::new(1.0, 2.0)).unwrap();
        let b = construction.add_point(Vec2::new(-3.0, 4.0)).unwrap();
        assert_eq!(a, ObjectId(1));
        assert_eq!(b, ObjectId(2));
    }

    #[test]
    fn rejects_non_finite_point_coordinates() {
        let mut construction = Construction::new();
        assert_eq!(
            construction.add_point(Vec2::new(f64::NAN, 0.0)),
            Err(GeometryError::InvalidCoordinate)
        );
    }

    #[test]
    fn rejects_coordinates_outside_the_supported_range() {
        let mut construction = Construction::new();
        assert_eq!(
            construction.add_point(Vec2::new(MAX_ABS_COORDINATE + 1.0, 0.0)),
            Err(GeometryError::InvalidCoordinate)
        );
    }

    #[test]
    fn a_line_requires_two_existing_points() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::ZERO).unwrap();
        assert!(construction.add_line(a, ObjectId(99)).is_err());
    }

    #[test]
    fn creates_lines_and_circles_from_points() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = construction.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let line = construction.add_line(a, b).unwrap();
        assert!(matches!(
            &construction.get(line).unwrap().kind,
            ObjectKind::Line { .. }
        ));
        let circle = construction.add_circle(a, b).unwrap();
        assert!(matches!(
            &construction.get(circle).unwrap().kind,
            ObjectKind::Circle { .. }
        ));
    }

    #[test]
    fn rejects_lines_and_circles_from_coincident_points() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::new(2.0, 3.0)).unwrap();
        let b = construction.add_point(Vec2::new(2.0, 3.0)).unwrap();
        assert_eq!(
            construction.add_line(a, b),
            Err(GeometryError::IdenticalPoints)
        );
        assert_eq!(
            construction.add_circle(a, b),
            Err(GeometryError::IdenticalPoints)
        );
    }

    #[test]
    fn rejects_unknown_fields_in_project_data() {
        let invalid = r#"{
          "schema_version": 1,
          "next_id": 1,
          "objects": [],
          "future_payload": true
        }"#;
        assert!(Construction::from_json(invalid).is_err());
    }

    #[test]
    fn moving_a_point_preserves_object_identity() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::ZERO).unwrap();
        construction.move_point(a, Vec2::new(5.0, 6.0)).unwrap();
        assert_eq!(construction.point_position(a), Some(Vec2::new(5.0, 6.0)));
    }

    #[test]
    fn deleting_a_point_also_deletes_dependents() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::ZERO).unwrap();
        let b = construction.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let line = construction.add_line(a, b).unwrap();
        let removed = construction.remove_object(a).unwrap();
        assert!(removed.contains(&a));
        assert!(removed.contains(&line));
        assert!(construction.get(b).is_some());
        assert_eq!(construction.object_count(), 1);
    }

    #[test]
    fn project_round_trip_preserves_objects() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::new(1.25, -2.5)).unwrap();
        let b = construction.add_point(Vec2::new(3.0, 4.0)).unwrap();
        construction.add_line(a, b).unwrap();
        let encoded = construction.to_json().unwrap();
        let decoded = Construction::from_json(&encoded).unwrap();
        assert_eq!(construction, decoded);
    }

    #[test]
    fn rejects_projects_with_dangling_references() {
        let invalid = r#"{
          "schema_version": 1,
          "next_id": 3,
          "objects": [
            {"id": 1, "kind": {"type": "line", "data": {"start": 1, "end": 2}}}
          ]
        }"#;
        assert!(Construction::from_json(invalid).is_err());
    }

    #[test]
    fn exports_a_valid_svg_document() {
        let mut construction = Construction::new();
        let a = construction.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = construction.add_point(Vec2::new(2.0, 1.0)).unwrap();
        construction.add_line(a, b).unwrap();
        let svg = construction.to_svg().unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<circle"));
        assert!(svg.contains("<line"));
        assert!(svg.ends_with("</svg>"));
    }

    #[test]
    fn rejects_oversized_project_text_before_deserializing() {
        let source = " ".repeat(MAX_PROJECT_BYTES + 1);
        assert!(matches!(
            Construction::from_json(&source),
            Err(GeometryError::InvalidProject(_))
        ));
    }

    #[test]
    fn rejects_unknown_project_versions() {
        let invalid = r#"{"schema_version": 42, "next_id": 1, "objects": []}"#;
        assert!(matches!(
            Construction::from_json(invalid),
            Err(GeometryError::UnsupportedFormatVersion(42))
        ));
    }

    fn approx(a: Vec2, x: f64, y: f64) {
        assert!(
            (a.x - x).abs() < 1e-9 && (a.y - y).abs() < 1e-9,
            "{a:?} != ({x}, {y})"
        );
    }

    fn pts(c: &mut Construction, coords: &[(f64, f64)]) -> Vec<ObjectId> {
        coords
            .iter()
            .map(|(x, y)| c.add_point(Vec2::new(*x, *y)).unwrap())
            .collect()
    }

    #[test]
    fn midpoint_follows_its_parents() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 2.0)]);
        let m = c.add_midpoint(p[0], p[1]).unwrap();
        approx(c.point_position(m).unwrap(), 2.0, 1.0);
        c.move_point(p[1], Vec2::new(10.0, 0.0)).unwrap();
        approx(c.point_position(m).unwrap(), 5.0, 0.0);
        assert_eq!(
            c.add_midpoint(p[0], p[0]),
            Err(GeometryError::IdenticalPoints)
        );
        let line = c.add_line(p[0], p[1]).unwrap();
        assert_eq!(
            c.add_midpoint(line, p[0]),
            Err(GeometryError::ExpectedPoint(line))
        );
    }

    #[test]
    fn midpoints_can_be_used_by_other_objects() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (2.0, 0.0), (0.0, 4.0)]);
        let m1 = c.add_midpoint(p[0], p[1]).unwrap();
        let m2 = c.add_midpoint(m1, p[2]).unwrap();
        approx(c.point_position(m2).unwrap(), 0.5, 2.0);
        let seg = c.add_segment(m1, m2).unwrap();
        // Deleting a root removes everything built on it.
        let removed = c.remove_object(p[0]).unwrap();
        assert!(removed.contains(&m1) && removed.contains(&m2) && removed.contains(&seg));
    }

    #[test]
    fn segment_and_ray_intersections_respect_their_extent() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (2.0, 0.0), (3.0, -1.0), (3.0, 1.0)]);
        let seg = c.add_segment(p[0], p[1]).unwrap();
        let ray = c.add_ray(p[0], p[1]).unwrap();
        let vertical = c.add_line(p[2], p[3]).unwrap();
        // x = 3 is beyond the segment but on the ray.
        assert_eq!(
            c.add_intersection(seg, vertical, 0),
            Err(GeometryError::NoIntersection)
        );
        let hit = c.add_intersection(ray, vertical, 0).unwrap();
        approx(c.point_position(hit).unwrap(), 3.0, 0.0);
        // Moving the vertical line away makes the point undefined, not an error.
        c.move_point(p[2], Vec2::new(-3.0, -1.0)).unwrap();
        c.move_point(p[3], Vec2::new(-3.0, 1.0)).unwrap();
        assert_eq!(c.point_position(hit), None);
        assert!(c.validate().is_ok());
    }

    #[test]
    fn parallel_lines_do_not_intersect() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        let a = c.add_line(p[0], p[1]).unwrap();
        let b = c.add_line(p[2], p[3]).unwrap();
        assert_eq!(
            c.add_intersection(a, b, 0),
            Err(GeometryError::NoIntersection)
        );
        assert_eq!(
            c.add_intersection(a, b, 2),
            Err(GeometryError::InvalidIntersectionIndex)
        );
        assert_eq!(
            c.add_intersection(a, a, 0),
            Err(GeometryError::NoIntersection)
        );
        assert_eq!(
            c.add_intersection(a, p[0], 0),
            Err(GeometryError::ExpectedCurve(p[0]))
        );
    }

    #[test]
    fn line_circle_solutions_are_ordered_along_the_line() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (5.0, 0.0), (-2.0, 0.0), (2.0, 0.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let line = c.add_line(p[2], p[3]).unwrap();
        let first = c.add_intersection(line, circle, 0).unwrap();
        let second = c.add_intersection(circle, line, 1).unwrap();
        approx(c.point_position(first).unwrap(), -5.0, 0.0);
        approx(c.point_position(second).unwrap(), 5.0, 0.0);
        // A segment that stops inside the circle only reaches one solution.
        let seg = c.add_segment(p[2], p[3]).unwrap();
        assert_eq!(
            c.add_intersection(seg, circle, 1),
            Err(GeometryError::NoIntersection)
        );
    }

    #[test]
    fn tangent_line_touches_circle_once() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (0.0, 1.0), (-1.0, 1.0), (1.0, 1.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let line = c.add_line(p[2], p[3]).unwrap();
        let t = c.add_intersection(line, circle, 0).unwrap();
        approx(c.point_position(t).unwrap(), 0.0, 1.0);
    }

    #[test]
    fn circle_circle_solutions_are_left_then_right() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (2.0, 0.0), (2.0, 0.0), (4.0, 0.0)]);
        let a = c.add_circle(p[0], p[1]).unwrap();
        let b = c.add_circle(p[2], p[3]).unwrap();
        let left = c.add_intersection(a, b, 0).unwrap();
        let right = c.add_intersection(a, b, 1).unwrap();
        approx(c.point_position(left).unwrap(), 1.0, 3f64.sqrt());
        approx(c.point_position(right).unwrap(), 1.0, -(3f64.sqrt()));
        // Far apart circles do not meet.
        c.move_point(p[3], Vec2::new(100.0, 0.0)).unwrap();
        c.move_point(p[2], Vec2::new(98.0, 0.0)).unwrap();
        assert_eq!(c.point_position(left), None);
    }

    #[test]
    fn derived_objects_round_trip_through_json() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0), (2.0, -1.0), (2.0, 1.0)]);
        let seg = c.add_segment(p[0], p[1]).unwrap();
        let line = c.add_line(p[2], p[3]).unwrap();
        c.add_intersection(seg, line, 0).unwrap();
        c.add_midpoint(p[0], p[1]).unwrap();
        c.add_ray(p[0], p[3]).unwrap();
        let decoded = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(c, decoded);
        assert!(decoded.to_svg().unwrap().contains("<line"));
    }

    #[test]
    fn rejects_forward_and_cyclic_references() {
        let forward = r#"{"schema_version":1,"next_id":4,"objects":[
          {"id":1,"kind":{"type":"point","data":{"position":{"x":0,"y":0}}}},
          {"id":2,"kind":{"type":"midpoint","data":{"a":1,"b":3}}},
          {"id":3,"kind":{"type":"midpoint","data":{"a":1,"b":2}}}]}"#;
        assert!(Construction::from_json(forward).is_err());
        let bad_index = r#"{"schema_version":1,"next_id":7,"objects":[
          {"id":1,"kind":{"type":"point","data":{"position":{"x":0,"y":0}}}},
          {"id":2,"kind":{"type":"point","data":{"position":{"x":1,"y":0}}}},
          {"id":3,"kind":{"type":"point","data":{"position":{"x":0,"y":1}}}},
          {"id":4,"kind":{"type":"line","data":{"start":1,"end":2}}},
          {"id":5,"kind":{"type":"line","data":{"start":1,"end":3}}},
          {"id":6,"kind":{"type":"intersection","data":{"first":4,"second":5,"index":7}}}]}"#;
        assert!(
            Construction::from_json(bad_index).unwrap_err()
                == GeometryError::InvalidIntersectionIndex
        );
    }

    #[test]
    fn intersection_must_reference_curves_not_points() {
        let src = r#"{"schema_version":1,"next_id":4,"objects":[
          {"id":1,"kind":{"type":"point","data":{"position":{"x":0,"y":0}}}},
          {"id":2,"kind":{"type":"point","data":{"position":{"x":1,"y":0}}}},
          {"id":3,"kind":{"type":"intersection","data":{"first":1,"second":2,"index":0}}}]}"#;
        assert!(matches!(
            Construction::from_json(src),
            Err(GeometryError::ExpectedCurve(_))
        ));
    }

    #[test]
    fn perpendicular_and_parallel_follow_their_reference() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0)]);
        let base = c.add_segment(p[0], p[1]).unwrap();
        let perp = c.add_perpendicular(p[2], base).unwrap();
        let par = c.add_parallel(p[2], base).unwrap();
        let g = c.straight_geometries();
        let (gp, gq) = (g[&perp], g[&par]);
        approx(gp.origin, 1.0, 3.0);
        assert!(dot(gp.direction, Vec2::new(4.0, 0.0)).abs() < 1e-9);
        assert!(cross(gq.direction, Vec2::new(4.0, 0.0)).abs() < 1e-9);
        assert!(gp.min.is_infinite() && gp.max.is_infinite());
        // The perpendicular meets the base line at the foot of the perpendicular.
        let line = c.add_line(p[0], p[1]).unwrap();
        let foot = c.add_intersection(perp, line, 0).unwrap();
        approx(c.point_position(foot).unwrap(), 1.0, 0.0);
        // Moving the reference turns the perpendicular.
        c.move_point(p[1], Vec2::new(0.0, 4.0)).unwrap();
        let g = c.straight_geometries();
        assert!(cross(g[&perp].direction, Vec2::new(1.0, 0.0)).abs() < 1e-9);
        assert!(cross(g[&par].direction, Vec2::new(0.0, 1.0)).abs() < 1e-9);
    }

    #[test]
    fn derived_lines_can_reference_derived_lines() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (2.0, 1.0), (5.0, 5.0)]);
        let base = c.add_line(p[0], p[1]).unwrap();
        let perp = c.add_perpendicular(p[2], base).unwrap();
        let perp_of_perp = c.add_perpendicular(p[2], perp).unwrap();
        let par_of_perp = c.add_parallel(p[0], perp).unwrap();
        let g = c.straight_geometries();
        assert!(cross(g[&perp_of_perp].direction, Vec2::new(2.0, 1.0)).abs() < 1e-9);
        assert!(dot(g[&par_of_perp].direction, Vec2::new(2.0, 1.0)).abs() < 1e-9);
        // Deleting the base removes the whole chain.
        let removed = c.remove_object(base).unwrap();
        assert!(removed.contains(&perp) && removed.contains(&perp_of_perp));
        assert!(removed.contains(&par_of_perp));
    }

    #[test]
    fn derived_lines_need_a_straight_reference_and_a_point() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (1.0, 0.0), (2.0, 2.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let line = c.add_line(p[0], p[1]).unwrap();
        assert_eq!(
            c.add_perpendicular(p[2], circle),
            Err(GeometryError::ExpectedStraight(circle))
        );
        assert_eq!(
            c.add_parallel(p[2], p[1]),
            Err(GeometryError::ExpectedStraight(p[1]))
        );
        assert_eq!(
            c.add_parallel(line, line),
            Err(GeometryError::ExpectedPoint(line))
        );
        assert_eq!(
            c.add_parallel(p[2], ObjectId(99)),
            Err(GeometryError::UnknownObject(ObjectId(99)))
        );
    }

    #[test]
    fn derived_lines_round_trip_and_export() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (3.0, 0.0), (1.0, 2.0)]);
        let base = c.add_line(p[0], p[1]).unwrap();
        c.add_perpendicular(p[2], base).unwrap();
        c.add_parallel(p[2], base).unwrap();
        let decoded = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(c, decoded);
        assert_eq!(
            decoded.to_svg().unwrap().matches("<line").count() - grid_lines(),
            3
        );
        let bad = r#"{"schema_version":1,"next_id":5,"objects":[
          {"id":1,"kind":{"type":"point","data":{"position":{"x":0,"y":0}}}},
          {"id":2,"kind":{"type":"point","data":{"position":{"x":1,"y":0}}}},
          {"id":3,"kind":{"type":"circle","data":{"center":1,"through":2}}},
          {"id":4,"kind":{"type":"parallel","data":{"through":1,"reference":3}}}]}"#;
        assert_eq!(
            Construction::from_json(bad).unwrap_err(),
            GeometryError::ExpectedStraight(ObjectId(3))
        );
    }

    fn grid_lines() -> usize {
        // The SVG background grid and axes are also <line> elements.
        Construction::new()
            .to_svg()
            .unwrap()
            .matches("<line")
            .count()
    }

    #[test]
    fn dependency_graph_reports_parents_children_and_closures() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (2.0, -2.0)]);
        let base = c.add_line(p[0], p[1]).unwrap();
        let perp = c.add_perpendicular(p[2], base).unwrap();
        let other = c.add_line(p[0], p[3]).unwrap();
        let hit = c.add_intersection(perp, other, 0).unwrap();
        let g = c.dependency_graph();
        assert_eq!(g.parents(hit), &[perp, other]);
        assert_eq!(g.parents(p[0]), &[]);
        assert_eq!(g.children(p[0]), &[base, other]);
        assert_eq!(g.descendants(p[0]), vec![base, perp, other, hit]);
        assert_eq!(
            g.ancestors(hit),
            vec![p[0], p[1], p[2], p[3], base, perp, other]
        );
        assert_eq!(g.descendants(hit), Vec::<ObjectId>::new());
        assert_eq!(g.children(ObjectId(999)), &[]);
        // Siblings are not descendants.
        assert!(!g.descendants(p[3]).contains(&base));
    }

    #[test]
    fn removal_uses_the_graph_and_keeps_unrelated_objects() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0), (1.0, 3.0), (2.0, -2.0)]);
        let base = c.add_line(p[0], p[1]).unwrap();
        let other = c.add_line(p[2], p[3]).unwrap();
        let removed = c.remove_object(p[1]).unwrap();
        assert_eq!(removed, vec![p[1], base]);
        assert!(c.get(other).is_some() && c.get(p[0]).is_some());
        assert_eq!(
            c.remove_object(ObjectId(77)),
            Err(GeometryError::UnknownObject(ObjectId(77)))
        );
    }

    #[test]
    fn deleting_the_root_of_a_very_deep_chain_is_fast() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::ZERO).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        // Build a long midpoint chain directly; adding through the public API
        // would recompute positions for every step.
        let mut previous = b;
        for _ in 0..20_000 {
            let id = c.allocate_id().unwrap();
            c.objects.push(GeometryObject {
                id,
                kind: ObjectKind::Midpoint { a, b: previous },
            });
            previous = id;
        }
        assert!(c.validate().is_ok());
        let graph = c.dependency_graph();
        assert_eq!(graph.descendants(b).len(), 20_000);
        assert_eq!(graph.ancestors(previous).len(), 20_001);
        assert_eq!(c.remove_object(b).unwrap().len(), 20_001);
        assert_eq!(c.object_count(), 1);
    }

    #[test]
    fn snapping_rounds_to_the_nearest_grid_step() {
        let p = Vec2::new(1.26, -0.74).snapped(0.5);
        assert_eq!(p, Vec2::new(1.5, -0.5));
        // -0.1 snaps to 0, not to negative zero.
        assert!(Vec2::new(-0.1, 0.1).snapped(1.0).x.is_sign_positive());
        assert_eq!(Vec2::new(0.3, 0.7).snapped(0.0), Vec2::new(0.3, 0.7));
        assert_eq!(Vec2::new(0.3, 0.7).snapped(f64::NAN), Vec2::new(0.3, 0.7));
        assert_eq!(Vec2::new(0.3, 0.7).snapped(-1.0), Vec2::new(0.3, 0.7));
        let once = Vec2::new(3.17159, 2.61828).snapped(0.25);
        assert_eq!(once.snapped(0.25), once);
    }

    #[test]
    fn near_tangent_lines_follow_the_tolerance_policy() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (0.0, 1.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        // A line 1e-14 above the circle's top is treated as tangent...
        let q = pts(&mut c, &[(-1.0, 1.0 + 1e-14), (1.0, 1.0 + 1e-14)]);
        let tangent = c.add_line(q[0], q[1]).unwrap();
        assert!(c.add_intersection(tangent, circle, 0).is_ok());
        // ...but 1e-6 above it clearly misses.
        let r = pts(&mut c, &[(-1.0, 1.0 + 1e-6), (1.0, 1.0 + 1e-6)]);
        let miss = c.add_line(r[0], r[1]).unwrap();
        assert_eq!(
            c.add_intersection(miss, circle, 0),
            Err(GeometryError::NoIntersection)
        );
    }

    #[test]
    fn nearly_parallel_lines_are_parallel_but_a_visible_angle_is_not() {
        let mut c = Construction::new();
        let p = pts(
            &mut c,
            &[
                (0.0, 0.0),
                (1.0, 0.0),
                (0.0, 1.0),
                (1.0, 1.0 + 1e-14),
                (5.0, 2.0),
            ],
        );
        let a = c.add_line(p[0], p[1]).unwrap();
        let almost = c.add_line(p[2], p[3]).unwrap();
        assert_eq!(
            c.add_intersection(a, almost, 0),
            Err(GeometryError::NoIntersection)
        );
        let tilted = c.add_line(p[2], p[4]).unwrap();
        assert!(c.add_intersection(a, tilted, 0).is_ok());
    }

    #[test]
    fn an_intersection_at_a_segment_end_point_is_found() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (1.0, 0.0), (1.0, -1.0), (1.0, 1.0)]);
        let seg = c.add_segment(p[0], p[1]).unwrap();
        let vertical = c.add_line(p[2], p[3]).unwrap();
        let hit = c.add_intersection(seg, vertical, 0).unwrap();
        approx(c.point_position(hit).unwrap(), 1.0, 0.0);
    }

    #[test]
    fn results_outside_the_coordinate_range_are_undefined_not_clamped() {
        let mut c = Construction::new();
        // Two almost parallel lines that meet far beyond MAX_ABS_COORDINATE.
        let p = pts(
            &mut c,
            &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0 - 1e-9)],
        );
        let a = c.add_line(p[0], p[1]).unwrap();
        let b = c.add_line(p[2], p[3]).unwrap();
        assert_eq!(
            c.add_intersection(a, b, 0),
            Err(GeometryError::NoIntersection)
        );
    }

    #[test]
    fn random_constructions_stay_valid_finite_and_round_trip() {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..30 {
            let mut c = Construction::new();
            for _ in 0..150 {
                let n = c.objects.len();
                let ids: Vec<ObjectId> = c.objects.iter().map(|o| o.id).collect();
                let pick = |r: u64| ids[(r % n.max(1) as u64) as usize];
                let (a, b) = (next(), next());
                if n < 2 {
                    let x = (a % 2001) as f64 / 100.0 - 10.0;
                    let y = (b % 2001) as f64 / 100.0 - 10.0;
                    let _ = c.add_point(Vec2::new(x, y));
                    continue;
                }
                let (first, second) = (pick(a), pick(b));
                // Errors (wrong kinds, parallel lines, ...) are expected and must
                // leave the construction untouched; only successes are checked.
                let _ = match next() % 9 {
                    0 => c.add_point(Vec2::new(
                        (a % 2001) as f64 / 100.0 - 10.0,
                        (b % 2001) as f64 / 100.0 - 10.0,
                    )),
                    1 => c.add_line(first, second),
                    2 => c.add_circle(first, second),
                    3 => c.add_segment(first, second),
                    4 => c.add_ray(first, second),
                    5 => c.add_midpoint(first, second),
                    6 => c.add_perpendicular(first, second),
                    7 => c.add_parallel(first, second),
                    _ => c.add_intersection(first, second, (a % 2) as u8),
                };
                if next() % 5 == 0 {
                    let id = pick(next());
                    let x = (b % 2001) as f64 / 100.0 - 10.0;
                    let _ = c.move_point(id, Vec2::new(x, -x));
                }
                assert!(c.validate().is_ok());
            }
            for p in c.positions().values() {
                assert!(p.x.is_finite() && p.y.is_finite());
                assert!(p.x.abs() <= MAX_ABS_COORDINATE && p.y.abs() <= MAX_ABS_COORDINATE);
            }
            let restored = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(restored, c);
            assert!(c.to_svg().is_ok());
        }
    }

    #[test]
    fn snapping_to_objects_picks_the_nearest_curve_within_tolerance() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)]);
        let seg = c.add_segment(p[0], p[1]).unwrap();
        let circle = c.add_circle(p[0], p[2]).unwrap();
        let _ = (seg, circle);
        // Near the segment: projected onto it.
        let on_segment = c.snap_to_object(Vec2::new(2.0, 0.1), 0.2, None).unwrap();
        approx(on_segment, 2.0, 0.0);
        // Near the circle (radius 3), beyond the segment's end: projected radially.
        let on_circle = c.snap_to_object(Vec2::new(0.1, 3.05), 0.3, None).unwrap();
        assert!((on_circle.x.hypot(on_circle.y) - 3.0).abs() < 1e-9);
        // Too far away: no snap.
        assert!(c.snap_to_object(Vec2::new(2.0, 1.5), 0.2, None).is_none());
        // A segment is clamped to its end points, not extended.
        let end = c.snap_to_object(Vec2::new(4.05, 0.05), 0.2, None).unwrap();
        approx(end, 4.0, 0.0);
    }

    #[test]
    fn snapping_ignores_objects_built_from_the_excluded_point() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0)]);
        let _ = c.add_segment(p[0], p[1]).unwrap();
        assert!(c
            .snap_to_object(Vec2::new(2.0, 0.0), 0.2, Some(p[1]))
            .is_none());
        assert!(c.snap_to_object(Vec2::new(2.0, 0.0), 0.2, None).is_some());
    }
}
