//! The geometries that each have a module of their own here, and the one joint by which they are part of a document.
//!
//! What such a geometry keeps in the file is its variant of [`PlaneConfig`]; what it answers is its [`Plane`]. Everywhere else
//! in the engine there is a single question for all of them (`Construction::own_plane`), so that another one is added with its
//! module, its name in [`crate::geometry::GeometryFamily`] and its lines in this file. What only one of them can build is an
//! [`ObjectKind::Built`], and what only it can tell the app goes through [`Plane::ask`].

pub mod affine;
pub mod car;
pub mod double_torus;
pub mod horizon;
pub mod laguerre;
mod laid;
mod lorentz;
pub mod moulton;
pub mod padic;
pub(crate) mod raised;
mod shared;
pub mod tropical;
pub mod universe;

use crate::export::Scene;
use crate::geometry::{GeometryConfig, GeometryFamily};
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, Vec3};
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The settings of a geometry that has a module here, in the file under its name. They are copied about with the document, so
/// the corners of a curve are kept in place too.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaneConfig {
    Affine(affine::Affine),
    Moulton(moulton::Moulton),
    DoubleTorus(double_torus::DoubleTorus),
    Padic(padic::Padic),
    Tropical(tropical::Tropical),
    Universe(universe::Universe),
    Horizon(horizon::Horizon),
    Laguerre(laguerre::Laguerre),
    Car(car::Car),
}

impl PlaneConfig {
    /// What a new document of `family` has; `None` for the families that are computed elsewhere.
    pub fn usual(family: GeometryFamily) -> Option<Self> {
        Some(match family {
            GeometryFamily::Affine => Self::Affine(Default::default()),
            GeometryFamily::Moulton => Self::Moulton(Default::default()),
            GeometryFamily::DoubleTorus => Self::DoubleTorus(Default::default()),
            GeometryFamily::Padic => Self::Padic(Default::default()),
            GeometryFamily::Tropical => Self::Tropical(Default::default()),
            GeometryFamily::Universe => Self::Universe(Default::default()),
            GeometryFamily::Horizon => Self::Horizon(Default::default()),
            GeometryFamily::Laguerre => Self::Laguerre(Default::default()),
            GeometryFamily::Car => Self::Car(Default::default()),
            _ => return None,
        })
    }

    /// The family with this name in a file, when it has a module here.
    pub fn family_named(name: &str) -> Option<GeometryFamily> {
        let name: serde::de::value::StrDeserializer<serde::de::value::Error> =
            serde::de::IntoDeserializer::into_deserializer(name);
        let family = GeometryFamily::deserialize(name).ok()?;
        Self::usual(family).map(|_| family)
    }

    pub fn family(&self) -> GeometryFamily {
        match self {
            Self::Affine(_) => GeometryFamily::Affine,
            Self::Moulton(_) => GeometryFamily::Moulton,
            Self::DoubleTorus(_) => GeometryFamily::DoubleTorus,
            Self::Padic(_) => GeometryFamily::Padic,
            Self::Tropical(_) => GeometryFamily::Tropical,
            Self::Universe(_) => GeometryFamily::Universe,
            Self::Horizon(_) => GeometryFamily::Horizon,
            Self::Laguerre(_) => GeometryFamily::Laguerre,
            Self::Car(_) => GeometryFamily::Car,
        }
    }

    pub(crate) fn plane(&self) -> &dyn Plane {
        match self {
            Self::Affine(plane) => plane,
            Self::Moulton(plane) => plane,
            Self::DoubleTorus(plane) => plane,
            Self::Padic(plane) => plane,
            Self::Tropical(plane) => plane,
            Self::Universe(plane) => plane,
            Self::Horizon(plane) => plane,
            Self::Laguerre(plane) => plane,
            Self::Car(plane) => plane,
        }
    }
}

