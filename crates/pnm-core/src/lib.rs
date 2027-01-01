//! PnM's small, deterministic 2D geometry model.
//!
//! The core is UI-independent and is shared directly by every PnM frontend.

pub mod aim;
pub mod always;
mod bend;
mod calls;
mod carry;
pub mod ck;
mod ckconstruct;
mod conformal;
pub mod conic;
pub mod constraints;
mod coordinates;
pub mod creases;
pub mod cut;
mod derivative;
mod drawn;
mod edit;
mod elliptic;
pub mod euclid;
pub mod export;
mod export_curved;
pub mod export_folded;
mod export_marks;
pub mod expr;
pub mod finite;
pub mod fold;
pub mod fold_arrows;
pub mod gconstruct;
pub mod geometry;
pub mod graph_area;
mod hconic;
mod hconstruct;
pub mod hilbert;
pub mod history;
mod hsolid;
mod hsurface;
pub mod hyperbolic;
mod integral;
pub mod inversive;
mod kappa;
mod layers;
mod live;
pub mod marks;
pub mod measure;
mod meet;
pub mod metadata;
mod minkowski;
mod named;
mod nconstruct;
mod net;
pub mod norm;
pub mod origami;
pub mod pattern;
mod pconstruct;
pub mod pdf_font;
pub mod picture;
pub mod places;
pub mod planes;
mod polyhedron;
pub mod projective;
mod quotient;
mod region;
pub mod regions;
pub mod repeat;
mod rise;
mod round_cone;
mod scone;
mod sconic;
mod sconstruct;
pub mod shape;
pub mod simulate;
pub mod solid;
pub mod space;
mod sparse;
pub mod spherical;
mod ssolid;
pub mod stack;
pub mod style;
mod surfaces;
pub mod symmetry;
pub mod tex;
pub mod timeline;
mod turned;
pub mod typeset;
pub mod vecexpr;
mod vectors;
mod view;
pub mod wheel;
pub use bend::{Blockers, MIN_CURVATURE};
pub use elliptic::{PEN_DOWN, PEN_UP, RING};
pub use hsurface::{ball_skin, hyperbolic_boundary, Lift, Surface};
pub use view::ViewMap;

pub use constraints::{Constraint, SolveReport, SolveStatus};
pub use history::{BendReport, History};
pub use meet::Meeting;
pub use metadata::{ImportSource, Metadata, SkippedItem};
pub use nconstruct::Ruling;
pub use ssolid::PLANE_FIGURE;
pub use style::{Dash, Style, MAX_NAME_OFFSET, MAX_PARALLEL};
pub use surfaces::Pose;

use serde::{Deserialize, Serialize};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::fmt;

