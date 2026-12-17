//! Bending a construction: the Euclidean, hyperbolic, spherical and elliptic planes as one plane whose
//! curvature is chosen.
//!
//! The curved engines compute on the planes of curvature −1 and +1. The plane of curvature `K / u²` is one
//! of those at another size: with `L = u / √|K|`, what is kept at `p` lies at `2L p` on the flat picture and
//! a length the engine calls `d` measures `L d`. So bending is a change of the size in which the same
//! construction is kept, and changes engines where the sign of `K` does. At `K = 0` the flat picture is the
//! Euclidean plane itself, so that what is built there comes back unchanged from being bent.

use std::borrow::Cow;

use serde::Serialize;

use crate::geometry::{GeometryConfig, GeometryFamily, GeometryModel};
use crate::hyperbolic::IDEAL_TOLERANCE;
use crate::solid::{SolidId, SolidKind};
use crate::{
    project_parameter, Constraint, Construction, GeometryError, ObjectId, ObjectKind, Vec2,
};

/// Curvatures closer to zero than this are zero, and the nearest to zero a curved plane comes.
pub const MIN_CURVATURE: f64 = 0.01;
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
            | GeometryFamily::Torus
            | GeometryFamily::Mobius
            | GeometryFamily::KleinBottle
    )
}

fn round_up(need: f64) -> f64 {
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
            let positions = self.positions();
            project_parameter(self.curve(curve, &positions)?, near)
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
    fn fitting_unit(&self) -> f64 {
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
        self.bent(self.bend_curvature(), elliptic)
    }

    /// The construction as it is saved. A plane bent no further than the engines compute it is written the
    /// way such files always were, so that earlier versions still open it.
    pub(crate) fn portable(&self) -> Cow<'_, Self> {
        let as_computed = self.geometry.unit == Some(1.0) && self.bend_curvature().abs() == 1.0;
        if !as_computed || self.geometry.model == GeometryModel::CurvaturePlane {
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
        let target = family_of(k, elliptic);
        for id in &blockers.objects {
            if self.get(*id).is_some() {
                self.remove_object(*id)?;
            }
        }
        if !blockers.constraints.is_empty() {
            self.constraints.retain(|c| c.applies_in(target));
        }
        if !blockers.solids.is_empty() {
            self.solids.clear();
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
            return Ok(self.clone());
        }
        self.converted(config)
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
                .map_or_else(|_| out, |flat| flat.switch_blockers(target));
        }
        let mut out = Blockers::default();
        if target == self.geometry.family {
            return out;
        }
        let probe = Construction {
            geometry: GeometryConfig::new(target),
            ..Construction::new()
        };
        // Beyond the sides of a glued surface there is nothing: a point there would come back elsewhere.
        let sides = probe.glue().map(|g| (g.width / 2.0, g.height / 2.0));
        out.objects = self
            .objects
            .iter()
            .filter(|object| {
                !probe.kind_supported(&object.kind)
                    || matches!(&object.kind, ObjectKind::Measure { quantity, .. }
                        if !quantity.supported_in(target))
                    || matches!((sides, &object.kind), (Some((x, y)), ObjectKind::Point { position })
                        if position.x.abs() > x || position.y.abs() > y)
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
        let flat_target = target == GeometryFamily::Euclidean || is_flat_variant(target);
        if !flat_target || !(self.bends() || is_flat_variant(self.geometry.family)) {
            return Err(GeometryError::InvalidProject(
                "only the flat plane takes another metric or other sides".into(),
            ));
        }
        let mut source = self.clone();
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
        if remove {
            let blockers = source.switch_blockers(target);
            for id in &blockers.objects {
                if source.get(*id).is_some() {
                    source.remove_object(*id)?;
                }
            }
            if !blockers.constraints.is_empty() {
                source.constraints.retain(|c| c.applies_in(target));
            }
            if !blockers.solids.is_empty() {
                source.solids.clear();
            }
            if blockers.scene {
                source.space = Default::default();
            }
        }
        let blockers = source.switch_blockers(target);
        if !blockers.is_empty() {
            return Ok(Err(blockers));
        }
        let mut out = source.clone();
        out.geometry = GeometryConfig::new(target);
        out.rematch(&source, |p| p);
        out.validate()?;
        Ok(Ok(out))
    }

    fn converted(&self, config: GeometryConfig) -> Result<Self, GeometryError> {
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
        for object in &mut out.objects {
            match &mut object.kind {
                ObjectKind::Point { position } => {
                    let at = shown.as_ref().and_then(|s| s.get(&object.id));
                    *position = moved(at.copied().unwrap_or(*position));
                }
                ObjectKind::Text { position, .. } => *position = moved(*position),
                _ => {}
            }
        }
        for constraint in &mut out.constraints {
            if let Constraint::Fixed { x, y, .. } = constraint {
                let p = moved(Vec2::new(*x, *y));
                (*x, *y) = (p.x, p.y);
            }
        }
        for solid in &mut out.solids {
            match &mut solid.kind {
                SolidKind::Point { position } => *position = map.solid(*position),
                SolidKind::PointOn { at, .. } => *at = map.solid(*at),
                _ => {}
            }
        }
        out.scale_lengths(g);
        out.rematch(self, moved);
        // Points have moved apart or together, so what constrains them is solved again.
        if !out.constraints.is_empty() {
            crate::constraints::solve(&mut out);
        }
        out.validate()?;
        Ok(out)
    }

    /// Chooses again what is kept as a number or a parameter, so that the points built that way stay where
    /// they were in `before`, whose coordinates `moved` carries to these.
    fn rematch(&mut self, before: &Self, moved: impl Fn(Vec2) -> Vec2) {
        let turned = self.geometry.family != before.geometry.family;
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
                    if let Ok(parameter) = self.project_on(curve, target) {
                        self.objects[at].kind = ObjectKind::PointOn { curve, parameter };
                    }
                }
                ObjectKind::Intersection {
                    first,
                    second,
                    index,
                } => {
                    let choose = |index| ObjectKind::Intersection {
                        first,
                        second,
                        index,
                    };
                    let nearest = [index, 1 - index.min(1)]
                        .into_iter()
                        .filter_map(|i| {
                            self.objects[at].kind = choose(i);
                            let p: Vec2 = *self.positions().get(&id)?;
                            Some((i, p.distance(target)))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    self.objects[at].kind = choose(nearest.map_or(index, |(i, _)| i));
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
                    assert!(p.distance(*q) < 1e-12);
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
}