/// What is built in one of these geometries alone. `of` of the object is what it is made of, in the order said here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Built {
    /// Where a point goes by the affine map that takes three points to three others: the point, the three, the others.
    AffineImage,
    /// A tropical curve by the numbers of its terms 1, x, y, x², xy, y², and for degree 3 also x³, x²y, xy², y³.
    TropicalCurve,
    /// A p-adic triangle by its three corners.
    PadicTriangle,
    /// What stays where it is in an expanding universe, by one event of it.
    Galaxy,
    /// What can be seen from an event: the light that has come since the beginning, and the farthest galaxies it is from.
    ParticleHorizon,
    /// The last light that reaches the galaxy of an event, however long one waits.
    EventHorizon,
    /// Light that one clock sends at equal times to another: the two, the time between and how many.
    Signals,
    /// What falls freely into a black hole from rest far away, by one event of it.
    Faller,
    /// What stays at its distance from a black hole, by one event of it.
    Hovering,
    /// The line through two points that goes from the second to the first.
    TurnedLine,
    /// The circle about a point through another that goes round clockwise.
    TurnedCircle,
    /// The circle that touches three lines, in the directions they go.
    TouchingCircle,
    /// A line that touches two circles, either of which can be a point: from the first to the second (0) or back (1).
    CommonTangent,
    /// A car by the place in the middle of its rear axle and the direction it looks in.
    Car,
    /// The shortest way from one car to another.
    Drive,
    /// Where a car can be after a drive of at most some length.
    InReach,
}

/// What an object can be used as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Point,
    Curve,
    /// Neither: it is looked at only.
    Picture,
}

impl Built {
    pub fn is_line(self) -> bool {
        matches!(self, Self::TurnedLine | Self::CommonTangent)
    }

    pub fn is_circle(self) -> bool {
        matches!(self, Self::TurnedCircle | Self::TouchingCircle)
    }

    pub fn role(self) -> Role {
        match self {
            Self::AffineImage => Role::Point,
            Self::TropicalCurve | Self::Galaxy | Self::Faller | Self::Hovering | Self::Drive => {
                Role::Curve
            }
            Self::TurnedLine | Self::TurnedCircle => Role::Curve,
            Self::TouchingCircle | Self::CommonTangent => Role::Curve,
            Self::PadicTriangle
            | Self::ParticleHorizon
            | Self::EventHorizon
            | Self::Signals
            | Self::Car
            | Self::InReach => Role::Picture,
        }
    }
}

/// A curve as it is drawn: `x0, y0, x1, y1, …`, a new run after the mark that [`Construction::view_curves`] has.
pub(crate) type Drawn = (ObjectId, Vec<f64>);

/// What a geometry has to answer. What has a usual answer here is left out by those that have nothing to say of it.
pub(crate) trait Plane {
    /// Whether its figures are those of the Euclidean plane, computed and drawn there. What this trait asks of points and
    /// curves is then never asked.
    fn flat(&self) -> bool {
        false
    }

    /// Whether the numbers in the file make sense.
    fn is_valid(&self) -> bool;

    /// Whether an object of this kind means something here.
    fn supports(&self, kind: &ObjectKind) -> bool;

    /// Whether this can be measured here.
    fn measures(&self, _quantity: Quantity) -> bool {
        false
    }

    /// Whether the objects fit together, beyond what is asked of them in every geometry.
    fn check(&self, _c: &Construction) -> Result<(), GeometryError> {
        Ok(())
    }

    /// Where a point asked for at `at` goes, or `None` where there is no place for it.
    fn admit(&self, at: Vec2) -> Option<Vec2> {
        Some(at)
    }

    /// Where the free points `at` of a copy go, about `by` from where they are. `None` to shift them all by just that.
    fn beside(&self, _c: &Construction, _at: &[Vec2], _by: Vec2) -> Option<Vec<Vec2>> {
        None
    }

    /// Whether a point of the flat plane has a place here when its figure is brought here.
    fn takes(&self, at: Vec2) -> bool {
        self.admit(at).is_some()
    }

    /// The points that are defined.
    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2>;

    /// Whether there is such a line or other curve now.
    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool;

    /// The same for any object.
    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool;

    /// The most often that two curves meet.
    fn most_meetings(&self) -> usize {
        4
    }

    /// Where two curves meet, in the order that the number of an intersection counts.
    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2>;

    /// The parameters of a point that goes once along a curve; `None` when none runs along it.
    fn range(&self, _c: &Construction, _curve: ObjectId) -> Option<(f64, f64)> {
        None
    }

    /// The parameter of the place on a curve nearest to `near`.
    fn project(&self, _c: &Construction, _curve: ObjectId, _near: Vec2) -> Option<f64> {
        None
    }

