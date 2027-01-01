//! Bending a construction: the Euclidean, hyperbolic, spherical and elliptic planes as one plane whose
//! curvature is chosen.
//!
//! The curved engines compute on the planes of curvature −1 and +1. The plane of curvature `K / u²` is one
//! of those at another size: with `L = u / √|K|`, what is kept at `p` lies at `2L p` on the flat picture and
//! a length the engine calls `d` measures `L d`. So bending is a change of the size in which the same
//! construction is kept, and changes engines where the sign of `K` does. At `K = 0` the flat picture is the
//! Euclidean plane itself, so that what is built there comes back unchanged from being bent.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::constraints::{plane_distance, SolveStatus, System, SOLVE_TOLERANCE};
use crate::geometry::{GeometryConfig, GeometryFamily, GeometryModel};
use crate::hyperbolic::IDEAL_TOLERANCE;
use crate::measure::Quantity;
use crate::planes::PlaneConfig;
use crate::quotient::Glue;
use crate::solid::{SolidId, SolidKind};
use crate::view::ViewMap;
use crate::{
    project_parameter, Constraint, Construction, Figure, GeometryError, ObjectId, ObjectKind, Vec2,
};

/// Curvatures closer to zero than this are zero, and the nearest to zero a curved plane comes.
pub const MIN_CURVATURE: f64 = 0.01;
/// A length shorter than this is not one to keep.
const MIN_LENGTH: f64 = 1.0e-9;
/// Past this many points or lengths the solver is too slow to run on every frame of a bend.
const MOST_POINTS: usize = 250;
const MOST_LENGTHS: usize = 400;
/// How much the solver may have computed (see [`System::work`]) before no more lengths are tried one after another.
const MOST_WORK: usize = 100_000;

/// What a bend keeps, as measured before it.
#[derive(Debug, Clone, PartialEq)]
enum Kept {
    /// The point stays where the radial map put it.
    Anchor(ObjectId),
    /// The length between two points.
    Length(ObjectId, ObjectId, f64),
    /// A point's distance from the origin.
    Origin(ObjectId, f64),
}

/// What was decided to keep in the first frame of a bend, so that its other frames need not decide again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LengthPlan {
    kept: Vec<Kept>,
    loosened: usize,
    /// The lengths were too hard to keep, so that only the distances from the origin are.
    only_reach: bool,
}
/// The farthest a unit chosen for a figure lets it reach, in the disk the engines work in.
const FITTED_REACH: f64 = 0.5;

/// What in a construction has no meaning at the curvature asked for.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Blockers {
    pub objects: Vec<ObjectId>,
    /// Indices into [`Construction::constraints`].
    pub constraints: Vec<usize>,
    pub solids: Vec<SolidId>,
    /// Whether there are 3D items of an imported file, which only the flat plane has.
    pub scene: bool,
}

impl Blockers {
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
            && self.constraints.is_empty()
            && self.solids.is_empty()
            && !self.scene
    }
}

/// The curvature asked for, within `[-1, 1]` and zero when nearly so.
pub fn settle_curvature(k: f64) -> Result<f64, GeometryError> {
    if !k.is_finite() {
        return Err(GeometryError::InvalidCoordinate);
    }
    Ok(if k.abs() < MIN_CURVATURE {
        0.0
    } else {
        k.clamp(-1.0, 1.0)
    })
}

/// The family of the plane of curvature `k`.
fn family_of(k: f64, elliptic: bool) -> GeometryFamily {
    if k < 0.0 {
        GeometryFamily::Hyperbolic
    } else if k == 0.0 {
        GeometryFamily::Euclidean
    } else if elliptic {
        GeometryFamily::Elliptic
    } else {
        GeometryFamily::Spherical
    }
}

/// The smallest of 1, 2, 5, 10, 20, ... that is at least `need`.
/// How far out, in length scales doubled, a point can be carried before the engines cannot tell it from the
/// boundary of the hyperbolic plane, or from the far side of the sphere.
const FARTHEST_HYPERBOLIC: f64 = 9.0;
const FARTHEST_SPHERICAL: f64 = 0.99 * std::f64::consts::FRAC_PI_2;

/// Where coordinates of one plane go in another: every point keeps its direction from the origin and its
/// distance from it, as measured, so what is far from the origin is drawn in or spread out the most.
#[derive(Clone, Copy, PartialEq)]
struct Radial {
    /// The sign of the curvature and the length scale, before and after.
    from: (f64, f64),
    to: (f64, f64),
}

impl Radial {
    /// The distance from the origin of a point kept at radius `r`.
    fn distance(state: (f64, f64), r: f64) -> f64 {
        match state {
            (sign, l) if sign < 0.0 => 2.0 * l * r.atanh(),
            (sign, l) if sign > 0.0 => 2.0 * l * r.atan(),
            _ => r,
        }
    }

    /// The radius at which a point that far from the origin is kept.
    fn radius(state: (f64, f64), distance: f64) -> f64 {
        match state {
            (sign, l) if sign < 0.0 => (distance / (2.0 * l)).tanh(),
            (sign, l) if sign > 0.0 => (distance / (2.0 * l)).tan(),
            _ => distance,
        }
    }

    /// The factor by which a point kept at radius `r` moves out from the origin, or in.
    fn factor(self, r: f64) -> f64 {
        // What is at infinity stays there, and has no distance to keep.
        let at_infinity = self.from.0 < 0.0 && r >= 1.0 - IDEAL_TOLERANCE;
        if self.from == self.to || r <= 0.0 || at_infinity {
            return 1.0;
        }
        Self::radius(self.to, Self::distance(self.from, r)) / r
    }

    fn point(self, p: Vec2) -> Vec2 {
        p * self.factor(p.length())
    }

    fn solid(self, p: crate::space::Vec3) -> crate::space::Vec3 {
        p.scale(self.factor(p.dot(p).sqrt()))
    }
}

/// Whether this is the flat plane with another metric, or with its sides glued.
pub(crate) fn is_flat_variant(family: GeometryFamily) -> bool {
    matches!(
        family,
        GeometryFamily::Minkowski
            | GeometryFamily::CayleyKlein
            | GeometryFamily::Normed
            | GeometryFamily::Hilbert
            | GeometryFamily::Riemannian
            | GeometryFamily::Inversive
            | GeometryFamily::Finite
            | GeometryFamily::Torus
            | GeometryFamily::Mobius
            | GeometryFamily::KleinBottle
            | GeometryFamily::Polyhedral
            | GeometryFamily::Origami
    ) || PlaneConfig::usual(family).is_some()
}

/// Asks of `system` what it has room for among `parts`, those before the others, on top of what is `asked` already:
/// all at once, and where that fails one half after the other.
fn admit(system: &mut System, asked: &mut [bool], parts: &[usize]) {
    if parts.is_empty() || system.work.get() > MOST_WORK {
        return;
    }
    parts.iter().for_each(|i| asked[*i] = true);
    let held = system.hold(asked);
    let left: Vec<usize> = parts.iter().copied().filter(|i| !held[*i]).collect();
    left.iter().for_each(|i| asked[*i] = false);
    if parts.len() > 1 {
        let (first, second) = left.split_at(left.len() / 2);
        admit(system, asked, first);
        admit(system, asked, second);
    }
}

pub(crate) fn round_up(need: f64) -> f64 {
    if need <= 1.0 {
        return 1.0;
    }
    let power = 10_f64.powf(need.log10().floor());
    [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|u| *u >= need)
        .unwrap_or(10.0 * power)
}

impl Construction {
    /// Whether this document is one of the planes that bend into each other.
    pub fn bends(&self) -> bool {
        matches!(
            self.geometry.family,
            GeometryFamily::Euclidean
                | GeometryFamily::Hyperbolic
                | GeometryFamily::Spherical
                | GeometryFamily::Elliptic
                | GeometryFamily::Curvature
        )
    }

    /// The parameter a point on `curve` has when it stands as near to `near` as it can.
    pub(crate) fn project_on(&self, curve: ObjectId, near: Vec2) -> Result<f64, GeometryError> {
        if self.is_curved() {
            self.curved_project(curve, near)
        } else {
            let figure = Figure::of(self);
            if figure.is_graph(curve) {
                figure.nearest_on_graph(curve, near)
            } else {
                let positions = self.positions();
                project_parameter(self.curve(curve, &positions)?, near)
            }
        }
        .ok_or(GeometryError::DegenerateDefinition)
    }

    /// The curvature as the slider has it, in `[-1, 1]`.
    pub fn bend_curvature(&self) -> f64 {
        match self.geometry.family {
            GeometryFamily::Hyperbolic => self.geometry.curvature.unwrap_or(-1.0),
            GeometryFamily::Spherical | GeometryFamily::Elliptic => {
                self.geometry.curvature.unwrap_or(1.0)
            }
            GeometryFamily::Curvature => self.geometry.curvature.unwrap_or(0.0),
            _ => 0.0,
        }
    }

    /// `(c, l)`: what is kept at `p` lies at `c p` on the flat picture, and a length kept as `d` measures `l d`.
    pub(crate) fn scales(&self) -> (f64, f64) {
        match self.geometry.family {
            GeometryFamily::Hyperbolic | GeometryFamily::Spherical | GeometryFamily::Elliptic => {
                let l = self.geometry.unit.unwrap_or(1.0) / self.bend_curvature().abs().sqrt();
                (2.0 * l, l)
            }
            _ => (1.0, 1.0),
        }
    }

    /// How much longer a length measures than the engine of the document makes it.
    pub(crate) fn length_scale(&self) -> f64 {
        self.scales().1
    }

