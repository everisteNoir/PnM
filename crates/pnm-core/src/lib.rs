//! PnM's small, deterministic 2D geometry model.
//!
//! The core is UI-independent and is shared directly by every PnM frontend.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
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
    Point { position: Vec2 },
    Line { start: ObjectId, end: ObjectId },
    Circle { center: ObjectId, through: ObjectId },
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
        self.ensure_point(start)?;
        self.ensure_point(end)?;
        if start == end || self.point_position(start) == self.point_position(end) {
            return Err(GeometryError::IdenticalPoints);
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Line { start, end },
        });
        Ok(id)
    }

    pub fn add_circle(
        &mut self,
        center: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.ensure_point(center)?;
        self.ensure_point(through)?;
        if center == through || self.point_position(center) == self.point_position(through) {
            return Err(GeometryError::IdenticalPoints);
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Circle { center, through },
        });
        Ok(id)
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

    /// Removes an object and any objects that depend on it.
    pub fn remove_object(&mut self, id: ObjectId) -> Result<Vec<ObjectId>, GeometryError> {
        if self.get(id).is_none() {
            return Err(GeometryError::UnknownObject(id));
        }

        let mut removed = BTreeSet::new();
        removed.insert(id);
        loop {
            let previous_count = removed.len();
            for object in &self.objects {
                let depends_on_removed = match &object.kind {
                    ObjectKind::Point { .. } => false,
                    ObjectKind::Line { start, end } => {
                        removed.contains(start) || removed.contains(end)
                    }
                    ObjectKind::Circle { center, through } => {
                        removed.contains(center) || removed.contains(through)
                    }
                };
                if depends_on_removed {
                    removed.insert(object.id);
                }
            }
            if removed.len() == previous_count {
                break;
            }
        }

        self.objects.retain(|object| !removed.contains(&object.id));
        Ok(removed.into_iter().collect())
    }

    pub fn point_position(&self, id: ObjectId) -> Option<Vec2> {
        match &self.get(id)?.kind {
            ObjectKind::Point { position } => Some(*position),
            _ => None,
        }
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

        let point_positions: HashMap<ObjectId, Vec2> = self
            .objects
            .iter()
            .filter_map(|object| match &object.kind {
                ObjectKind::Point { position } => Some((object.id, *position)),
                _ => None,
            })
            .collect();

        for object in &self.objects {
            match &object.kind {
                ObjectKind::Point { position } => {
                    let px = ox + position.x * SCALE;
                    let py = oy - position.y * SCALE;
                    svg.push_str(&format!(
                        r##"<circle cx="{px:.3}" cy="{py:.3}" r="5" fill="#bd704d" stroke="#ffffff" stroke-width="2"/><text x="{:.3}" y="{:.3}" font-family="sans-serif" font-size="13" fill="#55534d">P{}</text>"##,
                        px + 10.0, py - 10.0, object.id.0
                    ));
                }
                ObjectKind::Line { start, end } => {
                    if let (Some(a), Some(b)) = (
                        point_positions.get(start).copied(),
                        point_positions.get(end).copied(),
                    ) {
                        let ax = ox + a.x * SCALE;
                        let ay = oy - a.y * SCALE;
                        let bx = ox + b.x * SCALE;
                        let by = oy - b.y * SCALE;
                        let dx = bx - ax;
                        let dy = by - ay;
                        let length = dx.hypot(dy);
                        if length > f64::EPSILON {
                            let ux = dx / length;
                            let uy = dy / length;
                            let extent = 2400.0;
                            svg.push_str(&format!(
                                r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#55788b" stroke-width="2"/>"##,
                                ax - ux * extent, ay - uy * extent, ax + ux * extent, ay + uy * extent
                            ));
                        }
                    }
                }
                ObjectKind::Circle { center, through } => {
                    if let (Some(c), Some(p)) = (
                        point_positions.get(center).copied(),
                        point_positions.get(through).copied(),
                    ) {
                        let cx = ox + c.x * SCALE;
                        let cy = oy - c.y * SCALE;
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
        let mut point_positions = HashMap::new();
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
                point_positions.insert(object.id, *position);
            }
        }

        if self.next_id == 0 || self.next_id <= largest_id {
            return Err(GeometryError::InvalidProject(
                "next_id must be greater than every existing object ID".into(),
            ));
        }

        let validate_point_reference = |id: ObjectId| -> Result<(), GeometryError> {
            if !ids.contains(&id) {
                Err(GeometryError::UnknownObject(id))
            } else if !point_positions.contains_key(&id) {
                Err(GeometryError::ExpectedPoint(id))
            } else {
                Ok(())
            }
        };

        for object in &self.objects {
            match &object.kind {
                ObjectKind::Point { .. } => {}
                ObjectKind::Line { start, end } => {
                    if start == end {
                        return Err(GeometryError::InvalidProject(
                            "a line must reference two different points".into(),
                        ));
                    }
                    validate_point_reference(*start)?;
                    validate_point_reference(*end)?;
                    if point_positions.get(start) == point_positions.get(end) {
                        return Err(GeometryError::InvalidProject(
                            "a line cannot be defined by coincident points".into(),
                        ));
                    }
                }
                ObjectKind::Circle { center, through } => {
                    if center == through {
                        return Err(GeometryError::InvalidProject(
                            "a circle must reference two different points".into(),
                        ));
                    }
                    validate_point_reference(*center)?;
                    validate_point_reference(*through)?;
                    if point_positions.get(center) == point_positions.get(through) {
                        return Err(GeometryError::InvalidProject(
                            "a circle must have a non-zero radius".into(),
                        ));
                    }
                }
            }
        }
        Ok(())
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

    fn ensure_point(&self, id: ObjectId) -> Result<(), GeometryError> {
        match self.get(id) {
            Some(GeometryObject {
                kind: ObjectKind::Point { .. },
                ..
            }) => Ok(()),
            Some(_) => Err(GeometryError::ExpectedPoint(id)),
            None => Err(GeometryError::UnknownObject(id)),
        }
    }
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
}