    /// Every curve as it is drawn, in ID order.
    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn>;

    /// Every angle as `(id, vertex, first arm, anticlockwise sweep, size)`.
    fn angles(&self, _c: &Construction) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        Vec::new()
    }

    fn measurements(&self, _c: &Construction, _pixels_per_unit: f64) -> Vec<Measurement> {
        Vec::new()
    }

    /// The picture as it is exported, where it is more than the curves and points.
    fn scene(&self, _c: &Construction) -> Option<Scene> {
        None
    }

    /// The figure in space, `rise` of the way from the flat picture. A geometry without a 3D view has none.
    fn items(&self, _c: &Construction, _rise: f64) -> Vec<Item> {
        Vec::new()
    }

    /// The surface of the 3D view in rows of places, to fill it with colour (see `Construction::curved_surface_mesh`).
    fn skin(&self, _rise: f64) -> Vec<f64> {
        Vec::new()
    }

    /// The place under a ray in the 3D view.
    fn under(&self, _c: &Construction, _origin: Vec3, _direction: Vec3) -> Option<Vec2> {
        None
    }

    /// The same while something is held that is at `held`: where places have heights of their own it stays at its height.
    fn under_held(
        &self,
        c: &Construction,
        origin: Vec3,
        direction: Vec3,
        _held: Vec2,
    ) -> Option<Vec2> {
        self.under(c, origin, direction)
    }

    /// Whether lengths come in kinds here, written as a proper distance `σ` or a proper time `τ`.
    fn is_spacetime(&self) -> bool {
        false
    }

    /// How the flat picture lies in space (see `Construction::flat_in_space`).
    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        None
    }

    /// The figure of `c` when these settings take the place of its own. The places of its points stay unless this says otherwise.
    fn changed(&self, _c: &mut Construction) {}

    /// The numbers of a built object after it has been taken hold of within `reach` of `from` and pulled to `to`; `None` for
    /// one that is not moved so.
    fn pulled(
        &self,
        _c: &Construction,
        _id: ObjectId,
        _from: Vec2,
        _to: Vec2,
        _reach: f64,
    ) -> Option<Vec<f64>> {
        None
    }

    /// What the app wants to know of this geometry alone.
    fn ask(&self, _c: &Construction, _what: &str, _with: &[f64]) -> Vec<f64> {
        Vec::new()
    }
}

impl Construction {
    /// An empty document of a geometry that has a module here.
    pub fn new_plane(config: PlaneConfig) -> Self {
        Self {
            geometry: GeometryConfig {
                plane: Some(config),
                ..GeometryConfig::new(config.family())
            },
            ..Self::new()
        }
    }

    /// The geometry of this document, when it has a module here: what may be built, measured and asked in it.
    pub(crate) fn plane_rules(&self) -> Option<&dyn Plane> {
        self.geometry.plane.as_ref().map(PlaneConfig::plane)
    }

    /// The same, when it also computes its figures itself.
    pub(crate) fn own_plane(&self) -> Option<&dyn Plane> {
        self.plane_rules().filter(|plane| !plane.flat())
    }

    pub(crate) fn validate_plane(&self) -> Result<(), GeometryError> {
        let wrong = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        let Some(plane) = self.plane_rules() else {
            return wrong("this geometry needs its settings");
        };
        if !self.solids.is_empty() || !self.constraints.is_empty() {
            return wrong("solids and constraints are not supported in this geometry");
        }
        if !self.objects.iter().all(|o| plane.supports(&o.kind)) {
            return wrong("some of these objects are not supported in this geometry");
        }
        let homeless = |o: &crate::GeometryObject| matches!(o.kind, ObjectKind::Point { position } if plane.admit(position) != Some(position));
        if self.objects.iter().any(homeless) {
            return wrong("a point is where this geometry has no place");
        }
        plane.check(self)
    }

    /// The same figure with other settings of its geometry.
    pub(crate) fn with_plane(&self, config: PlaneConfig) -> Result<Self, GeometryError> {
        if self.geometry.family != config.family() || !config.plane().is_valid() {
            return Err(GeometryError::InvalidProject(
                "this geometry cannot have these settings".into(),
            ));
        }
        let mut out = self.clone();
        config.plane().changed(&mut out);
        out.geometry.plane = Some(config);
        out.validate()?;
        Ok(out)
    }