    /// The construction as it is shown to a person: [`Construction::shown`], with every length it holds as
    /// it measures.
    pub fn presented(&self) -> Cow<'_, Construction> {
        let shown = self.shown();
        let l = self.length_scale();
        if l == 1.0 {
            return shown;
        }
        let mut out = shown.into_owned();
        out.scale_lengths(l);
        Cow::Owned(out)
    }

    fn scale_lengths(&mut self, by: f64) {
        for object in &mut self.objects {
            match &mut object.kind {
                ObjectKind::CircleRadius { radius, .. } => *radius *= by,
                ObjectKind::Offset { length, .. } => *length *= by,
                _ => {}
            }
        }
        for constraint in &mut self.constraints {
            if let Constraint::Distance { value, .. } = constraint {
                *value *= by;
            }
        }
        for solid in &mut self.solids {
            if let SolidKind::SphereRadius { radius, .. } = &mut solid.kind {
                *radius *= by;
            }
        }
    }

    /// A unit of curvature in which the figure, built flat, lies well inside the disk at `K = -1`.
    pub(crate) fn fitting_unit(&self) -> f64 {
        let at = |id: &ObjectId| match self.get(*id).map(|o| &o.kind) {
            Some(ObjectKind::Point { position }) => Some(*position),
            _ => None,
        };
        let reach = self
            .objects
            .iter()
            .filter_map(|object| match &object.kind {
                ObjectKind::Point { position } => Some(position.length()),
                ObjectKind::Circle { center, through } => {
                    let c = at(center)?;
                    Some(c.length() + c.distance(at(through)?))
                }
                ObjectKind::CircleRadius { center, radius } => Some(at(center)?.length() + radius),
                _ => None,
            })
            .fold(0.0, f64::max);
        round_up(reach / (2.0 * FITTED_REACH))
    }

    fn config_for(&self, k: f64, elliptic: bool) -> GeometryConfig {
        if k == 0.0 {
            return GeometryConfig::new(GeometryFamily::Euclidean);
        }
        let family = family_of(k, elliptic);
        // Leaving the flat plane, nothing is measured in the unit yet, so it is chosen for the figure.
        let unit = if self.bend_curvature() != 0.0 {
            self.geometry.unit.unwrap_or(1.0)
        } else {
            self.fitting_unit()
        };
        // A model chosen for this geometry stays; another geometry is shown in its own disk or sphere.
        let kept =
            family == self.geometry.family && self.geometry.model != GeometryModel::CurvaturePlane;
        let model = if kept {
            self.geometry.model
        } else {
            family.default_model()
        };
        GeometryConfig {
            family,
            model,
            curvature: Some(k),
            unit: Some(unit),
            signature: None,
            gauge: None,
            domain: None,
            surface: None,
            strings: false,
            // A kaleidoscope goes on as long as the plane is curved the way its tiles need.
            symmetry: self.geometry.symmetry.filter(|s| s.is_valid(family)),
            motion: None,
            polyhedron: None,
            space: self.geometry.space && family == GeometryFamily::Spherical,
            finite: None,
            paper: None,
            plane: None,
            passing: None,
        }
    }

    /// A document as it is worked on: a curved plane with its curvature set. Nothing moves and nothing
    /// measures differently. A file of the curved plane there used to be becomes the plane of its curvature.
    pub fn opened(&self) -> Result<Self, GeometryError> {
        let unset =
            self.geometry.family != GeometryFamily::Euclidean && self.geometry.curvature.is_none();
        let old = self.geometry.family == GeometryFamily::Curvature
            || self.geometry.model == GeometryModel::CurvaturePlane;
        if !self.bends() || !(unset || old) {
            return Ok(self.clone());
        }
        let elliptic = self.geometry.family == GeometryFamily::Elliptic;
        let mut out = self.bent(self.bend_curvature(), elliptic)?;
        if !old {
            // A text is saved where it is drawn, in the picture as large as it is worked on.
            for (now, was) in out.objects.iter_mut().zip(&self.objects) {
                if let ObjectKind::Text { .. } = was.kind {
                    now.kind = was.kind.clone();
                }
            }
        }
        Ok(out)
    }

    /// The construction as it is saved. A plane bent no further than the engines compute it is written the
    /// way such files always were, so that earlier versions still open it.
    pub(crate) fn portable(&self) -> Cow<'_, Self> {
        let as_computed = self.geometry.unit == Some(1.0) && self.bend_curvature().abs() == 1.0;
        // No earlier version opens a kaleidoscope or the 3-sphere.
        let new = self.geometry.symmetry.is_some() || self.geometry.space;
        if !as_computed || new || self.geometry.model == GeometryModel::CurvaturePlane {
            return Cow::Borrowed(self);
        }
        let mut out = self.clone();
        out.geometry = GeometryConfig::new(self.geometry.family);
        out.geometry.model = self.geometry.model;
        // Something bent past the boundary has no place in the older form.
        match out.validate() {
            Ok(()) => Cow::Owned(out),
            Err(_) => Cow::Borrowed(self),
        }
    }

    /// What has no meaning at curvature `k` (in the elliptic plane rather than on the sphere when `elliptic`).
    pub fn bend_blockers(&self, k: f64, elliptic: bool) -> Blockers {
        let target = family_of(k, elliptic);
        let mut out = Blockers::default();
        if target != self.geometry.family {
            let probe = Construction {
                geometry: GeometryConfig::new(target),
                ..Construction::new()
            };
            out.objects = self
                .objects
                .iter()
                .filter(|object| {
                    !probe.kind_supported(&object.kind)
                        || matches!(&object.kind, ObjectKind::Measure { quantity, .. }
                            if !quantity.supported_in(target))
                })
                .map(|object| object.id)
                .collect();
            // Only the hyperbolic plane has points at infinity.
            out.objects.extend(self.ideal_points());
            out.constraints = (0..self.constraints.len())
                .filter(|i| !self.constraints[*i].applies_in(target))
                .collect();
            out.solids = self.solids.iter().map(|s| s.id).collect();
            out.scene = !self.space.is_empty();
        } else if self.is_sphere_space() {
            out.solids = self.solids_too_far(k, elliptic);
        }
        out.objects.extend(self.too_far(k, elliptic));
        out.objects.sort_unstable();
        out.objects.dedup();
        out
    }

    /// The free points too far from the origin to be told from the boundary, or from the far side of the
    /// sphere, at curvature `k`.
    fn too_far(&self, k: f64, elliptic: bool) -> Vec<ObjectId> {
        if k == 0.0 || self.geometry.family == GeometryFamily::Curvature {
            return Vec::new();
        }
        let config = self.config_for(k, elliptic);
        let l = config.unit.unwrap_or(1.0) / k.abs().sqrt();
        let limit = if k < 0.0 {
            FARTHEST_HYPERBOLIC
        } else {
            FARTHEST_SPHERICAL
        };
        let from = self.state();
        self.objects
            .iter()
            .filter(|object| match object.kind {
                ObjectKind::Point { position } => {
                    let d = Radial::distance(from, position.length());
                    d.is_finite() && d / (2.0 * l) > limit
                }
                _ => false,
            })
            .map(|object| object.id)
            .collect()
    }

    /// The objects of the 3-sphere for which it would be too small at curvature `k`: points too far from the origin, as in
    /// [`Self::too_far`], and spheres whose radius would be more than the largest distance.
    fn solids_too_far(&self, k: f64, elliptic: bool) -> Vec<SolidId> {
        let l = self.config_for(k, elliptic).unit.unwrap_or(1.0) / k.abs().sqrt();
        let from = self.state();
        let far = |kind: &SolidKind| match kind {
            SolidKind::Point { position } => {
                Radial::distance(from, position.length()) / (2.0 * l) > FARTHEST_SPHERICAL
            }
            SolidKind::SphereRadius { radius, .. } => {
                radius * self.length_scale() / l >= std::f64::consts::PI
            }
            _ => false,
        };
        self.solids
            .iter()
            .filter(|s| far(&s.kind))
            .map(|s| s.id)
            .collect()
    }

    /// The sign of the curvature and the length scale: what says where coordinates lie.
    fn state(&self) -> (f64, f64) {
        let k = self.bend_curvature();
        if k == 0.0 {
            (0.0, 1.0)
        } else {
            (k.signum(), self.scales().1)
        }
    }

    /// The construction as it would be at curvature `k`, with what has no meaning there left out: what is
    /// shown while a change of curvature is played.
    pub fn seen_at(&self, k: f64, elliptic: bool) -> Result<Self, GeometryError> {
        let k = settle_curvature(k)?;
        let mut out = self.clone();
        out.remove_blockers(k, elliptic)?;
        out.bent(k, elliptic)
    }

    /// Deletes what stands in the way of curvature `k`, with what is built on it.
    pub(crate) fn remove_blockers(&mut self, k: f64, elliptic: bool) -> Result<(), GeometryError> {
        let blockers = self.bend_blockers(k, elliptic);
        self.drop_blockers(&blockers, family_of(k, elliptic))
    }

    /// Deletes `blockers`, which have no meaning in `target`, with what is built on them.
    pub(crate) fn drop_blockers(
        &mut self,
        blockers: &Blockers,
        target: GeometryFamily,
    ) -> Result<(), GeometryError> {
        for id in &blockers.objects {
            if self.get(*id).is_some() {
                self.remove_object(*id)?;
            }
        }
        if !blockers.constraints.is_empty() {
            self.constraints.retain(|c| c.applies_in(target));
        }
        for id in &blockers.solids {
            if self.solids.iter().any(|s| s.id == *id) {
                self.delete_solid(*id)?;
            }
        }
        if blockers.scene {
            self.space = Default::default();
        }
        Ok(())
    }

    /// The same construction at curvature `k`. Every point keeps its direction and measured distance from
    /// the origin, and lengths that were typed stay as measured. Refused when something has no meaning there
    /// (see [`Construction::bend_blockers`]).
    pub fn bent(&self, k: f64, elliptic: bool) -> Result<Self, GeometryError> {
        self.bent_counting(k, elliptic).map(|(out, _)| out)
    }

    /// [`Construction::bent`], and how many of the lengths drawn could not be kept (see
    /// `keep_lengths`).
    pub fn bent_counting(&self, k: f64, elliptic: bool) -> Result<(Self, usize), GeometryError> {
        self.bent_planned(k, elliptic, &mut None)
    }

    /// [`Construction::bent_counting`] for the frames of one bend: what the first frame decides to keep is left
    /// in `plan` for the others.
    pub fn bent_planned(
        &self,
        k: f64,
        elliptic: bool,
        plan: &mut Option<LengthPlan>,
    ) -> Result<(Self, usize), GeometryError> {
        if !self.bends() {
            return Err(GeometryError::InvalidProject(
                "this geometry has no curvature to choose".into(),
            ));
        }
        let k = settle_curvature(k)?;
        if !self.bend_blockers(k, elliptic).is_empty() {
            return Err(GeometryError::InvalidProject(
                "some of the construction has no meaning there".into(),
            ));
        }
        let config = self.config_for(k, elliptic);
        if config == self.geometry {
            return Ok((self.clone(), 0));
        }
        self.converted(config, plan)
    }

    /// What stands in the way of the flat plane `target`: Euclidean, of spacetime, or glued. A curved plane
    /// is flattened first, with what that needs.
    pub fn switch_blockers(&self, target: GeometryFamily) -> Blockers {
        if self.bend_curvature() != 0.0 && !is_flat_variant(self.geometry.family) {
            let out = self.bend_blockers(0.0, false);
            if !out.is_empty() {
                return out;
            }
            return self
                .bent(0.0, false)
                .map_or(out, |flat| flat.switch_blockers(target));
        }
        if target == self.geometry.family {
            return Blockers::default();
        }
        if let Some(flat) = self.off_paper() {
            return flat.switch_blockers(target);
        }
        if let Some(plain) = self.undirected() {
            return plain.switch_blockers(target);
        }
        self.unsupported_in(target)
    }

    /// What has no meaning in `target`, or no place where it stands now.
    pub(crate) fn unsupported_in(&self, target: GeometryFamily) -> Blockers {
        let mut out = Blockers::default();
        let probe = Construction {
            geometry: GeometryConfig::new(target),
            ..Construction::new()
        };
        // Beyond the sides of a glued surface there is nothing: a point there would come back elsewhere.
        let sides = probe.glue().map(|g| (g.width / 2.0, g.height / 2.0));
        let carried = self.carried_to(probe.glue());
        out.objects = self
            .objects
            .iter()
            .filter(|object| {
                !probe.kind_supported(&object.kind)
                    || matches!(&object.kind, ObjectKind::Measure { quantity, .. }
                        if !quantity.supported_in(target))
                    || matches!((sides, &object.kind), (Some((x, y)), ObjectKind::Point { position })
                        if position.x.abs() > x || carried(*position).y.abs() > y)
                    || matches!((probe.own_plane(), &object.kind), (Some(plane), ObjectKind::Point { position })
                        if !plane.takes(*position))
            })
            .map(|object| object.id)
            .collect();
        out.objects.sort_unstable();
        out.constraints = (0..self.constraints.len())
            .filter(|i| !self.constraints[*i].applies_in(target))
            .collect();
        if target != GeometryFamily::Euclidean {
            out.solids = self.solids.iter().map(|s| s.id).collect();
            out.scene = !self.space.is_empty();
        }
        out
    }

    /// The same construction on the flat plane `target`, every point where it was. Refused when something
    /// has no meaning there (see [`Construction::switch_blockers`]); with `remove`, that is deleted instead,
    /// with what is built on it.
    pub(crate) fn switched(
        &self,
        target: GeometryFamily,
        remove: bool,
    ) -> Result<Result<Self, Blockers>, GeometryError> {
        // A polyhedron is entered with the solid it is (see `on_polyhedron`), and origami with its sheet (`on_paper`).
        let entered = matches!(target, GeometryFamily::Polyhedral | GeometryFamily::Origami);
        let flat_target =
            target == GeometryFamily::Euclidean || is_flat_variant(target) && !entered;
        if !flat_target || !(self.bends() || is_flat_variant(self.geometry.family)) {
            return Err(GeometryError::InvalidProject(
                "only the flat plane takes another metric or other sides".into(),
            ));
        }
        // A Cayley–Klein plane is the flat plane in its chart only where its distances are flat.
        if self.signature().is_some_and(|s| s.k1 != 0.0) && target != self.geometry.family {
            return Err(GeometryError::InvalidProject(
                "flatten the Cayley–Klein plane (K = 0) before leaving it".into(),
            ));
        }
        // Without its paper, what is on a sheet is a figure of the plane.
        let left = (target != self.geometry.family).then(|| self.undirected());
        let mut source = (self.off_paper())
            .or(left.flatten())
            .unwrap_or_else(|| self.clone());
        if self.is_origami() {
            // What is said of a crease pattern has no meaning without one.
            let blockers = source.unsupported_in(GeometryFamily::Euclidean);
            if remove {
                source.drop_blockers(&blockers, GeometryFamily::Euclidean)?;
            } else if !blockers.is_empty() {
                return Ok(Err(blockers));
            }
        }
        if self.bend_curvature() != 0.0 && !is_flat_variant(self.geometry.family) {
            if remove {
                source.remove_blockers(0.0, false)?;
            }
            let blockers = source.bend_blockers(0.0, false);
            if !blockers.is_empty() {
                return Ok(Err(blockers));
            }
            source = source.bent(0.0, false)?;
        }
        if source.geometry.family == target {
            return Ok(Ok(source));
        }
        // Black holes are the metric of their plane, not figures drawn in it: they stay behind, their centres do not.
        // The glued surfaces are chosen beside the curved ones, and are entered like them.
        if Glue::of(target).is_some() {
            source.leave_holes()?;
        } else {
            source
                .objects
                .retain(|o| !matches!(o.kind, ObjectKind::Hole { .. }));
        }
        if remove {
            let blockers = source.switch_blockers(target);
            source.drop_blockers(&blockers, target)?;
        }
        let mut blockers = source.switch_blockers(target);
        if !blockers.is_empty() {
            // A constraint that goes with them, or cannot be kept there either, is named too.
            if !remove && !source.constraints.is_empty() {
                if let Ok(after) = source.switched(target, true)? {
                    blockers.constraints = (0..source.constraints.len())
                        .filter(|i| !after.constraints.contains(&source.constraints[*i]))
                        .collect();
                }
            }
            return Ok(Err(blockers));
        }
        let mut out = source.clone();
        out.geometry = GeometryConfig::new(target);
        if target == GeometryFamily::CayleyKlein {
            // The flat plane it comes from: spacetime, or the Euclidean plane.
            let k2 = if source.geometry.family == GeometryFamily::Minkowski {
                -1.0
            } else {
                1.0
            };
            out.set_signature(0.0, k2)?;
        }
        let carried = source.carried_to(out.glue());
        for object in &mut out.objects {
            if let ObjectKind::Point { position } | ObjectKind::Text { position, .. } =
                &mut object.kind
            {
                *position = carried(*position);
            }
        }
        if out.is_finite_plane() {
            out.snap_to_places();
        }
        if let Some(config) = out.geometry.plane {
            for object in &mut out.objects {
                if let ObjectKind::Point { position } = &mut object.kind {
                    *position = config.plane().admit(*position).unwrap_or(*position);
                }
            }
        }
        out.rematch(&source, carried);
        // Round a glued surface points can be nearer to one another than they were, so what constrains them is solved
        // again. What cannot be kept there stands in the way like anything else without a meaning.
        while !out.constraints.is_empty() {
            let report = crate::constraints::solve(&mut out);
            if report.status != SolveStatus::Inconsistent || report.failing.is_empty() {
                break;
            }
            if !remove {
                return Ok(Err(Blockers {
                    constraints: report.failing,
                    ..Blockers::default()
                }));
            }
            for i in report.failing.into_iter().rev() {
                out.constraints.remove(i);
            }
        }
        out.validate()?;
        Ok(Ok(out))
    }

    /// Changes what this plane is kept as and nothing that is seen of it: a Cayley–Klein plane at the end of the Time
    /// slider (`k2 = 1`) is the ordinary plane of its curvature, on the elliptic plane rather than the sphere when
    /// `elliptic`, and spacetime the one at the other end. Every point stays where the chart has it and every length
    /// measures as it did, so that both sliders lead through all nine planes in one go. What has no meaning there, or
    /// no place in it, is in the way like where the plane bends.
    pub(crate) fn crossed(
        &self,
        elliptic: bool,
        remove: bool,
    ) -> Result<Result<Self, Blockers>, GeometryError> {
        let kept = self.geometry;
        let (k, target, config) = if let Some(s) = kept.signature.filter(|_| self.is_ck()) {
            if s.k2 != 1.0 {
                return Err(GeometryError::InvalidProject(
                    "only at the end of the Time slider is this an ordinary plane".into(),
                ));
            }
            let k = settle_curvature(s.k1)?;
            let target = family_of(k, elliptic);
            let straight = kept.model == GeometryModel::CayleyKleinChart;
            let model = match target {
                GeometryFamily::Hyperbolic if straight => GeometryModel::KleinDisk,
                GeometryFamily::Spherical | GeometryFamily::Elliptic if straight => {
                    GeometryModel::Gnomonic
                }
                _ => target.default_model(),
            };
            let config = GeometryConfig {
                model,
                curvature: Some(k).filter(|k| *k != 0.0),
                unit: (k != 0.0).then_some(kept.unit.unwrap_or(1.0)),
                ..GeometryConfig::new(target)
            };
            (k, target, config)
        } else if self.is_minkowski() || (self.bends() && kept.family != GeometryFamily::Curvature)
        {
            let k = self.bend_curvature();
            let straight = matches!(
                kept.model,
                GeometryModel::KleinDisk | GeometryModel::Gnomonic
            );
            let target = GeometryFamily::CayleyKlein;
            let config = GeometryConfig {
                model: if k == 0.0 || straight {
                    GeometryModel::CayleyKleinChart
                } else {
                    GeometryModel::CayleyKleinConformal
                },
                unit: kept.unit.filter(|u| *u != 1.0),
                signature: Some(crate::geometry::SignatureConfig {
                    k1: k,
                    k2: if self.is_minkowski() { -1.0 } else { 1.0 },
                }),
                ..GeometryConfig::new(target)
            };
            (k, target, config)
        } else {
            return Err(GeometryError::InvalidProject(
                "this is not one of the nine Cayley–Klein planes".into(),
            ));
        };
        let l = kept.unit.unwrap_or(1.0) / k.abs().sqrt();
        // Between the chart, where a point is `tan(d / l)` out (or `tanh`), and the picture the ordinary planes are kept
        // in, which has half the angle there.
        let moved = |p: Vec2| -> Option<Vec2> {
            if k == 0.0 {
                return Some(p);
            }
            if self.is_ck() {
                let q = p * (1.0 / l);
                let p = q * (1.0 / (1.0 + (1.0 + k.signum() * q.length().powi(2)).sqrt()));
                // Beyond the absolute, or too near to it, there is no such point.
                return (p.is_valid() && (k > 0.0 || p.length().atanh() <= FARTHEST_HYPERBOLIC))
                    .then_some(p);
            }
            // The chart has one half of the sphere, and nothing at infinity.
            let there = p * (2.0 * l / (1.0 - k.signum() * p.length().powi(2)));
            (p.length() < 1.0 - 1e3 * IDEAL_TOLERANCE && there.is_valid()).then_some(there)
        };
        let mut source = self.clone();
        // A free point of the elliptic plane may be kept as its opposite.
        if kept.family == GeometryFamily::Elliptic {
            let shown = self.positions();
            for object in &mut source.objects {
                if let ObjectKind::Point { position } = &mut object.kind {
                    *position = shown.get(&object.id).copied().unwrap_or(*position);
                }
            }
        }
        let mut blockers = source.unsupported_in(target);
        blockers
            .objects
            .extend(source.objects.iter().filter_map(|o| match o.kind {
                ObjectKind::Point { position } if moved(position).is_none() => Some(o.id),
                _ => None,
            }));
        blockers.objects.sort_unstable();
        blockers.objects.dedup();
        if !blockers.is_empty() {
            if !remove {
                return Ok(Err(blockers));
            }
            source.drop_blockers(&blockers, target)?;
        }
        let mut out = source.clone();
        out.geometry = config;
        let texts = out.view_map();
        // The straight pictures of the ordinary planes are twice as large as the chart.
        let doubled = |g: &GeometryConfig| {
            matches!(g.model, GeometryModel::KleinDisk | GeometryModel::Gnomonic)
        };
        let larger = match (doubled(&config), doubled(&kept)) {
            (true, _) => 2.0,
            (_, true) => 0.5,
            _ => 1.0,
        };
        for object in &mut out.objects {
            match &mut object.kind {
                ObjectKind::Point { position } => {
                    *position = moved(*position).unwrap_or(*position);
                }
                ObjectKind::Text {
                    position,
                    anchor: None,
                    ..
                } => {
                    let to = |p| moved(p).unwrap_or(Vec2::new(f64::NAN, f64::NAN));
                    *position = self.text_carried(&texts, *position, to, larger);
                }
                _ => {}
            }
        }
        for constraint in &mut out.constraints {
            if let Constraint::Fixed { x, y, .. } = constraint {
                let p = Vec2::new(*x, *y);
                let p = moved(p).unwrap_or(p);
                (*x, *y) = (p.x, p.y);
            }
        }
        out.rematch(&source, |p| moved(p).unwrap_or(p));
        out.validate()?;
        Ok(Ok(out))
    }

    fn converted(
        &self,
        config: GeometryConfig,
        plan: &mut Option<LengthPlan>,
    ) -> Result<(Self, usize), GeometryError> {
        let mut out = self.clone();
        out.geometry = config;
        let g = self.scales().1 / out.scales().1;
        // The curved plane there used to be kept its flat picture as it was: only the scale differs.
        let conformal =
            (self.geometry.family == GeometryFamily::Curvature).then(|| 1.0 / out.scales().0);
        let map = Radial {
            from: self.state(),
            to: out.state(),
        };
        let moved = |p: Vec2| match conformal {
            Some(f) if map.to.0 != 0.0 => p * f,
            Some(_) => p,
            None => map.point(p),
        };
        // A free point of the elliptic plane may be kept as its opposite; where opposite points are two,
        // the one that was shown is carried over.
        let sphere = matches!(
            config.family,
            GeometryFamily::Spherical | GeometryFamily::Elliptic
        );
        let shown =
            (self.geometry.family == GeometryFamily::Elliptic && !sphere).then(|| self.positions());
        let texts = out.view_map();
        for object in &mut out.objects {
            match &mut object.kind {
                ObjectKind::Point { position } => {
                    let at = shown.as_ref().and_then(|s| s.get(&object.id));
                    *position = moved(at.copied().unwrap_or(*position));
                }
                ObjectKind::Text {
                    position,
                    anchor: None,
                    ..
                } => *position = self.text_carried(&texts, *position, moved, 1.0),
                _ => {}
            }
        }
        for constraint in &mut out.constraints {
            if let Constraint::Fixed { x, y, .. } = constraint {
                let p = moved(Vec2::new(*x, *y));
                (*x, *y) = (p.x, p.y);
            }
        }
        // On the 3-sphere a point held on a plane is kept by its place, and on anything else by a direction or a share,
        // which stays.
        let closed = self.is_sphere_space();
        let others = self.solids.iter().filter(|s| closed && !s.kind.is_plane());
        let others: HashSet<SolidId> = others.map(|s| s.id).collect();
        for solid in &mut out.solids {
            match &mut solid.kind {
                SolidKind::Point { position } => *position = map.solid(*position),
                SolidKind::PointOn { object, at } if !others.contains(object) => {
                    *at = map.solid(*at)
                }
                _ => {}
            }
        }
        out.scale_lengths(g);
        out.rematch(self, moved);
        // Points have moved apart or together, so what constrains them is solved again.
        if !out.constraints.is_empty() {
            crate::constraints::solve(&mut out);
        }
        let loosened = out.keep_lengths(self, plan);
        out.validate()?;
        Ok((out, loosened))
    }

    /// Where a text that stands at `p` in this picture stands in the picture `to`, when `moved` takes the points of the
    /// plane across: a text is kept where it is drawn. Beside the plane it keeps its place on a screen that shows the
    /// new picture `larger` times as large.
    fn text_carried(
        &self,
        to: &ViewMap,
        p: Vec2,
        moved: impl Fn(Vec2) -> Vec2,
        larger: f64,
    ) -> Vec2 {
        let at = self.view_map().back(p);
        let beside = self.geometry.family == GeometryFamily::Hyperbolic && at.length() >= 1.0;
        let there = to.point(moved(at));
        if !beside && at.is_valid() && there.is_valid() {
            there
        } else {
            p * larger
        }
    }

    /// Moves the points so that lengths measure as they did in `before`, where the new plane has room for
    /// them: the sides of what is drawn first (segments, polygon sides, radii, measured distances), then one
    /// distance from the origin for each piece, which keeps the piece from turning about it. The points
    /// start where the radial map put them and move as little as they must, so a point nothing joins to
    /// another only follows the radial map. What is kept is decided once, by trying the lengths one at a
    /// time, and remembered in `plan` for the other frames of the same bend. Returns how many of the lengths
    /// drawn could not be kept (the plane has no room for all of them).
    pub(crate) fn keep_lengths(&mut self, before: &Self, plan: &mut Option<LengthPlan>) -> usize {
        // The curved plane there used to be has its own engine and is only reopened, never changed.
        if before.geometry.family == GeometryFamily::Curvature
            || self.geometry.family == GeometryFamily::Curvature
        {
            return 0;
        }
        let free: Vec<ObjectId> = self
            .objects
            .iter()
            .filter(|o| matches!(o.kind, ObjectKind::Point { .. }))
            .map(|o| o.id)
            .collect();
        if free.is_empty() {
            return 0;
        }
        if free.len() > MOST_POINTS
            || plan.as_ref().is_some_and(|p| p.only_reach)
            || before.drawn_lengths().len() > MOST_LENGTHS
        {
            return self.keep_reach(before, &free);
        }
        // The origin is a point of its own, held in place, so that its distances can be kept like the rest.
        let kept = (self.constraints.len(), self.next_id);
        let Ok(origin) = self.add_point(Vec2::ZERO) else {
            return 0;
        };
        self.constraints.push(Constraint::Fixed {
            point: origin,
            x: 0.0,
            y: 0.0,
        });
        let loosened = self.fit_lengths(before, plan, origin, &free);
        self.constraints.truncate(kept.0);
        self.objects.retain(|o| o.id != origin);
        self.next_id = kept.1;
        loosened.unwrap_or_else(|| {
            *plan = Some(LengthPlan {
                only_reach: true,
                ..LengthPlan::default()
            });
            self.keep_reach(before, &free)
        })
    }

    /// The pairs of points whose distance the figure shows: segments, the radius of a circle, measured
    /// distances and the sides of polygons, each once.
    fn drawn_lengths(&self) -> Vec<(ObjectId, ObjectId)> {
        let mut drawn: Vec<(ObjectId, ObjectId)> = Vec::new();
        let mut known: HashSet<(ObjectId, ObjectId)> = HashSet::new();
        let mut side = |a: ObjectId, b: ObjectId| {
            let pair = if a < b { (a, b) } else { (b, a) };
            if a != b && known.insert(pair) {
                drawn.push(pair);
            }
        };
        for object in &self.objects {
            match &object.kind {
                ObjectKind::Segment { start, end } => side(*start, *end),
                ObjectKind::Circle { center, through } => side(*center, *through),
                ObjectKind::Measure {
                    quantity: Quantity::Distance,
                    targets,
                } if targets.len() == 2 => side(targets[0], targets[1]),
                ObjectKind::Polygon { vertices } => {
                    for (i, v) in vertices.iter().enumerate() {
                        side(*v, vertices[(i + 1) % vertices.len()]);
                    }
                }
                _ => {}
            }
        }
        drawn
    }

    /// For a figure too large or too tangled for the solver: every free point keeps its distance from the origin, moving
    /// along its ray from there, so the figure keeps its reach as the plane changes. The search starts where
    /// the radial map put the point, which is near. Returns how many of the lengths drawn this changes.
    fn keep_reach(&mut self, before: &Self, free: &[ObjectId]) -> usize {
        const STEPS: usize = 60;
        let (old, new, positions) = (
            before.length_scale(),
            self.length_scale(),
            before.positions(),
        );
        let now_at = self.positions();
        let reach = |c: &Self, p: Vec2| plane_distance(c, Vec2::ZERO, p);
        let mut moved: HashMap<ObjectId, Vec2> = HashMap::new();
        for id in free {
            let (Some(was), Some(now)) = (positions.get(id).copied(), now_at.get(id).copied())
            else {
                continue;
            };
            let Some(wanted) = reach(before, was).map(|d| (d * old / new).abs()) else {
                continue;
            };
            let size = now.length();
            if wanted <= MIN_LENGTH || size <= MIN_LENGTH {
                continue;
            }
            let ray = now * (1.0 / size);
            // The distance grows along the ray from the origin until the edge of the plane; past the edge, or
            // where it is of the other kind, there is none.
            let gap = |s: f64| reach(self, ray * s).map(|d| d.abs() - wanted);
            let close = |g: f64| g.abs() <= SOLVE_TOLERANCE * wanted.max(1.0);
            // Secant steps first; a bracket and bisection if they leave the plane or do not settle.
            let (mut s0, mut s1) = (size, size * (1.0 + 1e-3));
            let mut found = None;
            if let (Some(mut g0), Some(mut g1)) = (gap(s0), gap(s1)) {
                for _ in 0..8 {
                    if close(g1) {
                        found = Some(s1);
                        break;
                    }
                    let slope = (g1 - g0) / (s1 - s0);
                    if !slope.is_finite() || slope <= 0.0 {
                        break;
                    }
                    let next = s1 - g1 / slope;
                    let Some(gn) = (next > 0.0).then(|| gap(next)).flatten() else {
                        break;
                    };
                    (s0, g0, s1, g1) = (s1, g1, next, gn);
                }
            }
            if found.is_none() {
                let mut high = size;
                while matches!(gap(high), Some(g) if g < 0.0)
                    && high < crate::MAX_ABS_COORDINATE / 2.0
                {
                    high *= 2.0;
                }
                let mut low = 0.0;
                for _ in 0..STEPS {
                    let mid = (low + high) * 0.5;
                    match gap(mid) {
                        Some(g) if g < 0.0 => low = mid,
                        _ => high = mid,
                    }
                }
                let mid = (low + high) * 0.5;
                found = gap(mid).filter(|g| close(*g)).map(|_| mid);
            }
            if let Some(s) = found {
                moved.insert(*id, ray * s);
            }
        }
        self.place_points(&moved);
        // The lengths drawn that now measure otherwise.
        let after = self.positions();
        let measure =
            |c: &Self, at: &HashMap<ObjectId, Vec2>, scale: f64, a: ObjectId, b: ObjectId| {
                plane_distance(c, *at.get(&a)?, *at.get(&b)?).map(|d| d * scale)
            };
        before
            .drawn_lengths()
            .into_iter()
            .filter(|(a, b)| {
                match (
                    measure(before, &positions, old, *a, *b),
                    measure(self, &after, new, *a, *b),
                ) {
                    (Some(x), Some(y)) => (x - y).abs() > SOLVE_TOLERANCE * x.abs().max(1.0),
                    _ => true,
                }
            })
            .count()
    }

    /// See [`Self::keep_lengths`]. `None` when it takes too long to find what the plane has room for; nothing has moved then.
    fn fit_lengths(
        &mut self,
        before: &Self,
        plan: &mut Option<LengthPlan>,
        origin: ObjectId,
        free: &[ObjectId],
    ) -> Option<usize> {
        let new = self.length_scale();
        let placed: HashMap<ObjectId, Vec2> = self
            .objects
            .iter()
            .filter_map(|o| match o.kind {
                ObjectKind::Point { position } => Some((o.id, position)),
                _ => None,
            })
            .collect();
        // The constraint that keeps one thing.
        let constraint = |item: &Kept| match item {
            Kept::Anchor(id) => Constraint::Fixed {
                point: *id,
                x: placed[id].x,
                y: placed[id].y,
            },
            Kept::Length(a, b, d) => Constraint::Distance {
                a: *a,
                b: *b,
                value: d / new,
            },
            Kept::Origin(p, d) => Constraint::Distance {
                a: origin,
                b: *p,
                value: d / new,
            },
        };
        // The document's own constraints hold with what is kept.
        let own = self.constraints.clone();
        let with = |items: &[Kept]| -> Vec<Constraint> {
            let kept = items.iter().map(constraint);
            own.iter().cloned().chain(kept).collect()
        };
        // What was decided for an earlier frame of this bend is tried first, all at once.
        if let Some(known) = plan.as_ref() {
            let mut system = System::new(self, with(&known.kept));
            let all = vec![true; own.len() + known.kept.len()];
            if !system.hold(&all).contains(&false) {
                self.place_points(&system.moved().collect());
                return Some(known.loosened);
            }
        }

        // The lengths as they measured, by the points they run between.
        let (old, positions) = (before.length_scale(), before.positions());
        let measured = |a: ObjectId, b: ObjectId| -> Option<f64> {
            // A space-like interval of a Cayley–Klein plane measures below zero.
            let d = plane_distance(before, *positions.get(&a)?, *positions.get(&b)?)?;
            (d.abs() * old > MIN_LENGTH).then_some(d * old)
        };
        let mut drawn = before.drawn_lengths();
        drawn.retain(|(a, b)| measured(*a, *b).is_some());

        // What is joined is one piece, which may still turn about the origin. One point of each piece stays
        // where the radial map put it, and another has its distance from the origin kept, so that a bend and
        // its way back leave the figure as it was.
        let mut piece: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
        fn root(piece: &mut BTreeMap<ObjectId, ObjectId>, mut id: ObjectId) -> ObjectId {
            while let Some(parent) = piece.get(&id).copied().filter(|p| *p != id) {
                id = parent;
            }
            *piece.entry(id).or_insert(id)
        }
        for (a, b) in &drawn {
            let (ra, rb) = (root(&mut piece, *a), root(&mut piece, *b));
            piece.insert(ra.max(rb), ra.min(rb));
        }
        let mut members: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        for id in free {
            if piece.contains_key(id) {
                let top = root(&mut piece, *id);
                members.entry(top).or_default().push(*id);
            }
        }
        let from_origin = |p: ObjectId| -> Option<f64> {
            let d = plane_distance(before, Vec2::ZERO, *positions.get(&p)?)? * old;
            (d.abs() > MIN_LENGTH).then_some(d)
        };
        let mut items: Vec<Kept> = Vec::new();
        let mut spare: Vec<Vec<(ObjectId, f64)>> = Vec::new();
        for group in members.values() {
            items.push(Kept::Anchor(group[0]));
            let mut list: Vec<(ObjectId, f64)> = group[1..]
                .iter()
                .filter_map(|p| Some((*p, from_origin(*p)?)))
                .collect();
            list.sort_by(|x, y| y.1.abs().total_cmp(&x.1.abs()));
            spare.push(list);
        }
        let lengths = drawn
            .iter()
            .filter_map(|(a, b)| Some(Kept::Length(*a, *b, measured(*a, *b)?)));
        items.extend(lengths);
        // The farthest point of each piece first, then the next farthest of each, and so on.
        for rank in 0..spare.iter().map(Vec::len).max().unwrap_or(0) {
            for list in &spare {
                if let Some((p, d)) = list.get(rank) {
                    items.push(Kept::Origin(*p, *d));
                }
            }
        }

        // Taken in this order, the lengths that add something to the ones before them can all be kept at
        // once; the rest are kept already, or cannot be.
        let mut system = System::new(self, with(&items));
        let base = own.len();
        let from_there = |i: usize| i >= base && matches!(items[i - base], Kept::Origin(..));
        let own = |mut parts: Vec<bool>| {
            parts[..base].fill(true);
            parts
        };
        // What the plane could not have even alone is not asked for.
        let mut possible: Vec<bool> = (0..base + items.len())
            .map(|i| i < base || system.alone(i))
            .collect();
        let mut asked = own(system.independent(&possible, from_there));
        let mut held = system.hold(&asked);
        // Where a piece has no room, first the distances from the origin are left out, in case they were what had none;
        // then every length that nearly follows from the others.
        let mut left = Vec::new();
        for strict in [false, true] {
            if !held.contains(&false) || system.work.get() > MOST_WORK {
                break;
            }
            let stuck: Vec<usize> = (base..held.len()).filter(|i| !held[*i]).collect();
            for i in &stuck {
                possible[*i] &= !from_there(*i);
            }
            let again = own(system.independent(&possible, |_| strict));
            for i in stuck {
                if strict && asked[i] && !again[i] {
                    left.push(i);
                }
                asked[i] = again[i];
            }
            held = system.hold(&asked);
        }
        if held.contains(&false) && system.work.get() > MOST_WORK {
            return None;
        }
        // Whatever the plane has room for of what is left over, in order.
        for i in (base..held.len()).filter(|i| !held[*i]) {
            asked[i] = false;
            if possible[i] && !left.contains(&i) {
                left.push(i);
            }
        }
        left.sort_unstable();
        admit(&mut system, &mut asked, &left);
        self.place_points(&system.moved().collect());
        // A length implied by the others holds now or cannot hold; it is not asked of the other frames, where it
        // may not hold.
        let loosened = (base..asked.len())
            .filter(|i| {
                !asked[*i]
                    && matches!(items[*i - base], Kept::Length(..))
                    && system.residual(*i) > SOLVE_TOLERANCE
            })
            .count();
        let mut asked = asked[base..].iter();
        items.retain(|_| asked.next().is_some_and(|asked| *asked));
        *plan = Some(LengthPlan {
            kept: items,
            loosened,
            only_reach: false,
        });
        Some(loosened)
    }

    fn place_points(&mut self, places: &HashMap<ObjectId, Vec2>) {
        for object in &mut self.objects {
            if let (Some(at), ObjectKind::Point { position }) =
                (places.get(&object.id), &mut object.kind)
            {
                *position = *at;
            }
        }
    }

    /// Chooses again what is kept as a number or a parameter, so that the points built that way stay where
    /// they were in `before`, whose coordinates `moved` carries to these.
    pub(crate) fn rematch(&mut self, before: &Self, moved: impl Fn(Vec2) -> Vec2) {
        let turned = self.geometry.family != before.geometry.family
            || self.geometry.polyhedron != before.geometry.polyhedron;
        if !turned && self.scales() == before.scales() {
            return;
        }
        let mut chosen: Vec<ObjectId> = self
            .objects
            .iter()
            .filter(|o| match o.kind {
                ObjectKind::PointOn { .. } => true,
                ObjectKind::Intersection { .. } => turned,
                _ => false,
            })
            .map(|o| o.id)
            .collect();
        if chosen.is_empty() {
            return;
        }
        chosen.sort_unstable();
        let old = before.positions();
        for id in chosen {
            let Some(target) = old.get(&id).map(|p| moved(*p)) else {
                continue;
            };
            let Some(at) = self.objects.iter().position(|o| o.id == id) else {
                continue;
            };
            match self.objects[at].kind.clone() {
                ObjectKind::PointOn { curve, .. } => {
                    if let Ok(held) = self.held_on(curve, target) {
                        self.objects[at].kind = held;
                    }
                }
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                    near: None,
                } => {
                    let choose = |index| ObjectKind::Intersection {
                        first,
                        second,
                        index,
                        near: None,
                    };
                    let most = if self.is_polyhedral() {
                        self.polyhedron_meetings(first, second).len() as u8
                    } else if let Some(plane) = self.own_plane() {
                        plane.meetings(self, first, second).len() as u8
                    } else {
                        2
                    };
                    let nearest = std::iter::once(index)
                        .chain(0..most)
                        .filter_map(|i| {
                            self.objects[at].kind = choose(i);
                            let p: Vec2 = *self.positions().get(&id)?;
                            Some((i, p.distance(target)))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    // One that is nowhere now still has a number that can be kept here.
                    let kept = if before.is_polyhedral() {
                        index.min(1)
                    } else {
                        index
                    };
                    self.objects[at].kind = choose(nearest.map_or(kept, |(i, _)| i));
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_svg, ExportOptions};
    use crate::history::History;
    use crate::measure::Quantity;
    use crate::view::ViewMap;

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn value(c: &Construction, id: ObjectId) -> f64 {
        let all = c.measurements(100.0);
        all.iter().find(|m| m.id == id).unwrap().value.unwrap()
    }

    /// Where every point is, as its direction from the origin and its measured distance from it.
    fn flat(c: &Construction) -> Vec<(ObjectId, Vec2)> {
        let out = |p: Vec2| {
            let r = p.length();
            if r <= 0.0 {
                p
            } else {
                p * (Radial::distance(c.state(), r) / r)
            }
        };
        let mut all: Vec<_> = c
            .positions()
            .into_iter()
            .map(|(id, p)| (id, out(p)))
            .collect();
        all.sort_unstable_by_key(|(id, _)| *id);
        all
    }

    fn apart(a: &[(ObjectId, Vec2)], b: &[(ObjectId, Vec2)]) -> f64 {
        assert_eq!(a.len(), b.len(), "a point came or went");
        a.iter()
            .zip(b)
            .map(|(a, b)| {
                assert_eq!(a.0, b.0);
                a.1.distance(b.1)
            })
            .fold(0.0, f64::max)
    }

    /// A figure of what every curvature has, away from anything special.
    fn figure() -> (Construction, [ObjectId; 3]) {
        let mut c = Construction::new();
        let a = point(&mut c, 0.1, 0.2);
        let b = point(&mut c, 1.1, 0.3);
        let p = point(&mut c, 0.4, 1.0);
        let ab = c.add_line(a, b).unwrap();
        let circle = c.add_circle_radius(a, 0.7).unwrap();
        c.add_intersection(ab, circle, 0).unwrap();
        c.add_intersection(ab, circle, 1).unwrap();
        let bp = c.add_circle(b, p).unwrap();
        c.add_intersection(circle, bp, 0).unwrap();
        c.add_intersection(circle, bp, 1).unwrap();
        c.add_midpoint(a, b).unwrap();
        c.add_point_on(ab, Vec2::new(0.8, 0.0)).unwrap();
        c.add_point_on(circle, Vec2::new(-1.0, 0.9)).unwrap();
        c.add_reflection(p, ab).unwrap();
        c.add_rotation(p, a, 40.0).unwrap();
        let foot = c.add_perpendicular(p, ab).unwrap();
        c.add_intersection(foot, ab, 0).unwrap();
        let bisector = c.add_angle_bisector(b, a, p).unwrap();
        c.add_intersection(bisector, bp, 1).unwrap();
        (c, [a, b, p])
    }

    #[test]
    fn leaving_the_flat_plane_a_little_moves_nothing_much() {
        let (c, _) = figure();
        let before = flat(&c);
        for (k, elliptic) in [(-0.01, false), (0.01, false), (0.01, true)] {
            let bent = c.bent(k, elliptic).unwrap();
            let moved = apart(&before, &flat(&bent));
            assert!(moved < 0.05, "K = {k}: a point moved by {moved}");
        }
    }

    #[test]
    fn bending_and_back_gives_the_construction_again() {
        let (c, _) = figure();
        for (k, elliptic) in [(-1.0, false), (0.5, false), (1.0, true)] {
            let back = c.bent(k, elliptic).unwrap().bent(0.0, false).unwrap();
            assert_eq!(back.geometry, c.geometry);
            let moved = apart(&flat(&c), &flat(&back));
            assert!(moved < 1e-3, "K = {k}: a point came back {moved} away");
            for (old, new) in c.objects.iter().zip(&back.objects) {
                if let (ObjectKind::Point { position: p }, ObjectKind::Point { position: q }) =
                    (&old.kind, &new.kind)
                {
                    // Lengths are kept by a solver, which is exact to its tolerance.
                    assert!(p.distance(*q) < 1e-6);
                }
            }
        }
    }

    #[test]
    fn tangents_stay_on_their_sides_when_the_engine_changes() {
        let mut c = Construction::new();
        let o = point(&mut c, 0.1, 0.2);
        let q = point(&mut c, 0.4, 1.0);
        let circle = c.add_circle_radius(o, 0.7).unwrap();
        let e = point(&mut c, -2.0, -0.6);
        let f = point(&mut c, 2.0, -0.5);
        let base = c.add_line(e, f).unwrap();
        for index in [0, 1] {
            let tangent = c.add_tangent(q, circle, index).unwrap();
            c.add_intersection(tangent, base, 0).unwrap();
        }
        for k in [-0.01, 0.01] {
            let moved = apart(&flat(&c), &flat(&c.bent(k, false).unwrap()));
            // One intersection lies far out, where even a slight curvature shows.
            assert!(
                moved < 0.6,
                "K = {k}: a tangent went to the other side ({moved})"
            );
        }
    }

    #[test]
    fn lengths_stay_as_measured_and_the_angle_sum_tends_to_a_half_turn() {
        let mut c = Construction::new();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 0.3, 0.0);
        let p = point(&mut c, 0.0, 0.3);
        let corners =
            [(b, a, p), (p, b, a), (a, p, b)].map(|(x, v, y)| c.add_angle(x, v, y).unwrap());
        let circle = c.add_circle_radius(a, 0.25).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        let side = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let sum = |c: &Construction| -> f64 {
            c.view_angles(ViewMap::PLAIN)
                .into_iter()
                .filter(|(id, ..)| corners.contains(id))
                .map(|(.., size)| size.to_degrees())
                .sum()
        };
        for k in [-1.0, -0.3, -0.01, 0.01, 0.3, 1.0] {
            let bent = c.bent(k, false).unwrap();
            assert!((value(&bent, radius) - 0.25).abs() < 1e-9, "K = {k}");
            // The sides from the origin are longer on the hyperbolic plane than they look, and shorter
            // on the sphere.
            assert!((value(&bent, side) - 0.3).abs() < 0.01, "K = {k}");
            let excess = sum(&bent) - 180.0;
            assert!(excess * k > 0.0, "K = {k}: {excess}");
            assert!(excess.abs() < 6.0 * k.abs() + 1e-6, "K = {k}: {excess}");
        }
    }

    #[test]
    fn the_unit_is_chosen_so_that_a_large_figure_fits() {
        let mut c = Construction::new();
        let a = point(&mut c, 30.0, 0.0);
        let b = point(&mut c, -10.0, 5.0);
        let bent = c.bent(-1.0, false).unwrap();
        assert_eq!(bent.geometry.unit, Some(30.0));
        assert_eq!(bent.positions().len(), 2);
        let back = bent.bent(0.0, false).unwrap();
        for id in [a, b] {
            let (p, q) = (c.point_position(id), back.point_position(id));
            assert!(p.unwrap().distance(q.unwrap()) < 1e-9);
        }
        // The unit is kept while the plane stays curved.
        assert_eq!(bent.bent(0.4, false).unwrap().geometry.unit, Some(30.0));
    }

    #[test]
    fn what_has_no_meaning_on_the_other_side_is_named_and_stands_in_the_way() {
        let (mut c, [a, b, p]) = figure();
        let line = c.add_line(a, b).unwrap();
        let parallel = c.add_parallel(p, line).unwrap();
        for k in [-1.0, 1.0] {
            assert_eq!(c.bend_blockers(k, false).objects, vec![parallel]);
            assert!(c.bent(k, false).is_err());
        }
        assert!(c.bend_blockers(0.0, false).is_empty());

        let mut h = History::new();
        let start = c.clone();
        let report = h.bend(&mut c, -0.7, false, false).unwrap();
        assert_eq!(report.blockers.objects, vec![parallel]);
        assert_eq!((c.clone(), h.undo_len()), (start.clone(), 0));

        let report = h.bend(&mut c, -0.7, false, true).unwrap();
        assert!(report.blockers.is_empty());
        assert_eq!(report.curvature, -0.7);
        assert!(c.get(parallel).is_none());
        assert_eq!(h.undo_len(), 1);
        assert!(h.undo(&mut c));
        assert_eq!(c, start);
        assert!(h.redo(&mut c));
        assert_eq!(c.bend_curvature(), -0.7);
    }

    #[test]
    fn the_slider_stops_at_the_boundary_it_cannot_pass() {
        let mut c = Construction::new().bent(-0.5, false).unwrap();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 0.3, 0.1);
        let p = point(&mut c, 0.1, 0.4);
        let line = c.add_line(a, b).unwrap();
        let limiting = c.add_limiting_parallel(p, line, 0).unwrap();
        let mut h = History::new();
        h.begin_gesture();
        // Past zero there is no limiting parallel, nor at zero: the plane stops just short of it.
        let report = h.bend(&mut c, 0.8, false, false).unwrap();
        assert_eq!(report.curvature, -MIN_CURVATURE);
        assert_eq!(report.blockers.objects, vec![limiting]);
        let report = h.bend(&mut c, -1.0, false, false).unwrap();
        assert!(report.blockers.is_empty());
        assert_eq!(h.undo_len(), 1, "one drag is one step");
    }

    #[test]
    fn the_sphere_and_the_elliptic_plane_are_told_apart_at_one_curvature() {
        let (c, _) = figure();
        let sphere = c.bent(0.5, false).unwrap();
        let elliptic = sphere.bent(0.5, true).unwrap();
        assert_eq!(elliptic.geometry.family, GeometryFamily::Elliptic);
        assert_eq!(elliptic.bent(0.5, false).unwrap().geometry, sphere.geometry);

        let mut with_ray = c.clone();
        let a = point(&mut with_ray, -0.3, -0.3);
        let b = point(&mut with_ray, -0.6, -0.1);
        let ray = with_ray.add_ray(a, b).unwrap();
        let sphere = with_ray.bent(0.5, false).unwrap();
        assert_eq!(sphere.bend_blockers(0.5, true).objects, vec![ray]);
        let mut h = History::new();
        let mut on = sphere.clone();
        let report = h.bend(&mut on, 0.5, true, false).unwrap();
        assert_eq!((on, report.curvature), (sphere, 0.5));
    }

    #[test]
    fn a_hyperbolic_file_of_before_keeps_its_distances_from_the_origin() {
        let mut c = Construction::new_hyperbolic();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 0.5, 0.0);
        let side = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let circle = c.add_circle_radius(a, 0.4).unwrap();
        let bent = c.bent(-1.0, false).unwrap();
        assert_eq!(bent.geometry.unit, Some(1.0));
        assert_eq!(bent.point_position(b), Some(Vec2::new(0.5, 0.0)));
        assert_eq!(value(&bent, side), value(&c, side));
        assert_eq!(bent.get(circle), c.get(circle));
        let flat = bent.bent(0.0, false).unwrap();
        let far = flat.point_position(b).unwrap();
        assert!((far.x - value(&c, side)).abs() < 1e-12 && far.y == 0.0);
    }

    #[test]
    fn what_is_far_from_the_origin_moves_the_most() {
        let mut c = Construction::new();
        let near = point(&mut c, 0.5, 0.0);
        let far = point(&mut c, 6.0, 8.0);
        for k in [-1.0, -0.2, 0.6] {
            let bent = c.bent(k, false).unwrap();
            let map = bent.view_map();
            let shown = bent.view_positions(map);
            // Each keeps its direction and its distance from the origin, as measured.
            for (id, built) in [(near, Vec2::new(0.5, 0.0)), (far, Vec2::new(6.0, 8.0))] {
                let origin_to = Radial::distance(bent.state(), bent.positions()[&id].length());
                assert!((origin_to - built.length()).abs() < 1e-9, "K = {k}");
            }
            // On screen it is drawn in on the hyperbolic plane and spread out on the sphere.
            let stretched = |id, built: Vec2| shown[&id].length() / built.length();
            let (n, f) = (
                stretched(near, Vec2::new(0.5, 0.0)),
                stretched(far, Vec2::new(6.0, 8.0)),
            );
            assert!((n - 1.0).abs() < (f - 1.0).abs(), "K = {k}: {n} {f}");
            assert!((f - 1.0) * k > 0.0, "K = {k}: {f}");
            // What is pointed at is read back where the point is kept.
            let read = map.back(shown[&far]);
            assert!(read.distance(bent.point_position(far).unwrap()) < 1e-12);
            let rim = bent.curvature_rim().unwrap();
            // The figure reaches 10 from the origin, for which the unit is 10.
            assert!((rim - 2.0 * 10.0 / k.abs().sqrt()).abs() < 1e-12, "{rim}");
            assert!(to_svg(&bent, &ExportOptions::default()).is_ok());
        }
    }

    #[test]
    fn what_is_too_far_for_a_curvature_stands_in_the_way() {
        let mut c = Construction::new().bent(0.01, false).unwrap();
        // Half way to the far side of this large sphere, past it on a small one.
        let far = point(&mut c, 1.0, 0.0);
        assert_eq!(c.bend_blockers(1.0, false).objects, vec![far]);
        assert!(c.bent(1.0, false).is_err());
        let mut h = History::new();
        let report = h.bend(&mut c, 1.0, false, false).unwrap();
        assert_eq!(report.blockers.objects, vec![far]);
        assert!(c.get(far).is_some());
        // On the hyperbolic plane there is room for it.
        assert!(c.bend_blockers(-1.0, false).is_empty());
    }

    #[test]
    fn a_change_of_curvature_can_be_shown_without_making_it() {
        let (c, [a, b, p]) = figure();
        let mut with = c.clone();
        let line = with.add_line(a, b).unwrap();
        let parallel = with.add_parallel(p, line).unwrap();
        let seen = with.seen_at(-0.5, false).unwrap();
        assert!(seen.get(parallel).is_none());
        assert_eq!(seen.bend_curvature(), -0.5);
        assert!(with.get(parallel).is_some());
    }

    #[test]
    fn the_flat_plane_takes_another_metric_and_other_sides_where_it_stands() {
        let mut c = Construction::new();
        let a = point(&mut c, 1.0, 0.5);
        let b = point(&mut c, 3.0, 1.5);
        c.add_segment(a, b).unwrap();
        c.add_midpoint(a, b).unwrap();
        for target in [
            GeometryFamily::Minkowski,
            GeometryFamily::Torus,
            GeometryFamily::KleinBottle,
        ] {
            let there = c.switched(target, false).unwrap().unwrap();
            assert_eq!(there.geometry.family, target);
            assert_eq!(there.objects, c.objects);
            let back = there
                .switched(GeometryFamily::Euclidean, false)
                .unwrap()
                .unwrap();
            assert_eq!(back, c);
        }
    }

    /// A triangle with its sides measured and a circle, bent to `k`.
    fn measured_figure(k: f64, elliptic: bool) -> Construction {
        let mut c = Construction::new();
        let a = point(&mut c, -1.0, -0.6);
        let b = point(&mut c, 1.1, -0.4);
        let d = point(&mut c, 0.2, 1.0);
        for (p, q) in [(a, b), (b, d), (d, a)] {
            c.add_segment(p, q).unwrap();
            c.add_measure(Quantity::Distance, vec![p, q]).unwrap();
        }
        c.add_circle(a, d).unwrap();
        c.add_angle(a, b, d).unwrap();
        c.bent(k, elliptic).unwrap()
    }

    #[test]
    fn at_the_end_of_time_a_plane_is_kept_the_other_way_with_the_same_measures_and_the_same_picture(
    ) {
        for (k, elliptic) in [
            (0.0, false),
            (-1.0, false),
            (-0.3, false),
            (1.0, false),
            (0.5, false),
            (1.0, true),
        ] {
            let plain = measured_figure(k, elliptic);
            let ck = plain.crossed(elliptic, false).unwrap().unwrap();
            assert!(ck.is_ck());
            let set = ck.geometry.signature.unwrap();
            assert_eq!((set.k1, set.k2), (k, 1.0));
            let values = |c: &Construction| -> Vec<f64> {
                c.measurements(50.0)
                    .iter()
                    .map(|m| m.value.unwrap())
                    .collect()
            };
            for (was, now) in values(&plain).iter().zip(values(&ck)) {
                assert!((was - now).abs() < 1e-9, "K = {k}: {was} became {now}");
            }
            // The picture that keeps angles is the plane's own, as large.
            let seen = |c: &Construction| c.view_positions(c.view_map());
            let (before, after) = (seen(&plain), seen(&ck));
            for (id, p) in &before {
                assert!(
                    p.distance(after[id]) < 1e-9,
                    "K = {k}: {p:?} {:?}",
                    after[id]
                );
            }
            let back = ck.crossed(elliptic, false).unwrap().unwrap();
            assert_eq!(back.geometry, plain.geometry);
            for (id, p) in back.positions() {
                assert!(p.distance(plain.positions()[&id]) < 1e-12);
            }
        }
    }

    #[test]
    fn a_text_stays_where_it_is_drawn_when_the_plane_changes() {
        let mut flat = Construction::new();
        let here = Vec2::new(3.0, 2.0);
        let point = flat.add_point(here).unwrap();
        let free = flat.add_text("free", here, None).unwrap();
        let offset = Vec2::new(0.5, 0.25);
        let held = flat.add_text("held", offset, Some(point)).unwrap();
        let far = flat.add_text("beside", Vec2::new(90.0, 0.0), None).unwrap();
        let beside = |c: &Construction, what: &str| {
            let (at, texts) = (
                c.view_map().point(c.positions()[&point]),
                c.text_positions(),
            );
            assert!(
                texts[&free].distance(at) < 1e-9,
                "{what}: {:?} and {at:?}",
                texts[&free]
            );
            assert!(texts[&held].distance(at + offset) < 1e-9, "{what}");
        };
        beside(&flat, "flat");
        for k in [-1.0, -0.3, 0.4, 1.0] {
            let bent = flat.bent(k, false).unwrap();
            beside(&bent, &format!("K = {k}"));
            beside(&bent.bent(0.0, false).unwrap(), "flat again");
            let straight = |mut c: Construction, model| {
                c.set_model(model).unwrap();
                c
            };
            let model = if k < 0.0 {
                GeometryModel::KleinDisk
            } else {
                GeometryModel::Gnomonic
            };
            for c in [bent.clone(), straight(bent, model)] {
                // The texts are put to their points again, as another model does not take them along.
                let mut c = c;
                let at = c.view_map().point(c.positions()[&point]);
                c.move_point(free, at).unwrap();
                beside(&c, "drawn anew");
                let chart = c.crossed(false, false).unwrap().unwrap();
                beside(&chart, "the chart");
                beside(&chart.crossed(false, false).unwrap().unwrap(), "back");
            }
        }
        // What stands beside the disk has no place in the plane: it keeps the one it has on the screen.
        let mut disk = flat.bent(-1.0, false).unwrap();
        let caption = Vec2::new(-3.0 * disk.curvature_rim().unwrap(), 0.0);
        disk.move_point(far, caption).unwrap();
        assert_eq!(
            disk.bent(0.0, false).unwrap().text_positions()[&far],
            caption
        );
    }

    #[test]
    fn a_chart_becomes_the_model_with_straight_lines_half_as_large() {
        for (k, model) in [
            (-1.0, GeometryModel::KleinDisk),
            (1.0, GeometryModel::Gnomonic),
        ] {
            let mut ck = measured_figure(k, false)
                .crossed(false, false)
                .unwrap()
                .unwrap();
            ck.set_model(GeometryModel::CayleyKleinChart).unwrap();
            let plain = ck.crossed(false, false).unwrap().unwrap();
            assert_eq!(plain.geometry.model, model);
            let (chart, drawn) = (ck.positions(), plain.view_positions(plain.view_map()));
            for (id, p) in &chart {
                assert!((*p * 2.0).distance(drawn[id]) < 1e-9);
            }
        }
    }

    #[test]
    fn time_leads_from_the_hyperbolic_plane_to_de_sitter_space_and_back_in_one_step() {
        let mut c = measured_figure(-1.0, false);
        let start = c.clone();
        let mut history = crate::history::History::default();
        history.begin_gesture();
        assert!(history
            .cross_time(&mut c, false, false)
            .unwrap()
            .blockers
            .is_empty());
        for t in [0.7, 0.2, 0.0, -0.4, -1.0] {
            history.set_signature(&mut c, -1.0, t).unwrap();
            // Every point stays in the plane: its curvature is counted in the unit of the figure.
            let plane = c.signature().unwrap();
            assert!(
                c.positions().values().all(|p| plane.q(*p) > 0.0),
                "Time {t}"
            );
        }
        for t in [-0.5, 0.0, 0.6, 1.0] {
            history.set_signature(&mut c, -1.0, t).unwrap();
        }
        assert!(history
            .cross_time(&mut c, false, false)
            .unwrap()
            .blockers
            .is_empty());
        assert_eq!(c.geometry, start.geometry);
        for (id, p) in c.positions() {
            assert!(p.distance(start.positions()[&id]) < 1e-9);
        }
        assert!(history.undo(&mut c));
        assert_eq!(c, start);
        assert!(!history.undo(&mut c));
    }

    #[test]
    fn what_has_no_place_in_the_other_plane_stops_the_time_slider() {
        // The far half of the sphere is not in the chart.
        let mut sphere = Construction::new_spherical();
        let near = point(&mut sphere, 0.3, 0.1);
        let far = point(&mut sphere, 1.4, 0.0);
        let blockers = sphere.crossed(false, false).unwrap().unwrap_err();
        assert_eq!(blockers.objects, vec![far]);
        let left = sphere.crossed(false, true).unwrap().unwrap();
        assert!(left.get(near).is_some() && left.get(far).is_none());
        // What lies past the absolute is not in the hyperbolic plane.
        let mut ck = Construction::new_cayley_klein(-1.0, 1.0).unwrap();
        point(&mut ck, 0.5, 0.0);
        let past = point(&mut ck, 1.5, 0.0);
        let blockers = ck.crossed(false, false).unwrap().unwrap_err();
        assert_eq!(blockers.objects, vec![past]);
        // Anywhere but at its ends the slider has no ordinary plane.
        ck.set_signature(-1.0, 0.5).unwrap();
        assert!(ck.crossed(false, false).is_err());
    }

    #[test]
    fn what_another_metric_or_shape_has_not_stands_in_the_way() {
        let mut c = Construction::new();
        let a = point(&mut c, 0.0, 0.0);
        let far = point(&mut c, 9.0, 0.0);
        let turned = c.add_rotation(a, far, 30.0).unwrap();
        // Spacetime has no rotations, and the glued rectangle ends before the far point.
        assert_eq!(
            c.switch_blockers(GeometryFamily::Minkowski).objects,
            vec![turned]
        );
        assert_eq!(c.switch_blockers(GeometryFamily::Torus).objects, vec![far]);

        let mut h = History::new();
        let start = c.clone();
        let report = h
            .switch_plane(&mut c, GeometryFamily::Torus, false)
            .unwrap();
        assert_eq!(report.blockers.objects, vec![far]);
        assert_eq!((c.clone(), h.undo_len()), (start.clone(), 0));
        let report = h.switch_plane(&mut c, GeometryFamily::Torus, true).unwrap();
        assert!(report.blockers.is_empty());
        assert_eq!(c.geometry.family, GeometryFamily::Torus);
        assert!(c.get(far).is_none() && c.get(turned).is_none());
        assert!(h.undo(&mut c));
        assert_eq!(c, start);
    }

    #[test]
    fn bending_leaves_another_metric_for_the_euclidean_plane_first() {
        let mut c = Construction::new_minkowski();
        let a = point(&mut c, 0.2, 0.1);
        let line = c.add_null_line(a, 0).unwrap();
        let mut h = History::new();
        // At K = 0 spacetime is left alone.
        h.bend(&mut c, 0.0, false, false).unwrap();
        assert_eq!(c.geometry.family, GeometryFamily::Minkowski);
        let report = h.bend(&mut c, -0.5, false, false).unwrap();
        assert_eq!(report.blockers.objects, vec![line]);
        assert_eq!(c.geometry.family, GeometryFamily::Minkowski);
        let report = h.bend(&mut c, -0.5, false, true).unwrap();
        assert!(report.blockers.is_empty());
        assert_eq!(c.geometry.family, GeometryFamily::Hyperbolic);
        assert!(c.get(line).is_none());
    }

    #[test]
    fn files_of_before_open_as_they_were_and_are_saved_as_they_were() {
        let mut c = Construction::new_hyperbolic();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 0.4, 0.2);
        c.add_segment(a, b).unwrap();
        let open = c.opened().unwrap();
        assert_eq!(open.geometry.model, GeometryModel::PoincareDisk);
        assert_eq!(open.objects, c.objects);
        assert_eq!(open.to_json().unwrap(), c.to_json().unwrap());
        // Whatever model is chosen is still chosen after saving and opening.
        for model in [GeometryModel::KleinDisk, GeometryModel::PoincareDisk] {
            let mut chosen = open.clone();
            chosen.set_model(model).unwrap();
            let again = Construction::from_json(&chosen.to_json().unwrap()).unwrap();
            assert_eq!(again.opened().unwrap().geometry.model, model);
        }
        c.set_model(GeometryModel::KleinDisk).unwrap();
        assert_eq!(c.opened().unwrap().geometry.model, GeometryModel::KleinDisk);
        // A text comes back where it was, however often the file is saved and opened.
        for family in [
            GeometryFamily::Hyperbolic,
            GeometryFamily::Spherical,
            GeometryFamily::Elliptic,
        ] {
            let mut c = Construction::new();
            c.geometry = GeometryConfig::new(family);
            let a = point(&mut c, 0.3, 0.1);
            for (at, anchor) in [
                ((-1.6, 1.2), None),
                ((0.7, 0.3), None),
                ((0.2, 0.1), Some(a)),
            ] {
                c.add_text("here", Vec2::new(at.0, at.1), anchor).unwrap();
            }
            let open = c.opened().unwrap();
            assert_eq!(open.objects, c.objects, "{family:?}");
            let again = Construction::from_json(&open.to_json().unwrap()).unwrap();
            assert_eq!(again.opened().unwrap(), open, "{family:?}");
        }
    }

    #[test]
    fn a_file_of_the_curved_plane_opens_as_the_plane_of_its_curvature() {
        for (k, family) in [
            (-0.5, GeometryFamily::Hyperbolic),
            (0.0, GeometryFamily::Euclidean),
            (0.75, GeometryFamily::Spherical),
        ] {
            let mut c = Construction::new_curvature(k).unwrap();
            let a = point(&mut c, 0.2, 0.1);
            let b = point(&mut c, 0.9, -0.3);
            let p = point(&mut c, -0.2, 0.8);
            let line = c.add_line(a, b).unwrap();
            let circle = c.add_circle_radius(a, 0.6).unwrap();
            c.add_intersection(line, circle, 1).unwrap();
            c.add_point_on(circle, p_near()).unwrap();
            let ids = [
                c.add_measure(Quantity::Distance, vec![a, p]).unwrap(),
                c.add_measure(Quantity::Radius, vec![circle]).unwrap(),
                c.add_measure(Quantity::Length, vec![circle]).unwrap(),
            ];
            let open = c.opened().unwrap();
            assert_eq!(open.geometry.family, family);
            // The curved plane kept its flat picture: the same, magnified by the new scale.
            let drawn = |c: &Construction| -> Vec<(ObjectId, Vec2)> {
                let scale = if c.geometry.family == GeometryFamily::Curvature {
                    1.0
                } else {
                    c.scales().0
                };
                let mut all: Vec<_> = c
                    .positions()
                    .into_iter()
                    .map(|(id, p)| (id, p * scale))
                    .collect();
                all.sort_unstable_by_key(|(id, _)| *id);
                all
            };
            for id in ids {
                let (before, after) = (value(&c, id), value(&open, id));
                assert!((before - after).abs() < 1e-9, "K = {k}: {before} {after}");
            }
            let moved = apart(&drawn(&c), &drawn(&open));
            assert!(moved < 1e-6, "K = {k}: a point moved by {moved}");
        }
    }

    fn p_near() -> Vec2 {
        Vec2::new(-0.3, 0.2)
    }

    #[test]
    fn typed_and_saved_lengths_are_read_as_measured() {
        let mut c = Construction::new().bent(-0.25, false).unwrap();
        let a = point(&mut c, 0.0, 0.0);
        let circle = c.add_circle_radius(a, 1.5).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        assert!((value(&c, radius) - 1.5).abs() < 1e-12);
        let shown = c.presented();
        let Some(ObjectKind::CircleRadius { radius, .. }) = shown.get(circle).map(|o| &o.kind)
        else {
            panic!("a circle")
        };
        assert!((radius - 1.5).abs() < 1e-12);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
    }

    /// How a segment measures in `c`, in the unit of the plane.
    fn measure_of(c: &Construction, a: ObjectId, b: ObjectId) -> f64 {
        let at = c.positions();
        plane_distance(c, at[&a], at[&b]).unwrap() * c.length_scale()
    }

    #[test]
    fn what_is_drawn_keeps_its_lengths_as_measured() {
        // Two triangles sharing a side, a loose point, and a measured distance.
        let mut c = Construction::new();
        let ids = [
            point(&mut c, 0.1, 0.2),
            point(&mut c, 1.6, 0.3),
            point(&mut c, 0.5, 1.4),
            point(&mut c, 2.0, 1.5),
            point(&mut c, -1.0, -0.7),
        ];
        let sides = [(0, 1), (1, 2), (2, 0), (1, 3), (3, 2)];
        for (i, j) in sides {
            c.add_segment(ids[i], ids[j]).unwrap();
        }
        c.add_measure(Quantity::Distance, vec![ids[0], ids[4]])
            .unwrap();
        let mut pairs: Vec<(ObjectId, ObjectId)> =
            sides.iter().map(|(i, j)| (ids[*i], ids[*j])).collect();
        pairs.push((ids[0], ids[4]));
        let lengths: Vec<f64> = pairs.iter().map(|(a, b)| measure_of(&c, *a, *b)).collect();
        for (k, elliptic) in [
            (-0.5, false),
            (-1.0, false),
            (0.3, false),
            (0.3, true),
            (-0.05, false),
        ] {
            let (bent, loosened) = c.bent_counting(k, elliptic).unwrap();
            assert_eq!(loosened, 0, "K = {k}");
            for ((a, b), length) in pairs.iter().zip(&lengths) {
                let now = measure_of(&bent, *a, *b);
                assert!(
                    (now - length).abs() < 1e-6,
                    "K = {k}: {length} became {now}"
                );
            }
            // And back to the flat plane, the lengths are as they were.
            let back = bent.bent(0.0, false).unwrap();
            for ((a, b), length) in pairs.iter().zip(&lengths) {
                let now = measure_of(&back, *a, *b);
                assert!(
                    (now - length).abs() < 1e-6,
                    "K = {k}: {length} came back {now}"
                );
            }
        }
    }

    #[test]
    fn a_figure_of_many_points_keeps_its_lengths_too() {
        // A strip of triangles, more than sixty of them, wound into a spiral.
        let mut c = Construction::new();
        let ids: Vec<ObjectId> = (0..64)
            .map(|i| {
                let (a, r) = (0.35 * f64::from(i / 2), 1.0 + 0.6 * f64::from(i % 2));
                let out = r + 0.09 * f64::from(i);
                point(&mut c, out * a.cos(), out * a.sin())
            })
            .collect();
        let mut pairs: Vec<(ObjectId, ObjectId)> = Vec::new();
        for step in [1, 2] {
            pairs.extend(ids.iter().copied().zip(ids[step..].iter().copied()));
        }
        for (a, b) in &pairs {
            c.add_segment(*a, *b).unwrap();
        }
        for (k, elliptic) in [(-0.8, false), (0.6, false), (0.6, true)] {
            let (bent, loosened) = c.bent_counting(k, elliptic).unwrap();
            assert_eq!(loosened, 0, "K = {k}");
            for (a, b) in &pairs {
                let (was, now) = (measure_of(&c, *a, *b), measure_of(&bent, *a, *b));
                assert!((now - was).abs() < 1e-6, "K = {k}: {was} became {now}");
            }
        }
    }

    #[test]
    fn a_joined_figure_comes_back_where_it_was() {
        let mut c = Construction::new();
        let ids = [
            point(&mut c, 0.1, 0.2),
            point(&mut c, 1.6, 0.3),
            point(&mut c, 0.5, 1.4),
        ];
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            c.add_segment(ids[i], ids[j]).unwrap();
        }
        for (k, elliptic) in [(-1.0, false), (0.4, false), (0.4, true)] {
            let back = c.bent(k, elliptic).unwrap().bent(0.0, false).unwrap();
            let moved = apart(&flat(&c), &flat(&back));
            assert!(moved < 1e-6, "K = {k}: a point came back {moved} away");
        }
    }

    #[test]
    fn a_figure_with_more_lengths_than_the_plane_has_room_for_loosens_one() {
        // Four points with all six lengths drawn: flat they fit, bent they cannot all be kept.
        let mut c = Construction::new();
        let ids = [
            point(&mut c, 0.1, 0.2),
            point(&mut c, 1.6, 0.3),
            point(&mut c, 1.5, 1.7),
            point(&mut c, 0.0, 1.4),
        ];
        for i in 0..4 {
            for j in i + 1..4 {
                c.add_segment(ids[i], ids[j]).unwrap();
            }
        }
        let (bent, loosened) = c.bent_counting(-1.0, false).unwrap();
        assert_eq!(loosened, 1);
        bent.validate().unwrap();
        // What was kept is kept: five of the six lengths.
        let kept = (0..4)
            .flat_map(|i| (i + 1..4).map(move |j| (i, j)))
            .filter(|(i, j)| {
                (measure_of(&bent, ids[*i], ids[*j]) - measure_of(&c, ids[*i], ids[*j])).abs()
                    < 1e-6
            })
            .count();
        assert_eq!(kept, 5);
    }
}
