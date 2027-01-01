//! Which geometry a document lives in, kept apart from its curvature and its
//! drawing model.
//!
//! * the **family** is the kind of geometry (Euclidean, hyperbolic, spherical,
//!   projective). Projective geometry is an incidence geometry, not a curvature value;
//! * the **model** is how points are represented and drawn;
//! * curvature is `K = -1` hyperbolic, `K = 0` Euclidean, `K = +1` spherical and elliptic, none for
//!   projective, unless a bent document says otherwise (see `bend`): the hyperbolic, spherical and
//!   elliptic planes may hold a `curvature` of that sign and the `unit` it is counted in.
//!
//! A document without a `geometry` field is Euclidean, so existing projects are read
//! and written unchanged.

use crate::bend::MIN_CURVATURE;
use crate::planes::PlaneConfig;
use crate::{GeometryError, MAX_ABS_COORDINATE};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryFamily {
    #[default]
    Euclidean,
    Hyperbolic,
    Spherical,
    Projective,
    /// The sphere with opposite points counted as one (see `elliptic`).
    Elliptic,
    /// A plane whose constant curvature is chosen (see `kappa`).
    Curvature,
    /// Spacetime with one space and one time dimension.
    Minkowski,
    /// A rectangle with its opposite edges glued (see `quotient`).
    Torus,
    /// A strip whose ends are glued after a half turn.
    Mobius,
    /// A rectangle glued like a torus one way and like a Möbius strip the other.
    KleinBottle,
    /// One of the nine Cayley–Klein planes, chosen by its `signature` (see `ck`).
    CayleyKlein,
    /// A plane whose distance is a norm other than the Euclidean one, chosen by its `gauge` (see `norm`).
    Normed,
    /// The inside of a convex domain with the Hilbert or Funk distance, chosen by its `domain` (see `hilbert`).
    Hilbert,
    /// A plane whose lengths are stretched from place to place by the black holes in it (see `gconstruct`).
    Riemannian,
    /// The plane with a point at infinity, where lines are circles (see `inversive`).
    Inversive,
    /// The surface of a solid with flat faces, drawn as its net and chosen by its `polyhedron` (see `polyhedron`).
    Polyhedral,
    /// The plane whose coordinates are the integers mod a prime, its `finite` config (see `finite`).
    Finite,
    /// The Euclidean plane with a sheet of paper on it, its `paper` config, that can be folded (see `origami`).
    Origami,
    /// The Euclidean plane without lengths and angles (see `planes::affine`).
    Affine,
    /// The plane in which falling lines bend at the y-axis (see `planes::moulton`).
    Moulton,
    /// An octagon with its opposite sides glued (see `planes::double_torus`).
    DoubleTorus,
    /// The plane where a sum is a maximum and a product a sum (see `planes::tropical`).
    Tropical,
    /// The plane whose points have p-adic coordinates (see `planes::padic`).
    Padic,
    /// Space and time in which all lengths grow with time (see `planes::universe`).
    Universe,
    /// Space and time about a black hole (see `planes::horizon`).
    Horizon,
    /// Circles and lines with a direction, and which of them touch (see `planes::laguerre`).
    Laguerre,
    /// The plane of a car that has a turning circle (see `planes::car`).
    Car,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryModel {
    #[default]
    Cartesian,
    PoincareDisk,
    /// The hyperbolic plane as the disk in which its lines are straight chords. The same document as the
    /// Poincaré disk, drawn differently (see `view`).
    KleinDisk,
    /// The hyperbolic plane above a line, which is its boundary. Another drawing of the same document.
    UpperHalfPlane,
    Sphere,
    /// One hemisphere of the sphere seen from its centre, so that great circles are straight. Another
    /// drawing of the same document.
    Gnomonic,
    ProjectiveHomogeneous,
    /// The plane of chosen curvature, drawn conformally.
    CurvaturePlane,
    MinkowskiPlane,
    FlatTorus,
    MobiusStrip,
    FlatKleinBottle,
    /// The elliptic plane as the closed unit disk whose opposite rim points are one point, seen conformally.
    EllipticDisk,
    /// The projective plane as the unit disk with opposite boundary points the same point: the upper hemisphere
    /// seen by stereographic projection (see `pconstruct`). The same document as the affine chart, drawn
    /// differently.
    ProjectiveDisk,
    /// A Cayley–Klein plane in its projective chart, where every line is straight.
    CayleyKleinChart,
    /// A Cayley–Klein plane drawn so that its angles look as they do in the flat plane with the same angles. The same
    /// document as the chart, drawn differently.
    CayleyKleinConformal,
    /// A normed plane, drawn as the plane it is: only its circles and distances differ.
    NormedPlane,
    /// A Hilbert or Funk geometry, drawn as its domain.
    HilbertDomain,
    /// A plane of stretched lengths, in coordinates that show its angles as they are.
    ConformalPlane,
    /// A geometry with a module in `planes`, drawn as that says.
    OwnPlane,
    /// The plane of inversive geometry.
    InversivePlane,
    /// The surface of a solid cut open along some of its edges and laid flat.
    PolyhedronNet,
    /// A finite plane as the square grid of its points, zero in the middle.
    FiniteGrid,
    /// A sheet of paper seen from above.
    PaperSheet,
}

/// The corners of a polygon kept in a document: at most [`crate::norm::MAX_CORNERS`], written as a list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    len: u8,
    at: [crate::Vec2; crate::norm::MAX_CORNERS],
}