/// Current native schema. Version 1 documents are migrated on load (see `Construction::from_json`).
pub const PROJECT_FORMAT_VERSION: u32 = 2;
/// Longest label accepted on an object.
pub const MAX_LABEL_CHARS: usize = 64;
pub const MAX_PROJECT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_OBJECTS: usize = 100_000;
pub const MAX_ABS_COORDINATE: f64 = 1_000_000_000.0;
/// Most vertices in one polygon.
pub const MAX_POLYGON_VERTICES: usize = 1_000;
/// Largest angle (degrees) or scale factor accepted by transformations.
pub const MAX_TRANSFORM_PARAMETER: f64 = 1_000_000.0;
/// Most steps in a presentation timeline.
pub const MAX_TIMELINE_STEPS: usize = 2_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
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

    /// Not `hypot`: WebAssembly has no instruction for it, and its software version, which guards against
    /// overflow far beyond [`MAX_ABS_COORDINATE`], took a quarter of the engine's time on a large drawing.
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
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

    /// The next node of a grid of width `step` on the side `toward` points to: along the one of the two axes it is nearer to.
    pub fn next_node(self, toward: Self, step: f64) -> Self {
        let next = |value: f64, way: f64| {
            let at = value / step;
            // A node that rounding has put a hair to either side is where it stands, not the next one.
            let beyond = if way > 0.0 {
                (at + PARAMETER_TOLERANCE).floor() + 1.0
            } else {
                (at - PARAMETER_TOLERANCE).ceil() - 1.0
            };
            beyond * step
        };
        let node = self.snapped(step);
        if toward.x.abs() >= toward.y.abs() {
            Self::new(next(self.x, toward.x), node.y).snapped(step)
        } else {
            Self::new(node.x, next(self.y, toward.y)).snapped(step)
        }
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
    /// Optional display name (for example `A` from an imported file). When absent, `P<id>` style names are used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Hidden objects stay in the construction (and keep working as parents) but are not drawn or exported.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Drawing order, 0 (back) to 9 (front), as in GeoGebra's layers.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub layer: u8,
    /// Appearance overrides; `None` uses the theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Style>,
    /// The parts of a line on a sheet of paper that are folded; see [`pattern`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folds: Vec<pattern::FoldedPart>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_no_layer(layers: &u16) -> bool {
    *layers == 0
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

/// Highest drawing layer.
pub const MAX_LAYER: u8 = 9;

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
    /// The centre of a circle, ellipse or hyperbola.
    Center {
        of: ObjectId,
    },
    /// Spherical only: the point opposite another on the sphere.
    Antipode {
        of: ObjectId,
    },
    /// Spherical only: the pole of a great circle (the point at the positive normal of its plane).
    Pole {
        of: ObjectId,
    },
    /// Spherical only: the great circle whose pole is the point.
    Polar {
        of: ObjectId,
    },
    /// Projective only: the point at infinity of a line (its direction).
    PointAtInfinity {
        of: ObjectId,
    },
    /// Projective only: the point `d` on the line `a`-`b` with cross-ratio `(a, b; c, d) = -1`, for a
    /// point `c` on that line.
    HarmonicConjugate {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    },
    /// Euclidean only: the image of `point` under inversion in `circle`.
    Inversion {
        point: ObjectId,
        circle: ObjectId,
    },
    /// Euclidean only: a classical centre of the triangle `abc`.
    TriangleCentre {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
        centre: euclid::CentreKind,
    },
    /// Projective and Euclidean: the polar line of `point` with respect to the conic (the tangent when
    /// the point is on it). In the Euclidean plane the conic may be a circle.
    ConicPolar {
        point: ObjectId,
        conic: ObjectId,
    },
    /// Projective and Euclidean: the pole of the line with respect to the conic.
    ConicPole {
        line: ObjectId,
        conic: ObjectId,
    },
    /// Projective only: the image of `point` under the projectivity that takes the four points `from`
    /// to the four points `to`, in order.
    ProjectiveImage {
        point: ObjectId,
        from: Vec<ObjectId>,
        to: Vec<ObjectId>,
    },
    /// The point `length` away from `from`, in the direction `degrees` anticlockwise from the x axis
    /// (a segment of given length ends there). Euclidean only.
    Offset {
        from: ObjectId,
        length: f64,
        degrees: f64,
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
    ///
    /// Where the graph of a function takes part, the solutions of polynomials are numbered from left to right. For any
    /// other function there is `near` instead: the solution is the one nearest to that x where the graph comes from below
    /// (index 0) or from above (index 1).
    Intersection {
        first: ObjectId,
        second: ObjectId,
        index: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        near: Option<f64>,
    },
    /// Line through the midpoint of `a`-`b`, perpendicular to it.
    PerpendicularBisector {
        a: ObjectId,
        b: ObjectId,
    },
    /// Line bisecting the angle `a`-`vertex`-`b`.
    AngleBisector {
        a: ObjectId,
        vertex: ObjectId,
        b: ObjectId,
    },
    /// Circle through three non-collinear points.
    CircleThroughThree {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    },
    /// A point constrained to a line, segment, ray or circle. `parameter` is the distance factor
    /// along a straight object (`origin + t * direction`) or the angle in radians on a circle.
    /// The curve of an equation has no such number: the point is where it comes nearest to `near`.
    PointOn {
        curve: ObjectId,
        parameter: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        near: Option<Vec2>,
    },
    /// Circular arc around `center`, anticlockwise from the direction of `start` to that of `end`.
    Arc {
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
    },
    /// Like [`ObjectKind::Arc`] but drawn as a filled sector with its two radii.
    Sector {
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
    },
    /// Half circle on the diameter `a`-`b`, on the left of the direction `a` to `b`... (above `ab` when
    /// `a` is left of `b`): the arc runs anticlockwise from `b` to `a`.
    Semicircle {
        a: ObjectId,
        b: ObjectId,
    },
    /// Graph of `y = f(x)`; see [`expr`] for the language.
    Function {
        expression: String,
    },
    /// Curve given by an equation in `x` and `y`, such as `x^2 + y^2 = 1`; stored as written. `refs` are
    /// the names of objects in it, as in `x^2 + y^2 = MF^2`, each with the object it means.
    Implicit {
        expression: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        refs: Vec<(String, ObjectId)>,
    },
    /// Ellipse with foci `f1`, `f2` passing through `through`.
    Ellipse {
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
    },
    /// Hyperbola with foci `f1`, `f2`; draws the branch `through` lies on.
    Hyperbola {
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
    },
    /// The angle at `vertex` from the ray towards `a` anticlockwise to the ray towards `b`; an `inner` one is the smaller of
    /// the two angles between the rays, at most half a turn.
    Angle {
        a: ObjectId,
        vertex: ObjectId,
        b: ObjectId,
        #[serde(default, skip_serializing_if = "is_false")]
        inner: bool,
    },
    /// The angle from the direction of line `first` anticlockwise to the direction of line `second`, at their crossing.
    LineAngle {
        first: ObjectId,
        second: ObjectId,
    },
    /// The path of `tracer` while the point `mover` (a point on a curve) runs once along its curve.
    Locus {
        tracer: ObjectId,
        mover: ObjectId,
    },
    /// The envelope of the family of lines or circles `path` as the point `mover` runs along its curve.
    Envelope {
        path: ObjectId,
        mover: ObjectId,
    },
    /// The conic through five points.
    ConicFive {
        points: Vec<ObjectId>,
    },
    /// The conic that touches five lines of the projective plane.
    ConicTangents {
        lines: Vec<ObjectId>,
    },
    /// A conic given by its equation `A x² + B xy + C y² + D x + E y + F = 0`
    /// (`coefficients` in that order); a free object.
    ConicMatrix {
        coefficients: [f64; 6],
    },
    /// Parabola with a `focus` and a straight `directrix`.
    Parabola {
        focus: ObjectId,
        directrix: ObjectId,
    },
    /// Line touching the conic or circle that `point` (a point on it) lies on.
    TangentAt {
        point: ObjectId,
    },
    /// Circle around `center` whose radius is the distance `a`-`b` (the compass).
    CircleCompass {
        center: ObjectId,
        a: ObjectId,
        b: ObjectId,
    },
    /// Circle with a fixed `radius` around `center`.
    CircleRadius {
        center: ObjectId,
        radius: f64,
    },
    /// Line through `point` touching `circle`. `index` (0 or 1) picks one of the two tangents
    /// (0 is the one on the left looking from `point` to the centre... see `tangent_point`).
    Tangent {
        point: ObjectId,
        circle: ObjectId,
        index: u8,
    },
    /// Projective only: the image of `point` under the perspectivity from `center` onto `line`.
    Perspectivity {
        point: ObjectId,
        center: ObjectId,
        line: ObjectId,
    },
    /// Projective only: the image of `point` under the involution with this centre and axis.
    Involution {
        point: ObjectId,
        center: ObjectId,
        axis: ObjectId,
    },
    /// Hyperbolic only: the horocycle (a circle of infinite radius) about the ideal point `center`,
    /// through `through`.
    Horocycle {
        center: ObjectId,
        through: ObjectId,
    },
    /// Hyperbolic only: the hypercycle through `through`, the curve that keeps one distance from the line.
    Hypercycle {
        line: ObjectId,
        through: ObjectId,
    },
    /// Hyperbolic only: one of the two lines through `through` that approach the ends of the straight
    /// `reference` without meeting it (`index` 0 or 1).
    LimitingParallel {
        through: ObjectId,
        reference: ObjectId,
        index: u8,
    },
    /// Hyperbolic only: the line perpendicular to both of two straight objects that never meet.
    CommonPerpendicular {
        first: ObjectId,
        second: ObjectId,
    },
    /// Closed polygon through at least three points, in order.
    Polygon {
        vertices: Vec<ObjectId>,
    },
    /// Mirror image of `point` in the straight object `mirror`.
    Reflect {
        point: ObjectId,
        mirror: ObjectId,
    },
    /// `point` rotated anticlockwise by `degrees` about `center`.
    Rotate {
        point: ObjectId,
        center: ObjectId,
        degrees: f64,
    },
    /// Spacetime only: `point` boosted about `center` by `rapidity`.
    Boost {
        point: ObjectId,
        center: ObjectId,
        rapidity: f64,
    },
    /// Spacetime only: the light line through a point, rising to the right (`index` 0) or the left (1).
    NullLine {
        through: ObjectId,
        index: u8,
    },
    /// `point` moved by the vector `from` -> `to`.
    Translate {
        point: ObjectId,
        from: ObjectId,
        to: ObjectId,
    },
    /// `point` scaled about `center` by the formula `by` of the sliders, or by `factor` when there is none.
    Dilate {
        point: ObjectId,
        center: ObjectId,
        factor: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// Among black holes only: one of the given mass at the free point `center`, which bends the plane. In a plane of cosmic
    /// strings it is one of those, and its mass the part of a full turn that is missing round it.
    Hole {
        center: ObjectId,
        mass: f64,
    },
    /// Among black holes only: a fan of light from `source`, its middle ray to `toward`.
    Beam {
        source: ObjectId,
        toward: ObjectId,
    },
    /// Inversive only, as all that follow up to `Flow`: the point at infinity.
    Infinity,
    /// The circle at right angles to three circles or lines, through those of the three that are points.
    Orthogonal {
        to: Vec<ObjectId>,
    },
    /// One of the up to eight circles that touch three circles or lines, through those of the three that are points:
    /// each of the first two bits of `index` is the side of a circle it touches, the last which of two it is.
    Apollonius {
        to: Vec<ObjectId>,
        index: u8,
    },
    /// The mirror image of a curve or polygon in a circle or line.
    CurveInversion {
        curve: ObjectId,
        circle: ObjectId,
    },
    /// The image of a point under the Möbius map that takes the three points `from` to the three points `to`.
    MobiusImage {
        point: ObjectId,
        from: Vec<ObjectId>,
        to: Vec<ObjectId>,
    },
    /// The image of a curve or polygon under such a map.
    MobiusCurve {
        curve: ObjectId,
        from: Vec<ObjectId>,
        to: Vec<ObjectId>,
    },
    /// `count` circles in a ring, each touching the next, between `circle` and the one round `point` that they fit.
    /// `turn` in degrees is where the first of them is.
    SteinerChain {
        circle: ObjectId,
        point: ObjectId,
        count: u8,
        turn: f64,
    },
    /// The circles that touch one another at three points, with the gaps between them filled `depth` times.
    Gasket {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
        depth: u8,
    },
    /// What the group repeats that some mirrors, which are circles and lines, and some Möbius maps, each by three points and
    /// their images, generate together: the figure, by its copies that are no more than `depth` steps away, and the limit set
    /// of the group, where such copies pile up.
    LimitSet {
        mirrors: Vec<ObjectId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        maps: Vec<[ObjectId; 6]>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        figure: Vec<ObjectId>,
        depth: u8,
    },
    /// The regions of places nearest to some points, or with `links` lines between the points whose regions touch: the
    /// diagrams of Voronoi and Delaunay (see [`regions`]).
    Nearest {
        points: Vec<ObjectId>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        links: bool,
    },
    /// The two points the plane flows from and to (see [`inversive::MotionConfig`]).
    Flow {
        from: ObjectId,
        to: ObjectId,
    },
    /// Euclidean only: words on the drawing, at `position` or that far from the point `anchor`.
    Text {
        content: String,
        position: Vec2,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        anchor: Option<ObjectId>,
        /// What stands between braces is a value (see [`live`]). Older texts say their braces.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        live: bool,
        /// What stands between two `$` is a formula (see [`tex`]). Older texts say their dollar signs.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        math: bool,
        /// It was written when there was something in space, so its values may be read there (see [`live`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        space: bool,
    },
    /// Euclidean only: the curve `(x, y)` as `parameter` runs from `from` to `to`.
    Parametric {
        x: String,
        y: String,
        parameter: String,
        from: f64,
        to: f64,
    },
    /// What lies between a graph and the axis Ox, or between two graphs; see [`graph_area`].
    GraphArea(graph_area::GraphArea),
    /// A measured length, area or slope of `targets`; its value is computed on demand.
    Measure {
        quantity: measure::Quantity,
        targets: Vec<ObjectId>,
    },
    /// Origami only: a corner of the sheet, counted anticlockwise from the lower left.
    PaperCorner {
        index: u8,
    },
    /// Origami only: the side of the sheet from corner `index` to the next.
    PaperEdge {
        index: u8,
    },
    /// Origami only: the middle of a round sheet.
    PaperMiddle,
    /// Origami only: the rim of a round sheet.
    PaperRim,
    /// The point whose coordinates are the formulas `x` and `y`; see [`coordinates`]. `refs` are the names of objects in
    /// them, each with the object it means.
    PointAt {
        x: String,
        y: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        refs: Vec<(String, ObjectId)>,
    },
    /// The crease left by a fold that brings together what its `conditions` say. There can be several such folds; which
    /// one `index` means is told in [`origami`].
    Fold {
        conditions: Vec<origami::FoldCondition>,
        index: u8,
        /// Only on paper that is folded already, or when it stays folded; the crease then ends with its layer. See [`stack`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folded: Option<Box<stack::Folded>>,
    },
    /// The crease that a fold through several layers leaves in the one with the number `layer`.
    FoldLayer {
        fold: ObjectId,
        layer: u32,
    },
    /// What is folded in the parallelogram with these corners, the first beside the two others, again in every cell of so many
    /// columns and rows; 0 is as many as the paper takes. See [`repeat`].
    Repeat {
        corners: [ObjectId; 3],
        #[serde(default)]
        columns: u16,
        #[serde(default)]
        rows: u16,
    },
    /// A straight cut through the paper as the folds `on` have left it, along the line through two points. What is on its left
    /// is gone, or with `other` what is on its right. See [`cut`].
    Cut {
        from: ObjectId,
        to: ObjectId,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        on: Vec<ObjectId>,
        #[serde(default)]
        other: bool,
    },
    /// The crease from `point` that lets the paper fold flat there with the other creases that leave it, in the gap `gap`
    /// between them; see [`pattern`]. Each crease is a line through the point and whether it is the part of it that goes
    /// against its direction.
    Completion {
        point: ObjectId,
        creases: Vec<(ObjectId, bool)>,
        gap: u8,
    },
    /// What only one of the geometries in [`planes`] has: what it is, the objects it is made of and the numbers that go with it.
    Built {
        what: planes::Built,
        of: Vec<ObjectId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        numbers: Vec<f64>,
    },
}

fn unreadable(error: serde_json::Error) -> GeometryError {
    GeometryError::InvalidProject(error.to_string())
}

impl ObjectKind {
    /// The kinds in a JSON list. They are read as those of a file are: another way to read them would be compiled a second
    /// time, and the readers are a good part of what a visitor of the web app downloads.
    pub fn list_from_json(source: &str) -> Result<Vec<Self>, GeometryError> {
        let value: serde_json::Value = serde_json::from_str(source).map_err(unreadable)?;
        serde_json::from_value(value).map_err(unreadable)
    }

    /// How an angle between arms that leave at `from` and `to` radians is drawn and measured: where its arc begins and how
    /// far it opens anticlockwise, which for an inner angle is the shorter way round.
    pub(crate) fn arc(&self, from: f64, to: f64) -> (f64, f64) {
        let sweep = (to - from).rem_euclid(std::f64::consts::TAU);
        if matches!(self, Self::Angle { inner: true, .. }) && sweep > std::f64::consts::PI {
            (to, std::f64::consts::TAU - sweep)
        } else {
            (from, sweep)
        }
    }

    /// Objects this object is defined from.
    pub fn dependencies(&self) -> Vec<ObjectId> {
        match self {
            Self::Point { .. }
            | Self::Infinity
            | Self::PaperCorner { .. }
            | Self::PaperEdge { .. }
            | Self::PaperMiddle
            | Self::PaperRim => Vec::new(),
            Self::Fold {
                conditions, folded, ..
            } => {
                let on = folded.iter().flat_map(|f| f.on.iter().copied());
                let named = conditions.iter().flat_map(|c| c.objects());
                named.chain(on).collect()
            }
            Self::FoldLayer { fold, .. } => vec![*fold],
            Self::Repeat { corners, .. } => corners.to_vec(),
            Self::Cut { from, to, on, .. } => [*from, *to].iter().chain(on).copied().collect(),
            Self::Completion { point, creases, .. } => [*point]
                .into_iter()
                .chain(creases.iter().map(|c| c.0))
                .collect(),
            Self::Orthogonal { to } | Self::Apollonius { to, .. } | Self::Built { of: to, .. } => {
                to.clone()
            }
            Self::CurveInversion { curve, circle } => vec![*curve, *circle],
            Self::MobiusCurve {
                curve: image,
                from,
                to,
            }
            | Self::MobiusImage {
                point: image,
                from,
                to,
            } => [&[*image], from.as_slice(), to].concat(),
            Self::SteinerChain { circle, point, .. } => vec![*circle, *point],
            Self::Gasket { a, b, c, .. } => vec![*a, *b, *c],
            Self::LimitSet {
                mirrors,
                maps,
                figure,
                ..
            } => [mirrors.as_slice(), &maps.concat(), figure].concat(),
            Self::Nearest { points, .. } => points.clone(),
            Self::Flow { from, to } => vec![*from, *to],
            Self::Line { start, end } | Self::Segment { start, end } => vec![*start, *end],
            Self::Circle { center, through } => vec![*center, *through],
            Self::Ray { start, through } => vec![*start, *through],
            Self::Midpoint { a, b } => vec![*a, *b],
            Self::Center { of }
            | Self::Antipode { of }
            | Self::Pole { of }
            | Self::Polar { of }
            | Self::PointAtInfinity { of } => vec![*of],
            Self::NullLine { through, .. } => vec![*through],
            Self::Boost { point, center, .. } => vec![*point, *center],
            Self::HarmonicConjugate { a, b, c } | Self::TriangleCentre { a, b, c, .. } => {
                vec![*a, *b, *c]
            }
            Self::Inversion { point, circle } => vec![*point, *circle],
            Self::ConicPolar {
                point: first,
                conic: second,
            }
            | Self::ConicPole {
                line: first,
                conic: second,
            } => vec![*first, *second],
            Self::ProjectiveImage { point, from, to } => std::iter::once(*point)
                .chain(from.iter().copied())
                .chain(to.iter().copied())
                .collect(),
            Self::Offset { from, .. } => vec![*from],
            Self::Perpendicular { through, reference } | Self::Parallel { through, reference } => {
                vec![*through, *reference]
            }
            Self::Intersection { first, second, .. } => vec![*first, *second],
            Self::PerpendicularBisector { a, b } => vec![*a, *b],
            Self::AngleBisector { a, vertex, b } => vec![*a, *vertex, *b],
            Self::CircleThroughThree { a, b, c } => vec![*a, *b, *c],
            Self::Polygon { vertices } => vertices.clone(),
            Self::PointOn { curve, .. } => vec![*curve],
            Self::Angle { a, vertex, b, .. } => vec![*a, *vertex, *b],
            Self::LineAngle { first, second } => vec![*first, *second],
            Self::Locus { tracer, mover } => vec![*tracer, *mover],
            Self::Envelope { path, mover } => vec![*path, *mover],
            Self::Arc { center, start, end } | Self::Sector { center, start, end } => {
                vec![*center, *start, *end]
            }
            Self::Semicircle { a, b } => vec![*a, *b],
            Self::Function { .. } | Self::Parametric { .. } => Vec::new(),
            Self::Implicit { refs, .. } | Self::PointAt { refs, .. } => {
                refs.iter().map(|(_, id)| *id).collect()
            }
            Self::Text { anchor, .. } => anchor.iter().copied().collect(),
            Self::Ellipse { f1, f2, through } | Self::Hyperbola { f1, f2, through } => {
                vec![*f1, *f2, *through]
            }
            Self::Parabola { focus, directrix } => vec![*focus, *directrix],
            Self::ConicFive { points } => points.clone(),
            Self::ConicTangents { lines } => lines.clone(),
            Self::ConicMatrix { .. } => Vec::new(),
            Self::TangentAt { point } => vec![*point],
            Self::CircleRadius { center, .. } | Self::Hole { center, .. } => vec![*center],
            Self::Beam { source, toward } => vec![*source, *toward],
            Self::CircleCompass { center, a, b } => vec![*center, *a, *b],
            Self::Tangent { point, circle, .. } => vec![*point, *circle],
            Self::LimitingParallel {
                through, reference, ..
            } => vec![*through, *reference],
            Self::CommonPerpendicular { first, second } => vec![*first, *second],
            Self::Horocycle { center, through } => vec![*center, *through],
            Self::Perspectivity {
                point,
                center,
                line,
            } => vec![*point, *center, *line],
            Self::Involution {
                point,
                center,
                axis,
            } => vec![*point, *center, *axis],
            Self::Hypercycle { line, through } => vec![*line, *through],
            Self::Reflect { point, mirror } => vec![*point, *mirror],
            Self::Rotate { point, center, .. } | Self::Dilate { point, center, .. } => {
                vec![*point, *center]
            }
            Self::Translate { point, from, to } => vec![*point, *from, *to],
            Self::Measure { targets, .. } => targets.clone(),
            Self::GraphArea(area) => area.dependencies(),
        }
    }

    /// True for lines, segments, rays, derived lines and circles.
    pub fn is_curve(&self) -> bool {
        self.is_straight()
            || self.is_circle()
            || self.is_conic()
            || self.is_cycle()
            || self.built_as(planes::Role::Curve)
    }

    /// Whether this is something only one geometry has, and can be used as a `role`.
    fn built_as(&self, role: planes::Role) -> bool {
        matches!(self, Self::Built { what, .. } if what.role() == role)
    }

    /// True for horocycles and hypercycles, the curves of the hyperbolic plane that are neither.
    pub fn is_cycle(&self) -> bool {
        matches!(self, Self::Horocycle { .. } | Self::Hypercycle { .. })
    }

    /// True for the parts of a circle. Points lie on them, and curves meet them, on the sphere, in the elliptic plane and
    /// in the Cayley–Klein planes.
    pub fn is_arc(&self) -> bool {
        matches!(
            self,
            Self::Arc { .. } | Self::Sector { .. } | Self::Semicircle { .. }
        )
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
                | Self::PerpendicularBisector { .. }
                | Self::AngleBisector { .. }
                | Self::Tangent { .. }
                | Self::TangentAt { .. }
                | Self::LimitingParallel { .. }
                | Self::CommonPerpendicular { .. }
                | Self::Polar { .. }
                | Self::ConicPolar { .. }
                | Self::NullLine { .. }
                | Self::PaperEdge { .. }
                | Self::Fold { .. }
                | Self::FoldLayer { .. }
                | Self::Completion { .. }
        ) || matches!(self, Self::Built { what, .. } if what.is_line())
    }

    /// True for ellipses, hyperbolas and parabolas.
    pub fn is_conic(&self) -> bool {
        matches!(
            self,
            Self::Ellipse { .. }
                | Self::Hyperbola { .. }
                | Self::Parabola { .. }
                | Self::ConicFive { .. }
                | Self::ConicTangents { .. }
                | Self::ConicMatrix { .. }
        )
    }

    /// True for circles however they are defined.
    pub fn is_circle(&self) -> bool {
        matches!(
            self,
            Self::Circle { .. }
                | Self::CircleThroughThree { .. }
                | Self::CircleRadius { .. }
                | Self::CircleCompass { .. }
                | Self::Orthogonal { .. }
                | Self::Apollonius { .. }
                | Self::CurveInversion { .. }
                | Self::MobiusCurve { .. }
                | Self::PaperRim
        ) || matches!(self, Self::Built { what, .. } if what.is_circle())
    }

    /// True for objects that are points (free or derived).
    pub fn is_point(&self) -> bool {
        matches!(
            self,
            Self::Point { .. }
                | Self::Infinity
                | Self::MobiusImage { .. }
                | Self::Midpoint { .. }
                | Self::Center { .. }
                | Self::Antipode { .. }
                | Self::Pole { .. }
                | Self::PointAtInfinity { .. }
                | Self::HarmonicConjugate { .. }
                | Self::ProjectiveImage { .. }
                | Self::ConicPole { .. }
                | Self::Inversion { .. }
                | Self::TriangleCentre { .. }
                | Self::Perspectivity { .. }
                | Self::Involution { .. }
                | Self::Offset { .. }
                | Self::Intersection { .. }
                | Self::Reflect { .. }
                | Self::Rotate { .. }
                | Self::Boost { .. }
                | Self::Translate { .. }
                | Self::Dilate { .. }
                | Self::PointOn { .. }
                | Self::PaperCorner { .. }
                | Self::PaperMiddle
                | Self::PointAt { .. }
        ) || self.built_as(planes::Role::Point)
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
    Conic(conic::Conic),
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
            Curve::Straight {
                origin,
                direction,
                min,
                max,
            },
            Curve::Conic(c),
        )
        | (
            Curve::Conic(c),
            Curve::Straight {
                origin,
                direction,
                min,
                max,
            },
        ) => {
            let roots: Vec<f64> = c
                .line_hits(origin, direction)
                .into_iter()
                .filter(|t| in_range(*t, min, max))
                .collect();
            let t = *roots.get(usize::from(index))?;
            origin + direction * t
        }
        (Curve::Conic(a), Curve::Conic(b)) => {
            let hits = a.cross(&|p| b.value(p), &|_| true);
            *hits.get(usize::from(index))?
        }
        (Curve::Conic(c), Curve::Circle { center, radius })
        | (Curve::Circle { center, radius }, Curve::Conic(c)) => {
            let hits = c.cross(&|p| p.distance(center) - radius, &|_| true);
            *hits.get(usize::from(index))?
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

pub const MAX_PARAMETERS: usize = 256;

/// A named number with a slider range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// The value is `min` and a whole number of these; without it, any value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
}

/// How many decimals a number is written with.
fn decimals(value: f64) -> usize {
    (value.to_string().split_once('.')).map_or(0, |(_, after)| after.len())
}

impl Parameter {
    /// Puts the value of a slider with a step on the nearest of its places: `min` and whole steps from there, up to `max`.
    pub fn settle(&mut self) {
        let Some(step) = self.step else { return };
        let last = ((self.max - self.min) / step * (1.0 + RELATIVE_TOLERANCE)).floor();
        let steps = ((self.value - self.min) / step).round().clamp(0.0, last);
        // Three times 0.1 is 0.30000000000000004: a place has no more decimals than what it is made from.
        let places = decimals(self.min).max(decimals(step));
        let place = format!("{:.places$}", self.min + steps * step).parse::<f64>();
        self.value = place.unwrap_or(self.min).min(self.max) + 0.0;
    }

    pub fn validate(&self) -> Result<(), GeometryError> {
        let fail = |m: &str| {
            Err(GeometryError::InvalidProject(format!(
                "parameter {}: {m}",
                self.name
            )))
        };
        let mut chars = self.name.chars();
        let ident = chars.next().is_some_and(|c| c.is_alphabetic())
            && chars.all(|c| c.is_alphanumeric() || c == '_');
        if !ident || self.name.chars().count() > 32 {
            return fail("names are letters, digits and _, starting with a letter (32 at most)");
        }
        if self.name == "x"
            || self.name == "if"
            || self.name == "If"
            || expr::is_reserved(&self.name)
        {
            return fail("this name is already used by the formula language");
        }
        if ![self.value, self.min, self.max]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_ABS_COORDINATE)
            || self.min > self.max
        {
            return fail("value and range must be finite with min <= max");
        }
        if (self.step).is_some_and(|step| {
            !(step.is_finite()
                && step > 0.0
                && step <= MAX_ABS_COORDINATE
                && (self.max - self.min) * RELATIVE_TOLERANCE <= step)
        }) {
            return fail("a step must be a positive number, and not too small for the range");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Construction {
    pub schema_version: u32,
    pub next_id: u32,
    #[serde(default)]
    pub metadata: Metadata,
    pub objects: Vec<GeometryObject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<Constraint>,
    /// Optional presentation steps; see [`timeline`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timeline: Vec<timeline::Step>,
    /// Named numbers (sliders) that formulas can use.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Parameter>,
    /// 3D items (imported or created); empty for a purely 2D document.
    #[serde(default, skip_serializing_if = "space::Space::is_empty")]
    pub space: space::Space,
    /// Live 3D constructions (see [`solid`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub solids: Vec<solid::Solid>,
    #[serde(default = "one_u32", skip_serializing_if = "is_one")]
    pub next_solid_id: u32,
    /// Geometry family and model; absent means Euclidean.
    #[serde(default, skip_serializing_if = "geometry::GeometryConfig::is_default")]
    pub geometry: geometry::GeometryConfig,
    /// Drawing layers that are not shown, one bit per layer.
    #[serde(default, skip_serializing_if = "is_no_layer")]
    pub hidden_layers: u16,
    /// Drawing layers whose objects cannot be moved or deleted, one bit per layer.
    #[serde(default, skip_serializing_if = "is_no_layer")]
    pub locked_layers: u16,
}

fn one_u32() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n <= 1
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
    /// On a locked layer.
    Locked,
    NoIntersection,
    InvalidIntersectionIndex,
    IdenticalPoints,
    /// The defining points are collinear, coincident or otherwise cannot define the object.
    DegenerateDefinition,
    UnsupportedFormatVersion(u32),
    /// No rotation of the plane about the centre takes the one direction to the other.
    NoTurn,
    InvalidProject(String),
    /// Something asked for that cannot be done, in words for the person who asked.
    Refused(String),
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
            Self::Locked => write!(f, "it is on a locked layer: unlock the layer first"),
            Self::NoIntersection => write!(f, "these objects do not intersect"),
            Self::InvalidIntersectionIndex => write!(f, "there is no such intersection"),
            Self::IdenticalPoints => write!(f, "choose two different points"),
            Self::DegenerateDefinition => {
                write!(
                    f,
                    "these objects cannot define a valid result (collinear or coincident)"
                )
            }
            Self::UnsupportedFormatVersion(version) => {
                write!(f, "project format version {version} is not supported")
            }
            Self::NoTurn => write!(
                f,
                "no turn about the centre takes the start to that side of it"
            ),
            Self::InvalidProject(message) => write!(f, "invalid project: {message}"),
            Self::Refused(message) => f.write_str(message),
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
            metadata: Metadata::default(),
            objects: Vec::new(),
            constraints: Vec::new(),
            timeline: Vec::new(),
            parameters: Vec::new(),
            space: space::Space::default(),
            solids: Vec::new(),
            next_solid_id: 1,
            geometry: geometry::GeometryConfig::default(),
            hidden_layers: 0,
            locked_layers: 0,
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
        let Some(position) = self
            .admit_position(position)
            .filter(|_| position.is_valid())
        else {
            return Err(GeometryError::InvalidCoordinate);
        };
        let id = self.allocate_id()?;
        let label = self.next_letter();
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Point { position },
            label,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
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
        let id = self.add_derived_line(through, reference, |through, reference| {
            ObjectKind::Parallel { through, reference }
        })?;
        // A Cayley–Klein plane has one parallel only where its absolute is at infinity, at K = 0.
        if self.is_ck() && !self.ck_curve_defined(id) {
            self.objects.pop();
            self.next_id -= 1;
            return Err(GeometryError::InvalidProject(
                "only a plane with K = 0 has one parallel: elsewhere use the limiting parallels"
                    .into(),
            ));
        }
        Ok(id)
    }

    /// The centre of a circle, ellipse or hyperbola.
    pub fn add_center(&mut self, of: ObjectId) -> Result<ObjectId, GeometryError> {
        let kind = &self.get(of).ok_or(GeometryError::UnknownObject(of))?.kind;
        let central =
            kind.is_circle() || (kind.is_conic() && !matches!(kind, ObjectKind::Parabola { .. }));
        if !central {
            return Err(GeometryError::ExpectedCurve(of));
        }
        self.push_derived_point(ObjectKind::Center { of })
    }

    /// A point at distance `length` from `from` in direction `degrees` (anticlockwise from the x axis).
    pub fn add_offset(
        &mut self,
        from: ObjectId,
        length: f64,
        degrees: f64,
    ) -> Result<ObjectId, GeometryError> {
        let engines = self.is_hyperbolic()
            || self.is_spherical()
            || self.is_elliptic()
            || self.is_metric_plane()
            || self.is_riemannian()
            || self.glue().is_some();
        if self.is_curved() && !engines {
            return Err(GeometryError::InvalidProject(
                "a point at a given distance is not supported in this geometry".into(),
            ));
        }
        self.defined_point(from)?;
        // The length is given as measured and kept as the engine of the document counts it.
        self.push_derived_point(ObjectKind::Offset {
            from,
            length: length / self.length_scale(),
            degrees,
        })
    }

    pub fn add_midpoint(&mut self, a: ObjectId, b: ObjectId) -> Result<ObjectId, GeometryError> {
        self.defined_point(a)?;
        self.defined_point(b)?;
        if a == b {
            return Err(GeometryError::IdenticalPoints);
        }
        if self.is_curved() {
            // The midpoint of a segment with an end at infinity does not exist.
            return self.push_derived_point(ObjectKind::Midpoint { a, b });
        }
        let id = self.allocate_id()?;
        let label = self.next_letter();
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Midpoint { a, b },
            label,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
        });
        Ok(id)
    }

    /// Line through the midpoint of `a`-`b`, perpendicular to it.
    pub fn add_perpendicular_bisector(
        &mut self,
        a: ObjectId,
        b: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_two_point_object(a, b, ObjectKind::PerpendicularBisector { a, b })
    }

    /// Line bisecting the angle `a`-`vertex`-`b`.
    pub fn add_angle_bisector(
        &mut self,
        a: ObjectId,
        vertex: ObjectId,
        b: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        let (pa, pv, pb) = (
            self.defined_point(a)?,
            self.defined_point(vertex)?,
            self.defined_point(b)?,
        );
        ensure_distinct(&[a, vertex, b])?;
        if self.is_curved() {
            let id = self.push_object(ObjectKind::AngleBisector { a, vertex, b })?;
            self.refuse_if_empty_in_hyperbolic(id)?;
            return Ok(id);
        }
        angle_bisector_direction(pa, pv, pb).ok_or(GeometryError::DegenerateDefinition)?;
        self.push_object(ObjectKind::AngleBisector { a, vertex, b })
    }

    /// Circle through three points that are not on one line.
    pub fn add_circle_three(
        &mut self,
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        if self.is_inversive() {
            // One of them may be infinity, and three points in a row are on a line, which is a circle too.
            for id in [a, b, c] {
                self.placed_point(id)?;
            }
            ensure_distinct(&[a, b, c])?;
            return self.push_object(ObjectKind::CircleThroughThree { a, b, c });
        }
        let (pa, pb, pc) = (
            self.defined_point(a)?,
            self.defined_point(b)?,
            self.defined_point(c)?,
        );
        ensure_distinct(&[a, b, c])?;
        if self.is_elliptic() || self.is_kappa() || self.glue().is_some() {
            // Three points in a row in the picture need not be on one line, and the other way round.
            let id = self.push_object(ObjectKind::CircleThroughThree { a, b, c })?;
            self.refuse_if_empty_in_hyperbolic(id)?;
            return Ok(id);
        }
        circumcircle(pa, pb, pc).ok_or(GeometryError::DegenerateDefinition)?;
        self.push_object(ObjectKind::CircleThroughThree { a, b, c })
    }

    /// Closed polygon through the given points, in order.
    pub fn add_polygon(&mut self, vertices: &[ObjectId]) -> Result<ObjectId, GeometryError> {
        if vertices.len() < 3 || vertices.len() > MAX_POLYGON_VERTICES {
            return Err(GeometryError::InvalidProject(format!(
                "a polygon needs between 3 and {MAX_POLYGON_VERTICES} vertices"
            )));
        }
        for vertex in vertices {
            self.defined_point(*vertex)?;
        }
        ensure_distinct(vertices)?;
        self.push_object(ObjectKind::Polygon {
            vertices: vertices.to_vec(),
        })
    }

    /// Mirror image of a point in a line, segment or ray (treated as a full line).
    pub fn add_reflection(
        &mut self,
        point: ObjectId,
        mirror: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(point)?;
        let object = self
            .get(mirror)
            .ok_or(GeometryError::UnknownObject(mirror))?;
        if !object.kind.is_straight() {
            return Err(GeometryError::ExpectedStraight(mirror));
        }
        if self.is_curved() {
            if !self.curved_curve_defined(mirror) {
                return Err(GeometryError::DegenerateDefinition);
            }
        } else {
            self.curve(mirror, &self.positions())?;
        }
        self.push_derived_point(ObjectKind::Reflect { point, mirror })
    }

    /// The image of `point` under inversion in `circle` (Euclidean plane).
    pub fn add_inversion(
        &mut self,
        point: ObjectId,
        circle: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        if !self.is_inversive() {
            self.require_plane()?;
        }
        self.placed_point(point)?;
        match self.get(circle) {
            Some(object) if object.kind.is_circle() => {}
            Some(_) => return Err(GeometryError::ExpectedCurve(circle)),
            None => return Err(GeometryError::UnknownObject(circle)),
        }
        self.push_derived_point(ObjectKind::Inversion { point, circle })
    }

    /// The centroid, circumcentre, incentre or orthocentre of the triangle `abc` (Euclidean plane).
    pub fn add_triangle_centre(
        &mut self,
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
        centre: euclid::CentreKind,
    ) -> Result<ObjectId, GeometryError> {
        self.require_centre_geometry()?;
        for id in [a, b, c] {
            self.defined_point(id)?;
        }
        ensure_distinct(&[a, b, c])?;
        self.push_derived_point(ObjectKind::TriangleCentre { a, b, c, centre })
    }

    /// The planes with a triangle whose centres can be built: the flat one and the three of constant curvature.
    fn require_centre_geometry(&self) -> Result<(), GeometryError> {
        if self.is_hyperbolic() || self.is_spherical() || self.is_elliptic() {
            Ok(())
        } else {
            self.require_plane()
        }
    }

    fn require_plane(&self) -> Result<(), GeometryError> {
        // What an affine plane does not have of it is refused when it is added.
        if self.geometry.family.is_euclidean()
            || self.geometry.family == geometry::GeometryFamily::Affine
        {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "this construction belongs to the Euclidean plane".into(),
            ))
        }
    }

    /// Point rotated anticlockwise by `degrees` about `center`.
    pub fn add_rotation(
        &mut self,
        point: ObjectId,
        center: ObjectId,
        degrees: f64,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(point)?;
        self.defined_point(center)?;
        if !degrees.is_finite() || degrees.abs() > MAX_TRANSFORM_PARAMETER {
            return Err(GeometryError::InvalidCoordinate);
        }
        self.push_derived_point(ObjectKind::Rotate {
            point,
            center,
            degrees,
        })
    }

    /// Point moved by the vector from `from` to `to`.
    pub fn add_translation(
        &mut self,
        point: ObjectId,
        from: ObjectId,
        to: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(point)?;
        self.defined_point(from)?;
        self.defined_point(to)?;
        if from == to {
            return Err(GeometryError::IdenticalPoints);
        }
        self.push_derived_point(ObjectKind::Translate { point, from, to })
    }

    /// Point scaled by `factor` about `center`.
    pub fn add_dilation(
        &mut self,
        point: ObjectId,
        center: ObjectId,
        factor: f64,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(point)?;
        self.defined_point(center)?;
        if !factor.is_finite() || factor.abs() > MAX_TRANSFORM_PARAMETER {
            return Err(GeometryError::InvalidCoordinate);
        }
        self.push_derived_point(ObjectKind::Dilate {
            point,
            center,
            factor,
            by: None,
        })
    }

    /// A point on a line, segment, ray, circle, conic or graph, at the spot nearest to `near`.
    pub fn add_point_on(&mut self, curve: ObjectId, near: Vec2) -> Result<ObjectId, GeometryError> {
        if !near.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        // In the projective disk the position comes in as drawn there; the curve is projected in the chart.
        let near = if self.projective_disk() {
            self.chart_from_disk(near)
                .ok_or(GeometryError::InvalidCoordinate)?
        } else {
            near
        };
        let held = self.held_on(curve, near)?;
        self.push_derived_point(held)
    }

    /// The point of `curve` nearest to `near`, as a point that is held there.
    fn held_on(&self, curve: ObjectId, near: Vec2) -> Result<ObjectKind, GeometryError> {
        if self.is_bent_equation(curve) {
            let place = self.nearest_on_equation(curve, near, &self.positions());
            return Ok(ObjectKind::PointOn {
                curve,
                parameter: 0.0,
                near: Some(place.ok_or(GeometryError::DegenerateDefinition)?),
            });
        }
        Ok(ObjectKind::PointOn {
            curve,
            parameter: self.project_on(curve, near)?,
            near: None,
        })
    }

    pub fn add_arc(
        &mut self,
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.check_arc_points(center, start, end)?;
        self.push_arc(ObjectKind::Arc { center, start, end })
    }

    pub fn add_sector(
        &mut self,
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.check_arc_points(center, start, end)?;
        self.push_arc(ObjectKind::Sector { center, start, end })
    }

    /// In a Cayley–Klein plane the turn may not exist: no boost takes a time-like direction to a space-like one.
    fn push_arc(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        let turns = self.is_ck();
        self.push_object(kind).map_err(|error| match error {
            GeometryError::DegenerateDefinition if turns => GeometryError::NoTurn,
            error => error,
        })
    }

    fn check_arc_points(
        &self,
        center: ObjectId,
        start: ObjectId,
        end: ObjectId,
    ) -> Result<(), GeometryError> {
        let (c, s) = (self.defined_point(center)?, self.defined_point(start)?);
        self.defined_point(end)?;
        ensure_distinct(&[center, start, end])?;
        if c == s {
            return Err(GeometryError::IdenticalPoints);
        }
        Ok(())
    }

    /// A regular polygon with `sides` sides whose first side runs from `a` to `b`, anticlockwise: the
    /// other corners are rotations (so they follow `a` and `b` when those are dragged), then the polygon.
    /// Not offered in hyperbolic geometry, where the angle of a regular polygon depends on its size.
    pub fn add_regular_polygon(
        &mut self,
        a: ObjectId,
        b: ObjectId,
        sides: u32,
    ) -> Result<ObjectId, GeometryError> {
        if self.is_curved() || !(3..=MAX_REGULAR_POLYGON_SIDES).contains(&sides) {
            return Err(GeometryError::InvalidCoordinate);
        }
        let (kept, next) = (self.objects.len(), self.next_id);
        let built = self.build_regular_polygon(a, b, sides);
        if built.is_err() {
            self.objects.truncate(kept);
            self.next_id = next;
        }
        built
    }

    fn build_regular_polygon(
        &mut self,
        a: ObjectId,
        b: ObjectId,
        sides: u32,
    ) -> Result<ObjectId, GeometryError> {
        let (pa, pb) = (self.defined_point(a)?, self.defined_point(b)?);
        if a == b || pa == pb {
            return Err(GeometryError::IdenticalPoints);
        }
        // Each corner is the one before the last turned about the last by the exterior angle plus a half turn.
        let degrees = 180.0 + 360.0 / f64::from(sides);
        let mut corners = vec![a, b];
        while corners.len() < sides as usize {
            let (before, last) = (corners[corners.len() - 2], corners[corners.len() - 1]);
            corners.push(self.add_rotation(before, last, degrees)?);
        }
        self.add_polygon(&corners)
    }

    pub fn add_semicircle(&mut self, a: ObjectId, b: ObjectId) -> Result<ObjectId, GeometryError> {
        let (pa, pb) = (self.defined_point(a)?, self.defined_point(b)?);
        if a == b || pa == pb {
            return Err(GeometryError::IdenticalPoints);
        }
        self.push_object(ObjectKind::Semicircle { a, b })
    }

    /// Ellipse with foci `f1`, `f2` through `through`.
    pub fn add_ellipse(
        &mut self,
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_two_focus_conic(f1, f2, through, false)
    }

    /// The angle at `vertex` from the ray to `a` anticlockwise to the ray to `b`.
    pub fn add_angle(
        &mut self,
        a: ObjectId,
        vertex: ObjectId,
        b: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        let (pa, pv, pb) = (
            self.defined_point(a)?,
            self.defined_point(vertex)?,
            self.defined_point(b)?,
        );
        ensure_distinct(&[a, vertex, b])?;
        if pa == pv || pb == pv {
            return Err(GeometryError::IdenticalPoints);
        }
        self.push_object(ObjectKind::Angle {
            a,
            vertex,
            b,
            inner: false,
        })
    }

    /// Makes an angle the inner one between its rays, or the one opening anticlockwise from the first to the second.
    pub fn set_angle_inner(&mut self, id: ObjectId, to: bool) -> Result<(), GeometryError> {
        match self.objects.iter_mut().find(|o| o.id == id) {
            Some(GeometryObject {
                kind: ObjectKind::Angle { inner, .. },
                ..
            }) => {
                *inner = to;
                Ok(())
            }
            _ => Err(GeometryError::UnknownObject(id)),
        }
    }

    /// The angle between two lines (or rays or segments), measured from the first one's direction to the second's.
    pub fn add_line_angle(
        &mut self,
        first: ObjectId,
        second: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        for id in [first, second] {
            match self.get(id) {
                Some(object) if object.kind.is_straight() => {}
                Some(object) if self.is_inversive() && object.kind.is_circle() => {}
                Some(_) => return Err(GeometryError::ExpectedStraight(id)),
                None => return Err(GeometryError::UnknownObject(id)),
            }
        }
        ensure_distinct(&[first, second])?;
        self.push_object(ObjectKind::LineAngle { first, second })
    }

    /// The path of the point `tracer` as `mover` (a point on a curve) goes round its curve.
    pub fn add_locus(
        &mut self,
        tracer: ObjectId,
        mover: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(tracer)?;
        self.check_mover(mover)?;
        if tracer == mover {
            return Err(GeometryError::InvalidProject(
                "a locus needs a traced point other than the moving point".into(),
            ));
        }
        self.push_object(ObjectKind::Locus { tracer, mover })
    }

    /// The envelope of the lines or circles `path` as `mover` goes round its curve.
    pub fn add_envelope(
        &mut self,
        path: ObjectId,
        mover: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        let kind = &self
            .get(path)
            .ok_or(GeometryError::UnknownObject(path))?
            .kind;
        if !(kind.is_straight() || kind.is_circle()) {
            return Err(GeometryError::ExpectedCurve(path));
        }
        self.check_mover(mover)?;
        self.push_object(ObjectKind::Envelope { path, mover })
    }

    /// Whether `mover` is a point that can go round its curve by itself.
    fn check_mover(&self, mover: ObjectId) -> Result<(), GeometryError> {
        match self.get(mover).map(|o| &o.kind) {
            Some(ObjectKind::PointOn { near: Some(_), .. }) => Err(GeometryError::Refused(
                "a point on the curve of an equation cannot go round it by itself: use a point on a line, a circle, a conic or a graph".into(),
            )),
            Some(ObjectKind::PointOn { .. }) => Ok(()),
            _ => Err(GeometryError::ExpectedPoint(mover)),
        }
    }

    /// Hyperbola with foci `f1`, `f2` through `through`.
    pub fn add_hyperbola(
        &mut self,
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.add_two_focus_conic(f1, f2, through, true)
    }

    fn add_two_focus_conic(
        &mut self,
        f1: ObjectId,
        f2: ObjectId,
        through: ObjectId,
        hyperbola: bool,
    ) -> Result<ObjectId, GeometryError> {
        let (p1, p2, pt) = (
            self.defined_point(f1)?,
            self.defined_point(f2)?,
            self.defined_point(through)?,
        );
        if f1 == through || f2 == through || (hyperbola && f1 == f2) {
            return Err(GeometryError::IdenticalPoints);
        }
        let kind = if hyperbola {
            ObjectKind::Hyperbola { f1, f2, through }
        } else {
            ObjectKind::Ellipse { f1, f2, through }
        };
        if self.is_hyperbolic()
            || self.is_spherical()
            || self.is_elliptic()
            || self.is_ck()
            || self.is_minkowski()
        {
            return self.push_conic(kind);
        }
        let shape = if hyperbola {
            conic::Conic::hyperbola(p1, p2, pt)
        } else {
            conic::Conic::ellipse(p1, p2, pt)
        };
        shape.ok_or(GeometryError::DegenerateDefinition)?;
        self.push_object(kind)
    }

    /// The conic through five points.
    pub fn add_conic_through(&mut self, points: &[ObjectId]) -> Result<ObjectId, GeometryError> {
        ensure_distinct(points)?;
        for p in points {
            self.defined_point(*p)?;
        }
        self.push_conic(ObjectKind::ConicFive {
            points: points.to_vec(),
        })
    }

    /// A conic from its equation `A x² + B xy + C y² + D x + E y + F = 0`.
    pub fn add_conic_equation(
        &mut self,
        coefficients: [f64; 6],
    ) -> Result<ObjectId, GeometryError> {
        self.push_conic(ObjectKind::ConicMatrix { coefficients })
    }

    /// Whether the conic `id` has a curve with the points as they are.
    fn conic_exists(&self, id: ObjectId) -> bool {
        if self.is_spherical() {
            self.spherical_object_defined(id)
        } else if self.is_elliptic() {
            self.elliptic_object_defined(id)
        } else if self.is_ck() {
            self.ck_object_defined(id)
        } else if self.is_finite_plane() {
            self.finite_object_defined(id)
        } else if let Some(plane) = self.own_plane() {
            plane.object_defined(self, id)
        } else {
            self.conic_geometries().contains_key(&id)
        }
    }

    fn push_conic(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(kind)?;
        if self.conic_exists(id) {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Parabola with `focus` and a straight `directrix`.
    pub fn add_parabola(
        &mut self,
        focus: ObjectId,
        directrix: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(focus)?;
        if !self
            .get(directrix)
            .ok_or(GeometryError::UnknownObject(directrix))?
            .kind
            .is_straight()
        {
            return Err(GeometryError::ExpectedStraight(directrix));
        }
        let id = self.push_object(ObjectKind::Parabola { focus, directrix })?;
        if self.conic_exists(id) {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Tangent line at a point that lies on a conic, a circle or the graph of a function.
    pub fn add_tangent_at(&mut self, point: ObjectId) -> Result<ObjectId, GeometryError> {
        if let Some(ObjectKind::PointOn { near: Some(_), .. }) = self.get(point).map(|o| &o.kind) {
            return Err(GeometryError::Refused(
                "the curve of an equation has no tangents yet: draw it as a conic or as the graph of a function".into(),
            ));
        }
        let id = self.push_object(ObjectKind::TangentAt { point })?;
        if (self.is_curved() && self.curved_object_defined(id))
            || self.straight_geometries().contains_key(&id)
        {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Where a point at `parameter` of `curve` goes when it runs along it by itself.
    fn mover_range(&self, curve: ObjectId, parameter: f64) -> Option<(f64, f64)> {
        match curve_of(&Figure::of(self), curve, &self.positions(), false)? {
            Curve::Circle { .. } => Some((0.0, std::f64::consts::TAU)),
            Curve::Straight {
                origin,
                direction,
                min,
                max,
            } => {
                let (min, max) =
                    Self::stretch_on(self.paper_sheet().as_ref(), (origin, direction), (min, max))?;
                Some((
                    if min.is_finite() {
                        min
                    } else {
                        parameter - 10.0
                    },
                    if max.is_finite() {
                        max
                    } else {
                        parameter + 10.0
                    },
                ))
            }
            Curve::Conic(c) => Some(match c.kind {
                conic::ConicKind::Ellipse => (0.0, std::f64::consts::TAU),
                _ => (-5.0, 5.0),
            }),
        }
    }

    /// Outlines of loci and envelopes: the construction is replayed with the moving point at many
    /// places along its curve. Pieces are separated by a NaN point.
    fn trace_geometries(&self) -> BTreeMap<ObjectId, Vec<Vec2>> {
        let mink = self.is_minkowski();
        const SAMPLES: usize = 240;
        let mut out = BTreeMap::new();
        let wanted: Vec<&GeometryObject> = self
            .objects
            .iter()
            .filter(|o| {
                matches!(
                    o.kind,
                    ObjectKind::Locus { .. } | ObjectKind::Envelope { .. }
                )
            })
            .collect();
        if wanted.is_empty() {
            return out;
        }
        let nan = Vec2::new(f64::NAN, f64::NAN);
        for object in wanted {
            let (subject, mover) = match &object.kind {
                ObjectKind::Locus { tracer, mover } => (*tracer, *mover),
                ObjectKind::Envelope { path, mover } => (*path, *mover),
                _ => continue,
            };
            let Some(mover_index) = self.objects.iter().position(|o| o.id == mover) else {
                continue;
            };
            let ObjectKind::PointOn {
                curve,
                parameter,
                near: None,
            } = self.objects[mover_index].kind
            else {
                continue;
            };
            let base_index = Figure::of(self);
            let (lo, hi) = if self.is_curved() {
                // Curved geometries trace loci only (an envelope of lines or circles needs the Euclidean plane).
                if matches!(object.kind, ObjectKind::Envelope { .. }) {
                    continue;
                }
                match self.curved_parameter_range(curve) {
                    Some(range) => range,
                    None => continue,
                }
            } else if base_index.is_graph(curve) {
                (parameter - 10.0, parameter + 10.0)
            } else {
                match self.mover_range(curve, parameter) {
                    Some(range) => range,
                    None => continue,
                }
            };
            let mut work = self.clone();
            let mut points: Vec<Vec2> = Vec::new();
            // Envelopes compare each family member with the next one.
            let mut previous: Option<Curve> = None;
            let mut branch: [Vec<Vec2>; 2] = [Vec::new(), Vec::new()];
            // Over a pole the moving point is suddenly somewhere else, and the curve is cut there as the graph is.
            let graph = base_index.is_graph(curve);
            let mut height: Option<f64> = None;
            for i in 0..=SAMPLES {
                let t = lo + (hi - lo) * i as f64 / SAMPLES as f64;
                work.objects[mover_index].kind = ObjectKind::PointOn {
                    curve,
                    parameter: t,
                    near: None,
                };
                let positions = work.positions();
                let index = Figure::of(&work);
                match &object.kind {
                    ObjectKind::Locus { .. } => {
                        let mut at = positions.get(&subject).copied().unwrap_or(nan);
                        if graph {
                            let now = positions.get(&mover).map(|p| p.y);
                            if height
                                .zip(now)
                                .is_some_and(|(a, b)| (a - b).abs() > 4.0 * (hi - lo))
                            {
                                points.push(nan);
                            }
                            height = now;
                        }
                        // On a glued surface the curve goes on over a side, in the copy nearest to where it was,
                        // unless the point is suddenly somewhere else.
                        if let (Some(glue), Some(last)) = (self.glue(), points.last().copied()) {
                            if at.is_finite() && last.is_finite() {
                                at = glue.nearest(at, last).0;
                                if at.distance(last) > glue.height / 4.0 {
                                    points.push(nan);
                                }
                            }
                        }
                        // In the elliptic disk a point that goes over the rim comes in on the other side:
                        // the curve is cut there, not drawn across the disk.
                        if self.is_elliptic()
                            && points.last().is_some_and(|last| last.distance(at) > 1.0)
                        {
                            points.push(nan);
                        }
                        // Far out on the stereographic plane the curve runs off to the south pole: cut it there.
                        points.push(if self.is_curved() && at.length() > 1.0e4 {
                            nan
                        } else {
                            at
                        });
                    }
                    _ => {
                        let now = curve_of(&index, subject, &positions, mink);
                        if let (Some(a), Some(b)) = (previous, now) {
                            match family_touch(a, b) {
                                Touch::One(p) => points.push(p),
                                Touch::Two(p, q) => {
                                    for (k, r) in [p, q].into_iter().enumerate() {
                                        branch[k].push(r);
                                    }
                                }
                                Touch::None => points.push(nan),
                            }
                        }
                        previous = now;
                    }
                }
            }
            if !branch[0].is_empty() {
                points.extend(branch[0].iter().copied());
                points.push(nan);
                points.extend(branch[1].iter().copied());
            }
            // A closed family closes its curve.
            out.insert(object.id, points);
        }
        out
    }

    /// Outline of every conic that is currently defined, as a polyline.
    pub fn conic_geometries(&self) -> BTreeMap<ObjectId, Vec<Vec2>> {
        let mink = self.is_minkowski();
        if self.glue().is_some() {
            return BTreeMap::new();
        }
        if self.is_projective() {
            return self.projective_conics();
        }
        if self.is_ck()
            || self.is_metric_plane()
            || self.is_riemannian()
            || self.is_inversive()
            || self.is_polyhedral()
            || self.is_finite_plane()
            || self.own_plane().is_some()
        {
            return BTreeMap::new();
        }
        if self.is_minkowski() {
            return self.minkowski_conics().into_iter().collect();
        }
        let mut traces = self.trace_geometries();
        // The conics of the sphere and of the elliptic plane are drawn with their other curves.
        if self.is_spherical() || self.is_elliptic() {
            return traces;
        }
        if self.is_hyperbolic() {
            traces.extend(self.hyperbolic_conics());
            return traces;
        }
        let positions = self.positions();
        let index = Figure::of(self);
        self.objects
            .iter()
            .filter_map(
                |object| match curve_of(&index, object.id, &positions, mink)? {
                    Curve::Conic(c) => Some((object.id, c.samples())),
                    _ => None,
                },
            )
            .chain(std::mem::take(&mut traces))
            .chain(self.parametric_runs())
            .collect()
    }

    fn expr_env<'a>(&'a self, earlier: &'a [(String, expr::Expr)]) -> expr::Env<'a> {
        expr::Env {
            y: 0.0,
            params: self.slider_values(),
            functions: earlier
                .iter()
                .map(|(name, body)| (name.as_str(), body))
                .collect(),
        }
    }

    fn slider_values(&self) -> HashMap<&str, f64> {
        self.parameters
            .iter()
            .map(|p| (p.name.as_str(), p.value))
            .collect()
    }

    /// Adds what the user typed: a function `y = f(x)`, an equation of a curve such as
    /// `x^2 + y^2 = 1`, or a system of inequalities such as `x >= 0, x + 2y < 4`, which
    /// becomes one object for each. An equation and an inequality may name objects: `MF` is the
    /// distance of two points. What the formula language reads by itself names none. `P = (1, 2)` is a point. Returns the
    /// last.
    pub fn add_formula(&mut self, text: &str) -> Result<ObjectId, GeometryError> {
        if let Some(point) = self.add_typed_point(text) {
            return point;
        }
        if self.is_origami() {
            return self.add_line_on_paper(text);
        }
        let error = match self.check_expression(text) {
            Ok(()) => return self.add_plain_formula(text),
            Err(error) => error,
        };
        let mut last = Err(error.into());
        for (expression, refs, relation) in
            self.named_equations(text).transpose()?.unwrap_or_default()
        {
            last = Ok(self.add_equation(expression, refs, relation)?);
        }
        last
    }

    fn add_equation(
        &mut self,
        expression: String,
        refs: named::Names,
        relation: expr::Relation,
    ) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(ObjectKind::Implicit { expression, refs })?;
        if relation == expr::Relation::Below {
            // The border does not belong to the region.
            self.set_style(
                id,
                Some(Style {
                    dash: Dash::Dashed,
                    ..Style::default()
                }),
            )?;
        }
        Ok(id)
    }

    fn add_plain_formula(&mut self, text: &str) -> Result<ObjectId, GeometryError> {
        if let Some(parts) = expr::inequalities(text) {
            let mut last = Err(GeometryError::InvalidCoordinate);
            for (_, part) in parts {
                let (_, relation) = expr::Expr::parse_relation(&part, &self.expr_context(None).0)?;
                let part = part.trim().to_string();
                last = Ok(self.add_equation(part, Vec::new(), relation)?);
            }
            last
        } else if expr::is_curve_equation(text) {
            self.add_equation(text.trim().to_string(), Vec::new(), expr::Relation::Equal)
        } else {
            let id = self.add_function(text)?;
            // `f(x) = x^2` goes by its name from the start, unless something else has it.
            if let Some(name) = expr::defined_name(text).filter(|name| !self.has_name(name)) {
                self.set_label(id, Some(name))?;
            }
            Ok(id)
        }
    }

    /// Whether an object or a slider is called `name`.
    fn has_name(&self, name: &str) -> bool {
        self.parameters.iter().any(|p| p.name == name)
            || self
                .objects
                .iter()
                .any(|o| o.label.as_deref() == Some(name))
            || self.solids.iter().any(|s| s.label.as_deref() == Some(name))
    }

    /// Checks what [`Construction::add_formula`] would make of a text, for the word that is wrong in it.
    pub fn check_formula(&self, text: &str) -> Result<(), expr::ExprError> {
        let said = |e: GeometryError| expr::ExprError {
            message: e.to_string(),
            position: 0,
            suggestion: None,
        };
        if let Some(point) = coordinates::typed(text) {
            return self.check_typed_point(&point).map_err(said);
        }
        if self.is_origami() {
            let added = self.clone().add_line_on_paper(text);
            return added.map(|_| ()).map_err(said);
        }
        self.check_expression(text)
            .or_else(|error| match self.named_equations(text) {
                None => Err(error),
                Some(read) => read.map(|_| ()).map_err(said),
            })
    }

    /// Every `(object, parent)` pair: each object with the objects it is defined from, in
    /// object order. Lets a view draw the construction as a tree.
    pub fn dependency_pairs(&self) -> Vec<(ObjectId, ObjectId)> {
        self.objects
            .iter()
            .flat_map(|o| o.kind.dependencies().into_iter().map(move |p| (o.id, p)))
            .collect()
    }

    /// Graph of `y = f(x)`. The expression is parsed and checked now.
    pub fn add_function(&mut self, expression: &str) -> Result<ObjectId, GeometryError> {
        let (scope, _) = self.expr_context(None);
        expr::Expr::parse_in(expression, &scope)?;
        self.push_object(ObjectKind::Function {
            expression: expression.trim().to_string(),
        })
    }

    /// Names a formula may use: parameters and the functions defined before `before` (all of them
    /// for `None`), with those functions' parsed bodies.
    fn expr_context(&self, before: Option<ObjectId>) -> (expr::Scope, Vec<(String, expr::Expr)>) {
        let mut bodies = Vec::new();
        let scope = self.each_graph(before, |_, name, body| {
            if let Some(name) = name {
                bodies.push((name.to_string(), body));
            }
        });
        (scope, bodies)
    }

    /// Every function of the document that can be read, in order, with its name and formula.
    fn graphs(&self) -> Vec<(ObjectId, Option<String>, expr::Expr)> {
        let mut all = Vec::new();
        self.each_graph(None, |id, name, body| {
            all.push((id, name.map(str::to_string), body));
        });
        all
    }

    /// Parses the functions before `before`, each with the names it may use, and returns the names there are then.
    fn each_graph(
        &self,
        before: Option<ObjectId>,
        mut visit: impl FnMut(ObjectId, Option<&str>, expr::Expr),
    ) -> expr::Scope {
        let mut scope = expr::Scope {
            params: self.parameters.iter().map(|p| p.name.clone()).collect(),
            functions: Vec::new(),
            allow_y: false,
        };
        for object in &self.objects {
            if Some(object.id) == before {
                break;
            }
            if let ObjectKind::Function { expression } = &object.kind {
                if let Ok(body) = expr::Expr::parse_in(expression, &scope) {
                    visit(object.id, object.label.as_deref(), body);
                    scope.functions.extend(object.label.clone());
                }
            }
        }
        scope
    }

    /// Completions for the word being typed in a formula, using this document's parameters and functions.
    pub fn suggest(&self, prefix: &str, limit: usize) -> Vec<expr::Suggestion> {
        let mut found = expr::suggest(prefix, &self.expr_context(None).0, limit);
        // A word that already is a value of the figure, such as the distance `AB`, comes before what it could become.
        if let Some(Ok(_)) = self.named_equations(&format!("x = {prefix}")) {
            let word = prefix.to_string();
            found.insert(
                0,
                expr::Suggestion {
                    name: word.clone(),
                    kind: "measurement",
                    signature: word.clone(),
                    doc: "its value in the figure".into(),
                    insert: word,
                },
            );
            found.truncate(limit);
        }
        found
    }

    /// Checks a formula against this document's names.
    pub fn check_expression(&self, source: &str) -> Result<(), expr::ExprError> {
        expr::check(source, &self.expr_context(None).0)
    }

    /// Creates or updates a named parameter (a slider value). Names follow identifier rules and
    /// cannot shadow `x`, constants or built-in functions.
    pub fn set_parameter(&mut self, mut parameter: Parameter) -> Result<(), GeometryError> {
        parameter.validate()?;
        parameter.settle();
        match self
            .parameters
            .iter_mut()
            .find(|p| p.name == parameter.name)
        {
            Some(slot) => *slot = parameter,
            None => {
                if self.parameters.len() >= MAX_PARAMETERS {
                    return Err(GeometryError::InvalidProject("too many parameters".into()));
                }
                let name = parameter.name.clone();
                self.keeping_equations(&name, None, |c| {
                    c.parameters.push(parameter);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    /// Moves a slider. One with a step goes to the nearest of its places; the ends of another give way to a value beyond them.
    pub fn slide(&mut self, name: &str, value: f64) -> Result<(), GeometryError> {
        let Some(slider) = self.parameters.iter().find(|p| p.name == name) else {
            return Ok(());
        };
        let mut moved = slider.clone();
        moved.value = value;
        if moved.step.is_none() {
            (moved.min, moved.max) = (moved.min.min(value), moved.max.max(value));
        }
        self.set_parameter(moved)
    }

    /// Removes a slider. One that a formula needs stays, since the formula could not be read without it; a text that names
    /// it shows a `?` from then on.
    pub fn remove_parameter(&mut self, name: &str) -> Result<(), GeometryError> {
        if let Some(user) = self.formula_with(name) {
            return Err(GeometryError::Refused(format!(
                "the slider {name} is used by {user}"
            )));
        }
        self.parameters.retain(|p| p.name != name);
        // A step that animated this slider has nothing left to drive.
        self.timeline
            .retain(|step| step.param.as_deref() != Some(name));
        Ok(())
    }

    /// The name of the first object whose formula has the slider `name` in it.
    fn formula_with(&self, name: &str) -> Option<String> {
        let (scope, _) = self.expr_context(None);
        let named = |label: &Option<String>, id: u32| label.clone().unwrap_or(format!("#{id}"));
        let has = |formula: Result<expr::Expr, expr::ExprError>| {
            formula.is_ok_and(|f| f.mentions(&|e| matches!(e, expr::Expr::Var(v) if v == name)))
        };
        let needs = |o: &&GeometryObject| {
            let own =
                matches!(&o.kind, ObjectKind::Parametric { parameter, .. } if parameter == name);
            let formulas = self.formulas_of(o, &scope);
            !own && formulas.into_iter().any(|f| has(Ok(f)))
        };
        let object = self.objects.iter().find(needs);
        object.map(|o| named(&o.label, o.id.0)).or_else(|| {
            let solid = self.solids.iter().find(|s| match &s.kind {
                solid::SolidKind::ExprPoint { expr, refs } => {
                    !refs.iter().any(|(point, _)| point == name)
                        && vecexpr::Expression::parse(expr)
                            .is_ok_and(|e| e.names().iter().any(|n| n == name))
                }
                kind => kind
                    .formulas()
                    .iter()
                    .any(|by| has(expr::Expr::parse_in(by, &scope))),
            });
            solid.map(|s| named(&s.label, s.id))
        })
    }

    /// The document as it looks at `time_ms` of the presentation: objects the timeline has not yet
    /// shown (or has already hidden) are hidden, so exports of a still frame leave them out.
    pub fn at_time(&self, time_ms: u32) -> Construction {
        let home = timeline::Camera {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        };
        let orbit = timeline::Orbit {
            yaw: 0.0,
            pitch: 0.0,
            zoom: 1.0,
        };
        let frame = timeline::evaluate(&self.timeline, time_ms, home, orbit);
        let mut still = self.clone();
        for parameter in &mut still.parameters {
            if let Some(value) = frame.params.get(&parameter.name) {
                parameter.value = *value;
                parameter.settle();
            }
        }
        for object in &mut still.objects {
            if frame
                .alpha
                .get(&object.id)
                .is_some_and(|alpha| *alpha < 0.5)
            {
                object.hidden = true;
            }
        }
        still.timeline.clear();
        still
    }

    /// Replaces the presentation timeline.
    pub fn set_timeline(&mut self, steps: Vec<timeline::Step>) -> Result<(), GeometryError> {
        self.check_timeline(&steps)?;
        self.timeline = steps;
        Ok(())
    }

    fn check_timeline(&self, steps: &[timeline::Step]) -> Result<(), GeometryError> {
        timeline::validate(steps)?;
        for step in steps {
            for id in &step.targets {
                let object = self.get(*id).ok_or(GeometryError::UnknownObject(*id))?;
                if step.action == timeline::Action::Fold
                    && !matches!(object.kind, ObjectKind::Fold { .. })
                {
                    return Err(GeometryError::InvalidProject(
                        "a fold step folds along a crease".into(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Arcs, sectors and semicircles as `(centre, radius, start angle, sweep)` in radians.
    pub fn arc_geometries(&self) -> BTreeMap<ObjectId, ArcGeometry> {
        if self.is_projective()
            || self.is_spherical()
            || self.is_elliptic()
            || self.is_kappa()
            || self.is_ck()
            || self.is_metric_plane()
            || self.is_riemannian()
            || self.is_inversive()
            || self.is_polyhedral()
            || self.is_finite_plane()
            || self.own_plane().is_some()
            || self.glue().is_some()
        {
            return BTreeMap::new();
        }
        if self.is_hyperbolic() {
            return self.hyperbolic_arc_images();
        }
        let positions = self.positions();
        self.objects
            .iter()
            .filter_map(|object| arc_of(&object.kind, &positions).map(|arc| (object.id, arc)))
            .collect()
    }

    /// `(x, y)` samples of a function over `[x_min, x_max]`; `y` is NaN where undefined.
    pub fn function_samples(
        &self,
        id: ObjectId,
        x_min: f64,
        x_max: f64,
        count: usize,
    ) -> Result<Vec<(f64, f64)>, GeometryError> {
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        let ObjectKind::Function { expression } = &object.kind else {
            return Err(GeometryError::ExpectedCurve(id));
        };
        if !(x_min.is_finite() && x_max.is_finite() && x_max > x_min)
            || !(2..=20_000).contains(&count)
        {
            return Err(GeometryError::InvalidCoordinate);
        }
        let (scope, earlier) = self.expr_context(Some(id));
        let compiled = expr::Expr::parse_in(expression, &scope)?;
        let env = self.expr_env(&earlier);
        let program = compiled.compile(&env);
        let mut scratch = expr::Scratch::default();
        Ok((0..count)
            .map(|i| {
                let x = x_min + (x_max - x_min) * i as f64 / (count - 1) as f64;
                let y = match &program {
                    Some(p) => p.eval(x, 0.0, &mut scratch),
                    None => compiled.eval_in(x, &env),
                };
                (
                    x,
                    if y.is_finite() && y.abs() <= MAX_ABS_COORDINATE {
                        y
                    } else {
                        f64::NAN
                    },
                )
            })
            .collect())
    }

    /// Circle around `center` with radius equal to the distance between `a` and `b`.
    pub fn add_compass(
        &mut self,
        center: ObjectId,
        a: ObjectId,
        b: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(center)?;
        let (pa, pb) = (self.defined_point(a)?, self.defined_point(b)?);
        if a == b || pa == pb {
            return Err(GeometryError::IdenticalPoints);
        }
        self.push_object(ObjectKind::CircleCompass { center, a, b })
    }

    pub fn add_circle_radius(
        &mut self,
        center: ObjectId,
        radius: f64,
    ) -> Result<ObjectId, GeometryError> {
        self.defined_point(center)?;
        if !radius.is_finite() || radius <= 0.0 || radius > MAX_ABS_COORDINATE {
            return Err(GeometryError::InvalidCoordinate);
        }
        let radius = radius / self.length_scale();
        self.push_object(ObjectKind::CircleRadius { center, radius })
    }

    /// Tangent line from `point` to `circle`; `index` picks one of the two tangents.
    pub fn add_tangent(
        &mut self,
        point: ObjectId,
        circle: ObjectId,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        if index > 1 {
            return Err(GeometryError::InvalidIntersectionIndex);
        }
        self.defined_point(point)?;
        if !self
            .get(circle)
            .ok_or(GeometryError::UnknownObject(circle))?
            .kind
            .is_circle()
        {
            return Err(GeometryError::ExpectedCurve(circle));
        }
        let id = self.push_object(ObjectKind::Tangent {
            point,
            circle,
            index,
        })?;
        if (self.is_curved() && self.curved_object_defined(id))
            || self.straight_geometries().contains_key(&id)
        {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Hyperbolic only: the limiting parallel (`index` 0 or 1) to a straight object through a point.
    pub fn add_limiting_parallel(
        &mut self,
        through: ObjectId,
        reference: ObjectId,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        if index > 1 {
            return Err(GeometryError::InvalidIntersectionIndex);
        }
        if !self.is_hyperbolic() && !self.is_ck() {
            return Err(GeometryError::InvalidProject(
                "limiting parallels exist only where the absolute has real points: hyperbolic geometry and the Cayley–Klein planes".into(),
            ));
        }
        let id = self.add_derived_line(through, reference, |through, reference| {
            ObjectKind::LimitingParallel {
                through,
                reference,
                index,
            }
        })?;
        let defined = if self.is_ck() {
            self.ck_curve_defined(id)
        } else {
            self.hyperbolic_curve_defined(id)
        };
        if defined {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Hyperbolic only: the horocycle about the ideal point `center` through `through`.
    pub fn add_horocycle(
        &mut self,
        center: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.require_disk("horocycles")?;
        self.defined_point(center)?;
        self.defined_point(through)?;
        self.push_cycle(ObjectKind::Horocycle { center, through })
    }

    /// Hyperbolic only: the hypercycle of `line` through `through`.
    pub fn add_hypercycle(
        &mut self,
        line: ObjectId,
        through: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.require_disk("hypercycles")?;
        self.defined_point(through)?;
        match self.get(line) {
            Some(object) if object.kind.is_straight() => {}
            Some(_) => return Err(GeometryError::ExpectedStraight(line)),
            None => return Err(GeometryError::UnknownObject(line)),
        }
        self.push_cycle(ObjectKind::Hypercycle { line, through })
    }

    fn require_disk(&self, what: &str) -> Result<(), GeometryError> {
        if self.is_hyperbolic() {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(format!(
                "{what} exist only in hyperbolic geometry"
            )))
        }
    }

    fn push_cycle(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(kind)?;
        if self.hyperbolic_object_defined(id) {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Hyperbolic only: the common perpendicular of two lines that neither meet nor share an end at infinity.
    pub fn add_common_perpendicular(
        &mut self,
        first: ObjectId,
        second: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        if !self.is_hyperbolic() {
            return Err(GeometryError::InvalidProject(
                "a common perpendicular exists only in hyperbolic geometry".into(),
            ));
        }
        for id in [first, second] {
            if !self
                .get(id)
                .ok_or(GeometryError::UnknownObject(id))?
                .kind
                .is_straight()
            {
                return Err(GeometryError::ExpectedStraight(id));
            }
        }
        ensure_distinct(&[first, second])?;
        let id = self.push_object(ObjectKind::CommonPerpendicular { first, second })?;
        if self.hyperbolic_curve_defined(id) {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::DegenerateDefinition)
        }
    }

    /// Sets or clears an object's style. A default (empty) style is stored as none.
    pub fn set_style(&mut self, id: ObjectId, style: Option<Style>) -> Result<(), GeometryError> {
        let style = style.filter(|style| !style.is_default());
        if let Some(style) = &style {
            style.validate()?;
        }
        self.objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or(GeometryError::UnknownObject(id))?
            .style = style;
        Ok(())
    }

    /// Moves an object to a drawing layer (0 back … 9 front).
    pub fn set_layer(&mut self, id: ObjectId, layer: u8) -> Result<(), GeometryError> {
        if layer > MAX_LAYER {
            return Err(GeometryError::InvalidProject(format!(
                "layers go from 0 to {MAX_LAYER}"
            )));
        }
        self.objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or(GeometryError::UnknownObject(id))?
            .layer = layer;
        Ok(())
    }

    pub fn set_hidden(&mut self, id: ObjectId, hidden: bool) -> Result<(), GeometryError> {
        self.objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or(GeometryError::UnknownObject(id))?
            .hidden = hidden;
        Ok(())
    }

    /// Adds a constraint and solves. If the system becomes inconsistent the constraint is not
    /// added and the document is unchanged; the returned report says why.
    pub fn add_constraint(&mut self, constraint: Constraint) -> Result<SolveReport, GeometryError> {
        if self.constraints.len() >= constraints::MAX_CONSTRAINTS {
            return Err(GeometryError::InvalidProject("too many constraints".into()));
        }
        // A distance is given as measured and kept as the engine of the document counts it.
        let constraint = match constraint {
            Constraint::Distance { a, b, value } => Constraint::Distance {
                a,
                b,
                value: value / self.length_scale(),
            },
            other => other,
        };
        constraint.validate(self)?;
        self.constraints.push(constraint);
        let before = self.clone();
        let report = constraints::solve(self);
        if report.status == SolveStatus::Inconsistent {
            *self = before;
            self.constraints.pop();
        }
        Ok(report)
    }

    pub fn remove_constraint(&mut self, index: usize) -> Result<(), GeometryError> {
        if index >= self.constraints.len() {
            return Err(GeometryError::InvalidProject("no such constraint".into()));
        }
        self.constraints.remove(index);
        Ok(())
    }

    pub fn solve_constraints(&mut self) -> SolveReport {
        constraints::solve(self)
    }

    /// Sets or clears an object's display name.
    fn push_object(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        let id = self.allocate_id()?;
        let label = kind.is_point().then(|| self.next_letter()).flatten();
        self.objects.push(GeometryObject {
            id,
            kind,
            label,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
        });
        self.refuse_if_empty_in_hyperbolic(id)?;
        Ok(id)
    }

    /// In a hyperbolic document, takes back the object just pushed if it has no geometry (a circle
    /// that would leave the disk, a polygon that crosses itself, an angle at a point at infinity).
    fn refuse_if_empty_in_hyperbolic(&mut self, id: ObjectId) -> Result<(), GeometryError> {
        // Most kinds of objects have no meaning mod p, which is another thing than points that do not suit.
        let unknown = |o: &GeometryObject| !Self::finite_kind_supported(&o.kind);
        if self.is_finite_plane() && self.get(id).is_some_and(unknown) {
            self.objects.pop();
            self.next_id -= 1;
            return Err(GeometryError::Refused(
                "this object has no meaning in a finite plane".into(),
            ));
        }
        let strange =
            |plane: &dyn planes::Plane| !self.objects.iter().all(|o| plane.supports(&o.kind));
        if self.plane_rules().is_some_and(strange) {
            self.objects.pop();
            self.next_id -= 1;
            return Err(GeometryError::Refused(
                "this object has no meaning in this geometry".into(),
            ));
        }
        if (self.is_curved() && !self.curved_object_defined(id))
            || (self.is_minkowski() && !self.minkowski_object_defined(id))
        {
            self.objects.pop();
            self.next_id -= 1;
            return Err(GeometryError::DegenerateDefinition);
        }
        Ok(())
    }

    /// Adds a derived point and rolls back if it has no position with the current inputs.
    fn push_derived_point(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(kind)?;
        // The point at infinity is a point like any other where there is one.
        if self.is_inversive() || self.positions().contains_key(&id) {
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::UndefinedPoint(id))
        }
    }

    /// Adds the point where two curves meet. Fails if they do not meet now.
    pub fn add_intersection(
        &mut self,
        first: ObjectId,
        second: ObjectId,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        if self.is_projective() {
            // Two different lines meet in exactly one point, which may be at infinity; a line and a
            // conic meet in up to two points of the chart.
            let kinds = [first, second].map(|id| self.get(id).map(|o| o.kind.is_conic()));
            let most = match kinds {
                [Some(true), Some(true)] => 3,
                [Some(true), _] | [_, Some(true)] => 1,
                _ => 0,
            };
            if index > most {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            for id in [first, second] {
                let kind = &self.get(id).ok_or(GeometryError::UnknownObject(id))?.kind;
                if !(kind.is_straight() || kind.is_conic()) {
                    return Err(GeometryError::ExpectedCurve(id));
                }
            }
            if first == second || !self.projective_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.glue().is_some() {
            // Lines that wind round the surface meet many times.
            if usize::from(index) >= quotient::MOST_MEETINGS {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || usize::from(index) >= self.glued_meetings(first, second).len() {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        let conics = [first, second]
            .iter()
            .any(|id| self.get(*id).is_some_and(|o| o.kind.is_conic()));
        if (self.is_elliptic() || self.is_spherical()) && conics {
            // A conic is two ovals on the sphere: a line meets it up to four times, a circle or a conic up to eight.
            if usize::from(index) >= scone::MOST_MEETINGS {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            let meets = if self.is_elliptic() {
                self.elliptic_curves_meet(first, second, index)
            } else {
                self.spherical_curves_meet(first, second, index)
            };
            if first == second || !meets {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_elliptic() {
            // Two lines meet once, a line and a circle twice, two circles up to four times; an arc counts
            // as its circle.
            let circles = [first, second]
                .iter()
                .filter(|id| {
                    self.get(**id).is_some_and(|o| {
                        o.kind.is_circle()
                            || matches!(o.kind, ObjectKind::Arc { .. } | ObjectKind::Sector { .. })
                    })
                })
                .count();
            if index >= [1, 2, 4][circles] {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.elliptic_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_ck() {
            // Two lines meet once, a line and a circle or conic twice, two of those up to four times; an arc counts
            // as its circle.
            let circles = [first, second]
                .iter()
                .filter(|id| {
                    self.get(**id).is_some_and(|o| {
                        o.kind.is_circle()
                            || o.kind.is_conic()
                            || matches!(o.kind, ObjectKind::Arc { .. } | ObjectKind::Sector { .. })
                    })
                })
                .count();
            if index >= [1, 2, 4][circles] {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.ck_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_riemannian() {
            if usize::from(index) >= gconstruct::MOST_MEETINGS {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.riemann_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_inversive() {
            // Two circles or lines share at most two points, and lines meet at infinity too.
            if index > 1 {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.inversive_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_polyhedral() {
            if usize::from(index) >= quotient::MOST_MEETINGS {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second
                || self.polyhedron_meetings(first, second).len() <= usize::from(index)
            {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_finite_plane() {
            // As many as two conics have, or a line or circle with anything but a conic.
            if index > if conics { 3 } else { 1 } {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if usize::from(index) >= self.finite_meetings(first, second).len() {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if let Some(plane) = self.own_plane() {
            if first == second || plane.meetings(self, first, second).len() <= usize::from(index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_metric_plane() {
            // Circles are convex: two lines meet once, anything with a circle at most twice.
            let circles = [first, second]
                .iter()
                .filter(|id| self.get(**id).is_some_and(|o| o.kind.is_circle()))
                .count();
            if index >= [1, 2, 2][circles] {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.metric_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_kappa() {
            // Two lines or circles share at most two points.
            if index > 1 {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.kappa_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_spherical() {
            // Two great circles meet in two opposite points; so do a great circle and a circle.
            if index > 1 {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.spherical_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_hyperbolic() && conics {
            // A hyperbola has two branches, and a conic is no circle: it is looked for up to a few times.
            if usize::from(index) >= hconic::MOST_MEETINGS {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.hyperbolic_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        if self.is_hyperbolic() {
            // Two lines meet once; a circle adds a second point.
            let circles = [first, second]
                .iter()
                .any(|id| self.get(*id).is_some_and(|o| o.kind.is_circle()));
            if index > u8::from(circles) {
                return Err(GeometryError::InvalidIntersectionIndex);
            }
            if first == second || !self.hyperbolic_curves_meet(first, second, index) {
                return Err(GeometryError::NoIntersection);
            }
            return self.push_intersection(first, second, index);
        }
        let conic_involved = [first, second]
            .iter()
            .any(|id| self.get(*id).is_some_and(|o| o.kind.is_conic()));
        // Two conics can meet in up to four points.
        if index > if conic_involved { 3 } else { 1 } {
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
        self.push_intersection(first, second, index)
    }

    fn push_intersection(
        &mut self,
        first: ObjectId,
        second: ObjectId,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        let id = self.allocate_id()?;
        let label = self.next_letter();
        self.objects.push(GeometryObject {
            id,
            kind: ObjectKind::Intersection {
                first,
                second,
                index,
                near: None,
            },
            label,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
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
        if self.is_locked(id) {
            return Err(GeometryError::Locked);
        }
        // A text is kept where it is drawn, also beside a plane that ends; over the side of a glued one it comes back.
        let admitted = if self.is_text(id) && self.glue().is_none() {
            Some(position)
        } else {
            self.admit_position(position)
        };
        let Some(position) = admitted.filter(|_| position.is_valid()) else {
            return Err(GeometryError::InvalidCoordinate);
        };
        let kind = self
            .objects
            .iter()
            .find(|object| object.id == id)
            .map(|object| object.kind.clone())
            .ok_or(GeometryError::UnknownObject(id))?;
        let new_kind = match kind {
            ObjectKind::Point { .. } => ObjectKind::Point { position },
            // A text on a point keeps following it, from where it was put.
            ObjectKind::Text {
                content,
                anchor,
                live,
                math,
                space,
                ..
            } => {
                let base = match anchor {
                    Some(point) => self
                        .point_position(point)
                        .map(|at| self.view_map().anchor(at))
                        .ok_or(GeometryError::UndefinedPoint(point))?,
                    None => Vec2::new(0.0, 0.0),
                };
                ObjectKind::Text {
                    content,
                    position: position - base,
                    anchor,
                    live,
                    math,
                    space,
                }
            }
            // A point on an object slides along it: the target is projected onto the curve.
            ObjectKind::PointOn { curve, .. } => self.held_on(curve, position)?,
            // A point at a given distance turns about the point it is measured from: only the length is kept.
            ObjectKind::Offset {
                from,
                length,
                degrees,
            } => {
                let centre = self
                    .point_position(from)
                    .ok_or(GeometryError::UndefinedPoint(from))?;
                // On the centre itself there is no direction to take.
                let degrees = match self.heading_degrees(centre, position) {
                    Some(toward) if length < 0.0 => toward + 180.0,
                    Some(toward) => toward,
                    None => degrees,
                };
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                }
            }
            _ => return Err(GeometryError::ExpectedPoint(id)),
        };
        if let Some(object) = self.objects.iter_mut().find(|object| object.id == id) {
            object.kind = new_kind;
        }
        Ok(())
    }

    /// Builds the dependency graph for the current construction.
    /// Nearest point on any line, segment, ray or circle within `tolerance` of
    /// `position` (world units), or `None`. Objects that are `exclude` or depend
    /// on it are skipped, so a point being dragged cannot snap to its own
    /// constructions. So is what is hidden, itself or with its layer: nobody
    /// sees what would hold the point there.
    pub fn snap_to_object(
        &self,
        position: Vec2,
        tolerance: f64,
        exclude: Option<ObjectId>,
    ) -> Option<Vec2> {
        let mink = self.is_minkowski();
        if self.is_curved() {
            return None;
        }
        let positions = self.positions();
        let index = Figure::of(self);
        let skipped = exclude.map_or_else(Vec::new, |id| {
            let mut ids = self.dependency_graph().descendants(id);
            ids.push(id);
            ids
        });
        let mut best: Option<(f64, Vec2)> = None;
        for object in &self.shown().objects {
            if object.hidden || skipped.contains(&object.id) {
                continue;
            }
            let Some(curve) = curve_of(&index, object.id, &positions, mink) else {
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
                Curve::Conic(c) => c.point(c.nearest_param(position)),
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
        let calls = self.calls();
        for object in &self.objects {
            let mut parents = object.kind.dependencies();
            for (_, function) in calls.iter().filter(|(by, _)| *by == object.id) {
                if !parents.contains(function) {
                    parents.push(*function);
                }
            }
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
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        if object.kind.is_paper() {
            return Err(GeometryError::Refused(
                "this belongs to the sheet of paper: choose another paper instead".into(),
            ));
        }

        let mut removed: BTreeSet<ObjectId> = self
            .dependency_graph()
            .descendants(id)
            .into_iter()
            .collect();
        removed.insert(id);

        self.objects.retain(|object| !removed.contains(&object.id));
        self.constraints
            .retain(|constraint| constraint.points().iter().all(|id| !removed.contains(id)));
        self.timeline.retain_mut(|step| {
            // Without its crease a step would fold everything that is marked.
            let along = step.action == timeline::Action::Fold && !step.targets.is_empty();
            step.targets.retain(|id| !removed.contains(id));
            !step.targets.is_empty()
                || !along
                    && matches!(
                        step.action,
                        timeline::Action::Camera
                            | timeline::Action::Orbit
                            | timeline::Action::Wait
                            | timeline::Action::Param
                            | timeline::Action::Fold
                    )
        });
        Ok(removed.into_iter().collect())
    }

    /// Position of a free or derived point. `None` if the object is not a
    /// point or a derived point is currently undefined.
    pub fn point_position(&self, id: ObjectId) -> Option<Vec2> {
        // A free point needs no evaluation. Without this shortcut every creation tool
        // recomputed all positions, making construction of large scenes quadratic.
        if let Some(ObjectKind::Point { position }) = self.get(id).map(|object| &object.kind) {
            return Some(*position);
        }
        self.positions().get(&id).copied()
    }

    /// Geometry of every straight object that is currently defined.
    pub fn straight_geometries(&self) -> BTreeMap<ObjectId, StraightGeometry> {
        let mink = self.is_minkowski();
        if self.is_projective() {
            return self.projective_straights();
        }
        if self.is_curved() {
            return BTreeMap::new();
        }
        let positions = self.positions();
        let index = Figure::of(self);
        let sheet = self.paper_sheet();
        self.objects
            .iter()
            .filter_map(
                |object| match curve_of(&index, object.id, &positions, mink)? {
                    Curve::Straight {
                        origin,
                        direction,
                        min,
                        max,
                    } => {
                        // On a sheet every line ends where the paper does.
                        let (min, max) =
                            Self::stretch_on(sheet.as_ref(), (origin, direction), (min, max))?;
                        Some((
                            object.id,
                            StraightGeometry {
                                origin,
                                direction,
                                min,
                                max,
                            },
                        ))
                    }
                    Curve::Circle { .. } | Curve::Conic(_) => None,
                },
            )
            .collect()
    }

    /// Centre and radius of every circle that is currently defined.
    pub fn circle_geometries(&self) -> BTreeMap<ObjectId, (Vec2, f64)> {
        let mink = self.is_minkowski();
        if self.is_projective()
            || self.is_elliptic()
            || self.is_kappa()
            || self.is_ck()
            || self.is_metric_plane()
            || self.is_riemannian()
            || self.is_inversive()
            || self.is_polyhedral()
            || self.is_finite_plane()
            || self.own_plane().is_some()
            || self.glue().is_some()
        {
            return BTreeMap::new();
        }
        if self.is_spherical() {
            return self.spherical_circle_images();
        }
        if self.is_hyperbolic() {
            return self.hyperbolic_circle_images();
        }
        let positions = self.positions();
        let index = Figure::of(self);
        self.objects
            .iter()
            .filter_map(
                |object| match curve_of(&index, object.id, &positions, mink)? {
                    Curve::Circle { center, radius } => Some((object.id, (center, radius))),
                    Curve::Straight { .. } | Curve::Conic(_) => None,
                },
            )
            .collect()
    }

    /// Current positions of every point that is defined, computed in ID order.
    /// Derived points that cannot be evaluated (for example an intersection of
    /// curves that no longer meet) are absent.
    pub fn positions(&self) -> HashMap<ObjectId, Vec2> {
        let mink = self.is_minkowski();
        if self.glue().is_some() {
            return self.glued_positions();
        }
        if self.is_projective() {
            return self.projective_positions();
        }
        if self.is_elliptic() {
            return self.elliptic_positions();
        }
        if self.is_kappa() {
            return self.kappa_positions();
        }
        if self.is_ck() {
            return self.ck_positions();
        }
        if self.is_riemannian() {
            return self.riemann_positions();
        }
        if self.is_inversive() {
            return self.inversive_positions(inversive::Mobius::IDENTITY);
        }
        if self.is_polyhedral() {
            return self.polyhedron_positions();
        }
        if self.is_finite_plane() {
            return self.finite_positions();
        }
        if let Some(plane) = self.own_plane() {
            return plane.positions(self);
        }
        if self.is_metric_plane() {
            return self.metric_positions();
        }
        if self.is_spherical() {
            return self.spherical_positions();
        }
        if self.is_hyperbolic() {
            return self.hyperbolic_positions();
        }
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut positions: HashMap<ObjectId, Vec2> = HashMap::new();
        let index = Figure::of(self);
        for object in ordered {
            let position = match &object.kind {
                ObjectKind::Point { position } => Some(*position),
                ObjectKind::PaperCorner { .. } | ObjectKind::PaperMiddle => {
                    self.paper_point(&object.kind)
                }
                ObjectKind::PointAt { .. } => self.place_at(object.id, &positions),
                ObjectKind::Midpoint { a, b } => match (positions.get(a), positions.get(b)) {
                    (Some(a), Some(b)) => Some((*a + *b) * 0.5),
                    _ => None,
                },
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                } => positions.get(from).map(|p| {
                    let (sin, cos) = degrees.to_radians().sin_cos();
                    *p + Vec2::new(cos, sin) * *length
                }),
                ObjectKind::Built {
                    what: planes::Built::AffineImage,
                    of,
                    ..
                } => {
                    let all: Option<Vec<Vec2>> =
                        of.iter().map(|p| positions.get(p).copied()).collect();
                    all.and_then(|all| match all[..] {
                        [p, a, b, c, d, e, f] => planes::affine::image(p, [a, b, c], [d, e, f]),
                        _ => None,
                    })
                }
                ObjectKind::Center { of } => match curve_of(&index, *of, &positions, mink) {
                    Some(Curve::Circle { center, .. }) => Some(center),
                    Some(Curve::Conic(c)) if !matches!(c.kind, conic::ConicKind::Parabola) => {
                        Some(c.center)
                    }
                    _ => None,
                },
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                    near,
                } => match (
                    curve_of(&index, *first, &positions, mink),
                    curve_of(&index, *second, &positions, mink),
                ) {
                    (Some(a), Some(b)) => intersect_curves(a, b, *which),
                    _ => index.graph_meeting((*first, *second), *which, *near, &positions),
                },
                ObjectKind::PointOn {
                    curve,
                    near: Some(near),
                    ..
                } => self.nearest_on_equation(*curve, *near, &positions),
                ObjectKind::PointOn {
                    curve, parameter, ..
                } if index.is_graph(*curve) => index.graph_point(*curve, *parameter),
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => match curve_of(&index, *curve, &positions, mink) {
                    Some(Curve::Straight {
                        origin,
                        direction,
                        min,
                        max,
                    }) => Some(origin + direction * parameter.clamp(min, max)),
                    Some(Curve::Circle { center, radius }) => {
                        Some(center + Vec2::new(parameter.cos(), parameter.sin()) * radius)
                    }
                    Some(Curve::Conic(c)) => Some(c.point(*parameter)),
                    None => None,
                },
                ObjectKind::Inversion { point, circle } => {
                    match (
                        positions.get(point),
                        curve_of(&index, *circle, &positions, mink),
                    ) {
                        (Some(p), Some(Curve::Circle { center, radius })) => {
                            euclid::invert(*p, center, radius)
                        }
                        _ => None,
                    }
                }
                ObjectKind::TriangleCentre { a, b, c, centre } => {
                    match (positions.get(a), positions.get(b), positions.get(c)) {
                        (Some(a), Some(b), Some(c)) => euclid::centre(*centre, *a, *b, *c),
                        _ => None,
                    }
                }
                ObjectKind::ConicPole { line, conic } => {
                    match (
                        curve_of(&index, *line, &positions, mink),
                        curve_of(&index, *conic, &positions, mink),
                    ) {
                        (
                            Some(Curve::Straight {
                                origin, direction, ..
                            }),
                            Some(curve),
                        ) => Frame::of(curve).and_then(|f| f.pole(origin, direction)),
                        _ => None,
                    }
                }
                ObjectKind::Boost {
                    point,
                    center,
                    rapidity,
                } => match (positions.get(point), positions.get(center)) {
                    (Some(p), Some(c)) => Some(minkowski::boost(*p, *c, *rapidity)),
                    _ => None,
                },
                ObjectKind::Reflect { point, mirror } => {
                    match (
                        positions.get(point),
                        curve_of(&index, *mirror, &positions, mink),
                    ) {
                        (
                            Some(p),
                            Some(Curve::Straight {
                                origin, direction, ..
                            }),
                        ) if mink => minkowski::reflect(*p, origin, direction),
                        (
                            Some(p),
                            Some(Curve::Straight {
                                origin, direction, ..
                            }),
                        ) => unit(direction).map(|d| {
                            let v = *p - origin;
                            origin + d * (2.0 * dot(v, d)) - v
                        }),
                        _ => None,
                    }
                }
                ObjectKind::Rotate {
                    point,
                    center,
                    degrees,
                } => match (positions.get(point), positions.get(center)) {
                    (Some(p), Some(c)) => {
                        let (sin, cos) = degrees.to_radians().sin_cos();
                        let r = *p - *c;
                        Some(*c + Vec2::new(r.x * cos - r.y * sin, r.x * sin + r.y * cos))
                    }
                    _ => None,
                },
                ObjectKind::Translate { point, from, to } => {
                    match (positions.get(point), positions.get(from), positions.get(to)) {
                        (Some(p), Some(f), Some(t)) => Some(*p + (*t - *f)),
                        _ => None,
                    }
                }
                ObjectKind::Dilate {
                    point,
                    center,
                    factor,
                    by,
                } => match (positions.get(point), positions.get(center)) {
                    (Some(p), Some(c)) => self
                        .scale_factor(*factor, by.as_deref())
                        .map(|k| *c + (*p - *c) * k),
                    _ => None,
                },
                _ => None,
            };
            if let Some(position) = position.filter(|position| position.is_valid()) {
                positions.insert(object.id, position);
            }
        }
        positions
    }

    pub fn to_json(&self) -> Result<String, GeometryError> {
        serde_json::to_string_pretty(&*self.portable())
            .map_err(|error| GeometryError::Serialization(error.to_string()))
    }

    pub fn from_json(source: &str) -> Result<Self, GeometryError> {
        if source.len() > MAX_PROJECT_BYTES {
            return Err(GeometryError::InvalidProject(format!(
                "project exceeds the {} MiB import limit",
                MAX_PROJECT_BYTES / (1024 * 1024)
            )));
        }
        let mut value: serde_json::Value = serde_json::from_str(source).map_err(unreadable)?;
        migrate(&mut value)?;
        let mut construction: Self = serde_json::from_value(value).map_err(unreadable)?;
        construction.validate()?;
        construction
            .parameters
            .iter_mut()
            .for_each(Parameter::settle);
        Ok(construction)
    }

    /// Export a vector SVG of the construction with the default (print) theme.
    pub fn to_svg(&self) -> Result<String, GeometryError> {
        export::to_svg(self, &export::ExportOptions::default())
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
        self.geometry.validate()?;
        // Each family checks that its document holds only objects that mean something there;
        // opening such a document as Euclidean would reinterpret its coordinates.
        match self.geometry.family {
            geometry::GeometryFamily::Euclidean => {}
            geometry::GeometryFamily::Hyperbolic => self.validate_hyperbolic()?,
            geometry::GeometryFamily::Spherical => self.validate_spherical()?,
            geometry::GeometryFamily::Projective => self.validate_projective()?,
            geometry::GeometryFamily::Elliptic => self.validate_elliptic()?,
            geometry::GeometryFamily::Curvature => self.validate_kappa()?,
            geometry::GeometryFamily::Minkowski => self.validate_minkowski()?,
            geometry::GeometryFamily::CayleyKlein => self.validate_ck()?,
            geometry::GeometryFamily::Normed | geometry::GeometryFamily::Hilbert => {
                self.validate_metric()?
            }
            geometry::GeometryFamily::Riemannian => self.validate_riemannian()?,
            geometry::GeometryFamily::Inversive => self.validate_inversive()?,
            geometry::GeometryFamily::Polyhedral => self.validate_polyhedral()?,
            geometry::GeometryFamily::Finite => self.validate_finite()?,
            geometry::GeometryFamily::Origami => self.validate_origami()?,
            geometry::GeometryFamily::Torus
            | geometry::GeometryFamily::Mobius
            | geometry::GeometryFamily::KleinBottle => self.validate_glued()?,
            _ => self.validate_plane()?,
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
            if let Some(label) = &object.label {
                check_label(label)?;
            }
            if let Some(style) = &object.style {
                style.validate()?;
            }
            if let ObjectKind::Point { position } = &object.kind {
                if !position.is_valid() {
                    return Err(GeometryError::InvalidCoordinate);
                }
            }
            let creased = self.is_origami() && object.kind.is_straight() && !object.kind.is_paper();
            if object.folds.len() > if creased { pattern::MAX_PARTS } else { 0 } {
                return Err(GeometryError::InvalidProject(
                    "only straight lines on a sheet of paper are folded, each in a limited number of parts".into(),
                ));
            }
            let mut angles = object.folds.iter().filter_map(|part| part.angle);
            if angles.any(|a| !(a > 0.0 && a < 180.0)) {
                return Err(GeometryError::InvalidProject(
                    "a crease is folded by an angle between 0 and 180 degrees".into(),
                ));
            }
        }

        self.metadata.validate()?;
        self.space.validate()?;
        solid::validate(&self.solids)?;
        if self.parameters.len() > MAX_PARAMETERS {
            return Err(GeometryError::InvalidProject("too many parameters".into()));
        }
        self.parameters.iter().try_for_each(Parameter::validate)?;
        self.check_timeline(&self.timeline)?;
        if self.constraints.len() > constraints::MAX_CONSTRAINTS {
            return Err(GeometryError::InvalidProject("too many constraints".into()));
        }
        for constraint in &self.constraints {
            constraint.validate(self)?;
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
        for object in &self.objects {
            // Referenced objects must exist, have the right type and be created
            // earlier (smaller ID). The ID order rules out dependency cycles.
            for (slot, dependency) in object.kind.dependencies().into_iter().enumerate() {
                let kind = kinds
                    .get(&dependency)
                    .ok_or(GeometryError::UnknownObject(dependency))?;
                // The curve of an equation may be a line, as the border of an inequality often is.
                let holds_points = kind.is_curve()
                    || matches!(kind, ObjectKind::Implicit { .. })
                    || kind.is_arc() && (self.is_spherical() || self.is_elliptic() || self.is_ck());
                match (&object.kind, slot) {
                    (ObjectKind::CommonPerpendicular { .. }, _) if !kind.is_straight() => {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::CommonPerpendicular { .. }, _) => {}
                    (ObjectKind::Intersection { .. }, _)
                        if !holds_points
                            && !(matches!(kind, ObjectKind::Function { .. })
                                && self.require_plane().is_ok()) =>
                    {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (
                        ObjectKind::Perpendicular { .. }
                        | ObjectKind::Parallel { .. }
                        | ObjectKind::LimitingParallel { .. }
                        | ObjectKind::Reflect { .. },
                        1,
                    )
                    | (ObjectKind::Hypercycle { .. }, 0)
                        if !kind.is_straight() =>
                    {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::Hypercycle { .. } | ObjectKind::Horocycle { .. }, i)
                        if !kind.is_point()
                            && !(i == 0
                                && matches!(object.kind, ObjectKind::Hypercycle { .. })) =>
                    {
                        return Err(GeometryError::ExpectedPoint(dependency));
                    }
                    (ObjectKind::Hypercycle { .. } | ObjectKind::Horocycle { .. }, _) => {}
                    (
                        ObjectKind::Intersection { .. }
                        | ObjectKind::Perpendicular { .. }
                        | ObjectKind::Parallel { .. }
                        | ObjectKind::LimitingParallel { .. },
                        _,
                    )
                    | (ObjectKind::Reflect { .. }, 1) => {}
                    (ObjectKind::Center { .. }, _) if !(kind.is_circle() || kind.is_conic()) => {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::Center { .. }, _) => {}
                    (ObjectKind::Pole { .. }, _) if !kind.is_straight() => {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::Pole { .. }, _) => {}
                    (ObjectKind::ConicPolar { .. }, 1) | (ObjectKind::ConicPole { .. }, 1)
                        if if self.is_projective() {
                            !kind.is_conic()
                        } else {
                            !(kind.is_conic() || kind.is_circle())
                        } =>
                    {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::ConicPole { .. }, 0) if !kind.is_straight() => {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::ConicPolar { .. } | ObjectKind::ConicPole { .. }, _) => {}
                    (ObjectKind::Inversion { .. }, 1) if !kind.is_circle() => {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::Inversion { .. }, _) => {}
                    (ObjectKind::Perspectivity { .. } | ObjectKind::Involution { .. }, 2)
                        if !kind.is_straight() =>
                    {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::Perspectivity { .. } | ObjectKind::Involution { .. }, 2) => {}
                    (ObjectKind::PointAtInfinity { .. } | ObjectKind::ConicTangents { .. }, _)
                        if !kind.is_straight() =>
                    {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::PointAtInfinity { .. } | ObjectKind::ConicTangents { .. }, _) => {}
                    (ObjectKind::Locus { .. }, 0) if !kind.is_point() => {
                        return Err(GeometryError::ExpectedPoint(dependency));
                    }
                    (ObjectKind::Envelope { .. }, 0)
                        if !(kind.is_straight() || kind.is_circle()) =>
                    {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::Locus { .. } | ObjectKind::Envelope { .. }, 1)
                        if !matches!(kind, ObjectKind::PointOn { .. }) =>
                    {
                        return Err(GeometryError::ExpectedPoint(dependency));
                    }
                    (ObjectKind::Locus { .. } | ObjectKind::Envelope { .. }, _) => {}
                    (ObjectKind::PointOn { .. }, _)
                        if !holds_points && !matches!(kind, ObjectKind::Function { .. }) =>
                    {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::PointOn { near: Some(_), .. }, _)
                        if !matches!(kind, ObjectKind::Implicit { .. }) =>
                    {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::PointOn { .. }, _) => {}
                    // What an equation asks of the objects it names is checked with its formula.
                    (ObjectKind::Implicit { .. } | ObjectKind::PointAt { .. }, _) => {}
                    (ObjectKind::Parabola { .. }, 1) if !kind.is_straight() => {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::Parabola { .. }, 1) => {}
                    (ObjectKind::TangentAt { .. }, _)
                        if !matches!(kind, ObjectKind::PointOn { .. }) =>
                    {
                        return Err(GeometryError::ExpectedPoint(dependency));
                    }
                    (ObjectKind::TangentAt { .. }, _) => {}
                    (ObjectKind::Tangent { .. }, 1) if !kind.is_circle() => {
                        return Err(GeometryError::ExpectedCurve(dependency));
                    }
                    (ObjectKind::Tangent { .. }, 1) => {}
                    (ObjectKind::LineAngle { .. }, _)
                        if !(kind.is_straight() || self.is_inversive() && kind.is_circle()) =>
                    {
                        return Err(GeometryError::ExpectedStraight(dependency));
                    }
                    (ObjectKind::LineAngle { .. }, _) => {}
                    // What these are made of is checked with the geometry, and with the formulas.
                    (ObjectKind::Measure { .. } | ObjectKind::GraphArea(_), _) => {}
                    // What a fold brings together is checked with its conditions.
                    (ObjectKind::Fold { .. } | ObjectKind::FoldLayer { .. }, _) => {}
                    // So are the folds that lie under a cut.
                    (ObjectKind::Cut { .. }, slot) if slot > 1 => {}
                    (ObjectKind::Completion { .. }, slot) if slot > 0 => {
                        if !kind.is_straight() {
                            return Err(GeometryError::ExpectedStraight(dependency));
                        }
                    }
                    (kind, _) if Self::only_inversive(kind) => {}
                    // Its geometry knows what it is made of.
                    (ObjectKind::Built { .. }, _) => {}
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
                // Its mass and its place are checked with the geometry.
                ObjectKind::Point { .. } | ObjectKind::Hole { .. } => {}
                ObjectKind::PaperCorner { .. }
                | ObjectKind::PaperEdge { .. }
                | ObjectKind::PaperMiddle
                | ObjectKind::PaperRim => {
                    if !self.is_origami() {
                        return Err(GeometryError::InvalidProject(
                            "the corners and sides of a sheet exist only in origami".into(),
                        ));
                    }
                }
                ObjectKind::Completion { creases, .. } => {
                    self.require_plane()?;
                    if creases.is_empty() || creases.len() > pattern::MAX_CORNER {
                        return Err(GeometryError::InvalidProject(
                            "a corner of a crease pattern has too many creases, or none".into(),
                        ));
                    }
                }
                ObjectKind::Fold {
                    conditions, folded, ..
                } => {
                    self.require_plane()?;
                    self.check_fold(conditions)?;
                    if let Some(folded) = folded {
                        self.check_folded(folded, conditions)?;
                    }
                }
                ObjectKind::FoldLayer { fold, layer } => {
                    self.check_fold_layer(*fold, *layer)?;
                }
                ObjectKind::Repeat { columns, rows, .. } => self.check_repeat(*columns, *rows)?,
                ObjectKind::Cut { on, .. } => self.check_cut(on)?,
                ObjectKind::Line { .. }
                | ObjectKind::Beam { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::Midpoint { .. } => {
                    if dependencies[0] == dependencies[1] {
                        return Err(GeometryError::InvalidProject(
                            "an object must reference two different points".into(),
                        ));
                    }
                }
                ObjectKind::Perpendicular { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Translate { .. } => {}
                ObjectKind::Measure { quantity, targets } => {
                    self.check_measure(*quantity, targets)?;
                }
                ObjectKind::Nearest { points, .. } => self.check_nearest(points)?,
                ObjectKind::PointOn {
                    parameter, near, ..
                } => {
                    if !parameter.is_finite()
                        || parameter.abs() > MAX_ABS_COORDINATE
                        || near.is_some_and(|p| !p.is_valid())
                    {
                        return Err(GeometryError::InvalidCoordinate);
                    }
                }
                ObjectKind::Arc { .. } | ObjectKind::Sector { .. } => {
                    if dependencies.iter().collect::<BTreeSet<_>>().len() != 3 {
                        return Err(GeometryError::InvalidProject(
                            "an arc needs three different points".into(),
                        ));
                    }
                }
                ObjectKind::CircleCompass { a, b, .. } => {
                    if a == b {
                        return Err(GeometryError::InvalidProject(
                            "a compass needs two different points for its radius".into(),
                        ));
                    }
                }
                ObjectKind::Semicircle { .. } => {
                    if dependencies[0] == dependencies[1] {
                        return Err(GeometryError::InvalidProject(
                            "a semicircle needs two different points".into(),
                        ));
                    }
                }
                ObjectKind::Function { expression } => {
                    let (scope, _) = self.expr_context(Some(object.id));
                    expr::Expr::parse_in(expression, &scope)?;
                }
                ObjectKind::Parametric { .. } => {
                    self.check_parametric(&object.kind, Some(object.id))?;
                }
                ObjectKind::Text {
                    content, position, ..
                } => {
                    if content.trim().is_empty()
                        || content.chars().count() > drawn::MAX_TEXT_CHARS
                        || !position.is_valid()
                    {
                        return Err(GeometryError::InvalidProject(
                            "a text is empty, too long or out of range".into(),
                        ));
                    }
                }
                ObjectKind::Implicit { refs, .. } if !refs.is_empty() => {
                    self.check_named(object.id)?;
                }
                ObjectKind::GraphArea(area) => self.check_graph_area(object.id, area)?,
                ObjectKind::PointAt { refs, .. } => {
                    self.check_point_at(object.id, !refs.is_empty())?;
                }
                ObjectKind::Implicit { expression, .. } => {
                    let (scope, _) = self.expr_context(Some(object.id));
                    expr::Expr::parse_relation(expression, &scope)?;
                }
                ObjectKind::Ellipse { f1, f2, through }
                | ObjectKind::Hyperbola { f1, f2, through } => {
                    if f1 == f2 && matches!(object.kind, ObjectKind::Hyperbola { .. })
                        || f1 == through
                        || f2 == through
                    {
                        return Err(GeometryError::InvalidProject(
                            "a conic needs distinct foci and a point off the foci".into(),
                        ));
                    }
                }
                ObjectKind::ConicFive { points } => {
                    if points.len() != 5 || points.iter().collect::<BTreeSet<_>>().len() != 5 {
                        return Err(GeometryError::InvalidProject(
                            "a conic through points needs five different points".into(),
                        ));
                    }
                }
                ObjectKind::ConicMatrix { coefficients } => {
                    if !coefficients
                        .iter()
                        .all(|v| v.is_finite() && v.abs() <= MAX_ABS_COORDINATE)
                    {
                        return Err(GeometryError::InvalidCoordinate);
                    }
                }
                ObjectKind::Parabola { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Center { .. } => {}
                ObjectKind::Offset {
                    length, degrees, ..
                } => {
                    if !(length.is_finite() && degrees.is_finite())
                        || length.abs() > MAX_ABS_COORDINATE
                        || degrees.abs() > MAX_ABS_COORDINATE
                    {
                        return Err(GeometryError::InvalidCoordinate);
                    }
                }
                ObjectKind::Tangent { index, .. } => {
                    if *index > 1 {
                        return Err(GeometryError::InvalidIntersectionIndex);
                    }
                }
                ObjectKind::Antipode { .. } if !self.is_spherical() => {
                    return Err(GeometryError::InvalidProject(
                        "antipodes exist only in spherical geometry".into(),
                    ));
                }
                ObjectKind::Pole { .. } | ObjectKind::Polar { .. }
                    if !(self.is_spherical() || self.is_elliptic()) =>
                {
                    return Err(GeometryError::InvalidProject(
                        "poles and polars exist only in spherical and elliptic geometry".into(),
                    ));
                }
                ObjectKind::Antipode { .. }
                | ObjectKind::Pole { .. }
                | ObjectKind::Polar { .. } => {}
                ObjectKind::NullLine { index, .. } => {
                    // A geometry with a module says itself whether it has them.
                    if *index > 1 || !(self.is_minkowski() || self.plane_rules().is_some()) {
                        return Err(GeometryError::InvalidProject(
                            "light lines belong to spacetime".into(),
                        ));
                    }
                }
                ObjectKind::Inversion { .. } => {
                    if !self.is_inversive() {
                        self.require_plane()?;
                    }
                }
                ObjectKind::Infinity
                | ObjectKind::Orthogonal { .. }
                | ObjectKind::Apollonius { .. }
                | ObjectKind::CurveInversion { .. }
                | ObjectKind::MobiusImage { .. }
                | ObjectKind::MobiusCurve { .. }
                | ObjectKind::SteinerChain { .. }
                | ObjectKind::Gasket { .. }
                | ObjectKind::LimitSet { .. }
                | ObjectKind::Flow { .. } => {
                    if !self.is_inversive() {
                        return Err(GeometryError::InvalidProject(
                            "infinity, touching circles, chains, packings and Möbius maps exist only in inversive geometry".into(),
                        ));
                    }
                }
                ObjectKind::TriangleCentre { .. } => {
                    self.require_centre_geometry()?;
                }
                ObjectKind::Built { numbers, .. } => {
                    if self.plane_rules().is_none() || !numbers.iter().all(|n| n.is_finite()) {
                        return Err(GeometryError::InvalidProject(
                            "this object exists only in another geometry".into(),
                        ));
                    }
                }
                ObjectKind::ConicPolar { .. } | ObjectKind::ConicPole { .. }
                    if self.require_plane().is_ok() => {}
                ObjectKind::PointAtInfinity { .. }
                | ObjectKind::HarmonicConjugate { .. }
                | ObjectKind::ConicTangents { .. }
                | ObjectKind::ConicPolar { .. }
                | ObjectKind::ConicPole { .. }
                | ObjectKind::ProjectiveImage { .. }
                | ObjectKind::Perspectivity { .. }
                | ObjectKind::Involution { .. } => {
                    if !self.is_projective() {
                        return Err(GeometryError::InvalidProject(
                            "points at infinity, harmonic conjugates and projective images exist only in projective geometry".into(),
                        ));
                    }
                    if let ObjectKind::ConicTangents { lines } = &object.kind {
                        if lines.len() != 5 || lines.iter().collect::<BTreeSet<_>>().len() != 5 {
                            return Err(GeometryError::InvalidProject(
                                "a conic by its tangents needs five different lines".into(),
                            ));
                        }
                    }
                    if let ObjectKind::ProjectiveImage { from, to, .. } = &object.kind {
                        if from.len() != 4 || to.len() != 4 {
                            return Err(GeometryError::InvalidProject(
                                "a projectivity needs four points and their four images".into(),
                            ));
                        }
                    }
                    if let ObjectKind::HarmonicConjugate { a, b, .. } = &object.kind {
                        if a == b {
                            return Err(GeometryError::InvalidProject(
                                "a harmonic conjugate needs two different points".into(),
                            ));
                        }
                    }
                }
                ObjectKind::CommonPerpendicular { first, second } => {
                    if first == second || !self.is_hyperbolic() {
                        return Err(GeometryError::InvalidProject(
                            "a common perpendicular needs two different lines in a hyperbolic document".into(),
                        ));
                    }
                }
                ObjectKind::LimitingParallel { index, .. } => {
                    if *index > 1 {
                        return Err(GeometryError::InvalidIntersectionIndex);
                    }
                    if !self.is_hyperbolic() {
                        return Err(GeometryError::InvalidProject(
                            "limiting parallels exist only in hyperbolic geometry".into(),
                        ));
                    }
                }
                ObjectKind::Horocycle { .. } | ObjectKind::Hypercycle { .. } => {
                    self.require_disk("horocycles and hypercycles")?;
                }
                ObjectKind::CircleRadius { radius, .. } => {
                    if !radius.is_finite() || *radius <= 0.0 || *radius > MAX_ABS_COORDINATE {
                        return Err(GeometryError::InvalidCoordinate);
                    }
                }
                ObjectKind::CircleThroughThree { .. } => {
                    if dependencies.iter().collect::<BTreeSet<_>>().len() != 3 {
                        return Err(GeometryError::InvalidProject(
                            "a circle through three points needs three different points".into(),
                        ));
                    }
                }
                ObjectKind::Polygon { vertices } => {
                    if vertices.len() < 3
                        || vertices.len() > MAX_POLYGON_VERTICES
                        || vertices.iter().collect::<BTreeSet<_>>().len() != vertices.len()
                    {
                        return Err(GeometryError::InvalidProject(format!(
                            "a polygon needs between 3 and {MAX_POLYGON_VERTICES} different vertices"
                        )));
                    }
                }
                ObjectKind::Rotate { degrees: value, .. }
                | ObjectKind::Dilate { factor: value, .. }
                | ObjectKind::Boost {
                    rapidity: value, ..
                } => {
                    if matches!(object.kind, ObjectKind::Boost { .. }) && !self.is_minkowski() {
                        return Err(GeometryError::InvalidProject(
                            "boosts belong to spacetime".into(),
                        ));
                    }
                    if !value.is_finite() || value.abs() > MAX_TRANSFORM_PARAMETER {
                        return Err(GeometryError::InvalidCoordinate);
                    }
                    // A formula whose slider is gone has no value; it is no reason to refuse the file.
                    if let ObjectKind::Dilate { by: Some(by), .. } = &object.kind {
                        if by.chars().count() > expr::MAX_EXPRESSION_CHARS {
                            return Err(GeometryError::InvalidProject(
                                "a factor is too long".into(),
                            ));
                        }
                    }
                }
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                    near,
                } => {
                    if first == second {
                        return Err(GeometryError::InvalidProject(
                            "an intersection needs two different objects".into(),
                        ));
                    }
                    let conic_involved = [first, second]
                        .iter()
                        .any(|id| kinds.get(id).is_some_and(|k| k.is_conic()));
                    let graph = [first, second]
                        .iter()
                        .any(|id| matches!(kinds.get(id), Some(ObjectKind::Function { .. })));
                    if near.is_some_and(|x| !graph || !Vec2::new(x, 0.0).is_valid()) {
                        return Err(GeometryError::InvalidCoordinate);
                    }
                    let most = match self.glue() {
                        _ if graph && near.is_none() => meet::MOST_MEETINGS as u8 - 1,
                        Some(_) => quotient::MOST_MEETINGS as u8 - 1,
                        None if self.is_polyhedral() => quotient::MOST_MEETINGS as u8 - 1,
                        // As many as `add_intersection` offers.
                        None if conic_involved && (self.is_spherical() || self.is_elliptic()) => {
                            scone::MOST_MEETINGS as u8 - 1
                        }
                        None if conic_involved && self.is_hyperbolic() => {
                            hconic::MOST_MEETINGS as u8 - 1
                        }
                        None if self.is_riemannian() => gconstruct::MOST_MEETINGS as u8 - 1,
                        None if self.own_plane().is_some() => {
                            self.own_plane().map_or(1, |plane| plane.most_meetings()) as u8 - 1
                        }
                        None if conic_involved || self.is_elliptic() || self.is_ck() => 3,
                        None => 1,
                    };
                    if *index > most {
                        return Err(GeometryError::InvalidIntersectionIndex);
                    }
                }
                ObjectKind::Locus { tracer, mover } => {
                    if tracer == mover {
                        return Err(GeometryError::InvalidProject(
                            "a locus needs a traced point other than the moving point".into(),
                        ));
                    }
                }
                ObjectKind::Envelope { .. } => {}
                ObjectKind::LineAngle { first, second } => {
                    if first == second {
                        return Err(GeometryError::InvalidProject(
                            "an angle between lines needs two different lines".into(),
                        ));
                    }
                }
                ObjectKind::Angle { a, vertex, b, .. } => {
                    if [a, vertex, b].iter().collect::<BTreeSet<_>>().len() != 3 {
                        return Err(GeometryError::InvalidProject(
                            "an angle needs three different points".into(),
                        ));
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
        self.objects.push(GeometryObject {
            id,
            kind,
            label: None,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
        });
        self.refuse_if_empty_in_hyperbolic(id)?;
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
        if self.is_curved() {
            if !self.curved_curve_defined(reference) {
                return Err(GeometryError::DegenerateDefinition);
            }
        } else {
            self.curve(reference, &self.positions())?;
        }
        let id = self.allocate_id()?;
        self.objects.push(GeometryObject {
            id,
            kind: make(through, reference),
            label: None,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
        });
        if (self.is_curved() && !self.curved_curve_defined(id))
            || (self.is_minkowski() && !self.minkowski_object_defined(id))
            || (self.plane_rules())
                .is_some_and(|plane| self.get(id).is_some_and(|o| !plane.supports(&o.kind)))
        {
            // E.g. a perpendicular from an end point of the line itself.
            self.objects.pop();
            self.next_id -= 1;
            return Err(GeometryError::DegenerateDefinition);
        }
        Ok(id)
    }

    /// Whether this is a point that exists now, at infinity too where that is a point.
    fn placed_point(&self, id: ObjectId) -> Result<(), GeometryError> {
        match self.get(id) {
            Some(object) if self.is_inversive() && object.kind.is_point() => {
                if self.inversive_object_defined(id) {
                    Ok(())
                } else {
                    Err(GeometryError::UndefinedPoint(id))
                }
            }
            _ => self.defined_point(id).map(|_| ()),
        }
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
        let index = Figure::of(self);
        if index.get(&id).is_none() {
            return Err(GeometryError::UnknownObject(id));
        }
        match curve_of(&index, id, positions, self.is_minkowski()) {
            Some(curve) => Ok(curve),
            None => {
                // Distinguish "not a curve" from "curve with an undefined point".
                match index.get(&id).map(|object| &object.kind) {
                    Some(
                        ObjectKind::Line { .. }
                        | ObjectKind::Segment { .. }
                        | ObjectKind::Ray { .. }
                        | ObjectKind::Circle { .. }
                        | ObjectKind::PerpendicularBisector { .. }
                        | ObjectKind::Fold { .. }
                        | ObjectKind::FoldLayer { .. }
                        | ObjectKind::Completion { .. }
                        | ObjectKind::AngleBisector { .. }
                        | ObjectKind::CircleThroughThree { .. }
                        | ObjectKind::CircleRadius { .. }
                        | ObjectKind::CircleCompass { .. }
                        | ObjectKind::Tangent { .. }
                        | ObjectKind::TangentAt { .. }
                        | ObjectKind::LimitingParallel { .. }
                        | ObjectKind::CommonPerpendicular { .. }
                        | ObjectKind::Ellipse { .. }
                        | ObjectKind::Hyperbola { .. }
                        | ObjectKind::Parabola { .. }
                        | ObjectKind::ConicFive { .. }
                        | ObjectKind::ConicTangents { .. }
                        | ObjectKind::ConicMatrix { .. },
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

/// Upgrades an older document in place to `PROJECT_FORMAT_VERSION`, one explicit step at a time.
/// Documents newer than this build, or with no version, are rejected rather than guessed at.
fn migrate(value: &mut serde_json::Value) -> Result<(), GeometryError> {
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| GeometryError::InvalidProject("missing schema_version".into()))?;
    let mut version =
        u32::try_from(version).map_err(|_| GeometryError::UnsupportedFormatVersion(u32::MAX))?;
    if version == 0 || version > PROJECT_FORMAT_VERSION {
        return Err(GeometryError::UnsupportedFormatVersion(version));
    }
    let Some(root) = value.as_object_mut() else {
        return Err(GeometryError::InvalidProject(
            "a project must be a JSON object".into(),
        ));
    };
    while version < PROJECT_FORMAT_VERSION {
        match version {
            // v1 -> v2: adds document metadata and optional object labels; objects are unchanged.
            1 => {
                root.entry("metadata")
                    .or_insert_with(|| serde_json::json!({}));
            }
            other => return Err(GeometryError::UnsupportedFormatVersion(other)),
        }
        version += 1;
        root.insert("schema_version".into(), serde_json::json!(version));
    }
    Ok(())
}

/// `(centre, radius, start angle, sweep)`; angles in radians, sweep in `(0, 2π]`.
/// Most sides of a regular polygon made in one step.
const MAX_REGULAR_POLYGON_SIDES: u32 = 64;

pub type ArcGeometry = (Vec2, f64, f64, f64);

fn arc_of(kind: &ObjectKind, positions: &HashMap<ObjectId, Vec2>) -> Option<ArcGeometry> {
    let tau = std::f64::consts::TAU;
    match kind {
        ObjectKind::Arc { center, start, end } | ObjectKind::Sector { center, start, end } => {
            let (c, s, e) = (
                *positions.get(center)?,
                *positions.get(start)?,
                *positions.get(end)?,
            );
            let radius = c.distance(s);
            if radius <= 0.0 || e == c {
                return None;
            }
            let from = (s.y - c.y).atan2(s.x - c.x);
            let to = (e.y - c.y).atan2(e.x - c.x);
            let sweep = (to - from).rem_euclid(tau);
            Some((c, radius, from, if sweep <= 1e-12 { tau } else { sweep }))
        }
        ObjectKind::Semicircle { a, b } => {
            let (pa, pb) = (*positions.get(a)?, *positions.get(b)?);
            let center = (pa + pb) * 0.5;
            let radius = pa.distance(pb) / 2.0;
            (radius > 0.0).then(|| {
                (
                    center,
                    radius,
                    (pb.y - center.y).atan2(pb.x - center.x),
                    std::f64::consts::PI,
                )
            })
        }
        _ => None,
    }
}

/// Parameter of the point on `curve` nearest to `near`: `t` on a straight object (clamped to its
/// extent), the angle on a circle.
fn project_parameter(curve: Curve, near: Vec2) -> Option<f64> {
    let parameter = match curve {
        Curve::Straight {
            origin,
            direction,
            min,
            max,
        } => {
            let length_squared = dot(direction, direction);
            if length_squared <= 0.0 {
                return None;
            }
            (dot(near - origin, direction) / length_squared).clamp(min, max)
        }
        Curve::Circle { center, .. } => {
            let v = near - center;
            if v.length() == 0.0 {
                return None;
            }
            v.y.atan2(v.x)
        }
        Curve::Conic(c) => c.nearest_param(near),
    };
    parameter.is_finite().then_some(parameter)
}

enum Touch {
    None,
    One(Vec2),
    Two(Vec2, Vec2),
}

/// Where two neighbouring members of a family of curves meet: the envelope passes through it.
fn family_touch(a: Curve, b: Curve) -> Touch {
    match (a, b) {
        (
            Curve::Straight {
                origin: oa,
                direction: da,
                ..
            },
            Curve::Straight {
                origin: ob,
                direction: db,
                ..
            },
        ) => {
            let cross = da.x * db.y - da.y * db.x;
            if cross.abs() < 1e-12 * (da.length() * db.length()).max(1e-300) {
                return Touch::None;
            }
            let w = ob - oa;
            let t = (w.x * db.y - w.y * db.x) / cross;
            let p = oa + da * t;
            if p.x.is_finite() && p.y.is_finite() {
                Touch::One(p)
            } else {
                Touch::None
            }
        }
        (
            Curve::Circle {
                center: c0,
                radius: r0,
            },
            Curve::Circle {
                center: c1,
                radius: r1,
            },
        ) => {
            let d = (c1 - c0).length();
            if d < 1e-12 || d > r0 + r1 || d < (r0 - r1).abs() {
                return Touch::None;
            }
            let x = (d * d + r0 * r0 - r1 * r1) / (2.0 * d);
            let h2 = r0 * r0 - x * x;
            if h2 < 0.0 {
                return Touch::None;
            }
            let h = h2.sqrt();
            let e = (c1 - c0) * (1.0 / d);
            let base = c0 + e * x;
            let n = Vec2::new(-e.y, e.x);
            Touch::Two(base + n * h, base - n * h)
        }
        _ => Touch::None,
    }
}

fn ensure_distinct(ids: &[ObjectId]) -> Result<(), GeometryError> {
    let unique: BTreeSet<_> = ids.iter().collect();
    if unique.len() == ids.len() {
        Ok(())
    } else {
        Err(GeometryError::IdenticalPoints)
    }
}

fn check_label(label: &str) -> Result<(), GeometryError> {
    if label.chars().count() > MAX_LABEL_CHARS || label.chars().any(char::is_control) {
        return Err(GeometryError::InvalidProject(format!(
            "labels are at most {MAX_LABEL_CHARS} characters and may not contain control characters"
        )));
    }
    Ok(())
}

fn unit(vector: Vec2) -> Option<Vec2> {
    let length = vector.length();
    (length > 0.0 && length.is_finite()).then(|| vector * (1.0 / length))
}

/// Direction of the bisector of the angle `a`-`vertex`-`b`. For a straight angle it is perpendicular to the sides.
fn angle_bisector_direction(a: Vec2, vertex: Vec2, b: Vec2) -> Option<Vec2> {
    let u = unit(a - vertex)?;
    let v = unit(b - vertex)?;
    let sum = u + v;
    if sum.length() > 1e-9 {
        Some(sum)
    } else {
        Some(Vec2::new(-u.y, u.x))
    }
}

/// Centre and radius of the circle through three points, or `None` if they are (nearly) collinear.
fn circumcircle(a: Vec2, b: Vec2, c: Vec2) -> Option<(Vec2, f64)> {
    // Work relative to `a` for numerical stability.
    let b = b - a;
    let c = c - a;
    let d = 2.0 * cross(b, c);
    if d.abs() <= 2.0 * EPSILON * b.length() * c.length() {
        return None;
    }
    let (b2, c2) = (dot(b, b), dot(c, c));
    let ux = (c.y * b2 - b.y * c2) / d;
    let uy = (b.x * c2 - c.x * b2) / d;
    let center = a + Vec2::new(ux, uy);
    let radius = ux.hypot(uy);
    (center.is_valid() && radius.is_finite() && radius > 0.0).then_some((center, radius))
}

/// A circle or conic in its own frame, where pole and polar are read off its matrix.
struct Frame {
    matrix: euclid::Quadric,
    shape: Curve,
}

impl Frame {
    fn of(curve: Curve) -> Option<Self> {
        let matrix = match &curve {
            Curve::Circle { radius, .. } => euclid::circle_quadric(*radius),
            Curve::Conic(c) => c.quadric(),
            Curve::Straight { .. } => return None,
        };
        Some(Self {
            matrix,
            shape: curve,
        })
    }

    fn local(&self, p: Vec2) -> Vec2 {
        match &self.shape {
            Curve::Circle { center, .. } => p - *center,
            Curve::Conic(c) => c.local(p),
            Curve::Straight { .. } => p,
        }
    }

    fn world(&self, p: Vec2) -> Vec2 {
        match &self.shape {
            Curve::Circle { center, .. } => p + *center,
            Curve::Conic(c) => c.world(p),
            Curve::Straight { .. } => p,
        }
    }

    fn polar(&self, point: Vec2) -> Option<Curve> {
        let (origin, direction) = euclid::polar(&self.matrix, self.local(point))?;
        let start = self.world(origin);
        Some(Curve::Straight {
            origin: start,
            direction: self.world(origin + direction) - start,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        })
    }

    fn pole(&self, origin: Vec2, direction: Vec2) -> Option<Vec2> {
        let start = self.local(origin);
        let along = self.local(origin + direction) - start;
        euclid::pole(&self.matrix, start, along).map(|p| self.world(p))
    }
}

/// What curves are looked up in: the objects by ID, and the functions and sliders a graph is drawn from. Those are
/// parsed once, when a graph is first asked for.
struct Figure<'a> {
    document: &'a Construction,
    objects: HashMap<ObjectId, &'a GeometryObject>,
    graphs: OnceCell<Vec<(ObjectId, Option<String>, expr::Expr)>>,
    lines: RefCell<HashMap<ObjectId, Option<region::Linear>>>,
    folds: OnceCell<Vec<ObjectId>>,
    creases: RefCell<Vec<Option<origami::Crease>>>,
    /// The folded paper after each fold that is made on such paper or stays folded.
    stacks: RefCell<HashMap<ObjectId, Option<std::rc::Rc<stack::After>>>>,
}

impl<'a> Figure<'a> {
    fn of(document: &'a Construction) -> Self {
        Self {
            document,
            objects: document.objects.iter().map(|o| (o.id, o)).collect(),
            graphs: OnceCell::new(),
            lines: RefCell::default(),
            folds: OnceCell::new(),
            creases: RefCell::default(),
            stacks: RefCell::default(),
        }
    }

    /// The crease of the fold `id`. Folds are often made with the creases of older ones, so they are worked out in the
    /// order they were made in, each once. Everything older than `id` has its `positions` by then.
    fn crease(&self, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<origami::Crease> {
        let folds = self.folds.get_or_init(|| {
            let mut folds: Vec<ObjectId> = (self.document.objects.iter())
                .filter(|o| matches!(o.kind, ObjectKind::Fold { .. }))
                .map(|o| o.id)
                .collect();
            folds.sort_unstable();
            folds
        });
        let at = folds.binary_search(&id).ok()?;
        loop {
            let next = self.creases.borrow().len();
            if next > at {
                return self.creases.borrow()[at];
            }
            let found = origami::crease_of(self, folds[next], positions);
            self.creases.borrow_mut().push(found);
        }
    }

    /// The line an equation or the border of an inequality is; `None` when it is not one. The objects it names have
    /// their `positions` by the time something asks for it, being older.
    fn line(&self, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<region::Linear> {
        *self
            .lines
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| self.document.linear_of(id, positions))
    }

    fn get(&self, id: &ObjectId) -> Option<&&'a GeometryObject> {
        self.objects.get(id)
    }

    fn len(&self) -> usize {
        self.objects.len()
    }

    /// Whether `id` is the graph of a function.
    fn is_graph(&self, id: ObjectId) -> bool {
        self.get(&id)
            .is_some_and(|o| matches!(o.kind, ObjectKind::Function { .. }))
    }

    /// Asks the function `id` something: its formula, with the values of the sliders and of the functions before it.
    /// `None` when `id` is not a function.
    fn graph<T>(&self, id: ObjectId, ask: impl FnOnce(&expr::Expr, &expr::Env) -> T) -> Option<T> {
        let graphs = self.graphs.get_or_init(|| self.document.graphs());
        let at = graphs.iter().position(|(of, ..)| *of == id)?;
        let earlier: Vec<(&str, &expr::Expr)> = graphs[..at]
            .iter()
            .filter_map(|(_, name, body)| Some((name.as_deref()?, body)))
            .collect();
        let env = expr::Env {
            y: 0.0,
            params: self.document.slider_values(),
            functions: earlier.into_iter().collect(),
        };
        Some(ask(&graphs[at].2, &env))
    }

    /// The point of the graph of the function `id` over `x`; `None` where it is not defined.
    fn graph_point(&self, id: ObjectId, x: f64) -> Option<Vec2> {
        let y = self.graph(id, |f, env| f.eval_in(x, env))?;
        Some(Vec2::new(x, y)).filter(|p| p.is_valid())
    }

    /// Where the graph of the function `id` comes nearest to `near`.
    ///
    /// A point of the graph at distance `d` bounds the search: anything nearer lies within `d` of `near.x`. So every
    /// round looks along that stretch, closest together around `near.x`, and shrinks it to the best place found.
    fn nearest_on_graph(&self, id: ObjectId, near: Vec2) -> Option<f64> {
        const PLACES: i32 = 200;
        const ROUNDS: usize = 12;
        self.graph(id, |f, env| {
            let program = f.compile(env);
            let mut scratch = expr::Scratch::default();
            let mut away = |x: f64| {
                let y = match &program {
                    Some(p) => p.eval(x, 0.0, &mut scratch),
                    None => f.eval_in(x, env),
                };
                let d = (x - near.x).hypot(y - near.y);
                if Vec2::new(x, y).is_valid() {
                    d
                } else {
                    f64::INFINITY
                }
            };
            let mut best = (away(near.x), near.x);
            // Not defined under the pointer: look further and further away for somewhere that is.
            let mut reach = 1.0;
            while best.0.is_infinite() {
                if reach > MAX_ABS_COORDINATE {
                    return None;
                }
                for i in -PLACES..=PLACES {
                    let x = near.x + reach * f64::from(i) / f64::from(PLACES);
                    let d = away(x);
                    if d < best.0 {
                        best = (d, x);
                    }
                }
                reach *= 4.0;
            }
            let mut step = 0.0;
            for _ in 0..ROUNDS {
                let reach = best.0;
                if reach == 0.0 {
                    break;
                }
                let offset = |i: i32| reach * (f64::from(i) / f64::from(PLACES)).powi(3);
                for i in -PLACES..=PLACES {
                    let x = near.x + offset(i);
                    let d = away(x);
                    if d < best.0 {
                        best = (d, x);
                    }
                }
                // The gap between the places looked at, around the best one.
                step = (1..=PLACES)
                    .find(|i| offset(*i) >= (best.1 - near.x).abs())
                    .map_or(reach, |i| offset(i + 1) - offset(i - 1));
                if best.0 > reach / 2.0 {
                    break;
                }
            }
            // Closes in on it from both sides; where the graph ends, on its end.
            for _ in 0..60 {
                step /= 2.0;
                for x in [best.1 - step, best.1 + step] {
                    let d = away(x);
                    if d < best.0 {
                        best = (d, x);
                    }
                }
            }
            // A round number that is as near is meant: the corner of |x| is at 0, not at 1e-17.
            let round = (best.1 / PARAMETER_TOLERANCE).round() * PARAMETER_TOLERANCE;
            let slack = PARAMETER_TOLERANCE * best.0.max(1.0);
            Some(if away(round) <= best.0 + slack {
                round
            } else {
                best.1
            })
        })?
    }
}

/// A crease from one end to the other.
fn crease_in([from, to]: [Vec2; 2]) -> Option<Curve> {
    Some(Curve::Straight {
        origin: from,
        direction: to - from,
        min: 0.0,
        max: 1.0,
    })
}

fn curve_of(
    index: &Figure,
    id: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
    mink: bool,
) -> Option<Curve> {
    if mink {
        if let Some(found) = minkowski::curve(&index.get(&id)?.kind, positions) {
            return found;
        }
    }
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
        ObjectKind::PaperEdge { index: side } => {
            let (origin, end) = index.document.paper_side(*side)?;
            Some(Curve::Straight {
                origin,
                direction: end - origin,
                min: 0.0,
                max: 1.0,
            })
        }
        ObjectKind::PaperRim => {
            let (center, radius) = index.document.paper_rim()?;
            Some(Curve::Circle { center, radius })
        }
        ObjectKind::Fold {
            folded: Some(folded),
            ..
        } => crease_in(index.mark(id, folded.layer, positions)?),
        ObjectKind::FoldLayer { fold, layer } => crease_in(index.mark(*fold, *layer, positions)?),
        ObjectKind::Fold { .. } => {
            let crease = index.crease(id, positions)?;
            Some(Curve::Straight {
                origin: crease.foot(Vec2::ZERO),
                direction: crease.along(),
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::Completion {
            point,
            creases,
            gap,
        } => {
            let origin = *positions.get(point)?;
            let lines =
                (creases.iter()).map(|(id, back)| match curve_of(index, *id, positions, mink)? {
                    Curve::Straight { direction, .. } => {
                        Some(direction * if *back { -1.0 } else { 1.0 })
                    }
                    _ => None,
                });
            Some(Curve::Straight {
                origin,
                direction: pattern::completion(&lines.collect::<Option<Vec<_>>>()?, *gap)?,
                min: 0.0,
                max: f64::INFINITY,
            })
        }
        ObjectKind::Implicit { .. } => {
            let (origin, direction) = region::border(index.line(id, positions)?)?;
            Some(Curve::Straight {
                origin,
                direction,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::NullLine { through, .. } => Some(Curve::Straight {
            origin: *positions.get(through)?,
            direction: straight_direction(index, id, positions, mink)?,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        }),
        ObjectKind::Perpendicular { through, .. } | ObjectKind::Parallel { through, .. } => {
            let direction = straight_direction(index, id, positions, mink)?;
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
        ObjectKind::CircleCompass { center, a, b } => {
            let radius = positions.get(a)?.distance(*positions.get(b)?);
            let center = *positions.get(center)?;
            (radius > 0.0).then_some(Curve::Circle { center, radius })
        }
        ObjectKind::CircleRadius { center, radius } => Some(Curve::Circle {
            center: *positions.get(center)?,
            radius: *radius,
        }),
        ObjectKind::Ellipse { f1, f2, through } => conic::Conic::ellipse(
            *positions.get(f1)?,
            *positions.get(f2)?,
            *positions.get(through)?,
        )
        .map(Curve::Conic),
        ObjectKind::Hyperbola { f1, f2, through } => conic::Conic::hyperbola(
            *positions.get(f1)?,
            *positions.get(f2)?,
            *positions.get(through)?,
        )
        .map(Curve::Conic),
        ObjectKind::Parabola { focus, directrix } => {
            let (origin, direction) = match curve_of(index, *directrix, positions, mink)? {
                Curve::Straight {
                    origin, direction, ..
                } => (origin, direction),
                _ => return None,
            };
            conic::Conic::parabola(*positions.get(focus)?, origin, origin + direction)
                .map(Curve::Conic)
        }
        ObjectKind::ConicFive { points } => {
            let pts: Option<Vec<Vec2>> = points.iter().map(|p| positions.get(p).copied()).collect();
            conic::Conic::through_points(&pts?).map(Curve::Conic)
        }
        ObjectKind::ConicMatrix { coefficients } => {
            conic::Conic::from_coefficients(*coefficients).map(Curve::Conic)
        }
        ObjectKind::ConicPolar { point, conic } => {
            Frame::of(curve_of(index, *conic, positions, mink)?)?.polar(*positions.get(point)?)
        }
        ObjectKind::TangentAt { point } => {
            let (origin, direction) = tangent_at(index, *point, positions, mink)?;
            Some(Curve::Straight {
                origin,
                direction,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::Tangent {
            point,
            circle,
            index: which,
        } => {
            let origin = *positions.get(point)?;
            let Curve::Circle { center, radius } = curve_of(index, *circle, positions, mink)?
            else {
                return None;
            };
            let direction = tangent_direction(origin, center, radius, *which)?;
            Some(Curve::Straight {
                origin,
                direction,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::PerpendicularBisector { a, b } => {
            let (pa, pb) = (*positions.get(a)?, *positions.get(b)?);
            let direction = bisector_direction(pa, pb)?;
            Some(Curve::Straight {
                origin: (pa + pb) * 0.5,
                direction,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::AngleBisector { a, vertex, b } => {
            let origin = *positions.get(vertex)?;
            let direction =
                angle_bisector_direction(*positions.get(a)?, origin, *positions.get(b)?)?;
            Some(Curve::Straight {
                origin,
                direction,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            })
        }
        ObjectKind::CircleThroughThree { a, b, c } => {
            let (center, radius) =
                circumcircle(*positions.get(a)?, *positions.get(b)?, *positions.get(c)?)?;
            Some(Curve::Circle { center, radius })
        }
        _ => None,
    }
}

/// Direction from `point` to the chosen touching point of the circle. For a point on the circle the
/// tangent is perpendicular to the radius (only index 0); inside the circle there is none.
fn tangent_direction(point: Vec2, center: Vec2, radius: f64, which: u8) -> Option<Vec2> {
    let v = point - center;
    let d = v.length();
    let slack = EPSILON * radius.max(d) * 1e3;
    if d < radius - slack {
        return None;
    }
    if d <= radius + slack {
        return (which == 0).then(|| Vec2::new(-v.y, v.x));
    }
    let along = radius * radius / (d * d);
    let across = radius * (d * d - radius * radius).sqrt() / (d * d);
    let sign = if which == 0 { 1.0 } else { -1.0 };
    let touch = center + v * along + Vec2::new(-v.y, v.x) * (across * sign);
    let direction = touch - point;
    (direction.length() > 0.0).then_some(direction)
}

/// Direction of the perpendicular bisector of the segment `a`-`b`.
fn bisector_direction(a: Vec2, b: Vec2) -> Option<Vec2> {
    let d = b - a;
    (d.length() > 0.0).then(|| Vec2::new(-d.y, d.x))
}

/// Direction of a straight object. Derived lines follow their reference chain
/// iteratively (a perpendicular turns the direction by 90 degrees), so long
/// chains cannot overflow the stack.
fn straight_direction(
    index: &Figure,
    start: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
    mink: bool,
) -> Option<Vec2> {
    // Turns a direction by the perpendiculars met on the way to it.
    let rotate = |direction: Vec2, turns: u32| {
        if mink && turns > 0 {
            let across = minkowski::perpendicular(direction)?;
            Some(if turns % 2 == 1 { across } else { direction })
        } else {
            rotate(direction, turns)
        }
    };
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
            ObjectKind::NullLine { index: which, .. } => {
                let rise = if *which == 0 { 1.0 } else { -1.0 };
                return rotate(Vec2::new(1.0, rise), quarter_turns);
            }
            ObjectKind::PerpendicularBisector { a, b } => {
                let (a, b) = (*positions.get(a)?, *positions.get(b)?);
                let across = if mink {
                    minkowski::perpendicular(b - a)
                } else {
                    bisector_direction(a, b)
                };
                return rotate(across?, quarter_turns);
            }
            ObjectKind::AngleBisector { a, vertex, b } => {
                let (a, v, b) = (
                    *positions.get(a)?,
                    *positions.get(vertex)?,
                    *positions.get(b)?,
                );
                let between = if mink {
                    minkowski::bisector(a - v, b - v)
                } else {
                    angle_bisector_direction(a, v, b)
                };
                return rotate(between?, quarter_turns);
            }
            ObjectKind::Tangent {
                point,
                circle,
                index: which,
            } => {
                let Curve::Circle { center, radius } = curve_of(index, *circle, positions, mink)?
                else {
                    return None;
                };
                return rotate(
                    tangent_direction(*positions.get(point)?, center, radius, *which)?,
                    quarter_turns,
                );
            }
            ObjectKind::TangentAt { point } => {
                return rotate(tangent_at(index, *point, positions, mink)?.1, quarter_turns);
            }
            ObjectKind::PaperEdge { index: side } => {
                let (start, end) = index.document.paper_side(*side)?;
                return rotate(end - start, quarter_turns);
            }
            ObjectKind::Fold { folded: None, .. } => {
                return rotate(index.crease(id, positions)?.along(), quarter_turns);
            }
            ObjectKind::Fold { .. }
            | ObjectKind::FoldLayer { .. }
            | ObjectKind::Completion { .. } => {
                let Some(Curve::Straight { direction, .. }) = curve_of(index, id, positions, mink)
                else {
                    return None;
                };
                return rotate(direction, quarter_turns);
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

/// Where a tangent at the point on a curve or graph touches, and its direction.
fn tangent_at(
    index: &Figure,
    point: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
    mink: bool,
) -> Option<(Vec2, Vec2)> {
    let ObjectKind::PointOn {
        curve, parameter, ..
    } = &index.get(&point)?.kind
    else {
        return None;
    };
    let origin = *positions.get(&point)?;
    if index.is_graph(*curve) {
        let slope = index.graph(*curve, |f, env| derivative::slope(f, *parameter, env))??;
        return Some((origin, Vec2::new(1.0, slope)));
    }
    let direction = match curve_of(index, *curve, positions, mink)? {
        Curve::Conic(c) => c.tangent(*parameter),
        Curve::Circle { .. } => {
            let v = origin
                - match curve_of(index, *curve, positions, mink)? {
                    Curve::Circle { center, .. } => center,
                    _ => return None,
                };
            Vec2::new(-v.y, v.x)
        }
        Curve::Straight { .. } => return None,
    };
    (direction.length() > 0.0).then_some((origin, direction))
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
    fn a_centre_follows_its_circle_or_conic_and_an_offset_its_point() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(1.0, 2.0)).unwrap();
        let q = c.add_point(Vec2::new(4.0, 6.0)).unwrap();
        let circle = c.add_circle(o, q).unwrap();
        let centre = c.add_center(circle).unwrap();
        assert_eq!(c.positions()[&centre], Vec2::new(1.0, 2.0));
        c.move_point(o, Vec2::new(-2.0, 0.5)).unwrap();
        assert_eq!(c.positions()[&centre], Vec2::new(-2.0, 0.5));
        // An ellipse is centred between its foci; a parabola and a line have no centre.
        let (f1, f2, t) = (
            c.add_point(Vec2::new(-3.0, 0.0)).unwrap(),
            c.add_point(Vec2::new(3.0, 0.0)).unwrap(),
            c.add_point(Vec2::new(0.0, 4.0)).unwrap(),
        );
        let ellipse = c.add_ellipse(f1, f2, t).unwrap();
        let middle = c.add_center(ellipse).unwrap();
        assert!((c.positions()[&middle] - Vec2::new(0.0, 0.0)).length() < 1e-9);
        let line = c.add_line(f1, f2).unwrap();
        assert!(c.add_center(line).is_err());
        let parabola = c.add_parabola(t, line).unwrap();
        assert!(c.add_center(parabola).is_err());
        // A point at distance 5 and 30 degrees from f1 comes back after saving.
        let far = c.add_offset(f1, 5.0, 30.0).unwrap();
        let p = c.positions()[&far];
        assert!((p - Vec2::new(-3.0 + 5.0 * 0.866_025_403_784_438_6, 2.5)).length() < 1e-9);
        c.add_segment(f1, far).unwrap();
        assert!(c.add_offset(f1, f64::NAN, 0.0).is_err());
        assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        // Hyperbolic: the centre of a circle is its hyperbolic centre.
        let mut h = Construction::new_hyperbolic();
        let (m, n) = (
            h.add_point(Vec2::new(0.2, 0.1)).unwrap(),
            h.add_point(Vec2::new(0.5, 0.3)).unwrap(),
        );
        let ring = h.add_circle(m, n).unwrap();
        let hc = h.add_center(ring).unwrap();
        assert!((h.positions()[&hc] - Vec2::new(0.2, 0.1)).length() < 1e-9);
        assert!(h.add_offset(m, 0.1, 0.0).is_ok());
        // A projective plane has no lengths to give.
        assert!(Construction::new_projective()
            .add_offset(ObjectId(1), 0.1, 0.0)
            .is_err());
    }

    #[test]
    fn a_point_at_a_given_distance_turns_about_its_start_and_keeps_the_length() {
        let mut c = Construction::new();
        let start = c.add_point(Vec2::new(1.0, 1.0)).unwrap();
        let end = c.add_offset(start, 3.0, 0.0).unwrap();
        c.add_segment(start, end).unwrap();
        let before = c.clone();
        let mut history = history::History::new();
        history.begin_gesture();
        history
            .move_point(&mut c, end, Vec2::new(1.0, 9.0))
            .unwrap();
        assert!(c.positions()[&end].distance(Vec2::new(1.0, 4.0)) < 1e-9);
        // Dragging the start carries the whole segment along.
        history.begin_gesture();
        history
            .move_point(&mut c, start, Vec2::new(-2.0, 0.0))
            .unwrap();
        assert!(c.positions()[&end].distance(Vec2::new(-2.0, 3.0)) < 1e-9);
        assert!(history.undo(&mut c));
        assert!(history.undo(&mut c));
        assert!(c.positions()[&end].distance(before.positions()[&end]) < 1e-9);
        // Onto the start there is no direction: the point stays where it pointed.
        c.move_point(end, Vec2::new(1.0, 1.0)).unwrap();
        assert!(c.positions()[&end].distance(Vec2::new(4.0, 1.0)) < 1e-9);
    }

    #[test]
    fn a_point_at_a_given_distance_keeps_its_length_in_the_curved_planes() {
        let angle = |c: &Construction, a: ObjectId, b: ObjectId| {
            let at = c.positions();
            constraints::engine_distance(c.geometry.family, at[&a], at[&b]).unwrap()
        };
        for family in [
            geometry::GeometryFamily::Hyperbolic,
            geometry::GeometryFamily::Spherical,
            geometry::GeometryFamily::Elliptic,
        ] {
            let mut c = Construction::new();
            c.geometry = geometry::GeometryConfig::new(family);
            let start = c.add_point(Vec2::new(0.2, -0.1)).unwrap();
            let end = c.add_offset(start, 0.7, 30.0).unwrap();
            c.add_segment(start, end).unwrap();
            assert!((angle(&c, start, end) - 0.7).abs() < 1e-9, "{family:?}");
            // The way it leaves is the plane direction asked for: a small step is along it.
            let near = c.add_offset(start, 1e-6, 30.0).unwrap();
            let (s, n) = (c.positions()[&start], c.positions()[&near]);
            let heading = (n.y - s.y).atan2(n.x - s.x).to_degrees();
            assert!((heading - 30.0).abs() < 1e-3, "{family:?}: {heading}");
            // Dragging the end turns it about the start, towards where it is dragged, and keeps the length.
            let target = Vec2::new(-0.1, 0.35);
            c.move_point(end, target).unwrap();
            assert!((angle(&c, start, end) - 0.7).abs() < 1e-9, "{family:?}");
            let heading = c.heading_degrees(s, target).unwrap();
            let Some(ObjectKind::Offset { degrees, .. }) = c.get(end).map(|o| o.kind.clone())
            else {
                panic!("an offset")
            };
            assert!((degrees - heading).abs() < 1e-9, "{family:?}");
            // Dragging the start carries it along, at the same length and heading.
            c.move_point(start, Vec2::new(0.1, 0.2)).unwrap();
            assert!((angle(&c, start, end) - 0.7).abs() < 1e-9, "{family:?}");
            let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(back, c);
        }
    }

    #[test]
    fn the_centres_of_a_triangle_are_where_they_should_be_in_the_curved_planes() {
        use constraints::{engine_distance, Constraint, System};
        for family in [
            geometry::GeometryFamily::Hyperbolic,
            geometry::GeometryFamily::Spherical,
            geometry::GeometryFamily::Elliptic,
        ] {
            let mut c = Construction::new();
            c.geometry = geometry::GeometryConfig::new(family);
            let corners = [
                c.add_point(Vec2::new(-0.3, -0.2)).unwrap(),
                c.add_point(Vec2::new(0.35, -0.15)).unwrap(),
                c.add_point(Vec2::new(0.05, 0.3)).unwrap(),
            ];
            let [a, b, d] = corners;
            let mut centre =
                |kind: euclid::CentreKind| c.add_triangle_centre(a, b, d, kind).unwrap();
            let (g, o, i, h) = (
                centre(euclid::CentreKind::Centroid),
                centre(euclid::CentreKind::Circumcentre),
                centre(euclid::CentreKind::Incentre),
                centre(euclid::CentreKind::Orthocentre),
            );
            let mid = c.add_midpoint(b, d).unwrap();
            let at = c.positions();
            let dist = |p: ObjectId, q: ObjectId| engine_distance(family, at[&p], at[&q]).unwrap();
            // The centroid is on the median: the two parts add up to the whole.
            assert!(
                (dist(a, g) + dist(g, mid) - dist(a, mid)).abs() < 1e-9,
                "{family:?} centroid"
            );
            // The circumcentre is as far from each corner.
            assert!(
                (dist(o, a) - dist(o, b)).abs() < 1e-9,
                "{family:?} circumcentre"
            );
            assert!(
                (dist(o, a) - dist(o, d)).abs() < 1e-9,
                "{family:?} circumcentre"
            );
            // The orthocentre is on the altitudes.
            for (from, side) in [(a, (b, d)), (b, (a, d)), (d, (a, b))] {
                let altitude = Constraint::Perpendicular {
                    a: from,
                    b: h,
                    c: side.0,
                    d: side.1,
                };
                assert!(
                    System::new(&c, vec![altitude]).residual(0) < 1e-8,
                    "{family:?} orthocentre"
                );
            }
            // The incentre is as far from the three sides: the perpendicular to each meets it at a foot.
            let mut reach = Vec::new();
            for (p, q) in [(a, b), (b, d), (a, d)] {
                let side = c.add_line(p, q).unwrap();
                let drop = c.add_perpendicular(i, side).unwrap();
                let made: Vec<ObjectId> = (0..2)
                    .filter_map(|index| c.add_intersection(side, drop, index).ok())
                    .collect();
                let at = c.positions();
                let feet: Vec<f64> = made
                    .iter()
                    .map(|foot| engine_distance(family, at[&i], at[foot]).unwrap())
                    .collect();
                reach.push(feet.into_iter().fold(f64::INFINITY, f64::min));
            }
            assert!(
                (reach[0] - reach[1]).abs() < 1e-8,
                "{family:?} incentre {reach:?}"
            );
            assert!(
                (reach[0] - reach[2]).abs() < 1e-8,
                "{family:?} incentre {reach:?}"
            );
        }
    }

    #[test]
    fn a_text_can_be_written_in_the_curved_planes_and_follows_its_point() {
        for family in [
            geometry::GeometryFamily::Hyperbolic,
            geometry::GeometryFamily::Spherical,
            geometry::GeometryFamily::Elliptic,
        ] {
            let mut c = Construction::new();
            c.geometry = geometry::GeometryConfig::new(family);
            let p = c.add_point(Vec2::new(0.1, 0.2)).unwrap();
            let free = c.add_text("here", Vec2::new(-0.2, 0.1), None).unwrap();
            let tied = c.add_text("near", Vec2::new(0.05, 0.05), Some(p)).unwrap();
            assert_eq!(
                c.text_positions()[&free],
                Vec2::new(-0.2, 0.1),
                "{family:?}"
            );
            assert!(c.text_positions()[&tied].distance(Vec2::new(0.15, 0.25)) < 1e-9);
            c.move_point(p, Vec2::new(0.3, 0.1)).unwrap();
            assert!(c.text_positions()[&tied].distance(Vec2::new(0.35, 0.15)) < 1e-9);
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        }
    }

    #[test]
    fn a_regular_polygon_has_equal_sides_and_follows_its_first_side() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let before = c.objects.len();
        let polygon = c.add_regular_polygon(a, b, 5).unwrap();
        assert_eq!(c.objects.len(), before + 4);
        let ObjectKind::Polygon { vertices } = c.get(polygon).unwrap().kind.clone() else {
            panic!("not a polygon")
        };
        let positions = c.positions();
        for i in 0..5 {
            let (p, q) = (positions[&vertices[i]], positions[&vertices[(i + 1) % 5]]);
            assert!((p.distance(q) - 2.0).abs() < 1e-9);
        }
        // Anticlockwise: the third corner is above the first side.
        assert!(positions[&vertices[2]].y > 0.0);
        c.move_point(b, Vec2::new(0.0, 3.0)).unwrap();
        let moved = c.positions();
        assert!((moved[&vertices[2]].distance(moved[&vertices[3]]) - 3.0).abs() < 1e-9);
        // Too few or too many sides, and the same point twice, make nothing.
        let count = c.objects.len();
        assert!(c.add_regular_polygon(a, b, 2).is_err());
        assert!(c.add_regular_polygon(a, b, 65).is_err());
        assert!(c.add_regular_polygon(a, a, 5).is_err());
        assert_eq!(c.objects.len(), count);
    }

    #[test]
    fn locus_and_envelope_follow_the_moving_point() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let r = c.add_point(Vec2::new(5.0, 0.0)).unwrap();
        let circle = c.add_circle(o, r).unwrap();
        let d = c.add_point_on(circle, Vec2::new(0.0, 5.0)).unwrap();
        let f = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        // The midpoint of a fixed point and the moving one runs on a circle of half the radius.
        let m = c.add_midpoint(f, d).unwrap();
        let locus = c.add_locus(m, d).unwrap();
        // The perpendicular bisector of F and D envelops the ellipse with foci O, F and major axis 5.
        let bisector = c.add_perpendicular_bisector(f, d).unwrap();
        let envelope = c.add_envelope(bisector, d).unwrap();
        let shapes = c.conic_geometries();
        let run = &shapes[&locus];
        assert!(run.len() > 200);
        for p in run.iter().filter(|p| p.x.is_finite()) {
            let centre = Vec2::new(1.0, 0.0);
            assert!(((*p - centre).length() - 2.5).abs() < 1e-9);
        }
        let run = &shapes[&envelope];
        let points: Vec<_> = run.iter().filter(|p| p.x.is_finite()).collect();
        assert!(points.len() > 200);
        for p in points {
            let sum = (*p - Vec2::new(0.0, 0.0)).length() + (*p - Vec2::new(2.0, 0.0)).length();
            assert!((sum - 5.0).abs() < 0.02, "sum of distances {sum}");
        }
        // Deleting the moving point removes both.
        assert!(c.add_locus(d, d).is_err());
    }

    #[test]
    fn an_inner_angle_never_passes_half_a_turn_and_its_arc_number_and_name_agree() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let p = c.add_point(Vec2::new(1.0, -3.0)).unwrap();
        for (id, name) in [(a, "A"), (b, "B"), (p, "C")] {
            c.set_label(id, Some(name.into())).unwrap();
        }
        let angle = c.add_angle(b, a, p).unwrap();
        c.set_label(angle, Some("α".into())).unwrap();
        let text = c
            .add_text("{∠BAC:1} {α:1}", Vec2::new(0.0, 1.0), None)
            .unwrap();
        let size = |c: &Construction| c.view_angles(c.view_map())[0].4.to_degrees();
        let said = |c: &Construction| c.live_texts()[&text].shown.clone();
        assert!((size(&c) - 288.434_949).abs() < 1e-5);
        assert_eq!(said(&c), "71.6° 288.4°");
        // As older files have it, and written back as it was.
        assert!(!c.to_json().unwrap().contains("inner"));
        c.set_angle_inner(angle, true).unwrap();
        assert!((size(&c) - 71.565_051).abs() < 1e-5);
        assert_eq!(said(&c), "71.6° 71.6°");
        let (_, _, first, sweep, _) = c.view_angles(c.view_map())[0];
        assert!((first.to_degrees() + 71.565_051).abs() < 1e-5 && sweep > 0.0);
        assert!(
            crate::export::to_svg(&c, &crate::export::ExportOptions::default())
                .unwrap()
                .contains("71.6°")
        );
        let read = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert!(matches!(
            read.get(angle).unwrap().kind,
            ObjectKind::Angle { inner: true, .. }
        ));
        // Once round: from nothing to half a turn and back, without a jump.
        let mut before = 0.0;
        for step in 0..=720 {
            let turn = f64::from(step) * 0.5;
            let (y, x) = turn.to_radians().sin_cos();
            c.move_point(p, Vec2::new(3.0 * x, 3.0 * y)).unwrap();
            let now = size(&c);
            assert!((now - turn.min(360.0 - turn)).abs() < 1e-9, "{turn}: {now}");
            assert!((now - before).abs() < 0.5 + 1e-9);
            before = now;
        }
    }

    #[test]
    fn an_inner_angle_is_the_smaller_one_in_every_geometry() {
        use crate::geometry::{GeometryConfig, GeometryFamily as F};
        for family in [
            F::Euclidean,
            F::Hyperbolic,
            F::Spherical,
            F::Elliptic,
            F::Torus,
            F::Mobius,
            F::KleinBottle,
            F::Riemannian,
            F::Inversive,
            F::Polyhedral,
            F::Minkowski,
            F::CayleyKlein,
        ] {
            let mut c = Construction::new();
            c.geometry = GeometryConfig::new(family);
            let v = c.add_point(Vec2::new(0.05, 0.02)).unwrap();
            let a = c.add_point(Vec2::new(0.35, 0.04)).unwrap();
            let b = c.add_point(Vec2::new(0.25, -0.03)).unwrap();
            let angle = c.add_angle(a, v, b).unwrap();
            let shape = |c: &Construction| c.view_angles(c.view_map())[0];
            let around = shape(&c);
            c.set_angle_inner(angle, true).unwrap();
            let inner = shape(&c);
            assert!(inner.3 <= std::f64::consts::PI, "{family:?}: {inner:?}");
            if matches!(family, F::Minkowski | F::CayleyKlein) {
                // Their angles were never more than half a turn.
                assert_eq!(around, inner);
                continue;
            }
            assert!(
                (around.4 + inner.4 - 2.0 * std::f64::consts::PI).abs() < 1e-9,
                "{family:?}"
            );
            assert!(
                (around.2 + around.3 - inner.2)
                    .rem_euclid(2.0 * std::f64::consts::PI)
                    .cos()
                    > 1.0 - 1e-12
            );
        }
    }

    #[test]
    fn angles_need_three_distinct_points_and_follow_deletion() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let v = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let angle = c.add_angle(a, v, b).unwrap();
        assert!(c.add_angle(a, v, a).is_err());
        assert!(c.add_angle(a, a, b).is_err());
        let removed = c.remove_object(v).unwrap();
        assert!(removed.contains(&angle));
        let json = c.to_json().unwrap();
        assert!(Construction::from_json(&json).is_ok());
    }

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
    fn a_figure_whose_points_have_come_together_opens_again() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        c.add_segment(a, b).unwrap();
        c.add_circle(a, b).unwrap();
        c.add_perpendicular_bisector(a, b).unwrap();
        c.move_point(b, Vec2::new(0.0, 0.0)).unwrap();
        assert!(c.straight_geometries().is_empty());
        let json = c.to_json().unwrap();
        let mut back = Construction::from_json(&json).unwrap();
        assert_eq!(back.to_json().unwrap(), json);
        back.move_point(b, Vec2::new(1.0, 1.0)).unwrap();
        assert!(back.straight_geometries().contains_key(&line));
        // One point used twice is still a mistake.
        let twice = json.replace(&format!("\"end\": {}", b.0), &format!("\"end\": {}", a.0));
        assert_ne!(twice, json);
        assert!(Construction::from_json(&twice).is_err());
    }

    fn slider(name: &str, value: f64) -> Parameter {
        Parameter {
            name: name.into(),
            value,
            min: -5.0,
            max: 5.0,
            step: None,
        }
    }

    #[test]
    fn a_point_on_a_graph_runs_along_it_and_follows_the_sliders() {
        let mut c = Construction::new();
        c.set_parameter(slider("k", 1.0)).unwrap();
        let f = c.add_function("k x^2").unwrap();
        let p = c.add_point_on(f, Vec2::new(2.0, 4.0)).unwrap();
        let at = |c: &Construction| c.point_position(p);
        assert_eq!(at(&c), Some(Vec2::new(2.0, 4.0)));
        // The nearest place, not the one straight above or below.
        c.move_point(p, Vec2::new(0.0, 2.0)).unwrap();
        let q = at(&c).unwrap();
        assert!((q.x.abs() - 1.5f64.sqrt()).abs() < 1e-6, "{q:?}");
        c.move_point(p, Vec2::new(1.0, 1.0)).unwrap();
        c.set_parameter(slider("k", 3.0)).unwrap();
        assert_eq!(at(&c), Some(Vec2::new(1.0, 3.0)));
        let json = c.to_json().unwrap();
        assert_eq!(
            Construction::from_json(&json).unwrap().positions(),
            c.positions()
        );
    }

    #[test]
    fn a_dragged_point_stays_on_the_graph_however_steep_or_broken_it_is() {
        for (source, near, x) in [
            // Far above the graph where the pointer is, close to it a little further on.
            ("e^x", Vec2::new(10.0, 0.0), None),
            // Not defined under the pointer: the point stops at the end.
            ("sqrt(x)", Vec2::new(-3.0, 0.0), Some(0.0)),
            ("ln(x)", Vec2::new(-2.0, -1.0), None),
            ("if(x > 100, 1)", Vec2::new(0.0, 0.0), Some(100.0)),
            // The corner is hit exactly.
            ("abs(x)", Vec2::new(0.1, -0.5), Some(0.0)),
            ("abs(x - 1.3)", Vec2::new(1.3, -2.0), Some(1.3)),
        ] {
            let mut c = Construction::new();
            let f = c.add_function(source).unwrap();
            let p = c.add_point_on(f, near).unwrap();
            let at = c.point_position(p).unwrap();
            if let Some(x) = x {
                assert!((at.x - x).abs() < 1e-6, "{source}: {at:?}");
            }
            // Nothing on the graph is nearer.
            let best = c
                .function_samples(f, near.x - 20.0, near.x + 20.0, 20_000)
                .unwrap()
                .into_iter()
                .filter(|(_, y)| y.is_finite())
                .map(|(x, y)| Vec2::new(x, y).distance(near))
                .fold(f64::INFINITY, f64::min);
            assert!(at.distance(near) <= best + 1e-9, "{source}: {at:?}");
        }
    }

    #[test]
    fn a_tangent_to_a_graph_follows_its_point_and_is_missing_at_a_corner() {
        let mut c = Construction::new();
        c.set_parameter(slider("k", 1.0)).unwrap();
        let f = c.add_function("k abs(x)").unwrap();
        let p = c.add_point_on(f, Vec2::new(1.0, 1.0)).unwrap();
        let tangent = c.add_tangent_at(p).unwrap();
        let slope = |c: &Construction| {
            c.straight_geometries()
                .get(&tangent)
                .map(|s| s.direction.y / s.direction.x)
        };
        assert_eq!(slope(&c), Some(1.0));
        c.move_point(p, Vec2::new(-2.0, 2.0)).unwrap();
        assert_eq!(slope(&c), Some(-1.0));
        c.move_point(p, Vec2::new(0.0, 0.0)).unwrap();
        assert_eq!(c.point_position(p), Some(Vec2::new(0.0, 0.0)));
        assert_eq!(slope(&c), None);
        assert!(c.add_tangent_at(p).is_err());
        // The file is kept, and with k = 0 the graph is a line and has its tangent again.
        let mut c = Construction::from_json(&c.to_json().unwrap()).unwrap();
        c.set_parameter(slider("k", 0.0)).unwrap();
        assert_eq!(slope(&c), Some(0.0));
    }

    #[test]
    fn a_secant_turns_into_the_tangent() {
        let mut c = Construction::new();
        let f = c.add_function("x^2").unwrap();
        let a = c.add_point_on(f, Vec2::new(1.0, 1.0)).unwrap();
        let b = c.add_point_on(f, Vec2::new(2.0, 4.0)).unwrap();
        let secant = c.add_line(a, b).unwrap();
        let tangent = c.add_tangent_at(a).unwrap();
        let slope = |c: &Construction, id| {
            c.straight_geometries()
                .get(&id)
                .map(|s| s.direction.y / s.direction.x)
        };
        for x in [2.0, 1.5, 1.1, 1.001] {
            c.move_point(b, Vec2::new(x, x * x)).unwrap();
            assert!((slope(&c, secant).unwrap() - (1.0 + x)).abs() < 1e-6);
        }
        // Together they define no line; the tangent is still there.
        c.move_point(b, Vec2::new(1.0, 1.0)).unwrap();
        assert_eq!(slope(&c, secant), None);
        assert_eq!(slope(&c, tangent), Some(2.0));
    }

    #[test]
    fn a_point_leaves_and_comes_back_with_the_graph() {
        let mut c = Construction::new();
        c.set_parameter(slider("k", 4.0)).unwrap();
        let f = c.add_function("sqrt(k - x)").unwrap();
        let p = c.add_point_on(f, Vec2::new(0.0, 2.0)).unwrap();
        let far = c.add_point(Vec2::new(3.0, 3.0)).unwrap();
        let s = c.add_segment(p, far).unwrap();
        c.set_parameter(slider("k", -1.0)).unwrap();
        assert_eq!(c.point_position(p), None);
        assert!(!c.straight_geometries().contains_key(&s));
        c.set_parameter(slider("k", 1.0)).unwrap();
        assert_eq!(c.point_position(p), Some(Vec2::new(0.0, 1.0)));
    }

    #[test]
    fn a_locus_is_traced_along_a_graph() {
        let mut c = Construction::new();
        let f = c.add_function("x^2").unwrap();
        let p = c.add_point_on(f, Vec2::new(0.0, 0.0)).unwrap();
        let o = c.add_point(Vec2::new(0.0, 2.0)).unwrap();
        let m = c.add_midpoint(o, p).unwrap();
        let locus = c.add_locus(m, p).unwrap();
        let curve = &c.conic_geometries()[&locus];
        assert!(curve.len() > 100);
        for q in curve {
            assert!((q.y - (2.0 * q.x * q.x + 1.0)).abs() < 1e-9);
        }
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
    fn v1_documents_migrate_to_the_current_schema() {
        let v1 = r#"{"schema_version":1,"next_id":3,"objects":[
          {"id":1,"kind":{"type":"point","data":{"position":{"x":0,"y":0}}}},
          {"id":2,"kind":{"type":"point","data":{"position":{"x":1,"y":0}}}}]}"#;
        let c = Construction::from_json(v1).unwrap();
        assert_eq!(c.schema_version, PROJECT_FORMAT_VERSION);
        assert_eq!(c.object_count(), 2);
        assert!(c.to_json().unwrap().contains("\"schema_version\": 2"));
        let future = v1.replace("\"schema_version\":1", "\"schema_version\":99");
        assert_eq!(
            Construction::from_json(&future).unwrap_err(),
            GeometryError::UnsupportedFormatVersion(99)
        );
        let zero = v1.replace("\"schema_version\":1", "\"schema_version\":0");
        assert!(Construction::from_json(&zero).is_err());
    }

    #[test]
    fn new_constructions_have_the_expected_geometry() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let t = c.add_point(Vec2::new(0.0, 3.0)).unwrap();
        // Circumcircle of a right triangle is centred on the hypotenuse midpoint.
        let circle = c.add_circle_three(a, b, t).unwrap();
        let (center, radius) = c.circle_geometries()[&circle];
        assert!(
            (center.x - 2.0).abs() < 1e-12
                && (center.y - 1.5).abs() < 1e-12
                && (radius - 2.5).abs() < 1e-12
        );
        let far = c.add_point(Vec2::new(8.0, 0.0)).unwrap();
        assert_eq!(
            c.add_circle_three(a, b, far),
            Err(GeometryError::DegenerateDefinition)
        );
        // Reflection of (0,3) in the x axis, rotation by 90 degrees, translation and dilation.
        let axis = c.add_line(a, b).unwrap();
        let r = c.add_reflection(t, axis).unwrap();
        assert_eq!(c.point_position(r).unwrap(), Vec2::new(0.0, -3.0));
        let rot = c.add_rotation(b, a, 90.0).unwrap();
        let p = c.point_position(rot).unwrap();
        assert!(p.x.abs() < 1e-12 && (p.y - 4.0).abs() < 1e-12);
        let tr = c.add_translation(a, b, t).unwrap();
        assert_eq!(c.point_position(tr).unwrap(), Vec2::new(-4.0, 3.0));
        let dil = c.add_dilation(b, a, 2.5).unwrap();
        assert_eq!(c.point_position(dil).unwrap(), Vec2::new(10.0, 0.0));
        // Bisectors.
        let bis = c.add_perpendicular_bisector(a, b).unwrap();
        let g = c.straight_geometries()[&bis];
        assert_eq!(g.origin, Vec2::new(2.0, 0.0));
        assert!(g.direction.x.abs() < 1e-12);
        let angle = c.add_angle_bisector(b, a, t).unwrap();
        let g = c.straight_geometries()[&angle];
        assert!((g.direction.x - g.direction.y).abs() < 1e-12);
        c.add_polygon(&[a, b, t]).unwrap();
        assert_eq!(
            c.add_polygon(&[a, b]),
            Err(GeometryError::InvalidProject(
                "a polygon needs between 3 and 1000 vertices".into()
            ))
        );
        let decoded = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(c, decoded);
    }

    #[test]
    fn undefined_derived_points_are_rolled_back_and_labels_are_validated() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let before = c.clone();
        assert_eq!(
            c.add_reflection(a, ObjectId(99)),
            Err(GeometryError::UnknownObject(ObjectId(99)))
        );
        assert_eq!(
            c.add_rotation(a, b, f64::NAN),
            Err(GeometryError::InvalidCoordinate)
        );
        assert_eq!(c, before);
        assert!(c
            .set_label(
                line,
                Some(
                    "x
y"
                    .into()
                )
            )
            .is_err());
        assert!(c.set_label(line, Some("l".into())).is_ok());
        assert!(c.set_label(line, Some("é".repeat(65))).is_err());
    }

    #[test]
    fn tangents_and_fixed_radius_circles() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let p = c.add_point(Vec2::new(5.0, 0.0)).unwrap();
        let circle = c.add_circle_radius(o, 3.0).unwrap();
        assert_eq!(c.circle_geometries()[&circle].1, 3.0);
        let t0 = c.add_tangent(p, circle, 0).unwrap();
        let t1 = c.add_tangent(p, circle, 1).unwrap();
        for t in [t0, t1] {
            let g = c.straight_geometries()[&t];
            // Distance from the centre to the tangent line equals the radius.
            let d = (g.direction.x * (0.0 - g.origin.y) - g.direction.y * (0.0 - g.origin.x)).abs()
                / g.direction.length();
            assert!((d - 3.0).abs() < 1e-9, "{d}");
        }
        assert_ne!(
            c.straight_geometries()[&t0].direction,
            c.straight_geometries()[&t1].direction
        );
        let inside = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        assert_eq!(
            c.add_tangent(inside, circle, 0),
            Err(GeometryError::DegenerateDefinition)
        );
        assert_eq!(
            c.add_tangent(p, t0, 0),
            Err(GeometryError::ExpectedCurve(t0))
        );
        assert_eq!(
            c.add_circle_radius(o, 0.0),
            Err(GeometryError::InvalidCoordinate)
        );
        let decoded = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(c, decoded);
    }

    #[test]
    fn hidden_flag_round_trips_and_is_undoable() {
        let mut c = Construction::new();
        let mut h = History::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        h.record_edit(&mut c, a, |c| c.set_hidden(a, true)).unwrap();
        assert!(c.get(a).unwrap().hidden);
        assert_eq!(c, Construction::from_json(&c.to_json().unwrap()).unwrap());
        assert!(h.undo(&mut c));
        assert!(!c.get(a).unwrap().hidden);
        assert!(h.redo(&mut c));
        assert!(c.get(a).unwrap().hidden);
    }

    #[test]
    fn constraint_edits_and_their_deletions_undo_exactly() {
        let mut c = Construction::new();
        let mut h = History::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 1.0)).unwrap();
        let start = c.clone();
        h.record_constraints(&mut c, |c| {
            c.add_constraint(Constraint::Horizontal { a, b })
        })
        .unwrap();
        assert!((c.point_position(b).unwrap().y - c.point_position(a).unwrap().y).abs() < 1e-9);
        let solved = c.clone();
        assert!(h.undo(&mut c));
        assert_eq!(c, start);
        assert!(h.redo(&mut c));
        assert_eq!(c, solved);
        h.record_remove(&mut c, b).unwrap();
        assert!(c.constraints.is_empty());
        assert!(h.undo(&mut c));
        assert_eq!(c, solved);
    }

    #[test]
    fn points_on_objects_slide_and_follow_their_curve() {
        let mut c = Construction::new();
        let mut h = History::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let seg = c.add_segment(a, b).unwrap();
        let on = c.add_point_on(seg, Vec2::new(1.0, 3.0)).unwrap();
        assert_eq!(c.point_position(on).unwrap(), Vec2::new(1.0, 0.0));
        h.move_point(&mut c, on, Vec2::new(99.0, 2.0)).unwrap();
        assert_eq!(
            c.point_position(on).unwrap(),
            Vec2::new(4.0, 0.0),
            "clamped to the segment"
        );
        c.move_point(a, Vec2::new(0.0, 4.0)).unwrap();
        assert_eq!(
            c.point_position(on).unwrap(),
            Vec2::new(4.0, 0.0),
            "still on the (moved) segment's end"
        );
        let circle = c.add_circle(a, b).unwrap();
        let on_circle = c.add_point_on(circle, Vec2::new(0.0, 100.0)).unwrap();
        let p = c.point_position(on_circle).unwrap();
        assert!((p.distance(Vec2::new(0.0, 4.0)) - 32f64.sqrt()).abs() < 1e-9);
        assert!(h.undo(&mut c));
        assert_ne!(
            c.point_position(on).unwrap(),
            Vec2::new(4.0, 0.0),
            "the slide was undone"
        );
        assert_eq!(c, Construction::from_json(&c.to_json().unwrap()).unwrap());
        assert_eq!(
            c.add_point_on(a, Vec2::ZERO),
            Err(GeometryError::ExpectedCurve(a))
        );
    }

    #[test]
    fn arcs_semicircles_and_functions() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let s = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let e = c.add_point(Vec2::new(0.0, 5.0)).unwrap();
        let arc = c.add_arc(o, s, e).unwrap();
        let (center, radius, start, sweep) = c.arc_geometries()[&arc];
        assert_eq!((center, radius, start), (Vec2::ZERO, 2.0, 0.0));
        assert!((sweep - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        let sector = c.add_sector(o, e, s).unwrap();
        assert!((c.arc_geometries()[&sector].3 - 1.5 * std::f64::consts::PI).abs() < 1e-12);
        let left = c.add_point(Vec2::new(-2.0, 0.0)).unwrap();
        let semi = c.add_semicircle(left, s).unwrap();
        assert!((c.arc_geometries()[&semi].3 - std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(c.add_arc(o, o, e), Err(GeometryError::IdenticalPoints));
        let f = c.add_function("x^2 - 1").unwrap();
        let samples = c.function_samples(f, -2.0, 2.0, 5).unwrap();
        assert_eq!(samples[0], (-2.0, 3.0));
        assert_eq!(samples[2], (0.0, -1.0));
        let broken = c.add_function("sqrt(x)").unwrap();
        assert!(c.function_samples(broken, -1.0, 1.0, 3).unwrap()[0]
            .1
            .is_nan());
        assert!(c.add_function("1 +").is_err());
        assert_eq!(c, Construction::from_json(&c.to_json().unwrap()).unwrap());
    }

    #[test]
    fn still_frames_hide_what_the_timeline_has_not_shown() {
        use timeline::{Action, Step};
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let step = |ids: Vec<ObjectId>| Step {
            action: Action::Show,
            targets: ids,
            duration_ms: 1000,
            camera: None,
            orbit: None,
            caption: None,
            param: None,
            from: None,
            to: None,
            easing: None,
            back: false,
        };
        c.set_timeline(vec![step(vec![b])]).unwrap();
        assert!(c.at_time(0).get(b).unwrap().hidden);
        assert!(
            !c.at_time(0).get(a).unwrap().hidden,
            "uncontrolled objects stay"
        );
        assert!(!c.at_time(1000).get(b).unwrap().hidden);
        assert!(c.at_time(0).timeline.is_empty());
        assert!(
            !c.get(b).unwrap().hidden,
            "the document itself is untouched"
        );
    }

    #[test]
    fn timeline_is_saved_validated_and_pruned_with_its_objects() {
        use timeline::{Action, Step};
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let step = |action, ids: Vec<ObjectId>| Step {
            action,
            targets: ids,
            duration_ms: 500,
            camera: None,
            orbit: None,
            caption: None,
            param: None,
            from: None,
            to: None,
            easing: None,
            back: false,
        };
        c.set_timeline(vec![
            step(Action::Show, vec![a]),
            step(Action::Wait, vec![]),
        ])
        .unwrap();
        assert_eq!(c, Construction::from_json(&c.to_json().unwrap()).unwrap());
        assert!(c
            .set_timeline(vec![step(Action::Show, vec![ObjectId(99)])])
            .is_err());
        c.remove_object(a).unwrap();
        assert_eq!(
            c.timeline.len(),
            1,
            "steps that lost every target are dropped, pauses stay"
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
            export::to_svg(
                &decoded,
                &export::ExportOptions {
                    grid: false,
                    axes: false,
                    ..Default::default()
                }
            )
            .unwrap()
            .matches("<line")
            .count(),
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
                label: None,
                hidden: false,
                layer: 0,
                style: None,
                folds: Vec::new(),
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
        let node = |x, y, dx, dy| Vec2::new(x, y).next_node(Vec2::new(dx, dy), 0.5);
        assert_eq!(node(1.0, 2.0, 0.2, 0.0), Vec2::new(1.5, 2.0));
        assert_eq!(node(1.0, 2.0, 0.0, -0.2), Vec2::new(1.0, 1.5));
        assert_eq!(node(0.5, 0.0, -0.2, 0.0), Vec2::ZERO);
        // From between two nodes to the nearer end of that way, never past it.
        assert_eq!(node(1.1, 2.1, 0.2, 0.0), Vec2::new(1.5, 2.0));
        assert_eq!(node(1.4, 2.1, 0.2, 0.0), Vec2::new(1.5, 2.0));
        assert_eq!(node(1.4, 2.1, -0.2, 0.0), Vec2::new(1.0, 2.0));
        assert_eq!(node(0.1 + 0.2 + 0.2, 0.0, 0.2, 0.0), Vec2::new(1.0, 0.0));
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
    fn snapping_passes_over_what_is_hidden() {
        let mut c = Construction::new();
        let p = pts(&mut c, &[(0.0, 0.0), (4.0, 0.0), (0.0, 0.1), (4.0, 0.1)]);
        let near = c.add_segment(p[0], p[1]).unwrap();
        let far = c.add_segment(p[2], p[3]).unwrap();
        let snap = |c: &Construction| c.snap_to_object(Vec2::new(2.0, 0.02), 0.2, None);
        approx(snap(&c).unwrap(), 2.0, 0.0);
        // The hidden one lies nearer, but the one that is seen takes the point.
        c.set_hidden(near, true).unwrap();
        approx(snap(&c).unwrap(), 2.0, 0.1);
        // A hidden layer hides what is on it.
        c.set_layer(far, 3).unwrap();
        c.set_layer_state(3, true, false).unwrap();
        assert!(snap(&c).is_none());
        c.set_layer_state(3, false, false).unwrap();
        c.set_hidden(near, false).unwrap();
        approx(snap(&c).unwrap(), 2.0, 0.0);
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

    #[test]
    fn point_position_shortcut_agrees_with_full_evaluation() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(-2.0, 1.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 3.0)).unwrap();
        let m = c.add_midpoint(a, b).unwrap();
        let line = c.add_line(a, b).unwrap();
        let all = c.positions();
        for id in [a, b, m, line, ObjectId(999)] {
            assert_eq!(c.point_position(id), all.get(&id).copied());
        }
    }

    #[test]
    fn conics_intersect_slide_and_have_tangents() {
        let mut c = Construction::new();
        let f1 = c.add_point(Vec2::new(-3.0, 0.0)).unwrap();
        let f2 = c.add_point(Vec2::new(3.0, 0.0)).unwrap();
        let t = c.add_point(Vec2::new(0.0, 4.0)).unwrap();
        let e = c.add_ellipse(f1, f2, t).unwrap();
        assert_eq!(c.conic_geometries().len(), 1);
        // A line through the foci meets the ellipse at its vertices.
        let axis = c.add_line(f1, f2).unwrap();
        let v = c.add_intersection(axis, e, 1).unwrap();
        assert!((c.point_position(v).unwrap().x - 5.0).abs() < 1e-9);
        // A point on the ellipse follows it when dragged, and has a horizontal tangent at the top.
        let p = c.add_point_on(e, Vec2::new(0.1, 9.0)).unwrap();
        let at = c.point_position(p).unwrap();
        assert!(at.y > 3.9 && at.x.abs() < 0.5, "{at:?}");
        c.move_point(p, Vec2::new(0.0, 100.0)).unwrap();
        let tangent = c.add_tangent_at(p).unwrap();
        let g = c.straight_geometries();
        assert!(g[&tangent].direction.y.abs() < 1e-6);
        c.validate().unwrap();
        let json = c.to_json().unwrap();
        assert!(Construction::from_json(&json).is_ok());
        // Parabola with a focus and a directrix; hyperbola.
        let a = c.add_point(Vec2::new(-1.0, -6.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, -6.0)).unwrap();
        let d = c.add_line(a, b).unwrap();
        let focus = c.add_point(Vec2::new(0.0, -4.0)).unwrap();
        assert!(c.add_parabola(focus, d).is_ok());
        let far = c.add_point(Vec2::new(5.0, 3.0)).unwrap();
        assert!(c.add_hyperbola(f1, f2, far).is_ok());
        assert!(c.add_hyperbola(f1, f2, t).is_err());
        assert!(c.add_ellipse(f1, f2, f1).is_err());
    }

    #[test]
    fn conics_intersect_conics_and_circles() {
        let mut c = Construction::new();
        let f1 = c.add_point(Vec2::new(-3.0, 0.0)).unwrap();
        let f2 = c.add_point(Vec2::new(3.0, 0.0)).unwrap();
        let t = c.add_point(Vec2::new(0.0, 4.0)).unwrap();
        let e = c.add_ellipse(f1, f2, t).unwrap();
        let g1 = c.add_point(Vec2::new(-5.0, 0.0)).unwrap();
        let g2 = c.add_point(Vec2::new(5.0, 0.0)).unwrap();
        let v = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let h = c.add_hyperbola(g1, g2, v).unwrap();
        let first = c.add_intersection(e, h, 0).unwrap();
        let second = c.add_intersection(e, h, 1).unwrap();
        assert!(
            c.point_position(first)
                .unwrap()
                .distance(c.point_position(second).unwrap())
                > 1.0
        );
        // Both branches of the hyperbola meet the ellipse: four points in all.
        assert!(c.add_intersection(e, h, 3).is_ok());
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let r = c.add_point(Vec2::new(0.0, 4.5)).unwrap();
        let circle = c.add_circle(o, r).unwrap();
        assert!(c.add_intersection(circle, e, 1).is_ok());
        assert_eq!(
            c.add_intersection(e, h, 4),
            Err(GeometryError::InvalidIntersectionIndex)
        );
        c.validate().unwrap();
    }

    #[test]
    fn conics_from_five_points_and_from_equations() {
        let mut c = Construction::new();
        let pts: Vec<ObjectId> = [(5.0, 0.0), (0.0, 4.0), (-5.0, 0.0), (0.0, -4.0), (3.0, 3.2)]
            .iter()
            .map(|(x, y)| c.add_point(Vec2::new(*x, *y)).unwrap())
            .collect();
        let five = c.add_conic_through(&pts).unwrap();
        // A point slides on it and a line meets it.
        let p = c.add_point_on(five, Vec2::new(9.0, 0.1)).unwrap();
        assert!((c.point_position(p).unwrap().x - 5.0).abs() < 0.05);
        let axis = c.add_line(pts[0], pts[2]).unwrap();
        assert!(c.add_intersection(axis, five, 1).is_ok());
        let eq = c
            .add_conic_equation([1.0, 0.0, -1.0, 0.0, 0.0, -1.0])
            .unwrap();
        assert!(c.add_intersection(five, eq, 0).is_ok());
        assert!(c
            .add_conic_equation([1.0, 0.0, 1.0, 0.0, 0.0, 1.0])
            .is_err());
        let collinear: Vec<ObjectId> = (0..5)
            .map(|i| c.add_point(Vec2::new(f64::from(i), f64::from(i))).unwrap())
            .collect();
        assert!(c.add_conic_through(&collinear).is_err());
        c.validate().unwrap();
        assert!(Construction::from_json(&c.to_json().unwrap()).is_ok());
    }

    #[test]
    fn an_equation_becomes_a_curve() {
        let mut c = Construction::new();
        let circle = c.add_formula("x^2 + y^2 = 1").unwrap();
        let function = c.add_formula("y = x^2").unwrap();
        assert!(matches!(
            c.get(function).unwrap().kind,
            ObjectKind::Function { .. }
        ));
        let frame = (Vec2::new(-2.0, -2.0), Vec2::new(2.0, 2.0));
        let runs = c.implicit_runs(circle, frame, (80, 80)).unwrap();
        assert_eq!(runs.len(), 1);
        assert!(runs[0].len() > 100, "{}", runs[0].len());
        assert!(runs[0].iter().all(|p| (p.length() - 1.0).abs() < 0.02));
        // A vertical line, and a curve with no points in the box.
        let line = c.add_formula("x = 0.5").unwrap();
        let runs = c.implicit_runs(line, frame, (40, 40)).unwrap();
        assert!(runs[0].iter().all(|p| (p.x - 0.5).abs() < 1e-9));
        let far = c.add_formula("x^2 + y^2 = -1").unwrap();
        assert!(c.implicit_runs(far, frame, (40, 40)).unwrap().is_empty());
        assert!(c.add_formula("x^2 + y^2 = q").is_err());
    }

    #[test]
    fn dependency_pairs_list_each_parent_of_each_object() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let mid = c.add_midpoint(a, b).unwrap();
        let pairs = c.dependency_pairs();
        assert_eq!(pairs, vec![(line, a), (line, b), (mid, a), (mid, b)]);
    }

    #[test]
    fn a_slider_with_a_step_is_always_on_one_of_its_places() {
        let slider = |value, min, max, step| Parameter {
            name: "n".into(),
            value,
            min,
            max,
            step: Some(step),
        };
        let settled = |value, min, max, step| {
            let mut c = Construction::new();
            c.set_parameter(slider(value, min, max, step)).unwrap();
            c.parameters[0].value
        };
        assert_eq!(settled(3.4, 1.0, 10.0, 1.0), 3.0);
        // The last place is not the end where the range is no whole number of steps, and nothing goes beyond.
        assert_eq!(settled(10.0, 1.0, 10.0, 2.0), 9.0);
        assert_eq!(settled(9.9, 0.0, 9.9, 2.0), 8.0);
        assert_eq!(settled(50.0, 1.0, 10.0, 1.0), 10.0);
        assert_eq!(settled(-50.0, 1.0, 10.0, 1.0), 1.0);
        assert_eq!(settled(5.0, 1.0, 1.0, 1.0), 1.0);
        // No tails, though 3 · 0.1 is 0.30000000000000004, and 0.3 / 0.1 falls short of 3.
        assert_eq!(settled(0.31, 0.0, 1.0, 0.1).to_string(), "0.3");
        assert_eq!(settled(9.0, 0.0, 0.3, 0.1).to_string(), "0.3");
        assert_eq!(settled(0.01, -0.3, 0.3, 0.1).to_string(), "0");
        assert_eq!(settled(1.0, 0.25, 3.0, 0.1).to_string(), "1.05");
        for k in 0..=1000 {
            let value = settled(f64::from(k) * 0.001, 0.0, 1.0, 0.001);
            assert!(value.to_string().len() <= 5, "{value}");
        }
        // A step that no decimals write out still ends where the range does.
        let pi = std::f64::consts::PI;
        assert_eq!(settled(9.0, 0.0, 2.0 * pi, pi / 6.0), 2.0 * pi);

        let mut c = Construction::new();
        for step in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-300] {
            assert!(c.set_parameter(slider(3.0, 1.0, 10.0, step)).is_err());
        }
        c.set_parameter(slider(3.0, 1.0, 10.0, 1.0)).unwrap();
        let text = c.add_text("n = {n}", Vec2::ZERO, None).unwrap();
        let says = |c: &Construction| c.live_texts()[&text].shown.clone();
        assert_eq!(says(&c), "n = 3");
        // The number of an integer slider is written out, where a measurement has four digits.
        c.set_parameter(slider(12_345.0, 0.0, 1e6, 1.0)).unwrap();
        assert_eq!(says(&c), "n = 12345");
        c.set_parameter(slider(3.0, 1.0, 10.0, 1.0)).unwrap();
        c.slide("n", 7.6).unwrap();
        assert_eq!(c.parameters[0], slider(8.0, 1.0, 10.0, 1.0));
        c.slide("n", 12.0).unwrap();
        assert_eq!(c.parameters[0], slider(10.0, 1.0, 10.0, 1.0));
        // Without a step a slider is as it was: its ends give way.
        c.parameters[0].step = None;
        c.slide("n", 12.25).unwrap();
        assert_eq!(c.parameters[0].max, 12.25);
        assert!(!c.to_json().unwrap().contains("step"));

        // In a file, and in a still frame of a presentation.
        c.set_parameter(slider(3.0, 1.0, 10.0, 1.0)).unwrap();
        let file = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&file).unwrap(), c);
        let between = file.replace("\"value\": 3.0", "\"value\": 3.2");
        assert_ne!(between, file);
        assert_eq!(Construction::from_json(&between).unwrap(), c);
        c.set_timeline(vec![timeline::Step {
            action: timeline::Action::Param,
            targets: vec![],
            duration_ms: 1000,
            camera: None,
            orbit: None,
            caption: None,
            param: Some("n".into()),
            from: Some(1.0),
            to: Some(10.0),
            easing: Some(timeline::Easing::Linear),
            back: false,
        }])
        .unwrap();
        assert_eq!(c.at_time(480).parameters[0].value, 5.0);
    }

    #[test]
    fn parameter_steps_drive_still_frames_and_survive_edits() {
        use timeline::{Action, Step};
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        c.set_parameter(Parameter {
            name: "k".into(),
            value: 5.0,
            min: 0.0,
            max: 10.0,
            step: None,
        })
        .unwrap();
        c.set_timeline(vec![Step {
            action: Action::Param,
            targets: vec![],
            duration_ms: 1000,
            camera: None,
            orbit: None,
            caption: None,
            param: Some("k".into()),
            from: Some(0.0),
            to: Some(8.0),
            easing: Some(timeline::Easing::Linear),
            back: false,
        }])
        .unwrap();
        assert_eq!(c.at_time(500).parameters[0].value, 4.0);
        assert_eq!(c.at_time(2000).parameters[0].value, 8.0);
        assert_eq!(
            c.parameters[0].value, 5.0,
            "the document itself is untouched"
        );
        assert_eq!(c, Construction::from_json(&c.to_json().unwrap()).unwrap());
        c.remove_object(a).unwrap();
        assert_eq!(c.timeline.len(), 1, "a parameter step needs no targets");
        c.remove_parameter("k").unwrap();
        assert!(
            c.timeline.is_empty(),
            "removing the slider removes its steps"
        );
    }

    #[test]
    fn documents_without_geometry_stay_euclidean_and_round_trip_unchanged() {
        let v2 = r#"{"schema_version":2,"next_id":2,"objects":[
          {"id":1,"kind":{"type":"point","data":{"position":{"x":1,"y":2}}}}]}"#;
        let c = Construction::from_json(v2).unwrap();
        assert!(c.geometry.is_default());
        let json = c.to_json().unwrap();
        assert!(
            !json.contains("geometry"),
            "default geometry is not written"
        );
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_document_with_an_angle_between_two_lines_opens_again() {
        let mut c = Construction::new();
        let p: Vec<ObjectId> = [(0.0, 0.0), (2.0, 1.0), (0.0, 1.0), (2.0, 0.0)]
            .iter()
            .map(|p| c.add_point(Vec2::new(p.0, p.1)).unwrap())
            .collect();
        let first = c.add_line(p[0], p[1]).unwrap();
        let second = c.add_segment(p[2], p[3]).unwrap();
        c.add_line_angle(first, second).unwrap();
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        // Points have no direction for it.
        let mut wrong = c.clone();
        wrong.objects.last_mut().unwrap().kind = ObjectKind::LineAngle {
            first: p[0],
            second,
        };
        assert!(Construction::from_json(&wrong.to_json().unwrap()).is_err());
    }

    #[test]
    fn a_geometry_family_is_written_and_only_a_matching_model_is_read() {
        let c = Construction::new_projective();
        let json = c.to_json().unwrap();
        assert!(json.contains("\"projective\""));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        // A mismatched model and an unknown field are rejected.
        let bad = json.replace("\"projective_homogeneous\"", "\"poincare_disk\"");
        assert!(Construction::from_json(&bad).is_err());
        let unknown = json.replace("\"family\"", "\"flavour\"");
        assert!(Construction::from_json(&unknown).is_err());
    }
}
