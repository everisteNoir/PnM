//! Live 3D constructions: the 2D toolset lifted to space. Free points carry (x, y, z); every other
//! object is derived from earlier ones (smaller ids), so moving a point moves everything built on it.
//! [`Construction::solid_items`] turns the current state into drawable [`Item`]s for the 3D view.

use crate::geometry::PolyhedronKind;
use crate::net::{self, Net};
use crate::round_cone::{tilted_normal, tilted_ring, Cone, Section};
use crate::space::{circle_run, Item, ItemKind, Vec3};
use crate::turned::{EdgeRun, Given, Turned};
use crate::{expr, Construction, GeometryError, PARAMETER_TOLERANCE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

pub type SolidId = u32;

/// Most live 3D objects in one document.
pub const MAX_SOLIDS: usize = 5_000;
const MAX_BASE: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum SolidKind {
    Point {
        position: Vec3,
    },
    Midpoint {
        a: SolidId,
        b: SolidId,
    },
    /// A point given by a formula over slider values and other 3D points, written as GeoGebra does
    /// (`(t * B) + ((1 - t) * A)`). `refs` binds each point name in the formula to an earlier object.
    ExprPoint {
        expr: String,
        refs: Vec<(String, SolidId)>,
    },
    Segment {
        a: SolidId,
        b: SolidId,
    },
    Line {
        a: SolidId,
        b: SolidId,
    },
    Ray {
        a: SolidId,
        b: SolidId,
    },
    /// Line through `through` parallel to the straight object `line`.
    ParallelLine {
        through: SolidId,
        line: SolidId,
    },
    /// The line of hyperbolic space through `through` that meets the straight object `line` at infinity; `index` (0 or 1)
    /// picks the end of `line` it goes to.
    LimitingLine {
        through: SolidId,
        line: SolidId,
        index: u8,
    },
    /// Line through `through` perpendicular to `plane`.
    PerpLine {
        through: SolidId,
        plane: SolidId,
    },
    /// Plane through three points.
    Plane {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    /// Plane through `through` perpendicular to the direction `a` to `b`.
    PerpPlane {
        through: SolidId,
        a: SolidId,
        b: SolidId,
    },
    /// Plane through `through` parallel to `plane`.
    ParallelPlane {
        through: SolidId,
        plane: SolidId,
    },
    Sphere {
        center: SolidId,
        through: SolidId,
    },
    SphereRadius {
        center: SolidId,
        radius: f64,
    },
    /// Circle through three points.
    Circle {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    Polygon {
        vertices: Vec<SolidId>,
    },
    /// Pyramid over a planar base polygon with the given apex.
    Pyramid {
        base: Vec<SolidId>,
        apex: SolidId,
    },
    /// Prism over a base polygon, translated by the vector from `base[0]` to `top`.
    Prism {
        base: Vec<SolidId>,
        top: SolidId,
    },
    /// Cube with edge `a`-`b`, standing on the side of the plane `a b c` that `c` is on.
    Cube {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    /// The convex solid spanned by points: the smallest one that holds all of them.
    Hull {
        points: Vec<SolidId>,
    },
    /// The solid with equal edges, one of them `a`-`b` in a face in the plane `a b c`, on the side of `c`; it stands on the
    /// side of that plane a cube with these points does.
    Regular {
        shape: PolyhedronKind,
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    LinePlane {
        line: SolidId,
        plane: SolidId,
    },
    PlanePlane {
        a: SolidId,
        b: SolidId,
    },
    /// `index` (0 or 1) picks the nearer-first intersection along the line.
    LineSphere {
        line: SolidId,
        sphere: SolidId,
        index: u8,
    },
    PlaneSphere {
        plane: SolidId,
        sphere: SolidId,
    },
    /// A point held on a straight object, a plane, a sphere or a circle. `at` says where, in terms that
    /// move with the object: on a straight object `at.x` is the multiple of its direction from its origin;
    /// on a plane `at` is the offset from its middle; on a sphere or circle, the direction from the centre.
    PointOn {
        object: SolidId,
        at: Vec3,
    },
    /// The line from `from` touching `sphere`, in the plane of `from`, the sphere's centre and `toward`;
    /// `index` (0 or 1) picks one of the two.
    TangentLine {
        sphere: SolidId,
        from: SolidId,
        toward: SolidId,
        index: u8,
    },
    /// The shorter arc about `center` from `start` towards `end` (as far round as `end`'s direction).
    Arc {
        center: SolidId,
        start: SolidId,
        end: SolidId,
    },
    /// [`SolidKind::Arc`] with its two radii, filled.
    Sector {
        center: SolidId,
        start: SolidId,
        end: SolidId,
    },
    /// The half circle on the diameter `a`-`b`, on the side of `toward`.
    Semicircle {
        a: SolidId,
        b: SolidId,
        toward: SolidId,
    },
    /// The arrow from `a` to `b`: a segment with an arrowhead at `b`.
    Vector {
        a: SolidId,
        b: SolidId,
    },
    /// The plane touching `sphere` at `point`, which must lie on it.
    TangentPlane {
        sphere: SolidId,
        point: SolidId,
    },
    /// The plane through the middle of `a`-`b`, perpendicular to it (the points equally far from both).
    BisectorPlane {
        a: SolidId,
        b: SolidId,
    },
    /// The line through `vertex` that splits the angle `a`-`vertex`-`b` (undefined for a straight angle,
    /// which has a whole plane of bisecting directions).
    AngleBisector {
        a: SolidId,
        vertex: SolidId,
        b: SolidId,
    },
    /// Mirror image of `point` in `plane`.
    Reflect {
        point: SolidId,
        plane: SolidId,
    },
    /// `point` turned by `degrees` about the straight object `axis` (anticlockwise seen from the end
    /// the axis points to).
    Rotate {
        point: SolidId,
        axis: SolidId,
        degrees: f64,
    },
    /// `point` moved by the vector `from` -> `to`.
    Translate {
        point: SolidId,
        from: SolidId,
        to: SolidId,
    },
    /// `point` scaled by `factor` about `center`.
    Dilate {
        point: SolidId,
        center: SolidId,
        factor: f64,
    },
    /// A measured length, angle, area or volume, shown as a label in space.
    Measure {
        quantity: SolidQuantity,
        targets: Vec<SolidId>,
    },
    /// The round cone of two nappes with its apex at `apex` and its axis through `toward`, drawn as far as `toward` is.
    /// Its generators make the angle `degrees` with the axis, or that of the formula `by` of the sliders.
    Cone {
        apex: SolidId,
        toward: SolidId,
        degrees: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// The plane through `through` turned by `degrees`, or by the formula `by` of the sliders, from standing across the
    /// axis of `cone`.
    TiltedPlane {
        cone: SolidId,
        through: SolidId,
        degrees: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// The curve `plane` cuts from `cone`: a circle, an ellipse, a parabola or a hyperbola; one or two lines, or the
    /// apex alone, when the plane goes through the apex.
    PlaneCone {
        plane: SolidId,
        cone: SolidId,
    },
    /// A sphere that touches `cone` along a circle and `plane` at one point; `index` (0 or 1) picks one of the two.
    Dandelin {
        plane: SolidId,
        cone: SolidId,
        index: u8,
    },
    /// The circle along which `sphere` touches `cone`.
    ConeTouch {
        cone: SolidId,
        sphere: SolidId,
    },
    /// The point at which `sphere` touches `plane`.
    PlaneTouch {
        plane: SolidId,
        sphere: SolidId,
    },
    /// The point at which the straight object `line` goes through the outline of `circle`, such as a generator of a cone
    /// and a circle round it.
    LineCircle {
        line: SolidId,
        circle: SolidId,
    },
    /// The solid between a circle of the radius `radius` about `base` and one of the radius `top_radius` about `top`, both
    /// across the line of the two points: a cylinder when the radii are the same, a cone when one of them is 0, else a
    /// frustum of a cone. The formulas `by` and `top_by` of the sliders give the radii where they are set.
    Frustum {
        base: SolidId,
        top: SolidId,
        radius: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
        top_radius: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top_by: Option<String>,
    },
    /// What lies between the graph of `y = expression` and the axis Ox from `from` to `to`, turned by `degrees` about that
    /// axis. The expression may use the functions of the document; the formulas `from_by`, `to_by` and `by` of the
    /// sliders give the numbers where they are set.
    Revolution {
        expression: String,
        from: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_by: Option<String>,
        to: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to_by: Option<String>,
        degrees: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
}

/// A number of an object, the formula of the sliders that gives it, and whether it is an angle.
type Dial<'a> = (&'a mut f64, &'a mut Option<String>, bool);

/// What a 3D measurement measures, and the objects it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolidQuantity {
    /// Between two points.
    Distance,
    /// Of a segment, or the circumference of a circle.
    Length,
    /// At the middle one of three points, in degrees.
    Angle,
    /// Of a polygon, a circle, a sphere or the faces of a solid.
    Area,
    Perimeter,
    /// Of a sphere, cube, pyramid or prism.
    Volume,
    /// Of a sphere or circle.
    Radius,
}

/// The ends of a segment or a vector.
fn segment_ends(kind: &SolidKind) -> Option<(SolidId, SolidId)> {
    match *kind {
        SolidKind::Segment { a, b } | SolidKind::Vector { a, b } => Some((a, b)),
        _ => None,
    }
}

fn check_name_offset(offset: Option<[f64; 2]>) -> Result<(), GeometryError> {
    crate::Style {
        name_offset: offset,
        ..crate::Style::default()
    }
    .validate()
}

/// Largest rotation angle or scale factor accepted.
const MAX_TRANSFORM_PARAMETER: f64 = 1_000_000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    pub id: SolidId,
    pub kind: SolidKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A point that leaves a trail as it moves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trace: bool,
    /// A straight line drawn with its name beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_shown: bool,
    /// How far that name was moved on the screen, along the line and away from it, in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_offset: Option<[f64; 2]>,
    /// How far a solid with flat faces is drawn opened to its net: 0 is the solid, 1 the net in the plane of its first face.
    #[serde(default, skip_serializing_if = "is_closed")]
    pub unfold: f64,
}

fn is_closed(unfold: &f64) -> bool {
    *unfold == 0.0
}

impl Solid {
    /// The name it goes by: its own, or, for a point, the one it is drawn with.
    pub(crate) fn written_name(&self) -> Option<String> {
        let drawn = || self.kind.is_point().then(|| format!("P{}", self.id));
        self.label.clone().or_else(drawn)
    }
}

/// The name of an object that the 3D view writes beside its line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpaceName {
    pub id: u32,
    /// An object of the plane, shown in space, and not one of space.
    pub plane: bool,
    pub name: String,
    pub moved: [f64; 2],
    /// Beside the middle of the line, and not where it leaves the picture.
    pub middle: bool,
    /// A point on the side where the name does not stand: a corner of the polygon the line is a side of.
    pub inside: Option<u32>,
}

/// A cylinder, cone, frustum or solid of revolution as it is now.
#[derive(Debug, Clone)]
pub struct RoundSolid {
    pub id: SolidId,
    solid: Rc<Turned>,
}

impl RoundSolid {
    /// The lines that are drawn of it as seen from `eye`, each cut where the solid itself begins to hide it.
    pub fn edges(&self, eye: Vec3) -> Vec<EdgeRun> {
        self.solid.edges(eye)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cat {
    Point,
    Straight,
    Plane,
    Sphere,
    Circle,
    Cone,
    /// Anything that has a value (a measurement looks at shapes and circles too).
    Any,
}

impl SolidKind {
    /// The kind given as JSON, read as [`crate::ObjectKind::list_from_json`] reads its list.
    pub fn from_json(source: &str) -> Result<Self, GeometryError> {
        let value: serde_json::Value = serde_json::from_str(source).map_err(crate::unreadable)?;
        serde_json::from_value(value).map_err(crate::unreadable)
    }

    pub(crate) fn is_point(&self) -> bool {
        self.category() == Some(Cat::Point)
    }

    pub(crate) fn is_plane(&self) -> bool {
        self.category() == Some(Cat::Plane)
    }

    fn category(&self) -> Option<Cat> {
        use SolidKind::*;
        match self {
            Point { .. }
            | Midpoint { .. }
            | ExprPoint { .. }
            | LinePlane { .. }
            | LineSphere { .. }
            | Reflect { .. }
            | Rotate { .. }
            | Translate { .. }
            | Dilate { .. }
            | PlaneTouch { .. }
            | LineCircle { .. }
            | PointOn { .. } => Some(Cat::Point),
            Segment { .. }
            | Line { .. }
            | Ray { .. }
            | ParallelLine { .. }
            | LimitingLine { .. }
            | PerpLine { .. }
            | PlanePlane { .. }
            | AngleBisector { .. }
            | Vector { .. }
            | TangentLine { .. } => Some(Cat::Straight),
            Plane { .. }
            | PerpPlane { .. }
            | ParallelPlane { .. }
            | BisectorPlane { .. }
            | TiltedPlane { .. }
            | TangentPlane { .. } => Some(Cat::Plane),
            Sphere { .. } | SphereRadius { .. } | Dandelin { .. } => Some(Cat::Sphere),
            Circle { .. } | PlaneSphere { .. } | ConeTouch { .. } => Some(Cat::Circle),
            Cone { .. } => Some(Cat::Cone),
            _ => None,
        }
    }

    /// What this object is built from, with the kind of object each slot needs.
    fn needs(&self) -> Vec<(SolidId, Cat)> {
        use SolidKind::*;
        let p = Cat::Point;
        match self {
            Point { .. } => vec![],
            PointOn { object, .. } => vec![(*object, Cat::Any)],
            TangentLine {
                sphere,
                from,
                toward,
                ..
            } => vec![(*sphere, Cat::Sphere), (*from, p), (*toward, p)],
            Arc { center, start, end } | Sector { center, start, end } => {
                vec![(*center, p), (*start, p), (*end, p)]
            }
            Semicircle { a, b, toward } => vec![(*a, p), (*b, p), (*toward, p)],
            ExprPoint { refs, .. } => refs.iter().map(|(_, id)| (*id, p)).collect(),
            Midpoint { a, b } | Segment { a, b } | Line { a, b } | Ray { a, b } => {
                vec![(*a, p), (*b, p)]
            }
            ParallelLine { through, line } | LimitingLine { through, line, .. } => {
                vec![(*through, p), (*line, Cat::Straight)]
            }
            PerpLine { through, plane } | ParallelPlane { through, plane } => {
                vec![(*through, p), (*plane, Cat::Plane)]
            }
            Plane { a, b, c } | Circle { a, b, c } | Cube { a, b, c } | Regular { a, b, c, .. } => {
                vec![(*a, p), (*b, p), (*c, p)]
            }
            PerpPlane { through, a, b } => vec![(*through, p), (*a, p), (*b, p)],
            Sphere { center, through } => vec![(*center, p), (*through, p)],
            SphereRadius { center, .. } => vec![(*center, p)],
            Polygon { vertices } | Hull { points: vertices } => {
                vertices.iter().map(|v| (*v, p)).collect()
            }
            Pyramid { base, apex } => base
                .iter()
                .chain(std::iter::once(apex))
                .map(|v| (*v, p))
                .collect(),
            Prism { base, top } => base
                .iter()
                .chain(std::iter::once(top))
                .map(|v| (*v, p))
                .collect(),
            LinePlane { line, plane } => vec![(*line, Cat::Straight), (*plane, Cat::Plane)],
            PlanePlane { a, b } => vec![(*a, Cat::Plane), (*b, Cat::Plane)],
            LineSphere { line, sphere, .. } => vec![(*line, Cat::Straight), (*sphere, Cat::Sphere)],
            PlaneSphere { plane, sphere } => vec![(*plane, Cat::Plane), (*sphere, Cat::Sphere)],
            BisectorPlane { a, b } | Vector { a, b } => vec![(*a, p), (*b, p)],
            TangentPlane { sphere, point } => vec![(*sphere, Cat::Sphere), (*point, p)],
            AngleBisector { a, vertex, b } => vec![(*a, p), (*vertex, p), (*b, p)],
            Reflect { point, plane } => vec![(*point, p), (*plane, Cat::Plane)],
            Rotate { point, axis, .. } => vec![(*point, p), (*axis, Cat::Straight)],
            Translate { point, from, to } => vec![(*point, p), (*from, p), (*to, p)],
            Dilate { point, center, .. } => vec![(*point, p), (*center, p)],
            Measure { quantity, targets } => {
                let want = match quantity {
                    SolidQuantity::Distance | SolidQuantity::Angle => p,
                    _ => Cat::Any,
                };
                targets.iter().map(|t| (*t, want)).collect()
            }
            Cone { apex, toward, .. } => vec![(*apex, p), (*toward, p)],
            TiltedPlane { cone, through, .. } => vec![(*cone, Cat::Cone), (*through, p)],
            PlaneCone { plane, cone } | Dandelin { plane, cone, .. } => {
                vec![(*plane, Cat::Plane), (*cone, Cat::Cone)]
            }
            ConeTouch { cone, sphere } => vec![(*cone, Cat::Cone), (*sphere, Cat::Sphere)],
            PlaneTouch { plane, sphere } => vec![(*plane, Cat::Plane), (*sphere, Cat::Sphere)],
            LineCircle { line, circle } => vec![(*line, Cat::Straight), (*circle, Cat::Circle)],
            Frustum { base, top, .. } => vec![(*base, p), (*top, p)],
            Revolution { .. } => vec![],
        }
    }

    /// Renames every object this one is built from (the same objects, in the same order, as `needs`).
    fn map_ids(&mut self, f: &impl Fn(SolidId) -> SolidId) {
        use SolidKind::*;
        let ids: Vec<&mut SolidId> = match self {
            Point { .. } => vec![],
            PointOn { object, .. } => vec![object],
            TangentLine {
                sphere,
                from,
                toward,
                ..
            } => vec![sphere, from, toward],
            Arc { center, start, end } | Sector { center, start, end } => vec![center, start, end],
            Semicircle { a, b, toward } => vec![a, b, toward],
            ExprPoint { refs, .. } => refs.iter_mut().map(|(_, id)| id).collect(),
            Midpoint { a, b }
            | Segment { a, b }
            | Line { a, b }
            | Ray { a, b }
            | PlanePlane { a, b }
            | BisectorPlane { a, b }
            | Vector { a, b } => vec![a, b],
            ParallelLine { through, line } | LimitingLine { through, line, .. } => {
                vec![through, line]
            }
            PerpLine { through, plane } | ParallelPlane { through, plane } => vec![through, plane],
            Plane { a, b, c } | Circle { a, b, c } | Cube { a, b, c } | Regular { a, b, c, .. } => {
                vec![a, b, c]
            }
            PerpPlane { through, a, b } => vec![through, a, b],
            Sphere { center, through } => vec![center, through],
            SphereRadius { center, .. } => vec![center],
            Polygon { vertices } | Hull { points: vertices } => vertices.iter_mut().collect(),
            Pyramid { base, apex } => base.iter_mut().chain(std::iter::once(apex)).collect(),
            Prism { base, top } => base.iter_mut().chain(std::iter::once(top)).collect(),
            LinePlane { line, plane } => vec![line, plane],
            LineSphere { line, sphere, .. } => vec![line, sphere],
            PlaneSphere { plane, sphere } => vec![plane, sphere],
            TangentPlane { sphere, point } => vec![sphere, point],
            AngleBisector { a, vertex, b } => vec![a, vertex, b],
            Reflect { point, plane } => vec![point, plane],
            Rotate { point, axis, .. } => vec![point, axis],
            Translate { point, from, to } => vec![point, from, to],
            Dilate { point, center, .. } => vec![point, center],
            Measure { targets, .. } => targets.iter_mut().collect(),
            Cone { apex, toward, .. } => vec![apex, toward],
            TiltedPlane { cone, through, .. } => vec![cone, through],
            PlaneCone { plane, cone } | Dandelin { plane, cone, .. } => vec![plane, cone],
            ConeTouch { cone, sphere } => vec![cone, sphere],
            PlaneTouch { plane, sphere } => vec![plane, sphere],
            LineCircle { line, circle } => vec![line, circle],
            Frustum { base, top, .. } => vec![base, top],
            Revolution { .. } => vec![],
        };
        for id in ids {
            *id = f(*id);
        }
    }

    /// Whether it is a solid with flat faces.
    pub(crate) fn is_polyhedron(&self) -> bool {
        matches!(
            self,
            Self::Cube { .. }
                | Self::Prism { .. }
                | Self::Pyramid { .. }
                | Self::Hull { .. }
                | Self::Regular { .. }
        )
    }

    /// Whether it is a cylinder, cone, frustum or solid of revolution.
    fn is_round(&self) -> bool {
        matches!(self, Self::Frustum { .. } | Self::Revolution { .. })
    }

    /// The numbers of this object that a formula of the sliders may give.
    fn dials(&mut self) -> Vec<Dial<'_>> {
        match self {
            SolidKind::Cone { degrees, by, .. } | SolidKind::TiltedPlane { degrees, by, .. } => {
                vec![(degrees, by, true)]
            }
            SolidKind::Frustum {
                radius,
                by,
                top_radius,
                top_by,
                ..
            } => vec![(radius, by, false), (top_radius, top_by, false)],
            SolidKind::Revolution {
                from,
                from_by,
                to,
                to_by,
                degrees,
                by,
                ..
            } => vec![
                (from, from_by, false),
                (to, to_by, false),
                (degrees, by, true),
            ],
            _ => Vec::new(),
        }
    }

    /// The formulas of the sliders, and for a solid of revolution of `x`, that this object is made with.
    pub(crate) fn formulas(&self) -> Vec<&str> {
        match self {
            SolidKind::Cone { by, .. } | SolidKind::TiltedPlane { by, .. } => {
                by.iter().map(String::as_str).collect()
            }
            SolidKind::Frustum { by, top_by, .. } => {
                by.iter().chain(top_by).map(String::as_str).collect()
            }
            SolidKind::Revolution {
                expression,
                from_by,
                to_by,
                by,
                ..
            } => std::iter::once(expression)
                .chain(from_by.iter().chain(to_by).chain(by))
                .map(String::as_str)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the object may be made while there is nothing to show: one of the two spheres of a parabola is only there
    /// once the plane has turned a little.
    fn may_wait(&self) -> bool {
        matches!(
            self,
            SolidKind::Dandelin { .. } | SolidKind::ConeTouch { .. } | SolidKind::PlaneTouch { .. }
        )
    }
}

/// A solved object.
#[derive(Debug, Clone)]
pub(crate) enum Value {
    Point(Vec3),
    Straight {
        origin: Vec3,
        dir: Vec3,
        min: f64,
        max: f64,
    },
    Plane {
        center: Vec3,
        normal: Vec3,
        half: f64,
    },
    Sphere {
        center: Vec3,
        radius: f64,
    },
    Circle {
        center: Vec3,
        normal: Vec3,
        radius: f64,
    },
    Cone(Cone),
    Section(Section),
    Turned(Rc<Turned>),
    Shape {
        faces: Vec<Vec<Vec3>>,
        edges: Vec<Vec<Vec3>>,
        /// The volume of a solid (none for a flat polygon).
        volume: Option<f64>,
    },
    /// A measurement: its value, where its label stands, and whether it is an angle in degrees.
    Number {
        value: f64,
        anchor: Vec3,
        degrees: bool,
    },
}

fn basis(n: Vec3) -> Option<(Vec3, Vec3)> {
    let n = n.normalized()?;
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = n.cross(helper).normalized()?;
    Some((u, n.cross(u)))
}

/// Area and unit normal of a planar polygon, from its vector area `½ Σ (rᵢ − r₀) × (rᵢ₊₁ − r₀)`.
fn vector_area(ring: &[Vec3]) -> (f64, Vec3) {
    let mut sum = Vec3::new(0.0, 0.0, 0.0);
    for i in 1..ring.len().saturating_sub(1) {
        sum = sum.add(ring[i].sub(ring[0]).cross(ring[i + 1].sub(ring[0])));
    }
    (
        sum.length() / 2.0,
        sum.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0)),
    )
}

/// The convex solid that points span; `None` when they lie in one plane.
fn spanned(points: &[Vec3]) -> Option<Value> {
    let hull = net::hull(points)?;
    let faces: Vec<Vec<Vec3>> = (hull.iter())
        .map(|ring| ring.iter().map(|i| points[*i]).collect())
        .collect();
    let mut edges = Vec::new();
    for ring in &hull {
        // Every edge is a side of two faces, which go along it opposite ways.
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if *a < b {
                edges.push(vec![points[*a], points[b]]);
            }
        }
    }
    let volume = (faces.iter())
        .map(|ring| {
            let (area, up) = vector_area(ring);
            area * up.dot(ring[0].sub(points[0])) / 3.0
        })
        .sum();
    Some(Value::Shape {
        faces,
        edges,
        volume: Some(volume),
    })
}

fn centroid(points: &[Vec3]) -> Vec3 {
    points
        .iter()
        .fold(Vec3::new(0.0, 0.0, 0.0), |sum, p| sum.add(*p))
        .scale(1.0 / points.len().max(1) as f64)
}

/// What an object lies on when its distance from another or its angle with it is asked for: a point, a whole line (also
/// that of a segment) or a whole plane (also that of a polygon or a circle), by a place and a unit direction or normal.
enum Carrier {
    Point(Vec3),
    Line(Vec3, Vec3),
    Plane(Vec3, Vec3),
}

impl Carrier {
    fn of(value: &Value) -> Option<Self> {
        Some(match value {
            Value::Point(p) => Self::Point(*p),
            Value::Straight { origin, dir, .. } => Self::Line(*origin, dir.normalized()?),
            Value::Plane { center, normal, .. } | Value::Circle { center, normal, .. } => {
                Self::Plane(*center, normal.normalized()?)
            }
            Value::Shape {
                faces,
                volume: None,
                ..
            } => {
                let face = faces.first()?;
                Self::Plane(centroid(face), vector_area(face).1)
            }
            _ => return None,
        })
    }

    fn place(&self) -> Vec3 {
        match self {
            Self::Point(p) | Self::Line(p, _) | Self::Plane(p, _) => *p,
        }
    }

    /// The least distance between the two, 0 where they meet.
    fn distance_to(&self, other: &Self) -> f64 {
        use Carrier::{Line, Plane, Point};
        let off = other.place().sub(self.place());
        let across = |dir: &Vec3| off.sub(dir.scale(off.dot(*dir))).length();
        let far = match (self, other) {
            (Point(_), Point(_)) => off.length(),
            (Point(_), Line(_, dir)) | (Line(_, dir), Point(_)) => across(dir),
            (Point(_), Plane(_, normal)) | (Plane(_, normal), Point(_)) => off.dot(*normal).abs(),
            (Line(_, u), Line(_, v)) => {
                let common = u.cross(*v);
                if common.length() <= PARAMETER_TOLERANCE {
                    across(u)
                } else {
                    off.dot(common).abs() / common.length()
                }
            }
            (Line(_, dir), Plane(_, normal)) | (Plane(_, normal), Line(_, dir)) => {
                let parallel = dir.dot(*normal).abs() <= PARAMETER_TOLERANCE;
                if parallel {
                    off.dot(*normal).abs()
                } else {
                    0.0
                }
            }
            (Plane(_, n), Plane(_, m)) => {
                let parallel = n.cross(*m).length() <= PARAMETER_TOLERANCE;
                if parallel {
                    off.dot(*n).abs()
                } else {
                    0.0
                }
            }
        };
        let size = self.place().length().max(other.place().length());
        no_noise(far, size)
    }

    /// The angle between two lines or planes, from 0 to a right angle, in radians.
    fn angle_to(&self, other: &Self) -> Option<f64> {
        use Carrier::{Line, Plane};
        let (u, v, crossed) = match (self, other) {
            (Line(_, u), Line(_, v)) | (Plane(_, u), Plane(_, v)) => (u, v, false),
            (Line(_, u), Plane(_, v)) | (Plane(_, v), Line(_, u)) => (u, v, true),
            _ => return None,
        };
        let (sine, cosine) = (u.cross(*v).length(), u.dot(*v).abs());
        let (sine, cosine) = if crossed {
            (cosine, sine)
        } else {
            (sine, cosine)
        };
        Some(no_noise(sine, 1.0).atan2(no_noise(cosine, 1.0)))
    }
}

/// `value`, or 0 where it is only what rounding left of numbers as large as `size`.
fn no_noise(value: f64, size: f64) -> f64 {
    if value.abs() <= crate::RELATIVE_TOLERANCE * size {
        0.0
    } else {
        value
    }
}

/// Everything in space worked out, to be asked for measures.
pub(crate) enum Solved {
    Flat(HashMap<SolidId, Value>),
    Curved(crate::hsolid::Solved),
    /// The 3-sphere.
    Closed(crate::ssolid::Solved),
}

impl Solved {
    /// Whether space is Euclidean.
    pub fn is_flat(&self) -> bool {
        matches!(self, Self::Flat(_))
    }

    pub fn defined(&self, id: SolidId) -> bool {
        match self {
            Self::Flat(at) => at.contains_key(&id),
            Self::Curved(at) => at.defined(id),
            Self::Closed(at) => at.defined(id),
        }
    }

    pub fn point(&self, id: SolidId) -> Option<Vec3> {
        let p = match self {
            Self::Flat(at) => match at.get(&id)? {
                Value::Point(p) => *p,
                _ => return None,
            },
            Self::Curved(at) => at.point(id)?,
            Self::Closed(at) => at.point(id)?,
        };
        let size = p.length();
        Some(Vec3::new(
            no_noise(p.x, size),
            no_noise(p.y, size),
            no_noise(p.z, size),
        ))
    }

    /// The polygon with these corners, which is not in the document.
    pub fn polygon(&mut self, vertices: Vec<SolidId>) -> SolidId {
        // No object has a number this large.
        let id = SolidId::MAX;
        let kind = SolidKind::Polygon { vertices };
        match self {
            Self::Flat(at) => {
                at.remove(&id);
                if let Some(value) = evaluate(&kind, at, &Given::default()) {
                    at.insert(id, value);
                }
            }
            Self::Curved(at) => at.set(id, kind),
            Self::Closed(at) => at.set(id, kind),
        }
        id
    }

    /// The value of a measurement, an angle in radians.
    pub fn measure(&self, quantity: SolidQuantity, targets: &[SolidId]) -> Option<f64> {
        let (value, _, degrees) = match self {
            Self::Flat(at) => measure(quantity, targets, at)?,
            Self::Curved(at) => at.measure(quantity, targets)?,
            Self::Closed(at) => at.measure(quantity, targets)?,
        };
        Some(if degrees { value.to_radians() } else { value })
    }
}

/// A 3D measurement: its value, the place for its label and whether it is in degrees. `None` when
/// the objects do not suit the quantity.
fn measure(
    quantity: SolidQuantity,
    targets: &[SolidId],
    at: &HashMap<SolidId, Value>,
) -> Option<(f64, Vec3, bool)> {
    use std::f64::consts::{PI, TAU};
    let point = |i: usize| match at.get(targets.get(i)?)? {
        Value::Point(p) => Some(*p),
        _ => None,
    };
    let one = || at.get(targets.first()?);
    // Of two objects that are not both points: how far apart or at what angle the lines and planes they lie on are.
    if let (SolidQuantity::Distance | SolidQuantity::Angle, [a, b]) = (quantity, targets) {
        let (a, b) = (at.get(a)?, at.get(b)?);
        if !matches!((a, b), (Value::Point(_), Value::Point(_))) {
            let (a, b) = (Carrier::of(a)?, Carrier::of(b)?);
            let anchor = a.place().add(b.place()).scale(0.5);
            return Some(if quantity == SolidQuantity::Angle {
                (a.angle_to(&b)?.to_degrees(), anchor, true)
            } else {
                (a.distance_to(&b), anchor, false)
            });
        }
    }
    let needed = match quantity {
        SolidQuantity::Distance => 2,
        SolidQuantity::Angle => 3,
        _ => 1,
    };
    if targets.len() != needed {
        return None;
    }
    match quantity {
        SolidQuantity::Distance => {
            let (a, b) = (point(0)?, point(1)?);
            Some((a.sub(b).length(), a.add(b).scale(0.5), false))
        }
        SolidQuantity::Angle => {
            let (a, v, b) = (point(0)?, point(1)?, point(2)?);
            let (u, w) = (a.sub(v), b.sub(v));
            let degrees = u.cross(w).length().atan2(u.dot(w)).to_degrees();
            let near = u.length().min(w.length()) * 0.35;
            let toward = u.normalized()?.add(w.normalized()?);
            let anchor = v.add(
                toward
                    .normalized()
                    .unwrap_or(Vec3::new(0.0, 0.0, 0.0))
                    .scale(near),
            );
            Some((degrees, anchor, true))
        }
        SolidQuantity::Length => match one()? {
            Value::Straight {
                origin,
                dir,
                min,
                max,
            } if min.is_finite() && max.is_finite() => Some((
                dir.length() * (max - min),
                origin.add(dir.scale((min + max) / 2.0)),
                false,
            )),
            Value::Circle {
                center,
                normal,
                radius,
            } => Some((
                TAU * radius,
                center.add(basis(*normal)?.0.scale(*radius)),
                false,
            )),
            _ => None,
        },
        SolidQuantity::Radius => match one()? {
            Value::Sphere { center, radius } | Value::Circle { center, radius, .. } => {
                Some((*radius, *center, false))
            }
            _ => None,
        },
        SolidQuantity::Perimeter => match one()? {
            Value::Shape {
                faces,
                edges,
                volume: None,
            } => {
                let run = edges.first()?;
                let length = run.windows(2).map(|w| w[1].sub(w[0]).length()).sum();
                Some((length, centroid(faces.first()?), false))
            }
            _ => None,
        },
        SolidQuantity::Area => match one()? {
            Value::Sphere { center, radius } => Some((4.0 * PI * radius * radius, *center, false)),
            Value::Circle { center, radius, .. } => Some((PI * radius * radius, *center, false)),
            Value::Shape { faces, .. } => Some((
                faces.iter().map(|f| vector_area(f).0).sum(),
                centroid(faces.first()?),
                false,
            )),
            Value::Turned(solid) => Some((solid.area()?, solid.middle(), false)),
            _ => None,
        },
        SolidQuantity::Volume => match one()? {
            Value::Turned(solid) => Some((solid.volume()?, solid.middle(), false)),
            Value::Sphere { center, radius } => {
                Some((4.0 / 3.0 * PI * radius.powi(3), *center, false))
            }
            Value::Shape {
                faces,
                volume: Some(volume),
                ..
            } => Some((
                *volume,
                centroid(&faces.iter().flatten().copied().collect::<Vec<_>>()),
                false,
            )),
            _ => None,
        },
    }
}

/// A number as shown in a label: at most three decimals, none when it is whole.
pub(crate) fn label_number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".into()
    } else {
        text.into()
    }
}

fn solve(solids: &[Solid], given: &Given) -> HashMap<SolidId, Value> {
    let mut out: HashMap<SolidId, Value> = HashMap::new();
    for solid in solids {
        if let Some(value) = evaluate(&solid.kind, &out, given) {
            out.insert(solid.id, value);
        }
    }
    out
}

/// Pieces of an arc drawn in space.
const ARC_STEPS: usize = 64;

/// The arc from the direction `e1` towards `e2` (unit, at right angles) through `sweep` radians.
fn arc_run(center: Vec3, e1: Vec3, e2: Vec3, radius: f64, sweep: f64) -> Vec<Vec3> {
    (0..=ARC_STEPS)
        .map(|i| {
            let angle = sweep * i as f64 / ARC_STEPS as f64;
            center
                .add(e1.scale(radius * angle.cos()))
                .add(e2.scale(radius * angle.sin()))
        })
        .collect()
}

/// Where a point held on `host` at `at` is now (see [`SolidKind::PointOn`]).
fn held_point(host: &Value, at: Vec3) -> Option<Vec3> {
    match host {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => Some(origin.add(dir.scale(at.x.clamp(*min, *max)))),
        Value::Plane { center, normal, .. } => {
            let n = normal.normalized()?;
            Some(center.add(at.sub(n.scale(at.dot(n)))))
        }
        Value::Sphere { center, radius } => Some(center.add(at.normalized()?.scale(*radius))),
        Value::Circle {
            center,
            normal,
            radius,
        } => {
            let n = normal.normalized()?;
            let flat = at.sub(n.scale(at.dot(n))).normalized()?;
            Some(center.add(flat.scale(*radius)))
        }
        Value::Section(section) => section.held(at),
        Value::Turned(solid) => solid.held(at),
        _ => None,
    }
}

/// The `at` of [`SolidKind::PointOn`] for the place on `host` that the viewing ray from `eye` along
/// `look` points at: where it pierces a plane or sphere, else where it passes closest.
fn attach(host: &Value, eye: Vec3, look: Vec3) -> Option<Vec3> {
    let look = look.normalized()?;
    // The point of the ray nearest to `p`.
    let beside = |p: Vec3| eye.add(look.scale(p.sub(eye).dot(look)));
    // Where the ray crosses the plane through `center` with unit normal `n`, unless it runs along it.
    let pierce = |center: Vec3, n: Vec3| {
        let along = n.dot(look);
        (along.abs() > 1e-6).then(|| eye.add(look.scale(n.dot(center.sub(eye)) / along)))
    };
    match host {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => {
            let apart = origin.sub(eye);
            let (a, b) = (dir.dot(*dir), dir.dot(look));
            let denom = a - b * b;
            let t = if denom > 1e-12 * a {
                (b * look.dot(apart) - dir.dot(apart)) / denom
            } else {
                0.0
            };
            Some(Vec3::new(t.clamp(*min, *max), 0.0, 0.0))
        }
        Value::Plane { center, normal, .. } => {
            let n = normal.normalized()?;
            Some(pierce(*center, n)?.sub(*center))
        }
        Value::Sphere { center, radius } => {
            let nearest = beside(*center);
            let off = nearest.sub(*center).length();
            let hit = if off < *radius {
                nearest.sub(look.scale((radius * radius - off * off).sqrt()))
            } else {
                nearest
            };
            hit.sub(*center).normalized()
        }
        Value::Circle { center, normal, .. } => {
            let n = normal.normalized()?;
            let hit = pierce(*center, n).unwrap_or_else(|| beside(*center));
            let out = hit.sub(*center);
            out.sub(n.scale(out.dot(n))).normalized()
        }
        Value::Section(section) => section.attach(eye, look),
        Value::Turned(solid) => solid.attach(eye, look),
        _ => None,
    }
}

/// The names a formula of an object of space may use.
fn names_of(given: &Given) -> expr::Scope {
    expr::Scope {
        params: given.numbers.keys().cloned().collect(),
        functions: given.functions.iter().map(|(n, _)| n.clone()).collect(),
        allow_y: false,
    }
}

/// The value of a formula of the sliders, such as `90 - a`.
fn slider_value(source: &str, given: &Given) -> Option<f64> {
    let value = expr::Expr::parse_in(source, &names_of(given))
        .ok()?
        .eval_in(f64::NAN, &given.env());
    (value.abs() <= MAX_TRANSFORM_PARAMETER).then_some(value)
}

/// The round solid `kind` now, or why there is none.
fn turned(kind: &SolidKind, at: &HashMap<SolidId, Value>, given: &Given) -> Result<Turned, String> {
    let number = |value: &f64, by: &Option<String>| match by {
        Some(by) => slider_value(by, given).ok_or_else(|| format!("{by} has no value now")),
        None => Ok(*value),
    };
    let (expression, from, from_by, to, to_by, degrees, by) = match kind {
        SolidKind::Frustum {
            base,
            top,
            radius,
            by,
            top_radius,
            top_by,
        } => {
            let (Some(Value::Point(base)), Some(Value::Point(top))) = (at.get(base), at.get(top))
            else {
                return Err("a point of its axis is not there".into());
            };
            let (first, second) = (number(radius, by)?, number(top_radius, top_by)?);
            return Turned::frustum(*base, *top, first, second);
        }
        SolidKind::Revolution {
            expression,
            from,
            from_by,
            to,
            to_by,
            degrees,
            by,
        } => (expression, from, from_by, to, to_by, degrees, by),
        _ => return Err("it is no round solid".into()),
    };
    let formula = expr::Expr::parse_in(expression, &names_of(given)).map_err(|e| e.message)?;
    Turned::graph(
        formula,
        given,
        number(from, from_by)?,
        number(to, to_by)?,
        number(degrees, by)?,
    )
}

fn evaluate(kind: &SolidKind, at: &HashMap<SolidId, Value>, given: &Given) -> Option<Value> {
    let params = &given.numbers;
    use SolidKind::*;
    let point = |id: &SolidId| match at.get(id)? {
        Value::Point(p) => Some(*p),
        _ => None,
    };
    let straight = |id: &SolidId| match at.get(id)? {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => Some((*origin, *dir, *min, *max)),
        _ => None,
    };
    let plane = |id: &SolidId| match at.get(id)? {
        Value::Plane {
            center,
            normal,
            half,
        } => Some((*center, *normal, *half)),
        _ => None,
    };
    let sphere = |id: &SolidId| match at.get(id)? {
        Value::Sphere { center, radius } => Some((*center, *radius)),
        _ => None,
    };
    let cone = |id: &SolidId| match at.get(id)? {
        Value::Cone(cone) => Some(*cone),
        _ => None,
    };
    let section = |p: &SolidId, c: &SolidId| {
        let (center, normal, _) = plane(p)?;
        Some(Section::new(cone(c)?, center, normal))
    };
    let dial = |value: &f64, by: &Option<String>| match by {
        Some(by) => slider_value(by, given),
        None => Some(*value),
    };
    let two = |a: Vec3, b: Vec3, min: f64, max: f64| {
        let dir = b.sub(a);
        (dir.length() > 0.0).then_some(Value::Straight {
            origin: a,
            dir,
            min,
            max,
        })
    };
    let ring = |ids: &[SolidId]| ids.iter().map(&point).collect::<Option<Vec<Vec3>>>();
    let value = match kind {
        Point { position } => Value::Point(*position),
        PointOn { object, at: held } => Value::Point(held_point(at.get(object)?, *held)?),
        TangentLine {
            sphere: s,
            from,
            toward,
            index,
        } => {
            let (center, radius) = sphere(s)?;
            let (from, toward) = (point(from)?, point(toward)?);
            let to_centre = center.sub(from);
            let distance = to_centre.length();
            // From inside the sphere nothing touches it.
            if distance < radius * (1.0 - 1e-12) || distance == 0.0 {
                return None;
            }
            let e1 = to_centre.scale(1.0 / distance);
            let across = toward.sub(from);
            let e2 = across.sub(e1.scale(across.dot(e1))).normalized()?;
            let sine = (radius / distance).min(1.0);
            let side = if *index == 0 { sine } else { -sine };
            Value::Straight {
                origin: from,
                dir: e1
                    .scale((1.0 - sine * sine).sqrt())
                    .add(e2.scale(side))
                    .scale(distance),
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        Arc { center, start, end } | Sector { center, start, end } => {
            let (c, a, b) = (point(center)?, point(start)?, point(end)?);
            let (u, w) = (a.sub(c), b.sub(c));
            let radius = u.length();
            let e1 = u.normalized()?;
            let e2 = w.sub(e1.scale(w.dot(e1))).normalized()?;
            let sweep = u.cross(w).length().atan2(u.dot(w));
            let run = arc_run(c, e1, e2, radius, sweep);
            if matches!(kind, Sector { .. }) {
                let mut outline = vec![c];
                outline.extend(run);
                let mut edge = outline.clone();
                edge.push(c);
                Value::Shape {
                    faces: vec![outline],
                    edges: vec![edge],
                    volume: None,
                }
            } else {
                Value::Shape {
                    faces: Vec::new(),
                    edges: vec![run],
                    volume: None,
                }
            }
        }
        Semicircle { a, b, toward } => {
            let (a, b, t) = (point(a)?, point(b)?, point(toward)?);
            let c = a.add(b).scale(0.5);
            let u = a.sub(c);
            let e1 = u.normalized()?;
            let w = t.sub(c);
            let e2 = w.sub(e1.scale(w.dot(e1))).normalized()?;
            Value::Shape {
                faces: Vec::new(),
                edges: vec![arc_run(c, e1, e2, u.length(), std::f64::consts::PI)],
                volume: None,
            }
        }
        Midpoint { a, b } => Value::Point(point(a)?.add(point(b)?).scale(0.5)),
        ExprPoint { expr, refs } => {
            let parsed = crate::vecexpr::Expression::parse(expr).ok()?;
            let found = parsed.eval(&|name| {
                if let Some((_, id)) = refs.iter().find(|(n, _)| n == name) {
                    return point(id).map(crate::vecexpr::Value::Point);
                }
                params.get(name).map(|v| crate::vecexpr::Value::Num(*v))
            })?;
            match found {
                crate::vecexpr::Value::Point(p) => Value::Point(p),
                crate::vecexpr::Value::Num(_) => return None,
            }
        }
        Segment { a, b } | Vector { a, b } => two(point(a)?, point(b)?, 0.0, 1.0)?,
        TangentPlane {
            sphere: s,
            point: p,
        } => {
            let (center, radius) = sphere(s)?;
            let q = point(p)?;
            let normal = q.sub(center).normalized()?;
            // The point has to be on the sphere, within rounding of where it was computed.
            ((q.sub(center).length() - radius).abs() <= 1e-9 * radius.max(1.0)).then_some(
                Value::Plane {
                    center: q,
                    normal,
                    half: radius,
                },
            )?
        }
        Line { a, b } => two(point(a)?, point(b)?, f64::NEG_INFINITY, f64::INFINITY)?,
        Ray { a, b } => two(point(a)?, point(b)?, 0.0, f64::INFINITY)?,
        LimitingLine { .. } => return None, // the flat space has none
        ParallelLine { through, line } => {
            let (_, dir, ..) = straight(line)?;
            Value::Straight {
                origin: point(through)?,
                dir,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        PerpLine { through, plane: p } => {
            let (_, normal, _) = plane(p)?;
            Value::Straight {
                origin: point(through)?,
                dir: normal,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        Plane { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let normal = pb.sub(pa).cross(pc.sub(pa)).normalized()?;
            let center = pa.add(pb).add(pc).scale(1.0 / 3.0);
            let far = [pa, pb, pc]
                .iter()
                .map(|p| p.sub(center).length())
                .fold(0.0, f64::max);
            Value::Plane {
                center,
                normal,
                half: (far * 1.5).max(2.0),
            }
        }
        PerpPlane { through, a, b } => {
            let normal = point(b)?.sub(point(a)?).normalized()?;
            Value::Plane {
                center: point(through)?,
                normal,
                half: 3.0,
            }
        }
        ParallelPlane { through, plane: p } => {
            let (_, normal, half) = plane(p)?;
            Value::Plane {
                center: point(through)?,
                normal,
                half,
            }
        }
        Sphere { center, through } => {
            let c = point(center)?;
            let radius = c.sub(point(through)?).length();
            (radius > 0.0).then_some(Value::Sphere { center: c, radius })?
        }
        SphereRadius { center, radius } => (*radius > 0.0).then_some(Value::Sphere {
            center: point(center)?,
            radius: *radius,
        })?,
        Circle { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let (ab, ac) = (pb.sub(pa), pc.sub(pa));
            let n = ab.cross(ac);
            let n2 = n.dot(n);
            if n2 <= 1e-24 {
                return None;
            }
            // Circumcentre of the triangle.
            let center = pa.add(
                n.cross(ab)
                    .scale(ac.dot(ac))
                    .add(ac.cross(n).scale(ab.dot(ab)))
                    .scale(1.0 / (2.0 * n2)),
            );
            Value::Circle {
                center,
                normal: n.normalized()?,
                radius: center.sub(pa).length(),
            }
        }
        Polygon { vertices } => {
            let ring = ring(vertices)?;
            let mut closed = ring.clone();
            closed.push(ring[0]);
            Value::Shape {
                faces: vec![ring],
                edges: vec![closed],
                volume: None,
            }
        }
        Pyramid { base, apex } => {
            let ring = ring(base)?;
            let top = point(apex)?;
            let mut faces = vec![ring.clone()];
            let mut edges = vec![];
            for i in 0..ring.len() {
                let next = ring[(i + 1) % ring.len()];
                faces.push(vec![ring[i], next, top]);
                edges.push(vec![ring[i], next]);
                edges.push(vec![ring[i], top]);
            }
            let (area, normal) = vector_area(&ring);
            let volume = area * normal.dot(top.sub(ring[0])).abs() / 3.0;
            Value::Shape {
                faces,
                edges,
                volume: Some(volume),
            }
        }
        Prism { base, top } => {
            let ring = ring(base)?;
            let shift = point(top)?.sub(ring[0]);
            let upper: Vec<Vec3> = ring.iter().map(|p| p.add(shift)).collect();
            let mut faces = vec![ring.clone(), upper.clone()];
            let mut edges = vec![];
            for i in 0..ring.len() {
                let j = (i + 1) % ring.len();
                faces.push(vec![ring[i], ring[j], upper[j], upper[i]]);
                edges.push(vec![ring[i], ring[j]]);
                edges.push(vec![upper[i], upper[j]]);
                edges.push(vec![ring[i], upper[i]]);
            }
            let (area, normal) = vector_area(&ring);
            let volume = area * normal.dot(shift).abs();
            Value::Shape {
                faces,
                edges,
                volume: Some(volume),
            }
        }
        Cube { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let e1 = pb.sub(pa);
            let edge = e1.length();
            let n = e1.cross(pc.sub(pa)).normalized()?;
            let mut e2 = n.cross(e1);
            if e2.dot(pc.sub(pa)) < 0.0 {
                e2 = e2.scale(-1.0);
            }
            let h = n.scale(edge);
            let base = [pa, pb, pb.add(e2), pa.add(e2)];
            let top: Vec<Vec3> = base.iter().map(|p| p.add(h)).collect();
            let mut faces = vec![base.to_vec(), top.clone()];
            let mut edges = vec![];
            for i in 0..4 {
                let j = (i + 1) % 4;
                faces.push(vec![base[i], base[j], top[j], top[i]]);
                edges.push(vec![base[i], base[j]]);
                edges.push(vec![top[i], top[j]]);
                edges.push(vec![base[i], top[i]]);
            }
            Value::Shape {
                faces,
                edges,
                volume: Some(edge * edge * edge),
            }
        }
        Hull { points } => {
            let points: Vec<Vec3> = points.iter().map(point).collect::<Option<_>>()?;
            spanned(&points)?
        }
        Regular { shape, a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let along = pb.sub(pa);
            let edge = along.length();
            let up = along.cross(pc.sub(pa)).normalized()?;
            let x = along.normalized()?;
            let y = up.cross(x);
            // The solid as it stands on its largest face, whose first side goes to the edge.
            let corners = net::corners(*shape);
            let faces = net::hull(&corners)?;
            let base = faces
                .iter()
                .max_by_key(|ring| (ring.len(), std::cmp::Reverse(ring[0])))?;
            // Seen from inside, the base goes round the other way.
            let (from, to) = (corners[base[1]], corners[base[0]]);
            let u = to.sub(from);
            let ring: Vec<Vec3> = base.iter().map(|i| corners[*i]).collect();
            let w = vector_area(&ring).1.scale(-1.0);
            let v = w.cross(u);
            let laid: Vec<Vec3> = (corners.iter())
                .map(|p| {
                    let p = p.sub(from).scale(edge);
                    pa.add(x.scale(p.dot(u)))
                        .add(y.scale(p.dot(v)))
                        .add(up.scale(p.dot(w)))
                })
                .collect();
            let first = faces.iter().position(|ring| ring == base)?;
            let mut value = spanned(&laid)?;
            if let Value::Shape { faces, .. } = &mut value {
                faces.swap(0, first);
            }
            value
        }
        BisectorPlane { a, b } => {
            let (pa, pb) = (point(a)?, point(b)?);
            let normal = pb.sub(pa).normalized()?;
            Value::Plane {
                center: pa.add(pb).scale(0.5),
                normal,
                half: (pb.sub(pa).length() * 0.75).max(2.0),
            }
        }
        AngleBisector { a, vertex, b } => {
            let v = point(vertex)?;
            let (u, w) = (
                point(a)?.sub(v).normalized()?,
                point(b)?.sub(v).normalized()?,
            );
            let sum = u.add(w);
            // Opposite arms bisect in a whole plane of directions: no single line.
            (sum.length() > 1e-9).then_some(Value::Straight {
                origin: v,
                dir: sum,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })?
        }
        Reflect {
            point: p,
            plane: pl,
        } => {
            let (center, normal, _) = plane(pl)?;
            let q = point(p)?;
            Value::Point(q.sub(normal.scale(2.0 * q.sub(center).dot(normal))))
        }
        Rotate {
            point: p,
            axis,
            degrees,
        } => {
            let (origin, dir, ..) = straight(axis)?;
            let k = dir.normalized()?;
            let (sin, cos) = degrees.to_radians().sin_cos();
            let v = point(p)?.sub(origin);
            let turned = v
                .scale(cos)
                .add(k.cross(v).scale(sin))
                .add(k.scale(k.dot(v) * (1.0 - cos)));
            Value::Point(origin.add(turned))
        }
        Translate { point: p, from, to } => {
            let shift = point(to)?.sub(point(from)?);
            (shift.length() > 0.0).then_some(Value::Point(point(p)?.add(shift)))?
        }
        Dilate {
            point: p,
            center,
            factor,
        } => {
            let c = point(center)?;
            Value::Point(c.add(point(p)?.sub(c).scale(*factor)))
        }
        Measure { quantity, targets } => {
            let (value, anchor, degrees) = measure(*quantity, targets, at)?;
            Value::Number {
                value,
                anchor,
                degrees,
            }
        }
        LinePlane { line, plane: p } => {
            let (origin, dir, min, max) = straight(line)?;
            let (center, normal, _) = plane(p)?;
            let denom = normal.dot(dir);
            if denom.abs() <= 1e-12 * dir.length() {
                return None;
            }
            let t = normal.dot(center.sub(origin)) / denom;
            if t < min - 1e-9 || t > max + 1e-9 {
                return None;
            }
            Value::Point(origin.add(dir.scale(t)))
        }
        PlanePlane { a, b } => {
            let ((ca, na, ha), (cb, nb, hb)) = (plane(a)?, plane(b)?);
            let dir = na.cross(nb);
            let len2 = dir.dot(dir);
            if len2 <= 1e-18 {
                return None;
            }
            let (d1, d2) = (na.dot(ca), nb.dot(cb));
            let origin = nb
                .cross(dir)
                .scale(d1)
                .add(dir.cross(na).scale(d2))
                .scale(1.0 / len2);
            let _ = (ha, hb);
            Value::Straight {
                origin,
                dir,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        LineSphere {
            line,
            sphere: s,
            index,
        } => {
            let (origin, dir, min, max) = straight(line)?;
            let (center, radius) = sphere(s)?;
            let f = origin.sub(center);
            let (qa, qb, qc) = (dir.dot(dir), 2.0 * f.dot(dir), f.dot(f) - radius * radius);
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < -1e-12 * (qb * qb).max(4.0 * qa * qc.abs()) {
                return None;
            }
            let root = disc.max(0.0).sqrt();
            let t = if *index == 0 {
                (-qb - root) / (2.0 * qa)
            } else {
                (-qb + root) / (2.0 * qa)
            };
            if t < min - 1e-9 || t > max + 1e-9 {
                return None;
            }
            Value::Point(origin.add(dir.scale(t)))
        }
        PlaneSphere {
            plane: p,
            sphere: s,
        } => {
            let (pc, normal, _) = plane(p)?;
            let (center, radius) = sphere(s)?;
            let d = normal.dot(center.sub(pc));
            let inside = radius * radius - d * d;
            if inside <= 1e-18 {
                return None;
            }
            Value::Circle {
                center: center.sub(normal.scale(d)),
                normal,
                radius: inside.sqrt(),
            }
        }
        Cone {
            apex,
            toward,
            degrees: half,
            by,
        } => Value::Cone(crate::round_cone::Cone::new(
            point(apex)?,
            point(toward)?,
            dial(half, by)?,
        )?),
        TiltedPlane {
            cone: c,
            through,
            degrees: tilt,
            by,
        } => {
            let (cone, through) = (cone(c)?, point(through)?);
            let normal = tilted_normal(&cone, dial(tilt, by)?.to_radians());
            let far = tilted_ring(&cone, through, normal);
            Value::Plane {
                center: through,
                normal,
                half: far
                    .iter()
                    .map(|p| p.sub(through).length())
                    .fold(0.0, f64::max),
            }
        }
        PlaneCone { plane: p, cone: c } => {
            let section = section(p, c)?;
            (!section.runs().is_empty()).then_some(Value::Section(section))?
        }
        Dandelin {
            plane: p,
            cone: c,
            index,
        } => {
            let (center, radius) = section(p, c)?.dandelin(*index)?;
            Value::Sphere { center, radius }
        }
        ConeTouch { cone: c, sphere: s } => {
            let cone = cone(c)?;
            let (center, radius) = sphere(s)?;
            let (center, radius) = cone.contact(center, radius)?;
            Value::Circle {
                center,
                normal: cone.axis,
                radius,
            }
        }
        PlaneTouch {
            plane: p,
            sphere: s,
        } => {
            let (on, normal, _) = plane(p)?;
            let (center, radius) = sphere(s)?;
            let above = normal.dot(center.sub(on));
            ((above.abs() - radius).abs() <= PARAMETER_TOLERANCE * radius.max(1.0))
                .then_some(Value::Point(center.sub(normal.scale(above))))?
        }
        LineCircle { line, circle } => {
            let (origin, dir, min, max) = straight(line)?;
            let Value::Circle {
                center,
                normal,
                radius,
            } = at.get(circle)?
            else {
                return None;
            };
            let along = normal.dot(dir);
            if along.abs() <= crate::RELATIVE_TOLERANCE * dir.length() {
                return None;
            }
            let t = normal.dot(center.sub(origin)) / along;
            let hit = origin.add(dir.scale(t));
            let slack = PARAMETER_TOLERANCE * radius.max(1.0);
            let on = (hit.sub(*center).length() - radius).abs() <= slack;
            (on && t >= min - PARAMETER_TOLERANCE && t <= max + PARAMETER_TOLERANCE)
                .then_some(Value::Point(hit))?
        }
        Frustum { .. } | Revolution { .. } => Value::Turned(Rc::new(turned(kind, at, given).ok()?)),
    };
    let valid = match &value {
        Value::Point(p) => p.is_valid(),
        Value::Straight { origin, dir, .. } => origin.is_valid() && dir.is_valid(),
        Value::Plane { center, normal, .. } => center.is_valid() && normal.is_valid(),
        Value::Sphere { center, radius } => center.is_valid() && radius.is_finite(),
        Value::Circle {
            center,
            normal,
            radius,
        } => center.is_valid() && normal.is_valid() && radius.is_finite(),
        Value::Shape { faces, .. } => faces.iter().flatten().all(|p| p.is_valid()),
        Value::Cone(cone) => cone.apex.is_valid() && cone.rim() <= crate::MAX_ABS_COORDINATE,
        Value::Section(_) => true, // between the rims of its cone
        Value::Turned(solid) => solid.is_valid(),
        Value::Number { value, anchor, .. } => value.is_finite() && anchor.is_valid(),
    };
    valid.then_some(value)
}

/// Checks ids, dependency order and kinds of dependencies.
pub fn validate(solids: &[Solid]) -> Result<(), GeometryError> {
    let bad = |m: &str| Err(GeometryError::InvalidProject(format!("3D: {m}")));
    if solids.len() > MAX_SOLIDS {
        return bad("too many objects");
    }
    let mut seen: HashMap<SolidId, Option<Cat>> = HashMap::new();
    for solid in solids {
        check_name_offset(solid.name_offset)?;
        let kind = &solid.kind;
        match kind {
            SolidKind::Point { position } if !position.is_valid() => {
                return bad("point out of range")
            }
            SolidKind::SphereRadius { radius, .. }
                if !(radius.is_finite()
                    && *radius > 0.0
                    && *radius <= crate::MAX_ABS_COORDINATE) =>
            {
                return bad("sphere radius must be positive")
            }
            SolidKind::PointOn { at, .. } if !at.is_valid() => return bad("point out of range"),
            SolidKind::LineSphere { index, .. }
            | SolidKind::TangentLine { index, .. }
            | SolidKind::LimitingLine { index, .. }
            | SolidKind::Dandelin { index, .. }
                if *index > 1 =>
            {
                return Err(GeometryError::InvalidIntersectionIndex)
            }
            SolidKind::Rotate { degrees: x, .. } | SolidKind::Dilate { factor: x, .. }
                if !(x.is_finite() && x.abs() <= MAX_TRANSFORM_PARAMETER) =>
            {
                return bad("a rotation angle or scale factor is out of range")
            }
            SolidKind::Cone { degrees: x, .. } | SolidKind::TiltedPlane { degrees: x, .. }
                if !(x.is_finite() && x.abs() <= MAX_TRANSFORM_PARAMETER) =>
            {
                return bad("an angle is out of range")
            }
            SolidKind::Frustum {
                radius: x,
                top_radius: y,
                ..
            } if !(x.is_finite() && y.is_finite()) => return bad("a radius is out of range"),
            SolidKind::Revolution {
                from, to, degrees, ..
            } if !(from.is_finite() && to.is_finite() && degrees.is_finite()) => {
                return bad("a solid of revolution is out of range")
            }
            _ if kind
                .formulas()
                .iter()
                .any(|by| by.chars().count() > expr::MAX_EXPRESSION_CHARS) =>
            {
                return bad("a formula is too long")
            }
            SolidKind::Polygon { vertices } if !(3..=MAX_BASE).contains(&vertices.len()) => {
                return bad("a polygon needs 3 to 64 points")
            }
            SolidKind::Pyramid { base, .. } | SolidKind::Prism { base, .. }
                if !(3..=MAX_BASE).contains(&base.len()) =>
            {
                return bad("a base needs 3 to 64 points")
            }
            SolidKind::Hull { points } if !(4..=net::MAX_HULL).contains(&points.len()) => {
                return bad("a polyhedron needs 4 to 32 points")
            }
            SolidKind::Regular { shape, .. } if *shape == PolyhedronKind::Box => {
                return bad("a box is no solid with equal edges")
            }
            _ => {}
        }
        if !(0.0..=1.0).contains(&solid.unfold) || (solid.unfold > 0.0 && !kind.is_polyhedron()) {
            return bad("only a solid with flat faces opens to a net");
        }
        if seen.contains_key(&solid.id) {
            return bad("duplicate id");
        }
        for (dep, want) in kind.needs() {
            match seen.get(&dep) {
                None => return bad("an object may only use objects created before it"),
                Some(cat) if want != Cat::Any && *cat != Some(want) => {
                    return bad("an object is built from the wrong kind of object")
                }
                _ => {}
            }
        }
        seen.insert(solid.id, kind.category());
    }
    Ok(())
}

/// Fill opacity of the faces of a round solid: seen through, but with more body than a sphere.
const ROUND_FACE_OPACITY: f64 = 0.26;
/// Fill opacity of a sphere's faces and of its grid lines (faint, like the ground grid).
const SPHERE_FACE_OPACITY: f64 = 0.22;
const SPHERE_GRID_OPACITY: f64 = 0.2;
/// The same of a cone, which is only looked through; and how many faces and generators it is drawn with.
const CONE_FACE_OPACITY: f64 = 0.14;
const CONE_SIDES: usize = 36;
const CONE_BANDS: usize = 2;
const CONE_LINES: usize = 12;
/// Finer grid layers a sphere offers on top of its base grid (see `Item::detail`).
const SPHERE_GRID_LEVELS: u32 = 2;
/// Faces around the equator and from pole to pole: 24 x 12, 15 degrees each, so the 30 degree grid lines run along face edges.
const SPHERE_LONGITUDES: usize = 24;
const SPHERE_LATITUDES: usize = 12;

/// The faces of a sphere as a polyhedron: quads between the parallels, triangles at the poles.
fn sphere_faces(center: Vec3, radius: f64) -> Vec<Vec<Vec3>> {
    let at = |i: usize, j: usize| {
        let phi = -std::f64::consts::FRAC_PI_2
            + std::f64::consts::PI * i as f64 / SPHERE_LATITUDES as f64;
        let theta =
            std::f64::consts::TAU * (j % SPHERE_LONGITUDES) as f64 / SPHERE_LONGITUDES as f64;
        center.add(Vec3::new(
            radius * phi.cos() * theta.cos(),
            radius * phi.cos() * theta.sin(),
            radius * phi.sin(),
        ))
    };
    let mut faces = Vec::with_capacity(SPHERE_LONGITUDES * SPHERE_LATITUDES);
    for i in 0..SPHERE_LATITUDES {
        for j in 0..SPHERE_LONGITUDES {
            faces.push(if i == 0 {
                vec![at(0, 0), at(1, j + 1), at(1, j)]
            } else if i == SPHERE_LATITUDES - 1 {
                vec![at(i, j), at(i, j + 1), at(i + 1, 0)]
            } else {
                vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]
            });
        }
    }
    faces
}

/// The meridians and parallels of a sphere, layer after layer: the first every 30 degrees of latitude and 36 of
/// longitude, and each finer one halves the spacing; the view shows those only when the sphere is large on screen.
pub(crate) fn sphere_grid(center: Vec3, radius: f64, level: u32) -> Vec<Vec<Vec3>> {
    let mut runs = Vec::new();
    // Parallels: level 0 is every multiple of 30 degrees, level n the odd multiples of 30 / 2^n.
    let lat_step = std::f64::consts::FRAC_PI_6 / f64::from(1u32 << level);
    let lat_max = (std::f64::consts::FRAC_PI_2 / lat_step).ceil() as i32;
    for k in -lat_max..=lat_max {
        if (level > 0 && k % 2 == 0)
            || f64::from(k.abs()) * lat_step >= std::f64::consts::FRAC_PI_2 - 1e-9
        {
            continue;
        }
        if level == 0 && k.abs() > 2 {
            continue;
        }
        let a = f64::from(k) * lat_step;
        let ring = radius * a.cos();
        if ring > 1e-9 {
            let at = center.add(Vec3::new(0.0, 0.0, radius * a.sin()));
            runs.extend(circle_run(at, Vec3::new(0.0, 0.0, 1.0), ring, 64));
        }
    }
    // Meridian circles (each is two half-meridians): level 0 every 36 degrees, level n the odd multiples of 36 / 2^n.
    let lon_step = std::f64::consts::PI / 5.0 / f64::from(1u32 << level);
    let lon_count = 5 * (1usize << level);
    for k in 0..lon_count {
        if level > 0 && k % 2 == 0 {
            continue;
        }
        let t = k as f64 * lon_step;
        runs.extend(circle_run(
            center,
            Vec3::new(-t.sin(), t.cos(), 0.0),
            radius,
            64,
        ));
    }
    runs
}

/// What a sphere is drawn as, each part with its opacity and its level of detail: a polyhedron of translucent faces
/// (15 degree steps), like any other solid's faces, and a thin grid on top, just enough to read the shape as a ball.
pub(crate) fn sphere_look(center: Vec3, radius: f64) -> impl Iterator<Item = (ItemKind, f64, u8)> {
    let faces = sphere_faces(center, radius)
        .into_iter()
        .map(|ring| (ItemKind::Polygon { ring }, SPHERE_FACE_OPACITY, 0));
    let grid = (0..=SPHERE_GRID_LEVELS).map(move |level| {
        let runs = sphere_grid(center, radius, level);
        (
            ItemKind::Polyline { runs },
            SPHERE_GRID_OPACITY,
            level as u8,
        )
    });
    faces.chain(grid)
}

fn item(id: SolidId, solid: &Solid, kind: ItemKind, opacity: f64) -> Item {
    Item {
        id: Some(id),
        label: solid.label.clone(),
        hidden: solid.hidden,
        color: solid.color.clone(),
        opacity,
        detail: 0,
        kind,
    }
}

impl Construction {
    /// What the formulas of 3D objects may use. The functions of the document are only read when there is a formula.
    fn given(&self) -> Given {
        let turns = |s: &Solid| !s.kind.formulas().is_empty();
        Given {
            numbers: self
                .parameters
                .iter()
                .map(|p| (p.name.clone(), p.value))
                .collect(),
            functions: Rc::new(if self.solids.iter().any(turns) {
                self.expr_context(None).1
            } else {
                Vec::new()
            }),
        }
    }

    /// The round solids there are now, whose lines depend on where they are seen from.
    pub fn round_solids(&self) -> Vec<RoundSolid> {
        if !self.solids.iter().any(|s| s.kind.is_round()) {
            return Vec::new();
        }
        let values = solve(&self.solids, &self.given());
        let solid = |s: &Solid| match values.get(&s.id) {
            Some(Value::Turned(solid)) => Some(RoundSolid {
                id: s.id,
                solid: solid.clone(),
            }),
            _ => None,
        };
        self.solids.iter().filter_map(solid).collect()
    }

    /// Why round solids are not there now, with the number of each.
    pub fn missing_round_solids(&self) -> Vec<(SolidId, String)> {
        let given = self.given();
        let values = solve(&self.solids, &given);
        self.solids
            .iter()
            .filter(|s| s.kind.is_round() && !values.contains_key(&s.id))
            .filter_map(|s| Some((s.id, turned(&s.kind, &values, &given).err()?)))
            .collect()
    }

    /// Turns the trail of a 3D point on or off.
    pub fn set_solid_trace(&mut self, id: SolidId, trace: bool) -> Result<(), GeometryError> {
        self.solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?
            .trace = trace;
        Ok(())
    }

    /// The path of a traced point as the slider it depends on most sweeps its range, drawn as a
    /// polyline. "Most" counts the formulas in its ancestry that mention the slider.
    fn trail(&self, id: SolidId) -> Option<Vec<Vec3>> {
        let mut uses: HashMap<&str, usize> = HashMap::new();
        let mut stack = vec![id];
        let mut seen = BTreeSet::new();
        let scope = self.expr_context(None).0;
        while let Some(at) = stack.pop() {
            if !seen.insert(at) {
                continue;
            }
            let solid = self.solid(at)?;
            if let SolidKind::ExprPoint { expr, .. } = &solid.kind {
                let names = crate::vecexpr::Expression::parse(expr).ok()?.names();
                for parameter in &self.parameters {
                    if names.contains(&parameter.name) {
                        *uses.entry(parameter.name.as_str()).or_default() += 1;
                    }
                }
            }
            for formula in solid.kind.formulas() {
                let Ok(formula) = expr::Expr::parse_in(formula, &scope) else {
                    continue;
                };
                for parameter in &self.parameters {
                    if formula
                        .mentions(&|e| matches!(e, expr::Expr::Var(v) if *v == parameter.name))
                    {
                        *uses.entry(parameter.name.as_str()).or_default() += 1;
                    }
                }
            }
            stack.extend(solid.kind.needs().into_iter().map(|(dep, _)| dep));
        }
        let driver = self
            .parameters
            .iter()
            .filter(|p| uses.contains_key(p.name.as_str()) && p.max > p.min)
            .max_by_key(|p| uses[p.name.as_str()])?;
        let mut values = self.given();
        let mut run = Vec::new();
        const STEPS: u32 = 96;
        for k in 0..=STEPS {
            let v = driver.min + (driver.max - driver.min) * f64::from(k) / f64::from(STEPS);
            values.numbers.insert(driver.name.clone(), v);
            if let Some(Value::Point(p)) = solve(&self.solids, &values).get(&id) {
                run.push(*p);
            }
        }
        (run.len() >= 2).then_some(run)
    }

    /// Ids of the 3D points that leave a trail.
    pub fn traced_solids(&self) -> Vec<SolidId> {
        self.solids
            .iter()
            .filter(|s| s.trace)
            .map(|s| s.id)
            .collect()
    }

    fn solid(&self, id: SolidId) -> Option<&Solid> {
        self.solids.iter().find(|s| s.id == id)
    }

    fn push_solid(&mut self, kind: SolidKind) -> Result<SolidId, GeometryError> {
        if self.solids.len() >= MAX_SOLIDS {
            return Err(GeometryError::InvalidProject("too many 3D objects".into()));
        }
        let id = self
            .next_solid_id
            .max(self.solids.iter().map(|s| s.id + 1).max().unwrap_or(1));
        self.solids.push(Solid {
            id,
            kind,
            label: None,
            hidden: false,
            color: None,
            trace: false,
            name_shown: false,
            name_offset: None,
            unfold: 0.0,
        });
        if self.is_hyperbolic() || self.is_sphere_space() {
            let checked = validate(&self.solids).and_then(|()| {
                if self.is_hyperbolic() {
                    self.check_newest_hyperbolic_solid()
                } else {
                    self.check_newest_sphere_solid()
                }
            });
            if let Err(error) = checked {
                self.solids.pop();
                return Err(error);
            }
            self.next_solid_id = id + 1;
            return Ok(id);
        }
        let ok = validate(&self.solids).is_ok()
            && (solve(&self.solids, &self.given()).contains_key(&id)
                || self.solids.last().is_some_and(|s| s.kind.may_wait()));
        if !ok {
            let error = validate(&self.solids)
                .err()
                .unwrap_or(GeometryError::DegenerateDefinition);
            self.solids.pop();
            return Err(error);
        }
        self.next_solid_id = id + 1;
        Ok(id)
    }

    /// Adds a 3D object; it is rejected when it is malformed or currently undefined (for example a
    /// plane through three collinear points).
    pub fn add_solid(&mut self, mut kind: SolidKind) -> Result<SolidId, GeometryError> {
        // A radius is given as measured and kept as the engine of the document counts it.
        if let SolidKind::SphereRadius { radius, .. } = &mut kind {
            *radius /= self.length_scale();
        }
        self.fix_dials(&mut kind)?;
        self.check_sphere(&kind)?;
        // Whichever way round its points were chosen, a solid stands on their plane and does not hang from it.
        if let SolidKind::Cube { a, b, c } | SolidKind::Regular { a, b, c, .. } = &mut kind {
            let solved = self.solved_solids();
            if let [Some(p), Some(q), Some(r)] = [*a, *b, *c].map(|id| solved.point(id)) {
                if q.sub(p).cross(r.sub(p)).z < 0.0 {
                    std::mem::swap(a, b);
                }
            }
        }
        if let SolidKind::Revolution { expression, .. } = &mut kind {
            *expression = expression.trim().to_string();
        }
        if kind.is_round() {
            let mut given = self.given();
            given.functions = Rc::new(self.expr_context(None).1);
            turned(&kind, &solve(&self.solids, &given), &given).map_err(GeometryError::Refused)?;
        }
        let missing = match kind {
            SolidKind::Cone { .. } => {
                "a cone needs two different points and an angle between 0° and 90°"
            }
            SolidKind::PlaneCone { .. } => "the plane does not meet the cone where it is drawn",
            SolidKind::LineCircle { .. } => "the line does not go through the circle",
            _ => return self.push_solid(kind),
        };
        self.push_solid(kind).map_err(|error| match error {
            GeometryError::DegenerateDefinition => GeometryError::Refused(missing.into()),
            other => other,
        })
    }

    /// A pyramid on these corners with its apex above the middle of them, or a prism as high; both are points to drag.
    /// Returns the apex, or the first corner of the top, and the solid.
    pub fn raise(
        &mut self,
        base: Vec<SolidId>,
        prism: bool,
    ) -> Result<[SolidId; 2], GeometryError> {
        let solved = self.solved_solids();
        let ring: Vec<Vec3> = (base.iter().map(|id| solved.point(*id)))
            .collect::<Option<_>>()
            .ok_or(GeometryError::DegenerateDefinition)?;
        let top = if self.is_hyperbolic() {
            crate::hsolid::above(&ring)
        } else if self.is_sphere_space() {
            crate::ssolid::above(&ring)
        } else {
            let (area, up) = vector_area(&ring);
            let up = if up.z < 0.0 { up.scale(-1.0) } else { up };
            let middle = centroid(&ring);
            let far = ring.iter().map(|p| p.sub(middle).length()).sum::<f64>() / ring.len() as f64;
            let from = if prism { ring[0] } else { middle };
            (area > PARAMETER_TOLERANCE * far * far).then(|| from.add(up.scale(far * 1.4)))
        };
        let top = top.ok_or_else(|| {
            GeometryError::Refused("the corners of a base may not lie on one line".into())
        })?;
        let was = (self.solids.len(), self.next_solid_id);
        let top = self.add_solid_point(top)?;
        let solid = self.add_solid(if prism {
            SolidKind::Prism { base, top }
        } else {
            SolidKind::Pyramid { base, apex: top }
        });
        match solid {
            Ok(solid) => Ok([top, solid]),
            Err(error) => {
                self.solids.truncate(was.0);
                self.next_solid_id = was.1;
                Err(error)
            }
        }
    }

    /// The spheres that touch both `plane` and `cone`, each with the circle along which it touches the cone and the point
    /// at which it touches the plane. Returns the three objects of one sphere, then those of the other.
    pub fn add_dandelin(
        &mut self,
        plane: SolidId,
        cone: SolidId,
    ) -> Result<Vec<SolidId>, GeometryError> {
        let before = (self.solids.clone(), self.next_solid_id);
        let mut made = Vec::with_capacity(6);
        let mut make = || {
            for index in 0..2 {
                let sphere = self.add_solid(SolidKind::Dandelin { plane, cone, index })?;
                made.push(sphere);
                made.push(self.add_solid(SolidKind::ConeTouch { cone, sphere })?);
                made.push(self.add_solid(SolidKind::PlaneTouch { plane, sphere })?);
            }
            let values = solve(&self.solids, &self.given());
            if made.iter().any(|id| values.contains_key(id)) {
                return Ok(());
            }
            Err(GeometryError::Refused(
                "no sphere touches both the plane and the cone where it is drawn".into(),
            ))
        };
        let done = make();
        if done.is_err() {
            (self.solids, self.next_solid_id) = before;
        }
        done.map(|()| made)
    }

    /// Reads the formula of a length or an angle in degrees, made of numbers and sliders.
    fn dial_formula(&self, source: &str, angle: bool) -> Result<expr::Expr, GeometryError> {
        let refused = |message: &str| Err(GeometryError::Refused(message.into()));
        if source.contains('°') {
            return refused(if angle {
                "the angle is in degrees already: write it without °"
            } else {
                "a length has no °"
            });
        }
        let formula = expr::Expr::parse_in(source, &self.expr_context(None).0)?;
        if formula.mentions(&|e| matches!(e, expr::Expr::X)) {
            return refused(if angle {
                "an angle is made of numbers and sliders, not of x"
            } else {
                "a length is made of numbers and sliders, not of x"
            });
        }
        Ok(formula)
    }

    /// Checks the formulas of the numbers of an object and works out their values now; one without a slider becomes a plain
    /// number.
    fn fix_dials(&self, kind: &mut SolidKind) -> Result<(), GeometryError> {
        for (number, by, angle) in kind.dials() {
            let Some(source) = by.take() else {
                continue;
            };
            let text = source.trim();
            let text = if angle {
                text.strip_suffix('°').unwrap_or(text).trim_end()
            } else {
                text
            };
            let formula = self.dial_formula(text, angle)?;
            let mut given = self.given();
            given.functions = Rc::new(self.expr_context(None).1);
            *number = slider_value(text, &given)
                .ok_or_else(|| GeometryError::Refused(format!("{text} has no value now")))?;
            let changes = |e: &expr::Expr| {
                use expr::Expr::{Derived, User, Var};
                matches!(e, Var(_) | User(..) | Derived(..))
            };
            if formula.mentions(&changes) {
                *by = Some(text.to_string());
            }
        }
        Ok(())
    }

    /// No sphere touches both a cone and a plane through its apex, however the plane turns about it.
    fn check_sphere(&self, kind: &SolidKind) -> Result<(), GeometryError> {
        let SolidKind::Dandelin { plane, cone, .. } = kind else {
            return Ok(());
        };
        let values = solve(&self.solids, &self.given());
        match (values.get(plane), values.get(cone)) {
            (Some(Value::Plane { center, normal, .. }), Some(Value::Cone(cone)))
                if Section::new(*cone, *center, *normal).through_apex() =>
            {
                Err(GeometryError::Refused(
                    "the plane goes through the apex of the cone, so no sphere touches both".into(),
                ))
            }
            _ => Ok(()),
        }
    }

    /// A point on the object `object` where the viewing ray from `eye` along `look` points.
    pub fn add_solid_point_on(
        &mut self,
        object: SolidId,
        eye: Vec3,
        look: Vec3,
    ) -> Result<SolidId, GeometryError> {
        self.add_turned_point_on(object, eye, look, 0.0)
    }

    /// [`Self::add_solid_point_on`] in the picture of the 3-sphere turned by `turn`.
    pub fn add_turned_point_on(
        &mut self,
        object: SolidId,
        eye: Vec3,
        look: Vec3,
        turn: f64,
    ) -> Result<SolidId, GeometryError> {
        let at = self.held_at(object, eye, look, turn)?;
        self.add_solid(SolidKind::PointOn { object, at })
    }

    /// Slides a point held on an object to where the viewing ray points.
    pub fn slide_solid_point(
        &mut self,
        id: SolidId,
        eye: Vec3,
        look: Vec3,
    ) -> Result<(), GeometryError> {
        self.slide_turned_point(id, eye, look, 0.0)
    }

    /// [`Self::slide_solid_point`] in the picture of the 3-sphere turned by `turn`.
    pub fn slide_turned_point(
        &mut self,
        id: SolidId,
        eye: Vec3,
        look: Vec3,
        turn: f64,
    ) -> Result<(), GeometryError> {
        let Some(SolidKind::PointOn { object, .. }) = self.solid(id).map(|s| &s.kind) else {
            return Err(GeometryError::InvalidProject(
                "only a point on an object slides".into(),
            ));
        };
        let found = self.held_at(*object, eye, look, turn)?;
        if let Some(Solid {
            kind: SolidKind::PointOn { at, .. },
            ..
        }) = self.solids.iter_mut().find(|s| s.id == id)
        {
            *at = found;
        }
        Ok(())
    }

    fn held_at(
        &self,
        object: SolidId,
        eye: Vec3,
        look: Vec3,
        turn: f64,
    ) -> Result<Vec3, GeometryError> {
        if !eye.is_valid() || !look.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        let found = if self.is_hyperbolic() {
            self.hyperbolic_held_at(object, eye, look)
        } else if self.is_sphere_space() {
            self.sphere_held_at(object, eye, look, turn)
        } else {
            solve(&self.solids, &self.given())
                .get(&object)
                .and_then(|host| attach(host, eye, look))
        };
        found.filter(|at| at.is_valid()).ok_or_else(|| {
            GeometryError::InvalidProject(
                "a point goes on a line, segment, ray, plane, sphere, circle, round solid or section of a cone"
                    .into(),
            )
        })
    }

    pub fn add_solid_point(&mut self, position: Vec3) -> Result<SolidId, GeometryError> {
        self.push_solid(SolidKind::Point { position })
    }

    /// Moves a free 3D point.
    pub fn move_solid_point(&mut self, id: SolidId, position: Vec3) -> Result<(), GeometryError> {
        if !position.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if self.is_hyperbolic() && !crate::hsolid::supports(&SolidKind::Point { position }) {
            return Err(GeometryError::Refused(
                "A point of hyperbolic space stays inside the ball".into(),
            ));
        }
        match self.solids.iter_mut().find(|s| s.id == id) {
            Some(Solid {
                kind: SolidKind::Point { position: slot },
                ..
            }) => {
                *slot = position;
                Ok(())
            }
            Some(_) => Err(GeometryError::InvalidProject(
                "only free 3D points can be moved".into(),
            )),
            None => Err(GeometryError::InvalidProject("no such 3D object".into())),
        }
    }

    /// Copies the 3D objects `ids` with everything they are built from, so that the copy moves on its
    /// own; the free points of the copy are shifted by `offset`, in hyperbolic space and on the 3-sphere as the motion that takes the centre
    /// there (or by its opposite, or not at all, when that would take a point out of the space). Labels are not copied. Returns the copies of
    /// `ids`, in their order; nothing changes when the copy cannot be made.
    pub fn duplicate_solids(
        &mut self,
        ids: &[SolidId],
        offset: Vec3,
    ) -> Result<Vec<SolidId>, GeometryError> {
        if !offset.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if ids.iter().any(|id| self.solid(*id).is_none()) {
            return Err(GeometryError::InvalidProject("no such 3D object".into()));
        }
        let mut wanted: BTreeSet<SolidId> = ids.iter().copied().collect();
        // What an object is built from comes before it, so one backwards pass finds every ancestor.
        for solid in self.solids.iter().rev() {
            if wanted.contains(&solid.id) {
                wanted.extend(solid.kind.needs().into_iter().map(|(id, _)| id));
            }
        }
        if self.solids.len() + wanted.len() > MAX_SOLIDS {
            return Err(GeometryError::InvalidProject(format!(
                "a document holds at most {MAX_SOLIDS} 3D objects"
            )));
        }
        let originals: Vec<Solid> = self
            .solids
            .iter()
            .filter(|s| wanted.contains(&s.id))
            .cloned()
            .collect();
        let (hyperbolic, closed) = (self.is_hyperbolic(), self.is_sphere_space());
        // In curved space the copy is moved as a whole there, so that it keeps its lengths and angles.
        let moved = |p: Vec3, d: Vec3| {
            if hyperbolic {
                crate::hsolid::add(d, p)
            } else if closed {
                crate::ssolid::moved(p, d)
            } else {
                p.add(d)
            }
        };
        let fits = |d: Vec3| {
            originals.iter().all(|s| match s.kind {
                SolidKind::Point { position } => {
                    let position = moved(position, d);
                    position.is_valid()
                        && (!hyperbolic || crate::hsolid::supports(&SolidKind::Point { position }))
                }
                _ => true,
            })
        };
        let offset = [offset, offset.scale(-1.0)]
            .into_iter()
            .find(|d| fits(*d))
            .unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let before = (self.solids.len(), self.next_solid_id);
        let mut renamed: HashMap<SolidId, SolidId> = HashMap::new();
        for original in originals {
            let mut copy = original.clone();
            copy.id = self.next_solid_id;
            self.next_solid_id += 1;
            copy.label = None;
            copy.name_shown = false;
            copy.kind.map_ids(&|id| renamed[&id]);
            if let SolidKind::Point { position } = &mut copy.kind {
                *position = moved(*position, offset);
            }
            renamed.insert(original.id, copy.id);
            self.solids.push(copy);
        }
        let solved = validate(&self.solids).is_ok() && {
            let there: BTreeSet<SolidId> = if hyperbolic {
                self.hyperbolic_there()
            } else if closed {
                self.sphere_there()
            } else {
                let values = solve(&self.solids, &self.given());
                values.into_keys().collect()
            };
            // What is not there now, such as the far sphere of a parabola, has a copy that is not there either.
            renamed
                .iter()
                .all(|(from, to)| there.contains(to) || !there.contains(from))
        };
        if !solved {
            self.solids.truncate(before.0);
            self.next_solid_id = before.1;
            return Err(GeometryError::DegenerateDefinition);
        }
        let mut seen = BTreeSet::new();
        Ok(ids
            .iter()
            .filter(|id| seen.insert(**id))
            .map(|id| renamed[id])
            .collect())
    }

    /// Removes a 3D object and everything built from it; returns the removed ids.
    pub fn delete_solid(&mut self, id: SolidId) -> Result<Vec<SolidId>, GeometryError> {
        if self.solid(id).is_none() {
            return Err(GeometryError::InvalidProject("no such 3D object".into()));
        }
        let mut gone: BTreeSet<SolidId> = BTreeSet::from([id]);
        for solid in &self.solids {
            if solid.kind.needs().iter().any(|(dep, _)| gone.contains(dep)) {
                gone.insert(solid.id);
            }
        }
        self.solids.retain(|s| !gone.contains(&s.id));
        Ok(gone.into_iter().collect())
    }

    pub fn set_solid_hidden(&mut self, id: SolidId, hidden: bool) -> Result<(), GeometryError> {
        let s = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        s.hidden = hidden;
        Ok(())
    }

    /// Opens a solid with flat faces to its net, from 0, the solid, to 1.
    pub fn set_solid_unfold(&mut self, id: SolidId, share: f64) -> Result<(), GeometryError> {
        let flat = !self.is_hyperbolic() && !self.is_sphere_space();
        let solid = (self.solids.iter_mut())
            .find(|s| s.id == id && flat && s.kind.is_polyhedron() && share.is_finite())
            .ok_or_else(|| {
                GeometryError::InvalidProject("only a solid with flat faces opens to a net".into())
            })?;
        solid.unfold = share.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn set_solid_label(
        &mut self,
        id: SolidId,
        label: Option<String>,
    ) -> Result<(), GeometryError> {
        if let Some(text) = &label {
            crate::check_label(text)?;
        }
        let places = self.references_to_solid(id);
        let s = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        s.label = label;
        let name = s.written_name();
        self.rename_in_texts(places, name);
        Ok(())
    }

    /// Puts other objects in space, as undo and redo do, and returns those that were there. A name that is another one then
    /// is so in the texts too.
    pub fn swap_solids(&mut self, solids: Vec<Solid>, next: u32) -> (Vec<Solid>, u32) {
        let renamed: Vec<(SolidId, Option<String>)> = solids
            .iter()
            .filter(|s| {
                let now = self.solids.iter().find(|now| now.id == s.id);
                now.is_some_and(|now| now.label != s.label)
            })
            .map(|s| (s.id, s.written_name()))
            .collect();
        for (id, name) in renamed {
            self.rename_in_texts(self.references_to_solid(id), name);
        }
        (
            std::mem::replace(&mut self.solids, solids),
            std::mem::replace(&mut self.next_solid_id, next),
        )
    }

    /// Everything in space worked out now, to be asked for measures.
    pub(crate) fn solved_solids(&self) -> Solved {
        if self.is_hyperbolic() {
            Solved::Curved(self.hyperbolic_solved())
        } else if self.is_sphere_space() {
            Solved::Closed(self.sphere_solved())
        } else {
            Solved::Flat(solve(&self.solids, &self.given()))
        }
    }

    /// Shows or hides the name of a straight line of space; one without a name gets the next free letter.
    pub fn show_solid_name(&mut self, id: SolidId, shown: bool) -> Result<(), GeometryError> {
        let letter = self.free_letter();
        let solid = self
            .solids
            .iter_mut()
            .find(|s| s.id == id && s.kind.category() == Some(Cat::Straight))
            .ok_or_else(|| GeometryError::InvalidProject("no such line".into()))?;
        solid.name_shown = shown;
        if shown && solid.label.is_none() {
            solid.label = Some(letter);
        }
        Ok(())
    }

    /// Moves the name of a line of space, along it and away from it; `None` puts it back.
    pub fn move_solid_name(
        &mut self,
        id: SolidId,
        offset: Option<[f64; 2]>,
    ) -> Result<(), GeometryError> {
        check_name_offset(offset)?;
        let solid = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        solid.name_offset = offset;
        Ok(())
    }

    /// The names that stand beside lines in the 3D view: of its own lines, and of the curves of the plane.
    pub fn space_names(&self) -> Vec<SpaceName> {
        let named = |s: &&Solid| s.name_shown && !s.hidden;
        let mut names = self.shown_names();
        if !self.solids.iter().any(|s| named(&s)) {
            return names;
        }
        let points: HashMap<SolidId, Vec3> = if self.is_hyperbolic() {
            self.hyperbolic_solid_points()
        } else if self.is_sphere_space() {
            self.sphere_solid_points()
        } else {
            let values = solve(&self.solids, &self.given());
            let point = |(id, value)| match value {
                Value::Point(p) => Some((id, p)),
                _ => None,
            };
            values.into_iter().filter_map(point).collect()
        };
        for solid in self.solids.iter().filter(named) {
            let ends = segment_ends(&solid.kind);
            names.extend(solid.label.clone().map(|name| SpaceName {
                id: solid.id,
                plane: false,
                name,
                moved: solid.name_offset.unwrap_or_default(),
                middle: ends.is_some(),
                inside: ends.and_then(|(a, b)| self.inner_solid_corner(&points, a, b)),
            }));
        }
        names
    }

    /// A corner on the inner side of the segment from `a` to `b`, of a polygon or a solid it is a side of or of the triangle
    /// that two other segments make with it.
    fn inner_solid_corner(
        &self,
        points: &HashMap<SolidId, Vec3>,
        a: SolidId,
        b: SolidId,
    ) -> Option<SolidId> {
        let shown = || self.solids.iter().filter(|s| !s.hidden);
        // The corner farthest from the line, on the inner side if there is one.
        let farthest = |corners: &[SolidId], inner: Option<Vec3>| {
            let (from, way) = (points.get(&a)?, points.get(&b)?.sub(*points.get(&a)?));
            let depth = |id: &&SolidId| {
                points.get(id).map_or(f64::NEG_INFINITY, |p| {
                    let off = p.sub(*from);
                    inner.map_or_else(|| way.cross(off).length(), |inner| inner.dot(off))
                })
            };
            corners
                .iter()
                .filter(|id| **id != a && **id != b)
                .max_by(|p, q| depth(p).total_cmp(&depth(q)))
                .copied()
        };
        let of_shape = shown().find_map(|s| match &s.kind {
            SolidKind::Polygon { vertices } => {
                let corners = crate::places::from_side(vertices, a, b)?;
                let at: Option<Vec<Vec3>> =
                    corners.iter().map(|id| points.get(id).copied()).collect();
                let at = at?;
                let normal = (1..at.len() - 1).fold(Vec3::new(0.0, 0.0, 0.0), |sum, i| {
                    sum.add(at[i].sub(at[0]).cross(at[i + 1].sub(at[0])))
                });
                farthest(&corners, Some(normal.cross(at[1].sub(at[0]))))
            }
            SolidKind::Pyramid { .. } | SolidKind::Prism { .. } | SolidKind::Cube { .. } => {
                let corners: Vec<SolidId> = s.kind.needs().iter().map(|(id, _)| *id).collect();
                (corners.contains(&a) && corners.contains(&b)).then(|| farthest(&corners, None))?
            }
            _ => None,
        });
        of_shape.or_else(|| {
            crate::places::third_corner(shown().filter_map(|s| segment_ends(&s.kind)), a, b)
        })
    }

    /// Current position of a 3D point (free or derived).
    pub fn solid_point(&self, id: SolidId) -> Option<Vec3> {
        if self.is_hyperbolic() {
            return self.hyperbolic_solid_point(id);
        }
        if self.is_sphere_space() {
            return self.sphere_solved().point(id);
        }
        match solve(&self.solids, &self.given()).get(&id)? {
            Value::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// Drawable items for every live 3D object that is currently defined. `reach` is how far lines
    /// and rays are drawn from their origin.
    pub fn solid_items(&self, reach: f64) -> Vec<Item> {
        if self.is_hyperbolic() {
            return self.hyperbolic_solid_items();
        }
        if self.is_sphere_space() {
            return self.sphere_solid_items(0.0);
        }
        let values = solve(&self.solids, &self.given());
        let mut out = Vec::new();
        for solid in self.solids.iter().filter(|s| s.trace && !s.hidden) {
            if let Some(run) = self.trail(solid.id) {
                let mut trail = Item::polyline(None, vec![run]);
                trail.color = solid.color.clone();
                trail.opacity = 0.55;
                out.push(trail);
            }
        }
        for solid in &self.solids {
            let Some(value) = values.get(&solid.id) else {
                continue;
            };
            let id = solid.id;
            match value {
                Value::Point(p) => {
                    let mut it = item(id, solid, ItemKind::Point { position: *p }, 1.0);
                    if it.label.is_none() {
                        it.label = Some(format!("P{id}"));
                    }
                    out.push(it)
                }
                Value::Straight {
                    origin,
                    dir,
                    min,
                    max,
                } => {
                    let len = dir.length();
                    let (lo, hi) = (min.max(-reach / len), max.min(reach / len));
                    let run = vec![origin.add(dir.scale(lo)), origin.add(dir.scale(hi))];
                    out.push(item(id, solid, ItemKind::Polyline { runs: vec![run] }, 1.0));
                    if matches!(solid.kind, SolidKind::Vector { .. }) && dir.length() > 0.0 {
                        // The head is a small cone the viewer sizes on the screen.
                        let tip = origin.add(dir.scale(*max));
                        let mut head = item(
                            id,
                            solid,
                            ItemKind::Cone {
                                tip,
                                direction: *dir,
                            },
                            1.0,
                        );
                        head.color = Some("#ffffff".into());
                        out.push(head);
                    }
                }
                Value::Plane {
                    center,
                    normal,
                    half,
                } => {
                    if let SolidKind::TiltedPlane { cone, .. } = &solid.kind {
                        if let Some(Value::Cone(cone)) = values.get(cone) {
                            let ring = tilted_ring(cone, *center, *normal);
                            out.push(item(id, solid, ItemKind::Polygon { ring }, 0.4));
                        }
                    } else if let Some((u, v)) = basis(*normal) {
                        let c =
                            |a: f64, b: f64| center.add(u.scale(a * half)).add(v.scale(b * half));
                        let ring = vec![c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
                        out.push(item(id, solid, ItemKind::Polygon { ring }, 0.4));
                    }
                }
                Value::Sphere { center, radius } => {
                    out.extend(
                        sphere_look(*center, *radius).map(|(kind, opacity, detail)| {
                            let mut part = item(id, solid, kind, opacity);
                            part.detail = detail;
                            part
                        }),
                    );
                }
                Value::Circle {
                    center,
                    normal,
                    radius,
                } => {
                    if let Some(run) = circle_run(*center, *normal, *radius, 96) {
                        out.push(item(id, solid, ItemKind::Polyline { runs: vec![run] }, 1.0));
                    }
                }
                Value::Cone(cone) => {
                    for ring in cone.faces(CONE_SIDES, CONE_BANDS) {
                        let face = ItemKind::Polygon { ring };
                        out.push(item(id, solid, face, CONE_FACE_OPACITY));
                    }
                    let runs = cone.lines(CONE_LINES);
                    let grid = ItemKind::Polyline { runs };
                    out.push(item(id, solid, grid, SPHERE_GRID_OPACITY));
                    let runs = [cone.height, -cone.height]
                        .iter()
                        .filter_map(|along| {
                            let center = cone.apex.add(cone.axis.scale(*along));
                            circle_run(center, cone.axis, cone.rim(), 96)
                        })
                        .collect();
                    out.push(item(id, solid, ItemKind::Polyline { runs }, 1.0));
                }
                Value::Turned(round) => {
                    for ring in round.pieces() {
                        let face = ItemKind::Polygon { ring };
                        out.push(item(id, solid, face, ROUND_FACE_OPACITY));
                    }
                    // The view draws the lines it has from where it looks (see `RoundSolid::edges`) in place of these.
                    let runs = round.rims();
                    out.push(item(id, solid, ItemKind::Polyline { runs }, 1.0));
                }
                Value::Section(section) => {
                    let runs = section.runs();
                    out.push(item(id, solid, ItemKind::Polyline { runs }, 1.0));
                }
                Value::Number {
                    value,
                    anchor,
                    degrees,
                } => {
                    let mut text = item(id, solid, ItemKind::Label { position: *anchor }, 1.0);
                    let unit = if *degrees { "°" } else { "" };
                    text.label = Some(format!("{}{unit}", label_number(*value)));
                    out.push(text);
                }
                Value::Shape { faces, edges, .. } => {
                    let net = (solid.unfold > 0.0).then(|| Net::of(faces)).flatten();
                    let open = net.map(|net| {
                        let faces = net.at(solid.unfold);
                        let edges = net.edges(&faces);
                        (faces, edges)
                    });
                    let (faces, edges) = open.as_ref().map_or((faces, edges), |(f, e)| (f, e));
                    for face in faces {
                        out.push(item(
                            id,
                            solid,
                            ItemKind::Polygon { ring: face.clone() },
                            0.25,
                        ));
                    }
                    out.push(item(
                        id,
                        solid,
                        ItemKind::Polyline {
                            runs: edges.clone(),
                        },
                        1.0,
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    fn label_of(c: &Construction, id: SolidId) -> String {
        c.solid_items(10.0)
            .into_iter()
            .find(|i| i.id == Some(id))
            .and_then(|i| i.label)
            .unwrap()
    }

    #[test]
    fn the_names_of_lines_in_space_know_the_inner_side_of_their_polygon() {
        let mut c = Construction::new();
        let at = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
        // A hollow quadrilateral: d lies inside the triangle abc.
        let corners = [(0.0, 0.0), (4.0, 0.0), (0.0, 4.0), (1.0, 1.0)]
            .map(|(x, y)| c.add_solid_point(at(x, y, x + y)).unwrap());
        let [a, b, d, inner] = corners;
        c.add_solid(SolidKind::Polygon {
            vertices: vec![a, b, inner, d],
        })
        .unwrap();
        let side = c.add_solid(SolidKind::Segment { a: inner, b }).unwrap();
        let line = c.add_solid(SolidKind::Line { a, b: d }).unwrap();
        assert_eq!(c.space_names(), vec![]);
        let before = c.to_json().unwrap();
        assert!(!before.contains("name_"));
        c.set_solid_label(a, Some("a".into())).unwrap();
        c.show_solid_name(side, true).unwrap();
        c.show_solid_name(line, true).unwrap();
        c.move_solid_name(line, Some([3.0, -4.0])).unwrap();
        assert!(c.move_solid_name(line, Some([1000.0, 0.0])).is_err());
        assert!(c.show_solid_name(a, true).is_err());
        let names = c.space_names();
        assert_eq!((names[0].name.as_str(), names[0].middle), ("b", true));
        // Across the side from b to the hollow corner the inside is where a is.
        assert_eq!(names[0].inside, Some(a));
        assert_eq!((names[1].name.as_str(), names[1].middle), ("c", false));
        assert_eq!((names[1].inside, names[1].moved), (None, [3.0, -4.0]));
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.space_names(), names);
        // Without the polygon, two more segments make a triangle.
        let mut c = Construction::new();
        let [a, b, d] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]
            .map(|(x, y)| c.add_solid_point(at(x, y, 0.0)).unwrap());
        for (a, b) in [(a, b), (b, d), (d, a)] {
            let side = c.add_solid(SolidKind::Segment { a, b }).unwrap();
            c.show_solid_name(side, true).unwrap();
        }
        let inside: Vec<_> = c.space_names().iter().map(|n| n.inside).collect();
        assert_eq!(inside, [Some(d), Some(a), Some(b)]);
    }

    #[test]
    fn a_duplicate_copies_what_it_is_built_from_and_moves_on_its_own() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let mid = c.add_solid(SolidKind::Midpoint { a, b }).unwrap();
        let segment = c.add_solid(SolidKind::Segment { a, b }).unwrap();
        c.set_solid_label(a, Some("A".into())).unwrap();
        let before = c.solids.len();
        let copies = c
            .duplicate_solids(&[segment, mid, segment], v(0.0, 0.0, 2.0))
            .unwrap();
        // The segment and the midpoint, each once, plus one shared copy of each end point.
        assert_eq!(copies.len(), 2);
        assert_eq!(c.solids.len(), before + 4);
        let copy_mid = c.solid_point(copies[1]).unwrap();
        assert!(copy_mid.sub(v(0.5, 0.0, 2.0)).length() < 1e-9);
        let SolidKind::Segment { a: a2, b: b2 } = c.solid(copies[0]).unwrap().kind else {
            panic!("the copy of a segment is a segment");
        };
        assert!(a2 != a && b2 != b && c.solid(a2).unwrap().label.is_none());
        // Moving an original leaves the copy where it is.
        c.move_solid_point(a, v(-4.0, 0.0, 0.0)).unwrap();
        assert!(c.solid_point(copies[1]).unwrap().sub(copy_mid).length() < 1e-9);
        // An unknown object changes nothing.
        let count = (c.solids.len(), c.next_solid_id);
        assert!(c.duplicate_solids(&[999], v(1.0, 0.0, 0.0)).is_err());
        assert_eq!((c.solids.len(), c.next_solid_id), count);
    }

    #[test]
    fn transformations_move_points_the_way_they_do_in_the_plane() {
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let x = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let z = c.add_solid_point(v(0.0, 0.0, 1.0)).unwrap();
        let p = c.add_solid_point(v(2.0, 0.0, 3.0)).unwrap();
        let at = |c: &Construction, id| c.solid_point(id).unwrap();
        // A quarter turn about the vertical axis takes (2, 0, 3) to (0, 2, 3).
        let axis = c.add_solid(SolidKind::Line { a: o, b: z }).unwrap();
        let turned = c
            .add_solid(SolidKind::Rotate {
                point: p,
                axis,
                degrees: 90.0,
            })
            .unwrap();
        assert!(at(&c, turned).sub(v(0.0, 2.0, 3.0)).length() < 1e-9);
        // The axis direction decides the sense: the opposite axis turns the other way.
        let down = c.add_solid(SolidKind::Line { a: z, b: o }).unwrap();
        let back = c
            .add_solid(SolidKind::Rotate {
                point: p,
                axis: down,
                degrees: 90.0,
            })
            .unwrap();
        assert!(at(&c, back).sub(v(0.0, -2.0, 3.0)).length() < 1e-9);
        // Reflection in the plane z = 0 flips the height; reflecting twice gives the point back.
        let b = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        let ground = c.add_solid(SolidKind::Plane { a: o, b: x, c: b }).unwrap();
        let mirrored = c
            .add_solid(SolidKind::Reflect {
                point: p,
                plane: ground,
            })
            .unwrap();
        assert!(at(&c, mirrored).sub(v(2.0, 0.0, -3.0)).length() < 1e-9);
        let again = c
            .add_solid(SolidKind::Reflect {
                point: mirrored,
                plane: ground,
            })
            .unwrap();
        assert!(at(&c, again).sub(at(&c, p)).length() < 1e-9);
        // Translation by o -> x and dilation by 2 about o.
        let moved = c
            .add_solid(SolidKind::Translate {
                point: p,
                from: o,
                to: x,
            })
            .unwrap();
        assert!(at(&c, moved).sub(v(3.0, 0.0, 3.0)).length() < 1e-9);
        let scaled = c
            .add_solid(SolidKind::Dilate {
                point: p,
                center: o,
                factor: 2.0,
            })
            .unwrap();
        assert!(at(&c, scaled).sub(v(4.0, 0.0, 6.0)).length() < 1e-9);
        // They follow their points.
        c.move_solid_point(p, v(0.0, 5.0, 1.0)).unwrap();
        assert!(at(&c, scaled).sub(v(0.0, 10.0, 2.0)).length() < 1e-9);
        // A translation by a null vector, or a plane that is not one, is refused.
        assert!(c
            .add_solid(SolidKind::Translate {
                point: p,
                from: o,
                to: o
            })
            .is_err());
        assert!(c
            .add_solid(SolidKind::Reflect {
                point: p,
                plane: axis
            })
            .is_err());
        assert!(c
            .add_solid(SolidKind::Dilate {
                point: p,
                center: o,
                factor: f64::NAN
            })
            .is_err());
    }

    #[test]
    fn a_vector_has_an_arrowhead_and_a_tangent_plane_touches_the_sphere() {
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let x = c.add_solid_point(v(3.0, 0.0, 0.0)).unwrap();
        let arrow = c.add_solid(SolidKind::Vector { a: o, b: x }).unwrap();
        // A shaft, and a white cone at the far end that points along the arrow.
        let parts: Vec<Item> = c
            .solid_items(10.0)
            .into_iter()
            .filter(|i| i.id == Some(arrow))
            .collect();
        assert_eq!(parts.len(), 2);
        let ItemKind::Cone { tip, direction } = &parts[1].kind else {
            panic!("the head is a cone")
        };
        assert!(tip.sub(v(3.0, 0.0, 0.0)).length() < 1e-12 && direction.x > 0.0);
        assert_eq!(parts[1].color.as_deref(), Some("#ffffff"));
        // A vector can serve as a rotation axis like any straight object.
        let p = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        assert!(c
            .add_solid(SolidKind::Rotate {
                point: p,
                axis: arrow,
                degrees: 90.0
            })
            .is_ok());
        // The tangent plane at (0, 0, 2) of the sphere about o through that point is z = 2.
        let top = c.add_solid_point(v(0.0, 0.0, 2.0)).unwrap();
        let ball = c
            .add_solid(SolidKind::Sphere {
                center: o,
                through: top,
            })
            .unwrap();
        let plane = c
            .add_solid(SolidKind::TangentPlane {
                sphere: ball,
                point: top,
            })
            .unwrap();
        let image = c.add_solid(SolidKind::Reflect { point: o, plane }).unwrap();
        assert!(c.solid_point(image).unwrap().sub(v(0.0, 0.0, 4.0)).length() < 1e-9);
        // A point off the sphere has no tangent plane.
        assert!(c
            .add_solid(SolidKind::TangentPlane {
                sphere: ball,
                point: x
            })
            .is_err());
        assert!(c
            .add_solid(SolidKind::TangentPlane {
                sphere: ball,
                point: o
            })
            .is_err());
        assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
    }

    #[test]
    fn bisectors_are_equidistant_and_even() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(4.0, 0.0, 0.0)).unwrap();
        let plane = c.add_solid(SolidKind::BisectorPlane { a, b }).unwrap();
        // The mirror image of a in that plane is b.
        let image = c.add_solid(SolidKind::Reflect { point: a, plane }).unwrap();
        assert!(c.solid_point(image).unwrap().sub(v(4.0, 0.0, 0.0)).length() < 1e-9);
        // Angle bisector of a right angle in the Oxy plane runs along (1, 1, 0).
        let (p, q) = (
            c.add_solid_point(v(3.0, 0.0, 0.0)).unwrap(),
            c.add_solid_point(v(0.0, 2.0, 0.0)).unwrap(),
        );
        let bisector = c
            .add_solid(SolidKind::AngleBisector {
                a: p,
                vertex: a,
                b: q,
            })
            .unwrap();
        let on = c.add_solid_point(v(1.0, 1.0, 0.0)).unwrap();
        let off = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let ids = |x| c.solid_items(10.0).into_iter().any(|i| i.id == Some(x));
        assert!(ids(bisector));
        let _ = (on, off);
        // Opposite arms have no single bisector.
        let opposite = c.add_solid_point(v(-1.0, 0.0, 0.0)).unwrap();
        assert!(c
            .add_solid(SolidKind::AngleBisector {
                a: p,
                vertex: a,
                b: opposite
            })
            .is_err());
    }

    #[test]
    fn measurements_read_lengths_angles_areas_and_volumes() {
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let x = c.add_solid_point(v(3.0, 0.0, 0.0)).unwrap();
        let y = c.add_solid_point(v(0.0, 4.0, 0.0)).unwrap();
        let measure = |c: &mut Construction, quantity, targets: Vec<SolidId>| {
            c.add_solid(SolidKind::Measure { quantity, targets })
        };
        let d = measure(&mut c, SolidQuantity::Distance, vec![x, y]).unwrap();
        assert_eq!(label_of(&c, d), "5");
        let angle = measure(&mut c, SolidQuantity::Angle, vec![x, o, y]).unwrap();
        assert_eq!(label_of(&c, angle), "90°");
        let triangle = c
            .add_solid(SolidKind::Polygon {
                vertices: vec![o, x, y],
            })
            .unwrap();
        let area = measure(&mut c, SolidQuantity::Area, vec![triangle]).unwrap();
        assert_eq!(label_of(&c, area), "6");
        let perimeter = measure(&mut c, SolidQuantity::Perimeter, vec![triangle]).unwrap();
        assert_eq!(label_of(&c, perimeter), "12");
        let segment = c.add_solid(SolidKind::Segment { a: x, b: y }).unwrap();
        let length = measure(&mut c, SolidQuantity::Length, vec![segment]).unwrap();
        assert_eq!(label_of(&c, length), "5");
        // A pyramid over the triangle with its apex 3 above the right angle: V = 6 * 3 / 3.
        let apex = c.add_solid_point(v(0.0, 0.0, 3.0)).unwrap();
        let pyramid = c
            .add_solid(SolidKind::Pyramid {
                base: vec![o, x, y],
                apex,
            })
            .unwrap();
        let volume = measure(&mut c, SolidQuantity::Volume, vec![pyramid]).unwrap();
        assert_eq!(label_of(&c, volume), "6");
        // A cube of edge 3; a sphere of radius 3 (4/3 pi r^3 = 113.097...).
        let side = c.add_solid_point(v(0.0, 3.0, 0.0)).unwrap();
        let cube = c
            .add_solid(SolidKind::Cube {
                a: o,
                b: x,
                c: side,
            })
            .unwrap();
        let cube_volume = measure(&mut c, SolidQuantity::Volume, vec![cube]).unwrap();
        assert_eq!(label_of(&c, cube_volume), "27");
        let cube_area = measure(&mut c, SolidQuantity::Area, vec![cube]).unwrap();
        assert_eq!(label_of(&c, cube_area), "54");
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: o,
                through: x,
            })
            .unwrap();
        let ball = measure(&mut c, SolidQuantity::Volume, vec![sphere]).unwrap();
        assert_eq!(label_of(&c, ball), "113.097");
        let radius = measure(&mut c, SolidQuantity::Radius, vec![sphere]).unwrap();
        assert_eq!(label_of(&c, radius), "3");
        // Measures follow their points, wrong objects are refused, and deleting a point deletes them.
        c.move_solid_point(y, v(0.0, 8.0, 0.0)).unwrap();
        assert_eq!(label_of(&c, area), "12");
        assert!(measure(&mut c, SolidQuantity::Volume, vec![triangle]).is_err());
        assert!(measure(&mut c, SolidQuantity::Distance, vec![x]).is_err());
        assert!(measure(&mut c, SolidQuantity::Radius, vec![segment]).is_err());
        assert!(c.delete_solid(y).unwrap().contains(&d));
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn planes_lines_and_spheres_intersect() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(4.0, 0.0, 0.0)).unwrap();
        let d = c.add_solid_point(v(0.0, 4.0, 0.0)).unwrap();
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let top = c.add_solid_point(v(1.0, 1.0, 3.0)).unwrap();
        let below = c.add_solid_point(v(1.0, 1.0, -2.0)).unwrap();
        let line = c.add_solid(SolidKind::Line { a: top, b: below }).unwrap();
        let hit = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
        assert!(c.solid_point(hit).unwrap().sub(v(1.0, 1.0, 0.0)).length() < 1e-9);
        // The foot of the perpendicular from `top` lands on the same point.
        let perp = c
            .add_solid(SolidKind::PerpLine {
                through: top,
                plane,
            })
            .unwrap();
        let foot = c
            .add_solid(SolidKind::LinePlane { line: perp, plane })
            .unwrap();
        assert!(c.solid_point(foot).unwrap().sub(v(1.0, 1.0, 0.0)).length() < 1e-9);
        // Sphere around a through b: the line a-b meets it twice.
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: a,
                through: b,
            })
            .unwrap();
        let axis = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let p0 = c
            .add_solid(SolidKind::LineSphere {
                line: axis,
                sphere,
                index: 0,
            })
            .unwrap();
        let p1 = c
            .add_solid(SolidKind::LineSphere {
                line: axis,
                sphere,
                index: 1,
            })
            .unwrap();
        assert!(
            (c.solid_point(p0).unwrap().x + 4.0).abs() < 1e-9
                && (c.solid_point(p1).unwrap().x - 4.0).abs() < 1e-9
        );
        // Plane x-y cut by a plane through three other points gives a line.
        let q1 = c.add_solid_point(v(0.0, 0.0, 1.0)).unwrap();
        let q2 = c.add_solid_point(v(1.0, 0.0, 1.0)).unwrap();
        let q3 = c.add_solid_point(v(0.0, 1.0, 2.0)).unwrap();
        let tilted = c
            .add_solid(SolidKind::Plane {
                a: q1,
                b: q2,
                c: q3,
            })
            .unwrap();
        assert!(c
            .add_solid(SolidKind::PlanePlane {
                a: plane,
                b: tilted
            })
            .is_ok());
        let cut = c
            .add_solid(SolidKind::PlaneSphere { plane, sphere })
            .unwrap();
        assert!(c.solid_items(10.0).iter().any(|i| i.id == Some(cut)));
        c.validate().unwrap();
    }

    #[test]
    fn degenerate_objects_are_rejected_and_moving_updates_dependants() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let col = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        assert!(c.add_solid(SolidKind::Plane { a, b, c: col }).is_err());
        assert!(c.add_solid(SolidKind::Segment { a, b: a }).is_err());
        assert!(c.add_solid(SolidKind::Segment { a, b: 99 }).is_err());
        let mid = c.add_solid(SolidKind::Midpoint { a, b }).unwrap();
        c.move_solid_point(b, v(4.0, 2.0, 6.0)).unwrap();
        assert!(c.solid_point(mid).unwrap().sub(v(2.0, 1.0, 3.0)).length() < 1e-12);
        assert!(c.move_solid_point(mid, v(0.0, 0.0, 0.0)).is_err());
        // A cube stands on its base; deleting a corner deletes it.
        let up = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        let _ = c.move_solid_point(b, v(1.0, 0.0, 0.0));
        let cube = c.add_solid(SolidKind::Cube { a, b, c: up }).unwrap();
        let faces = c
            .solid_items(10.0)
            .iter()
            .filter(|i| i.id == Some(cube) && matches!(i.kind, ItemKind::Polygon { .. }))
            .count();
        assert_eq!(faces, 6);
        let removed = c.delete_solid(up).unwrap();
        assert!(removed.contains(&cube) && !removed.contains(&a));
        c.validate().unwrap();
        // JSON round trip keeps live objects.
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.solids, c.solids);
    }

    #[test]
    fn a_sphere_offers_finer_grid_layers() {
        let mut c = Construction::new();
        let centre = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let through = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: centre,
                through,
            })
            .unwrap();
        let layers: Vec<(u8, usize)> = c
            .solid_items(10.0)
            .iter()
            .filter(|i| i.id == Some(sphere))
            .filter_map(|i| match &i.kind {
                ItemKind::Polyline { runs } => Some((i.detail, runs.len())),
                _ => None,
            })
            .collect();
        // Base: 5 parallels and 5 meridian circles; each finer layer adds the circles halfway between the ones before.
        assert_eq!(layers, vec![(0, 5 + 5), (1, 6 + 5), (2, 12 + 10)]);
    }

    #[test]
    fn prisms_pyramids_and_circles() {
        let mut c = Construction::new();
        let p: Vec<_> = [v(0.0, 0.0, 0.0), v(3.0, 0.0, 0.0), v(0.0, 3.0, 0.0)]
            .into_iter()
            .map(|q| c.add_solid_point(q).unwrap())
            .collect();
        let apex = c.add_solid_point(v(1.0, 1.0, 4.0)).unwrap();
        let pyramid = c
            .add_solid(SolidKind::Pyramid {
                base: p.clone(),
                apex,
            })
            .unwrap();
        let prism = c
            .add_solid(SolidKind::Prism {
                base: p.clone(),
                top: apex,
            })
            .unwrap();
        let circle = c
            .add_solid(SolidKind::Circle {
                a: p[0],
                b: p[1],
                c: p[2],
            })
            .unwrap();
        let items = c.solid_items(10.0);
        let count = |id| items.iter().filter(|i| i.id == Some(id)).count();
        assert_eq!(count(pyramid), 5); // 4 faces + edges
        assert_eq!(count(prism), 6); // 5 faces + edges
        assert_eq!(count(circle), 1);
        assert!(c.solid_items(10.0).iter().all(|i| i.validate().is_ok()));
    }

    /// A cone about the vertical axis with its apex at the origin, 4 high, and a plane 2 above the apex that the slider
    /// `t` tilts.
    fn cut_cone(half: f64, tilt: f64) -> (Construction, SolidId, SolidId) {
        let mut c = Construction::new();
        let slider = |c: &mut Construction, name: &str, value| {
            c.set_parameter(crate::Parameter {
                name: name.into(),
                value,
                min: 0.0,
                max: 90.0,
                step: None,
            })
            .unwrap()
        };
        slider(&mut c, "a", half);
        slider(&mut c, "t", tilt);
        let apex = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let toward = c.add_solid_point(v(0.0, 0.0, 4.0)).unwrap();
        let on = c.add_solid_point(v(0.0, 0.0, 2.0)).unwrap();
        let by = |name: &str| Some(name.to_string());
        let cone = c
            .add_solid(SolidKind::Cone {
                apex,
                toward,
                degrees: 0.0,
                by: by("a"),
            })
            .unwrap();
        let plane = c
            .add_solid(SolidKind::TiltedPlane {
                cone,
                through: on,
                degrees: 0.0,
                by: by(" t "),
            })
            .unwrap();
        (c, cone, plane)
    }

    fn turn(c: &mut Construction, tilt: f64) {
        c.parameters
            .iter_mut()
            .find(|p| p.name == "t")
            .unwrap()
            .value = tilt;
    }

    fn runs_of(c: &Construction, id: SolidId) -> Vec<Vec<Vec3>> {
        let found = c.solid_items(10.0).into_iter().find(|i| i.id == Some(id));
        match found.map(|i| i.kind) {
            Some(ItemKind::Polyline { runs }) => runs,
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_plane_cuts_every_conic_from_a_cone_and_two_spheres_touch_both() {
        let (mut c, cone, plane) = cut_cone(30.0, 0.0);
        let cut = c.add_solid(SolidKind::PlaneCone { plane, cone }).unwrap();
        let made = c.add_dandelin(plane, cone).unwrap();
        let (spheres, rings, foci) = ([made[0], made[3]], [made[1], made[4]], [made[2], made[5]]);
        // The tilt, how many pieces the curve has, whether it is closed, and in which nappe (1 for the upper, -1 for the
        // lower, 0 for none) each sphere is. The far one of a tilt near 60° touches the cone past its rim.
        for (tilt, pieces, closed, nappes) in [
            (0.0, 1, true, [1, 1]),
            (15.0, 1, true, [1, 1]),
            (40.0, 1, true, [0, 1]),
            (45.0, 1, false, [0, 1]),
            (60.0, 1, false, [0, 1]),
            (75.0, 2, false, [-1, 1]),
            (89.0, 2, false, [-1, 1]),
            (90.0, 2, false, [0, 0]),
        ] {
            turn(&mut c, tilt);
            let runs = runs_of(&c, cut);
            assert_eq!(runs.len(), pieces, "at {tilt}°");
            let whole = runs[0][0].sub(*runs[0].last().unwrap()).length() < 1e-9;
            assert_eq!(whole, closed, "at {tilt}°");
            let values = solve(&c.solids, &c.given());
            let normal = v(0.0, -tilt.to_radians().sin(), tilt.to_radians().cos());
            for p in runs.iter().flatten() {
                assert!((p.z * p.z - 3.0 * (p.x * p.x + p.y * p.y)).abs() < 1e-9);
                assert!(normal.dot(p.sub(v(0.0, 0.0, 2.0))).abs() < 1e-9);
                assert!(p.z.abs() <= 4.0 + 1e-9);
            }
            for (i, nappe) in nappes.into_iter().enumerate() {
                let Some(Value::Sphere { center, radius }) = values.get(&spheres[i]) else {
                    assert_eq!(nappe, 0, "sphere {i} at {tilt}°");
                    assert!(!values.contains_key(&rings[i]) && !values.contains_key(&foci[i]));
                    continue;
                };
                assert_eq!(center.z.signum() as i32, nappe, "sphere {i} at {tilt}°");
                // It touches the cone and the plane.
                assert!((center.z.abs() * 0.5 - radius).abs() < 1e-9);
                let above = normal.dot(center.sub(v(0.0, 0.0, 2.0)));
                assert!((above.abs() - radius).abs() < 1e-9);
                let focus = c.solid_point(foci[i]).unwrap();
                let Some(Value::Circle {
                    center: middle,
                    radius: round,
                    ..
                }) = values.get(&rings[i])
                else {
                    panic!("sphere {i} touches the cone along a circle at {tilt}°");
                };
                assert!((middle.z.abs() - 3f64.sqrt() * round).abs() < 1e-9);
                // The proof of Dandelin: from a point of the curve, the focus is as far as the circle is along the cone.
                for p in runs.iter().flatten() {
                    let far = p.z * (4.0f64 / 3.0).sqrt() - middle.z * (4.0f64 / 3.0).sqrt();
                    assert!((p.sub(focus).length() - far.abs()).abs() < 1e-9);
                }
            }
        }
        // Standing across the axis, both touch the plane where the axis goes through it.
        turn(&mut c, 0.0);
        for focus in &foci {
            assert!(
                c.solid_point(*focus)
                    .unwrap()
                    .sub(v(0.0, 0.0, 2.0))
                    .length()
                    < 1e-9
            );
        }
        // It is saved and read back with everything on it.
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.solids, c.solids);
        assert_eq!(back.solid_items(10.0), c.solid_items(10.0));
    }

    #[test]
    fn a_plane_through_the_apex_cuts_lines_or_a_point() {
        let mut c = Construction::new();
        let apex = c.add_solid_point(v(1.0, 2.0, 3.0)).unwrap();
        let toward = c.add_solid_point(v(1.0, 2.0, 7.0)).unwrap();
        let cone = c
            .add_solid(SolidKind::Cone {
                apex,
                toward,
                degrees: 30.0,
                by: None,
            })
            .unwrap();
        for (degrees, pieces, points) in [(20.0, 1, 1), (60.0, 1, 2), (80.0, 2, 2)] {
            let plane = c
                .add_solid(SolidKind::TiltedPlane {
                    cone,
                    through: apex,
                    degrees,
                    by: None,
                })
                .unwrap();
            let cut = c.add_solid(SolidKind::PlaneCone { plane, cone }).unwrap();
            let runs = runs_of(&c, cut);
            assert_eq!(runs.len(), pieces, "at {degrees}°");
            assert!(runs.iter().all(|run| run.len() == points));
            let error = c
                .add_solid(SolidKind::Dandelin {
                    plane,
                    cone,
                    index: 0,
                })
                .unwrap_err();
            assert!(error.to_string().contains("apex"), "{error}");
            // Nothing is left behind where the spheres cannot be made.
            let count = c.solids.len();
            assert!(c.add_dandelin(plane, cone).is_err() && c.solids.len() == count);
        }
    }

    #[test]
    fn a_point_on_a_section_keeps_its_generator_as_the_plane_turns() {
        let (mut c, cone, plane) = cut_cone(30.0, 0.0);
        let cut = c.add_solid(SolidKind::PlaneCone { plane, cone }).unwrap();
        // Looked at from the side, a little above the near side of the circle.
        let eye = v(9.0, -1.0, 2.1);
        let look = v(1.0, -0.5, 2.0).sub(eye);
        let m = c.add_solid_point_on(cut, eye, look).unwrap();
        let ring = c
            .add_solid(SolidKind::Dandelin {
                plane,
                cone,
                index: 1,
            })
            .and_then(|sphere| c.add_solid(SolidKind::ConeTouch { cone, sphere }))
            .unwrap();
        let line = c.add_solid(SolidKind::Line { a: 1, b: m }).unwrap();
        let q = c
            .add_solid(SolidKind::LineCircle { line, circle: ring })
            .unwrap();
        let start = c.solid_point(m).unwrap();
        assert!(start.x > 0.5, "the near side of the circle: {start:?}");
        let way = |p: Vec3| p.y.atan2(p.x);
        let mut last = start;
        for tilt in 0..=360 {
            turn(&mut c, f64::from(tilt) / 4.0);
            let Some(now) = c.solid_point(m) else {
                continue; // it is past the rim
            };
            assert!((now.z * now.z - 3.0 * (now.x * now.x + now.y * now.y)).abs() < 1e-9);
            if now.length() > 1e-6 {
                assert!((way(now) - way(start)).abs() < 1e-9 && now.z > 0.0);
            }
            assert!(now.sub(last).length() < 0.2, "a jump at {tilt}/4°");
            last = now;
            if let Some(foot) = c.solid_point(q) {
                // On the generator through the point.
                assert!(foot.cross(now).length() < 1e-9);
            }
        }
        // It slides to where the ray passes closest, on the other side as well.
        turn(&mut c, 20.0);
        c.slide_solid_point(m, v(-9.0, 0.0, 5.0), v(7.9, 0.0, -3.0))
            .unwrap();
        assert!(c.solid_point(m).unwrap().x < -0.5);
    }

    #[test]
    fn the_example_of_a_cone_keeps_its_two_distances_equal() {
        let file = include_str!("../../../examples/dandelin.pnm.json");
        for (tilt, eccentricity) in [
            (0.0, "0.00"),
            (40.0, "0.74"),
            (60.0, "1.00"),
            (75.0, "1.12"),
        ] {
            let mut c = Construction::from_json(file).unwrap();
            c.parameters[0].value = tilt;
            let lengths: Vec<String> = c
                .solids
                .iter()
                .filter(|s| matches!(s.kind, SolidKind::Measure { .. }))
                .map(|s| label_of(&c, s.id))
                .collect();
            assert!(
                lengths.len() == 2 && lengths[0] == lengths[1],
                "at {tilt}°: {lengths:?}"
            );
            let text = c.live_texts().into_values().next().unwrap();
            assert_eq!(text.problem, None);
            assert!(text.shown.ends_with(eccentricity), "{}", text.shown);
        }
    }

    #[test]
    fn the_angles_of_a_cone_follow_sliders_and_say_what_is_wrong() {
        let (mut c, cone, plane) = cut_cone(30.0, 10.0);
        let Some(SolidKind::TiltedPlane { by, degrees, .. }) = c.solid(plane).map(|s| &s.kind)
        else {
            panic!("a tilted plane");
        };
        assert_eq!((by.as_deref(), *degrees), (Some("t"), 10.0));
        // The sliders are needed.
        assert!(c.remove_parameter("a").is_err() && c.remove_parameter("t").is_err());
        let make = |c: &mut Construction, by: &str| {
            c.add_solid(SolidKind::Cone {
                apex: 1,
                toward: 2,
                degrees: 0.0,
                by: Some(by.into()),
            })
        };
        // A number is kept as one, with or without its sign.
        for text in ["25", " 25° "] {
            let id = make(&mut c, text).unwrap();
            assert!(matches!(
                c.solid(id).unwrap().kind,
                SolidKind::Cone { degrees, by: None, .. } if degrees == 25.0
            ));
        }
        for (text, word) in [
            ("90", "between"),
            ("0", "between"),
            ("x", "x"),
            ("2 q", "q"),
            ("a° + 1", "degrees"),
            ("1/0", "value"),
        ] {
            let error = make(&mut c, text).unwrap_err().to_string();
            assert!(error.contains(word), "{text}: {error}");
        }
        // A cone that is closed for a while takes what is on it along, and brings it back.
        let cut = c.add_solid(SolidKind::PlaneCone { plane, cone }).unwrap();
        c.parameters[0].value = 0.0;
        assert!(runs_of(&c, cut).is_empty());
        c.parameters[0].value = 40.0;
        assert_eq!(runs_of(&c, cut).len(), 1);
        // Hyperbolic space has no such cone.
        let mut h = Construction::new();
        h.geometry.family = crate::geometry::GeometryFamily::Hyperbolic;
        let apex = h.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let toward = h.add_solid_point(v(0.0, 0.0, 0.5)).unwrap();
        assert!(h
            .add_solid(SolidKind::Cone {
                apex,
                toward,
                degrees: 30.0,
                by: None
            })
            .is_err());
    }

    #[test]
    fn a_base_is_raised_to_a_pyramid_or_a_prism_in_every_space() {
        let corners = [
            v(0.3, 0.0, 0.0),
            v(0.0, 0.3, 0.0),
            v(-0.3, 0.0, 0.0),
            v(0.0, -0.3, 0.0),
        ];
        let mut closed = Construction::new_spherical();
        closed.geometry.space = true;
        for mut c in [Construction::new(), Construction::new_hyperbolic(), closed] {
            let base: Vec<SolidId> = corners.map(|p| c.add_solid_point(p).unwrap()).to_vec();
            let [apex, solid] = c.raise(base.clone(), false).unwrap();
            let at = c.solved_solids().point(apex).unwrap();
            assert!(
                at.x.abs() < 1e-9 && at.y.abs() < 1e-9 && at.z > 0.2,
                "{at:?}"
            );
            let volume = c.solved_solids().measure(SolidQuantity::Volume, &[solid]);
            assert!(volume.unwrap() > 0.0);
            // Three points of a line are no base, and nothing is left of the try.
            let line: Vec<SolidId> = [0.1, 0.2, 0.3]
                .map(|x| c.add_solid_point(v(x, 0.0, 0.0)).unwrap())
                .to_vec();
            let was = c.clone();
            assert!(c.raise(line, false).is_err());
            assert_eq!(c, was);
        }
        let mut c = Construction::new();
        let base: Vec<SolidId> = corners.map(|p| c.add_solid_point(p).unwrap()).to_vec();
        let [top, _] = c.raise(base, true).unwrap();
        let at = c.solid_point(top).unwrap();
        assert!(at.sub(corners[0]).length() > 0.3 && (at.x - 0.3).abs() < 1e-12);
    }

    #[test]
    fn a_solid_that_points_span_has_faces_edges_and_a_volume_and_follows_them() {
        let mut c = Construction::new();
        let at = [
            v(0.0, 0.0, 0.0),
            v(3.0, 0.0, 0.0),
            v(0.0, 3.0, 0.0),
            v(0.0, 0.0, 3.0),
            v(0.5, 0.5, 0.5),
        ];
        let points: Vec<SolidId> = at.map(|p| c.add_solid_point(p).unwrap()).to_vec();
        let kind = SolidKind::Hull {
            points: points.clone(),
        };
        let id = c.add_solid(kind).unwrap();
        let shape = |c: &Construction| match solve(&c.solids, &c.given()).remove(&id) {
            Some(Value::Shape {
                faces,
                edges,
                volume,
            }) => (faces.len(), edges.len(), volume.unwrap()),
            _ => panic!("no solid"),
        };
        // The last point is inside.
        let (faces, edges, volume) = shape(&c);
        assert_eq!((faces, edges), (4, 6));
        assert!((volume - 4.5).abs() < 1e-12);
        // Outside of the slanted face it is a corner of three faces instead of that one.
        c.move_solid_point(points[4], v(2.0, 2.0, 2.0)).unwrap();
        let (faces, edges, volume) = shape(&c);
        assert_eq!((faces, edges), (6, 9));
        assert!((volume - 9.0).abs() < 1e-12, "{volume}");
        assert!(c
            .add_solid(SolidKind::Hull {
                points: points[..3].to_vec()
            })
            .is_err());
        assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
    }

    #[test]
    fn solids_with_equal_edges_stand_on_the_edge_asked_for() {
        let third = 2f64.sqrt() / 12.0;
        for (shape, volume) in [
            (PolyhedronKind::Tetrahedron, third),
            (PolyhedronKind::Octahedron, 4.0 * third),
            (
                PolyhedronKind::Dodecahedron,
                (15.0 + 7.0 * 5f64.sqrt()) / 4.0,
            ),
            (
                PolyhedronKind::Icosahedron,
                5.0 * (3.0 + 5f64.sqrt()) / 12.0,
            ),
            (PolyhedronKind::Cuboctahedron, 20.0 * third),
            (PolyhedronKind::TruncatedOctahedron, 8.0 * 2f64.sqrt()),
        ] {
            let mut c = Construction::new();
            let [a, b, d] = [v(1.0, 0.0, 0.5), v(1.0, 2.0, 0.5), v(-3.0, 1.0, 0.5)]
                .map(|p| c.add_solid_point(p).unwrap());
            let id = c
                .add_solid(SolidKind::Regular { shape, a, b, c: d })
                .unwrap();
            let values = solve(&c.solids, &c.given());
            let Some(Value::Shape {
                faces,
                volume: Some(found),
                ..
            }) = values.get(&id)
            else {
                panic!("{shape:?}");
            };
            assert!((found - 8.0 * volume).abs() < 1e-9, "{shape:?} {found}");
            // The first face is in the plane, with the edge, on the side of the third point; all else is above.
            let near = |p: Vec3, q: Vec3| p.sub(q).length() < 1e-9;
            assert!(
                faces[0].iter().any(|p| near(*p, v(1.0, 0.0, 0.5))),
                "{shape:?}"
            );
            assert!(
                faces[0].iter().any(|p| near(*p, v(1.0, 2.0, 0.5))),
                "{shape:?}"
            );
            assert!(faces[0]
                .iter()
                .all(|p| (p.z - 0.5).abs() < 1e-9 && p.x < 1.0 + 1e-9));
            assert!(
                faces.iter().flatten().all(|p| p.z > 0.5 - 1e-9),
                "{shape:?}"
            );
        }
    }

    #[test]
    fn a_solid_stands_on_the_plane_whichever_way_round_its_points_are_chosen() {
        let shape = PolyhedronKind::Dodecahedron;
        for ends in [[1.0, 3.0], [3.0, 1.0]] {
            let mut c = Construction::new();
            let [a, b, d] = [v(ends[0], 0.0, 0.0), v(ends[1], 0.0, 0.0), v(2.0, 1.0, 0.0)]
                .map(|p| c.add_solid_point(p).unwrap());
            for kind in [
                SolidKind::Regular { shape, a, b, c: d },
                SolidKind::Cube { a, b, c: d },
            ] {
                let id = c.add_solid(kind).unwrap();
                let values = solve(&c.solids, &c.given());
                let Some(Value::Shape { faces, .. }) = values.get(&id) else {
                    panic!("no solid");
                };
                assert!(faces.iter().flatten().all(|p| p.z > -1e-9));
            }
        }
    }

    #[test]
    fn a_solid_opens_to_its_net_and_nothing_else_changes() {
        let mut c = Construction::new();
        let [a, b, d] = [v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(0.0, 2.0, 0.0)]
            .map(|p| c.add_solid_point(p).unwrap());
        let cube = c.add_solid(SolidKind::Cube { a, b, c: d }).unwrap();
        let area = SolidKind::Measure {
            quantity: SolidQuantity::Area,
            targets: vec![cube],
        };
        let area = c.add_solid(area).unwrap();
        let rings = |c: &Construction| -> Vec<Vec<Vec3>> {
            c.solid_items(10.0)
                .into_iter()
                .filter_map(|item| match item.kind {
                    ItemKind::Polygon { ring } if item.id == Some(cube) => Some(ring),
                    _ => None,
                })
                .collect()
        };
        let closed = rings(&c);
        c.set_solid_unfold(cube, 1.0).unwrap();
        let open = rings(&c);
        assert_eq!(open.len(), 6);
        assert_eq!(open[0], closed[0]);
        assert!(open.iter().flatten().all(|p| p.z.abs() < 1e-12));
        assert_eq!(label_of(&c, area), "24");
        let kept = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(kept, c);
        c.set_solid_unfold(cube, 0.0).unwrap();
        assert_eq!(rings(&c), closed);
        assert!(!c.to_json().unwrap().contains("unfold"));
        assert!(c.set_solid_unfold(a, 0.5).is_err());
        assert!(c.set_solid_unfold(cube, f64::NAN).is_err());
    }
}

#[cfg(test)]
mod formula_tests {
    use super::*;
    use crate::Parameter;

    #[test]
    fn a_formula_point_follows_its_points_and_sliders() {
        let mut c = Construction::new();
        c.set_parameter(Parameter {
            name: "t".into(),
            value: 0.25,
            min: 0.0,
            max: 1.0,
            step: None,
        })
        .unwrap();
        let a = c.add_solid_point(Vec3::new(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(Vec3::new(4.0, 0.0, 0.0)).unwrap();
        let d = c
            .add_solid(SolidKind::ExprPoint {
                expr: "(t * B) + ((1 - t) * A) + (0, 0, 2 * t)".into(),
                refs: vec![("A".into(), a), ("B".into(), b)],
            })
            .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(1.0, 0.0, 0.5)));
        c.set_parameter(Parameter {
            name: "t".into(),
            value: 1.0,
            min: 0.0,
            max: 1.0,
            step: None,
        })
        .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(4.0, 0.0, 2.0)));
        c.move_solid_point(b, Vec3::new(8.0, 0.0, 0.0)).unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(8.0, 0.0, 2.0)));
        // A formula naming something that does not exist is rejected, not stored.
        assert!(c
            .add_solid(SolidKind::ExprPoint {
                expr: "Q + A".into(),
                refs: vec![("A".into(), a)],
            })
            .is_err());
        c.set_solid_trace(d, true).unwrap();
        assert_eq!(c.traced_solids(), vec![d]);
    }

    #[test]
    fn points_stay_on_what_holds_them_and_tangents_touch_the_sphere() {
        let v = Vec3::new;
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let r = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let ball = c
            .add_solid(SolidKind::Sphere {
                center: o,
                through: r,
            })
            .unwrap();
        // Looking straight down at (1, 1) hits the top of the ball.
        let on = c
            .add_solid_point_on(ball, v(1.0, 1.0, 10.0), v(0.0, 0.0, -1.0))
            .unwrap();
        let p = c.solid_point(on).unwrap();
        assert!((p.x - 1.0).abs() < 1e-9 && (p.y - 1.0).abs() < 1e-9 && p.z > 1.0);
        c.move_solid_point(o, v(5.0, 0.0, 0.0)).unwrap();
        c.move_solid_point(r, v(8.0, 0.0, 0.0)).unwrap();
        let moved = c.solid_point(on).unwrap();
        assert!((moved.sub(v(5.0, 0.0, 0.0)).length() - 3.0).abs() < 1e-9);

        let from = c.add_solid_point(v(11.0, 0.0, 0.0)).unwrap();
        let toward = c.add_solid_point(v(11.0, 4.0, 0.0)).unwrap();
        for index in 0..2 {
            let tangent = c
                .add_solid(SolidKind::TangentLine {
                    sphere: ball,
                    from,
                    toward,
                    index,
                })
                .unwrap();
            let values = solve(&c.solids, &c.given());
            let Some(Value::Straight { origin, dir, .. }) = values.get(&tangent) else {
                panic!("a line");
            };
            // Its distance from the centre is the radius.
            let unit = dir.normalized().unwrap();
            let apart = v(5.0, 0.0, 0.0).sub(*origin);
            assert!((apart.sub(unit.scale(apart.dot(unit))).length() - 3.0).abs() < 1e-9);
        }
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn arcs_sectors_and_semicircles_keep_their_radius() {
        let v = Vec3::new;
        let mut c = Construction::new();
        let o = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let a = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(0.0, 0.0, 5.0)).unwrap();
        let (start, end) = (a, b);
        let arc = c
            .add_solid(SolidKind::Arc {
                center: o,
                start,
                end,
            })
            .unwrap();
        let sector = c
            .add_solid(SolidKind::Sector {
                center: o,
                start,
                end,
            })
            .unwrap();
        let half = c
            .add_solid(SolidKind::Semicircle {
                a: o,
                b: a,
                toward: b,
            })
            .unwrap();
        let values = solve(&c.solids, &c.given());
        let run = |id| match values.get(&id) {
            Some(Value::Shape { edges, .. }) => edges[0].clone(),
            _ => panic!("a shape"),
        };
        for p in run(arc) {
            assert!((p.length() - 2.0).abs() < 1e-9 && p.y.abs() < 1e-9);
        }
        assert!(run(arc).last().unwrap().sub(v(0.0, 0.0, 2.0)).length() < 1e-9);
        assert_eq!(run(sector).first(), run(sector).last());
        for p in run(half) {
            assert!((p.sub(v(1.0, 0.0, 0.0)).length() - 1.0).abs() < 1e-9 && p.z >= -1e-9);
        }
    }
}

#[cfg(test)]
mod round_tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    /// A cylinder, a cone or a frustum on the z axis.
    fn round(first: f64, second: f64, height: f64) -> (Construction, SolidId) {
        let mut c = Construction::new();
        let base = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let top = c.add_solid_point(v(0.0, 0.0, height)).unwrap();
        let solid = c.add_solid(frustum(base, top, first, second)).unwrap();
        (c, solid)
    }

    fn frustum(base: SolidId, top: SolidId, radius: f64, top_radius: f64) -> SolidKind {
        SolidKind::Frustum {
            base,
            top,
            radius,
            by: None,
            top_radius,
            top_by: None,
        }
    }

    #[test]
    fn a_formula_of_a_solid_may_derive_and_integrate() {
        let mut c = Construction::new();
        c.add_formula("f(x) = x^2").unwrap();
        let mut kind = revolved("f'(x)", 0.0, 1.0, 360.0);
        if let SolidKind::Revolution { to_by, .. } = &mut kind {
            *to_by = Some("integral(f, 0, 3)/9".into());
        }
        let id = c.add_solid(kind).unwrap();
        assert!(c.missing_round_solids().is_empty());
        let volume = c
            .solved_solids()
            .measure(crate::solid::SolidQuantity::Volume, &[id]);
        assert!((volume.unwrap() - 4.0 * std::f64::consts::PI / 3.0).abs() < 1e-9);
        // It keeps the name it calls.
        let f = c.objects[0].id;
        let error = c.set_label(f, Some("g".into())).unwrap_err().to_string();
        assert!(error.contains("solid in space"), "{error}");
    }

    fn revolved(expression: &str, from: f64, to: f64, degrees: f64) -> SolidKind {
        SolidKind::Revolution {
            expression: expression.into(),
            from,
            from_by: None,
            to,
            to_by: None,
            degrees,
            by: None,
        }
    }

    fn measured(c: &Construction, quantity: SolidQuantity, id: SolidId) -> f64 {
        measure(quantity, &[id], &solve(&c.solids, &c.given()))
            .unwrap()
            .0
    }

    fn lateral(c: &Construction, id: SolidId) -> f64 {
        match &solve(&c.solids, &c.given())[&id] {
            Value::Turned(solid) => solid.lateral().unwrap(),
            _ => panic!("a round solid"),
        }
    }

    fn near(got: f64, expected: f64) {
        assert!(
            (got - expected).abs() <= 1e-6 * expected.abs().max(1.0),
            "{got}, expected {expected}"
        );
    }

    #[test]
    fn round_solids_have_their_volume_and_area() {
        use std::f64::consts::PI;
        for (first, second, height, volume, area) in [
            (2.0, 2.0, 5.0, 20.0, 28.0),
            (3.0, 0.0, 4.0, 12.0, 24.0),
            (0.0, 3.0, 4.0, 12.0, 24.0),
            (5.0, 2.0, 4.0, 52.0, 64.0),
        ] {
            let (c, solid) = round(first, second, height);
            near(measured(&c, SolidQuantity::Volume, solid), volume * PI);
            near(measured(&c, SolidQuantity::Area, solid), area * PI);
        }
        let mut c = Construction::new();
        let root = c.add_solid(revolved("sqrt(x)", 0.0, 4.0, 360.0)).unwrap();
        near(measured(&c, SolidQuantity::Volume, root), 8.0 * PI);
        assert!((lateral(&c, root) - 36.177).abs() < 5e-4);
        near(
            measured(&c, SolidQuantity::Area, root),
            lateral(&c, root) + 4.0 * PI,
        );
        // Half a turn has half of it all, and the two flat faces of the cut.
        let half = c.add_solid(revolved("sqrt(x)", 0.0, 4.0, 180.0)).unwrap();
        near(measured(&c, SolidQuantity::Volume, half), 4.0 * PI);
        near(
            measured(&c, SolidQuantity::Area, half),
            0.5 * lateral(&c, root) + 2.0 * PI + 32.0 / 3.0,
        );
        // A ball, whose graph stands upright at both ends; the ends may be given the other way round.
        let ball = c.add_solid(revolved("sqrt(4 - x^2)", 2.0, -2.0, 360.0));
        let ball = ball.unwrap();
        near(measured(&c, SolidQuantity::Volume, ball), 32.0 * PI / 3.0);
        near(measured(&c, SolidQuantity::Area, ball), 16.0 * PI);
        // The graph goes through the axis: two solids that touch, and no part counts against the other.
        let wave = c
            .add_solid(revolved("sin(x)", 0.0, 2.0 * PI, 360.0))
            .unwrap();
        near(measured(&c, SolidQuantity::Volume, wave), PI * PI);
        // A graph with a corner.
        let roof = c
            .add_solid(revolved("abs(x - 1)", 0.0, 3.0, 360.0))
            .unwrap();
        near(measured(&c, SolidQuantity::Volume, roof), 3.0 * PI);
        near(lateral(&c, roof), 5.0 * 2f64.sqrt() * PI);
    }

    #[test]
    fn a_graph_that_makes_no_solid_is_refused_with_the_reason() {
        let mut c = Construction::new();
        for (expression, from, to, degrees, reason) in [
            ("sqrt(x)", -1.0, 4.0, 360.0, "no value at x = -1"),
            ("sqrt(x^2 - 1)", -2.0, 2.0, 360.0, "no value at x = "),
            ("ln(x)", 0.0, 1.0, 360.0, "no value at x = 0"),
            ("1/x", -1.0, 2.0, 360.0, "x = 0"),
            ("1/(x - 0.3)^2", 0.0, 2.0, 360.0, "x = 0.3"),
            ("floor(x)", 0.5, 2.5, 360.0, "broken at x = "),
            ("0 x", 0.0, 1.0, 360.0, "on the axis"),
            ("x", 1.0, 1.0, 360.0, "two different ends"),
            ("x", 0.0, 1.0, 400.0, "0° to 360°"),
            ("q(x)", 0.0, 1.0, 360.0, "q"),
        ] {
            let error = c.add_solid(revolved(expression, from, to, degrees));
            let error = error.unwrap_err().to_string();
            assert!(error.contains(reason), "{expression}: {error}");
        }
        assert!(c.solids.is_empty());
        // One hole does not matter, and neither does a steep or a wavy graph.
        for (expression, from, to) in [
            ("sin(x)/x", -3.0, 3.0),
            ("1000 x", 0.0, 1.0),
            ("sin(40x) + 2", 0.0, 6.0),
            ("cbrt(x)", -1.0, 1.0),
        ] {
            c.add_solid(revolved(expression, from, to, 360.0)).unwrap();
        }
        // Points and radii that make nothing.
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(0.0, 0.0, 1.0)).unwrap();
        for (first, second) in [(0.0, 0.0), (-1.0, 2.0), (f64::NAN, 1.0)] {
            assert!(c.add_solid(frustum(a, b, first, second)).is_err());
        }
        assert!(c.add_solid(frustum(a, a, 1.0, 1.0)).is_err());
    }

    #[test]
    fn sliders_and_functions_shape_round_solids() {
        use std::f64::consts::PI;
        let mut c = Construction::new();
        let f = c.add_function("sqrt(x)").unwrap();
        c.set_label(f, Some("f".into())).unwrap();
        for (name, value) in [("r", 2.0), ("t", 360.0), ("b", 4.0)] {
            c.set_parameter(crate::Parameter {
                name: name.into(),
                value,
                min: -10.0,
                max: 360.0,
                step: None,
            })
            .unwrap();
        }
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let top = c.add_solid_point(v(0.0, 0.0, 5.0)).unwrap();
        let by = |text: &str| Some(text.to_string());
        let cylinder = c
            .add_solid(SolidKind::Frustum {
                base: a,
                top,
                radius: 0.0,
                by: by(" r "),
                top_radius: 0.0,
                top_by: by("r"),
            })
            .unwrap();
        let solid = c
            .add_solid(SolidKind::Revolution {
                expression: "f(x)".into(),
                from: 0.0,
                from_by: by("1 - 1"),
                to: 0.0,
                to_by: by("b"),
                degrees: 0.0,
                by: by("t°"),
            })
            .unwrap();
        near(measured(&c, SolidQuantity::Volume, cylinder), 20.0 * PI);
        near(measured(&c, SolidQuantity::Volume, solid), 8.0 * PI);
        let json = c.to_json().unwrap();
        assert!(json.contains(r#""by": "r""#) && json.contains(r#""to_by": "b""#));
        assert!(!json.contains("from_by"), "a plain number needs no formula");
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        let set = |c: &mut Construction, name: &str, value: f64| c.slide(name, value).unwrap();
        set(&mut c, "r", 1.0);
        set(&mut c, "t", 90.0);
        near(measured(&c, SolidQuantity::Volume, cylinder), 5.0 * PI);
        near(measured(&c, SolidQuantity::Volume, solid), 2.0 * PI);
        // Not turned at all it is the flat region.
        set(&mut c, "t", 0.0);
        near(measured(&c, SolidQuantity::Volume, solid), 0.0);
        assert_eq!(c.missing_round_solids(), vec![]);
        // Beyond where the function has values there is no solid, and the reason is told.
        set(&mut c, "b", -1.0);
        let missing = c.missing_round_solids();
        assert_eq!((missing.len(), missing[0].0), (1, solid));
        assert!(missing[0].1.contains("no value at x = -1"));
        set(&mut c, "r", -1.0);
        assert!(!c.solid_items(10.0).iter().any(|i| i.id == Some(cylinder)));
        // The sliders are needed.
        for (name, user) in [("r", cylinder), ("b", solid)] {
            let error = c.remove_parameter(name).unwrap_err().to_string();
            assert!(error.contains(&format!("used by #{user}")), "{error}");
        }
        // An angle and x are no lengths.
        for wrong in ["30°", "x"] {
            let kind = SolidKind::Frustum {
                base: a,
                top,
                radius: 1.0,
                by: by(wrong),
                top_radius: 1.0,
                top_by: None,
            };
            assert!(c.add_solid(kind).is_err());
        }
    }

    #[test]
    fn points_on_a_round_solid_stay_on_it() {
        let (mut c, solid) = round(3.0, 0.0, 4.0);
        // From far along -x the ray meets the side at x = -1.5 where z = 2.
        let ray = |c: &mut Construction, id, eye: Vec3, look: Vec3| {
            let p = c.add_solid_point_on(id, eye, look).unwrap();
            (p, c.solid_point(p).unwrap())
        };
        let (on, at) = ray(&mut c, solid, v(-20.0, 0.0, 2.0), v(1.0, 0.0, 0.0));
        assert!(at.sub(v(-1.5, 0.0, 2.0)).length() < 1e-9, "{at:?}");
        // On the base from below, and beside the solid on its outline.
        let (_, under) = ray(&mut c, solid, v(1.0, 0.5, -9.0), v(0.0, 0.0, 1.0));
        assert!(under.sub(v(1.0, 0.5, 0.0)).length() < 1e-9, "{under:?}");
        let (_, beside) = ray(&mut c, solid, v(-20.0, 9.0, 0.0), v(1.0, 0.0, 0.0));
        assert!((beside.x.hypot(beside.y) - 3.0).abs() < 1e-6 && beside.y > 2.9);
        // It keeps its part of the way up when the solid grows.
        c.move_solid_point(2, v(0.0, 0.0, 8.0)).unwrap();
        let at = c.solid_point(on).unwrap();
        assert!(at.sub(v(-1.5, 0.0, 4.0)).length() < 1e-9, "{at:?}");

        // On a solid of revolution the point keeps to the graph itself, on either side of the axis.
        let mut c = Construction::new();
        let wave = c.add_solid(revolved("sin(x)", 0.0, 6.0, 360.0)).unwrap();
        for x in [0.7, 1.9, 4.0, 5.5] {
            let (_, at) = ray(&mut c, wave, v(x, 0.3, 30.0), v(0.0, 0.0, -1.0));
            assert!((at.y.hypot(at.z) - at.x.sin().abs()).abs() < 1e-9, "{at:?}");
            assert!((at.x - x).abs() < 1e-3 && at.z > 0.0, "{at:?}");
        }
        // The flat face of a quarter of a turn.
        let part = c.add_solid(revolved("2", 0.0, 6.0, 90.0)).unwrap();
        let (_, at) = ray(&mut c, part, v(3.0, 1.0, -30.0), v(0.0, 0.0, 1.0));
        assert!(at.sub(v(3.0, 1.0, 0.0)).length() < 1e-9, "{at:?}");
        assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
    }

    /// How long the shown and the hidden lines of a solid are, seen from `eye`.
    fn drawn(c: &Construction, eye: Vec3) -> (f64, f64) {
        let mut sums = (0.0, 0.0);
        for run in c.round_solids()[0].edges(eye) {
            let long: f64 = run.points.windows(2).map(|w| w[1].sub(w[0]).length()).sum();
            *(if run.hidden { &mut sums.1 } else { &mut sums.0 }) += long;
        }
        sums
    }

    #[test]
    fn the_lines_of_a_round_solid_follow_the_eye() {
        use std::f64::consts::{PI, TAU};
        // A circle is drawn as 96 lines, a little shorter than it is.
        let near = |got: f64, expected: f64| {
            assert!((got - expected).abs() < 0.01, "{got}, expected {expected}");
        };
        // From a little above, far away, a cylinder shows its upper rim, half of the lower one and two sides.
        let (c, _) = round(2.0, 2.0, 5.0);
        let far = 1e6;
        let (shown, hidden) = drawn(&c, v(far, 0.0, 0.3 * far));
        near(shown, (4.0 + 2.0) * PI + 10.0);
        near(hidden, 2.0 * PI);
        // From right above there is one circle, the other below it.
        let (shown, _) = drawn(&c, v(0.0, 0.0, far));
        near(shown, 4.0 * PI);
        // A cone seen from above, steeper than it is, has no side lines; from beside it has two.
        let (c, _) = round(3.0, 0.0, 4.0);
        near(drawn(&c, v(0.1 * far, 0.0, far)).0, 6.0 * PI);
        let (shown, hidden) = drawn(&c, v(far, 0.0, 0.1 * far));
        assert!(shown > 10.0 + 3.0 * PI && hidden > 2.0 && shown + hidden < 10.0 + 6.0 * PI + 1e-6);
        // The outline of a ball is one great circle, all of it in sight; with a waist part of the line is hidden.
        let mut c = Construction::new();
        c.add_solid(revolved("sqrt(4 - x^2)", -2.0, 2.0, 360.0))
            .unwrap();
        let (shown, hidden) = drawn(&c, v(0.3 * far, 0.5 * far, 0.4 * far));
        assert!((shown - 2.0 * TAU).abs() < 0.03, "{shown}");
        assert!(hidden < 0.2, "{hidden}");
        let mut c = Construction::new();
        c.add_solid(revolved("1.2 + cos(x)", 0.0, TAU, 360.0))
            .unwrap();
        let (_, hidden) = drawn(&c, v(far, 0.35 * far, 0.0));
        assert!(hidden > TAU * 2.2 / 2.0 + 0.5, "{hidden}");
        // A quarter of a turn has its two cuts and the axis.
        let mut c = Construction::new();
        c.add_solid(revolved("2", 0.0, 5.0, 90.0)).unwrap();
        let (shown, hidden) = drawn(&c, v(-0.2 * far, -far, -0.7 * far));
        // Seen onto the axis: the near end, both cuts, and what is behind of the far end.
        assert!(shown > 5.0 + 4.0 && hidden > 0.0, "{shown} {hidden}");
    }
}