impl Default for Corners {
    fn default() -> Self {
        Self::NONE
    }
}

impl Corners {
    pub const NONE: Self = Self {
        len: 0,
        at: [crate::Vec2::ZERO; crate::norm::MAX_CORNERS],
    };

    /// `None` when there are more corners than a document keeps.
    pub fn new(corners: &[crate::Vec2]) -> Option<Self> {
        let mut out = Self::default();
        if corners.len() > out.at.len() {
            return None;
        }
        out.at[..corners.len()].copy_from_slice(corners);
        out.len = corners.len() as u8;
        Some(out)
    }

    pub fn as_slice(&self) -> &[crate::Vec2] {
        &self.at[..usize::from(self.len)]
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Serialize for Corners {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Corners {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let list = Vec::<crate::Vec2>::deserialize(deserializer)?;
        Self::new(&list).ok_or_else(|| serde::de::Error::custom("too many corners"))
    }
}

/// Which norm a normed plane has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaugeKind {
    /// ℓp, with `q = 1/p`.
    Lp,
    /// The regular hexagon.
    Hexagon,
    /// A polygon the person drew, in `corners`.
    Polygon,
}

/// The norm of a normed plane.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaugeConfig {
    pub kind: GaugeKind,
    /// `1/p` in `[0, 1]` for ℓp: 1 is the taxicab norm, ½ the Euclidean one, 0 the Chebyshev norm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub q: f64,
    #[serde(default, skip_serializing_if = "Corners::is_empty")]
    pub corners: Corners,
    /// How far the unit circle is carried off by a wind; none when it is still.
    #[serde(default, skip_serializing_if = "is_still")]
    pub wind: crate::Vec2,
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

fn is_still(wind: &crate::Vec2) -> bool {
    *wind == crate::Vec2::ZERO
}

impl GaugeConfig {
    pub fn lp(q: f64) -> Self {
        Self {
            kind: GaugeKind::Lp,
            q,
            corners: Corners::default(),
            wind: crate::Vec2::ZERO,
        }
    }

    /// The norm itself; `None` for a description that is not one.
    pub fn gauge(&self) -> Option<crate::norm::Gauge> {
        let still = self.still()?;
        // One that was as strong as may be stays so.
        let most = crate::norm::STRONGEST_WIND * (1.0 + crate::PARAMETER_TOLERANCE);
        (self.wind.is_finite() && still.norm(self.wind) <= most)
            .then(|| still.clone().in_wind(self.wind))
    }

    /// The same in this wind, or in as much of it as one still gets on against.
    pub fn in_wind(self, wind: crate::Vec2) -> Self {
        let strength = self.still().map_or(0.0, |still| still.norm(wind));
        let share = (crate::norm::STRONGEST_WIND / strength).min(1.0);
        Self {
            wind: if share < 1.0 { wind * share } else { wind },
            ..self
        }
    }