    /// Adds what only this geometry can build. It must be there now.
    pub fn add_built(
        &mut self,
        what: Built,
        of: Vec<ObjectId>,
        numbers: Vec<f64>,
    ) -> Result<ObjectId, GeometryError> {
        let kind = ObjectKind::Built { what, of, numbers };
        for id in kind.dependencies() {
            self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        }
        let known = self
            .plane_rules()
            .is_some_and(|plane| plane.supports(&kind));
        if !known {
            return Err(GeometryError::InvalidProject(
                "this object exists only in another geometry".into(),
            ));
        }
        let id = self.push_object(kind)?;
        if let Err(error) = self.validate_plane() {
            self.objects.pop();
            self.next_id -= 1;
            return Err(error);
        }
        Ok(id)
    }

    fn numbers_of(&mut self, id: ObjectId) -> Option<&mut Vec<f64>> {
        match &mut self.objects.iter_mut().find(|o| o.id == id)?.kind {
            ObjectKind::Built { numbers, .. } => Some(numbers),
            _ => None,
        }
    }

    /// Gives an object that only this geometry can build other numbers, as many as it has.
    pub fn set_numbers(&mut self, id: ObjectId, to: Vec<f64>) -> Result<(), GeometryError> {
        let fits = |now: &Vec<f64>| now.len() == to.len() && to.iter().all(|n| n.is_finite());
        if !self.numbers_of(id).is_some_and(|now| fits(now)) {
            return Err(GeometryError::InvalidProject(
                "this object does not have such numbers".into(),
            ));
        }
        let was = self.numbers_of(id).map(|now| std::mem::replace(now, to));
        let fits = self.validate_plane();
        if let (true, Some(now), Some(was)) = (fits.is_err(), self.numbers_of(id), was) {
            *now = was;
        }
        fits
    }

    /// Pulls such an object by the place `from` on it, or within `reach` of it, to `to`. What it `began` with are the numbers
    /// it had when it was taken hold of.
    pub(crate) fn pull_built(
        &mut self,
        id: ObjectId,
        began: Option<Vec<f64>>,
        [from, to]: [Vec2; 2],
        reach: f64,
    ) -> Result<(), GeometryError> {
        let mut start = self.clone();
        if let (Some(now), Some(began)) = (start.numbers_of(id), began) {
            *now = began;
        }
        let pulled = start
            .own_plane()
            .and_then(|plane| plane.pulled(&start, id, from, to, reach));
        match pulled {
            Some(numbers) if to.is_valid() => self.set_numbers(id, numbers),
            _ => Err(GeometryError::Refused(
                "this cannot be taken hold of here".into(),
            )),
        }
    }

    /// The coordinates of a place: along its two arrows in an affine plane.
    pub(crate) fn counted(&self, p: Vec2) -> Vec2 {
        match self.geometry.plane {
            Some(PlaneConfig::Affine(plane)) => plane.numbers(p),
            _ => p,
        }
    }

    /// Whether the geometry of this document has a module here that computes its figures.
    pub fn has_own_plane(&self) -> bool {
        self.own_plane().is_some()
    }

    /// The figure of such a geometry in space, `rise` of the way from the flat picture.
    pub fn plane_items(&self, rise: f64) -> Vec<Item> {
        self.own_plane()
            .map_or_else(Vec::new, |plane| plane.items(self, rise))
    }

    /// The surface that such a geometry has in its 3D view.
    pub fn plane_skin(&self, rise: f64) -> Vec<f64> {
        self.own_plane()
            .map_or_else(Vec::new, |plane| plane.skin(rise))
    }

    /// The place of such a geometry under a ray in its 3D view.
    pub fn plane_under(&self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        self.own_plane()?.under(self, origin, direction)
    }

    /// The same while something is held that is at `held`.
    pub fn plane_under_held(&self, origin: Vec3, direction: Vec3, held: Vec2) -> Option<Vec2> {
        self.own_plane()?.under_held(self, origin, direction, held)
    }

    /// What the app asks of this geometry alone; nothing in the others.
    pub fn ask_plane(&self, what: &str, with: &[f64]) -> Vec<f64> {
        self.plane_rules()
            .map_or_else(Vec::new, |plane| plane.ask(self, what, with))
    }
}