    /// The same without the wind.
    pub fn still(&self) -> Option<crate::norm::Gauge> {
        match self.kind {
            GaugeKind::Lp => ((0.0..=1.0).contains(&self.q) && self.corners.is_empty())
                .then_some(crate::norm::Gauge::Lp(self.q)),
            GaugeKind::Hexagon => {
                (self.q == 0.0 && self.corners.is_empty()).then(crate::norm::Gauge::hexagon)
            }
            GaugeKind::Polygon => {
                let corners = self.corners.as_slice();
                let ball = crate::norm::Gauge::from_polygon(corners)?;
                // Kept as it was made: symmetric about the origin already, so making it again changes nothing.
                (self.q == 0.0 && ball == crate::norm::Gauge::Polygon(corners.to_vec())
                    || corners.len() >= 4 && self.q == 0.0 && symmetric(corners))
                .then(|| crate::norm::Gauge::Polygon(corners.to_vec()))
            }
        }
    }
}

/// Whether a polygon is convex, anticlockwise and symmetric about the origin.
fn symmetric(corners: &[crate::Vec2]) -> bool {
    let n = corners.len();
    let convex = (0..n).all(|i| {
        let (a, b, c) = (corners[i], corners[(i + 1) % n], corners[(i + 2) % n]);
        (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x) > 0.0
    });
    let size = corners.iter().map(|c| c.length()).fold(0.0, f64::max);
    convex
        && n.is_multiple_of(2)
        && (0..n / 2).all(|i| (corners[i] + corners[i + n / 2]).length() <= 1e-9 * size)
}

/// The domain of a Hilbert geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DomainKind {
    Triangle,
    Square,
    Hexagon,
    /// The unit disk, where the Hilbert distance is that of the Klein model of the hyperbolic plane.
    Disk,
    /// A convex polygon the person drew, in `corners`.
    Polygon,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainConfig {
    pub kind: DomainKind,
    /// The Funk distance, which is not symmetric, instead of Hilbert's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub funk: bool,
    #[serde(default, skip_serializing_if = "Corners::is_empty")]
    pub corners: Corners,
}

impl DomainConfig {
    pub fn of(kind: DomainKind) -> Self {
        Self {
            kind,
            funk: false,
            corners: Corners::default(),
        }
    }

    /// The domain itself; `None` for a description that is not one.
    pub fn domain(&self) -> Option<crate::hilbert::Domain> {
        use crate::hilbert::Domain;
        let none = self.corners.is_empty();
        match self.kind {
            DomainKind::Triangle => none.then(|| Domain::regular(3)),
            DomainKind::Square => none.then(|| Domain::regular(4)),
            DomainKind::Hexagon => none.then(|| Domain::regular(6)),
            DomainKind::Disk => none.then_some(Domain::Disk),
            DomainKind::Polygon => {
                let c = self.corners.as_slice();
                let n = c.len();
                let convex = n >= 3
                    && (0..n).all(|i| {
                        let (a, b, d) = (c[i], c[(i + 1) % n], c[(i + 2) % n]);
                        (b.x - a.x) * (d.y - b.y) - (b.y - a.y) * (d.x - b.x) > 0.0
                    });
                (convex && c.iter().all(|p| p.is_valid())).then(|| Domain::Polygon(c.to_vec()))
            }
        }
    }
}

/// The two numbers of a Cayley–Klein plane: `k1`, the curvature of its distances, and `k2`, the kind of its
/// angles (see `ck`). Both are in `[-1, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignatureConfig {
    pub k1: f64,
    pub k2: f64,
}

/// A curved surface of the Riemannian family (see `surfaces`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    /// A catenoid, two planes joined through a neck.
    Wormhole,
    /// Enneper's surface.
    Saddle,
    /// The torus of revolution.
    Ring,
    /// The potter's wheel: an outline turned about an axis (see `wheel`).
    Wheel,
}

/// Which surface it is, and how much it is curved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceConfig {
    pub kind: SurfaceKind,
    pub size: f64,
    /// The nodes of the outline on a potter's wheel; only that surface has one.
    #[serde(default, skip_serializing_if = "Corners::is_empty")]
    pub outline: Corners,
}

/// Which solid a polyhedral document is the surface of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolyhedronKind {
    /// A box, with three edges to choose.
    Box,
    /// The regular tetrahedron.
    Tetrahedron,
    /// The regular octahedron.
    Octahedron,
    /// The regular dodecahedron, of twelve pentagons.
    Dodecahedron,
    /// The regular icosahedron, of twenty triangles.
    Icosahedron,
    /// Eight triangles and six squares, two of each round every corner.
    Cuboctahedron,
    /// The octahedron with its corners cut off: eight hexagons and six squares.
    TruncatedOctahedron,
    /// Four triangles on a square.
    Pyramid,
    /// Two triangles with squares between them.
    Prism,
}

/// The solid of a polyhedral document.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolyhedronConfig {
    pub kind: PolyhedronKind,
    /// The length, width and height of a box; the other solids come in one size, with all their edges equal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 3]>,
}

impl PolyhedronConfig {
    /// The solid in its usual size.
    pub fn of(kind: PolyhedronKind) -> Self {
        Self {
            kind,
            size: (kind == PolyhedronKind::Box).then_some([4.0, 3.0, 2.0]),
        }
    }

    pub fn is_valid(&self) -> bool {
        use crate::polyhedron::{MAX_EDGE, MIN_EDGE};
        match self.size {
            Some(edges) => {
                self.kind == PolyhedronKind::Box
                    && edges.iter().all(|e| (MIN_EDGE..=MAX_EDGE).contains(e))
            }
            None => self.kind != PolyhedronKind::Box,
        }
    }
}

/// The prime a finite plane counts by (see `finite`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FiniteConfig {
    pub p: i64,
}

/// The shapes a sheet of paper comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperKind {
    #[default]
    Square,
    /// A rectangle, `ratio` times as wide as it is high.
    Rectangle,
    /// The equilateral triangle.
    Triangle,
    /// The isosceles triangle with a right angle.
    RightTriangle,
    Pentagon,
    Hexagon,
    Octagon,
    Circle,
    /// A convex polygon with the given corners.
    Drawn,
}

/// The two sides of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperColours {
    #[default]
    Blue,
    Red,
    Green,
    Gold,
    Violet,
    White,
}

/// The sheet of an origami document, in the middle of the plane.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaperConfig {
    pub kind: PaperKind,
    /// The side of a regular sheet, the width of a rectangle, a leg of the right triangle, the radius of a round one. For
    /// a drawn sheet it is 1: its corners say how large it is.
    pub size: f64,
    /// Width by height; only a rectangle has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    /// The corners of a drawn sheet, anticlockwise.
    #[serde(default, skip_serializing_if = "Corners::is_empty")]
    pub corners: Corners,
    #[serde(default)]
    pub colours: PaperColours,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryConfig {
    #[serde(default)]
    pub family: GeometryFamily,
    #[serde(default)]
    pub model: GeometryModel,
    /// The chosen curvature in `[-1, 1]`: of the `curvature` family, or of a bent hyperbolic, spherical
    /// or elliptic plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curvature: Option<f64>,
    /// The length a curvature of 1 or -1 belongs to; a bent plane has one, along with its curvature. A Cayley–Klein
    /// plane that says none counts in units of 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<f64>,
    /// The signature of a Cayley–Klein plane; only that family has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<SignatureConfig>,
    /// The norm of a normed plane; only that family has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauge: Option<GaugeConfig>,
    /// The domain of a Hilbert geometry; only that family has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<DomainConfig>,
    /// The surface of a Riemannian plane; without one it is flat, with the black holes put into it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceConfig>,
    /// Whether cosmic strings stand in that flat plane, and not black holes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strings: bool,
    /// The kaleidoscope the figure is repeated in (see `symmetry`), on the sphere, the flat or the hyperbolic plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symmetry: Option<crate::symmetry::SymmetryConfig>,
    /// How the picture of an inversive plane is moved; none while it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<crate::inversive::MotionConfig>,
    /// The solid whose surface is the plane; only a polyhedral document has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polyhedron: Option<PolyhedronConfig>,
    /// Whether the 3D side of a spherical document is space, the 3-sphere (see `ssolid`), rather than the globe.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub space: bool,
    /// The prime of a finite plane; only that family has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finite: Option<FiniteConfig>,
    /// The sheet of paper; only an origami document has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<PaperConfig>,
    /// The settings of a geometry that has a module in `planes`; only those families have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<PlaneConfig>,
    /// The norm or domain a plane is still on its way from. A matter of the picture while it changes: it is in no file.
    #[serde(skip)]
    pub passing: Option<Passing>,
}

/// Where a normed plane or a Hilbert geometry comes from while its shape changes, and how far it has come, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passing {
    pub gauge: Option<GaugeConfig>,
    pub domain: Option<DomainConfig>,
    pub share: f64,
}

impl Passing {
    /// `share` of the way from what `before` is; `None` when it has arrived.
    pub fn from(before: &GeometryConfig, share: f64) -> Option<Self> {
        (share < 1.0).then_some(Self {
            gauge: before.gauge,
            domain: before.domain,
            share: share.max(0.0),
        })
    }
}

impl GeometryConfig {
    /// Whether the distance back is another than the distance there: in a wind, and with Funk's distance.
    pub fn one_way(&self) -> bool {
        self.gauge.is_some_and(|g| !is_still(&g.wind)) || self.domain.is_some_and(|d| d.funk)
    }
}

impl GeometryFamily {
    /// Gaussian curvature of the constant-curvature families; `None` for projective geometry.
    pub fn curvature(self) -> Option<f64> {
        match self {
            Self::Euclidean
            | Self::Minkowski
            | Self::Torus
            | Self::Mobius
            | Self::KleinBottle
            | Self::Origami => Some(0.0),
            Self::Hyperbolic => Some(-1.0),
            Self::Spherical | Self::Elliptic => Some(1.0),
            _ => None,
        }
    }

    /// Whether this is the Euclidean plane, with a sheet of paper on it or without.
    pub fn is_euclidean(self) -> bool {
        matches!(self, Self::Euclidean | Self::Origami)
    }

    /// Whether lengths and angles mean something in this family.
    pub fn has_metric(self) -> bool {
        match PlaneConfig::usual(self) {
            Some(config) => config.plane().measures(crate::measure::Quantity::Distance),
            None => !matches!(self, Self::Projective | Self::Inversive | Self::Finite),
        }
    }

    /// The model a family uses unless the document says otherwise.
    pub fn default_model(self) -> GeometryModel {
        match self {
            Self::Euclidean => GeometryModel::Cartesian,
            Self::Hyperbolic => GeometryModel::PoincareDisk,
            Self::Spherical => GeometryModel::Sphere,
            Self::Projective => GeometryModel::ProjectiveHomogeneous,
            Self::Elliptic => GeometryModel::EllipticDisk,
            Self::Curvature => GeometryModel::CurvaturePlane,
            Self::Minkowski => GeometryModel::MinkowskiPlane,
            Self::Torus => GeometryModel::FlatTorus,
            Self::Mobius => GeometryModel::MobiusStrip,
            Self::KleinBottle => GeometryModel::FlatKleinBottle,
            Self::CayleyKlein => GeometryModel::CayleyKleinChart,
            Self::Normed => GeometryModel::NormedPlane,
            Self::Hilbert => GeometryModel::HilbertDomain,
            Self::Riemannian => GeometryModel::ConformalPlane,
            Self::Inversive => GeometryModel::InversivePlane,
            Self::Polyhedral => GeometryModel::PolyhedronNet,
            Self::Finite => GeometryModel::FiniteGrid,
            Self::Origami => GeometryModel::PaperSheet,
            _ => GeometryModel::OwnPlane,
        }
    }
}

impl GeometryConfig {
    pub fn new(family: GeometryFamily) -> Self {
        Self {
            family,
            model: family.default_model(),
            curvature: (family == GeometryFamily::Curvature).then_some(0.0),
            unit: None,
            signature: (family == GeometryFamily::CayleyKlein)
                .then_some(SignatureConfig { k1: 0.0, k2: 0.0 }),
            gauge: (family == GeometryFamily::Normed).then(|| GaugeConfig::lp(1.0)),
            domain: (family == GeometryFamily::Hilbert)
                .then(|| DomainConfig::of(DomainKind::Triangle)),
            surface: None,
            strings: false,
            symmetry: None,
            motion: None,
            polyhedron: (family == GeometryFamily::Polyhedral)
                .then(|| PolyhedronConfig::of(PolyhedronKind::Box)),
            space: false,
            finite: (family == GeometryFamily::Finite).then_some(FiniteConfig {
                p: crate::finite::DEFAULT_MODULUS,
            }),
            paper: (family == GeometryFamily::Origami).then(|| PaperConfig::of(PaperKind::Square)),
            plane: PlaneConfig::usual(family),
            passing: None,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Rejects a family combined with a model that cannot represent it.
    pub fn validate(&self) -> Result<(), GeometryError> {
        let other_view = matches!(
            (self.family, self.model),
            (GeometryFamily::Projective, GeometryModel::ProjectiveDisk)
                | (GeometryFamily::Hyperbolic, GeometryModel::KleinDisk)
                | (GeometryFamily::Hyperbolic, GeometryModel::UpperHalfPlane)
                | (
                    GeometryFamily::CayleyKlein,
                    GeometryModel::CayleyKleinConformal
                )
                | (
                    GeometryFamily::Spherical | GeometryFamily::Elliptic,
                    GeometryModel::Gnomonic
                )
        );
        let unit = self
            .unit
            .is_none_or(|u| u.is_finite() && u > 0.0 && u <= MAX_ABS_COORDINATE);
        let curvature = match (self.family, self.curvature, self.unit) {
            (GeometryFamily::Curvature, Some(k), None) => (-1.0..=1.0).contains(&k),
            (GeometryFamily::Curvature, _, _) => false,
            (_, None, None) | (GeometryFamily::CayleyKlein, None, _) => true,
            (GeometryFamily::Hyperbolic, Some(k), Some(_)) => (-1.0..=-MIN_CURVATURE).contains(&k),
            (GeometryFamily::Spherical | GeometryFamily::Elliptic, Some(k), Some(_)) => {
                (MIN_CURVATURE..=1.0).contains(&k)
            }
            _ => false,
        };
        let signature = match (self.family, self.signature) {
            (GeometryFamily::CayleyKlein, Some(s)) => {
                // A flat plane has no unit of curvature, and none makes a plane curve more than its K says.
                crate::ck::Signature::new(s.k1, s.k2).is_some()
                    && self.curvature.is_none()
                    && self.unit.is_none_or(|u| s.k1 != 0.0 && u >= 1.0)
            }
            (GeometryFamily::CayleyKlein, None) => false,
            (_, signature) => signature.is_none(),
        };
        let gauge = match (self.family, self.gauge) {
            (GeometryFamily::Normed, Some(g)) => g.gauge().is_some(),
            (GeometryFamily::Normed, None) => false,
            (_, gauge) => gauge.is_none(),
        };
        let domain = match (self.family, self.domain) {
            (GeometryFamily::Hilbert, Some(d)) => d.domain().is_some(),
            (GeometryFamily::Hilbert, None) => false,
            (_, domain) => domain.is_none(),
        };
        let surface = self
            .surface
            .is_none_or(|s| self.family == GeometryFamily::Riemannian && s.is_valid());
        let strings =
            !self.strings || self.family == GeometryFamily::Riemannian && self.surface.is_none();
        let symmetry = self.symmetry.is_none_or(|s| s.is_valid(self.family));
        let motion = self
            .motion
            .is_none_or(|m| self.family == GeometryFamily::Inversive && m.is_valid());
        let polyhedron = match (self.family, self.polyhedron) {
            (GeometryFamily::Polyhedral, Some(p)) => p.is_valid(),
            (GeometryFamily::Polyhedral, None) => false,
            (_, polyhedron) => polyhedron.is_none(),
        };
        let space = !self.space || self.family == GeometryFamily::Spherical;
        let finite = match (self.family, self.finite) {
            (GeometryFamily::Finite, Some(f)) => crate::finite::is_modulus(f.p),
            (GeometryFamily::Finite, None) => false,
            (_, finite) => finite.is_none(),
        };
        let paper = match (self.family, self.paper) {
            (GeometryFamily::Origami, Some(p)) => p.is_valid(),
            (GeometryFamily::Origami, None) => false,
            (_, paper) => paper.is_none(),
        };
        let plane = match (PlaneConfig::usual(self.family), self.plane) {
            (Some(_), Some(p)) => p.family() == self.family && p.plane().is_valid(),
            (usual, plane) => usual.is_none() && plane.is_none(),
        };
        let measured = !matches!(
            self.family,
            GeometryFamily::Normed
                | GeometryFamily::Hilbert
                | GeometryFamily::Riemannian
                | GeometryFamily::Inversive
                | GeometryFamily::Polyhedral
                | GeometryFamily::Finite
                | GeometryFamily::Origami
        ) && self.plane.is_none()
            || self.curvature.is_none() && self.unit.is_none() && self.signature.is_none();
        if !curvature
            || !unit
            || !signature
            || !gauge
            || !domain
            || !surface
            || !strings
            || !symmetry
            || !motion
            || !polyhedron
            || !space
            || !finite
            || !paper
            || !plane
            || !measured
        {
            return Err(GeometryError::InvalidProject(
                "this geometry cannot have this curvature or symmetry".into(),
            ));
        }
        // A bent plane is also drawn as it is built flat.
        let bent = self.curvature.is_some() && self.model == GeometryModel::CurvaturePlane;
        if self.model == self.family.default_model() || other_view || bent {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(format!(
                "geometry model {:?} cannot represent {:?} geometry",
                self.model, self.family
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_euclidean_and_not_serialized() {
        let config = GeometryConfig::default();
        assert!(config.is_default());
        assert_eq!(config.family, GeometryFamily::Euclidean);
        assert_eq!(config.family.curvature(), Some(0.0));
    }

    #[test]
    fn curvature_follows_the_family_and_projective_has_none() {
        assert_eq!(GeometryFamily::Hyperbolic.curvature(), Some(-1.0));
        assert_eq!(GeometryFamily::Spherical.curvature(), Some(1.0));
        assert_eq!(GeometryFamily::Projective.curvature(), None);
        assert!(!GeometryFamily::Projective.has_metric());
    }

    #[test]
    fn mismatched_family_and_model_are_rejected() {
        for family in [
            GeometryFamily::Euclidean,
            GeometryFamily::Hyperbolic,
            GeometryFamily::Spherical,
            GeometryFamily::Projective,
            GeometryFamily::CayleyKlein,
            GeometryFamily::Normed,
            GeometryFamily::Hilbert,
            GeometryFamily::Inversive,
            GeometryFamily::Finite,
            GeometryFamily::Origami,
        ] {
            assert!(GeometryConfig::new(family).validate().is_ok());
        }
        let bad = GeometryConfig {
            family: GeometryFamily::Projective,
            model: GeometryModel::PoincareDisk,
            ..GeometryConfig::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn the_projective_disk_is_a_view_of_the_projective_family_only() {
        let disk = |family| GeometryConfig {
            family,
            model: GeometryModel::ProjectiveDisk,
            ..GeometryConfig::default()
        };
        assert!(disk(GeometryFamily::Projective).validate().is_ok());
        assert!(disk(GeometryFamily::Spherical).validate().is_err());
        assert!(disk(GeometryFamily::Euclidean).validate().is_err());
    }

    #[test]
    fn only_a_cayley_klein_plane_has_a_signature_and_it_is_in_the_square() {
        let mut ck = GeometryConfig::new(GeometryFamily::CayleyKlein);
        assert!(ck.validate().is_ok());
        ck.signature = Some(SignatureConfig { k1: 1.0, k2: -1.0 });
        assert!(ck.validate().is_ok());
        ck.signature = Some(SignatureConfig { k1: 1.5, k2: 0.0 });
        assert!(ck.validate().is_err());
        ck.signature = None;
        assert!(ck.validate().is_err());
        let mut flat = GeometryConfig::new(GeometryFamily::Euclidean);
        flat.signature = Some(SignatureConfig { k1: 0.0, k2: 1.0 });
        assert!(flat.validate().is_err());
    }
}
