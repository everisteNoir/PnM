//! Editing operations of the workspace: copying a selection, and hiding or locking drawing layers.

use crate::{
    constraints::Constraint, geometry::GeometryFamily, Construction, GeometryError, GeometryObject,
    ObjectId, ObjectKind, Vec2, MAX_LAYER, MAX_OBJECTS,
};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

impl ObjectKind {
    /// Replaces every object this one is built from (see [`ObjectKind::dependencies`]).
    fn map_dependencies(&mut self, new: &dyn Fn(ObjectId) -> ObjectId) {
        let set = |ids: &mut [&mut ObjectId]| {
            for id in ids {
                **id = new(**id);
            }
        };
        match self {
            Self::Text { anchor, .. } => {
                if let Some(anchor) = anchor {
                    *anchor = new(*anchor);
                }
            }
            Self::Point { .. }
            | Self::Parametric { .. }
            | Self::Function { .. }
            | Self::Implicit { .. }
            | Self::ConicMatrix { .. } => {}
            Self::Line { start: a, end: b }
            | Self::Segment { start: a, end: b }
            | Self::Circle {
                center: a,
                through: b,
            }
            | Self::Ray {
                start: a,
                through: b,
            }
            | Self::Midpoint { a, b }
            | Self::PerpendicularBisector { a, b }
            | Self::Semicircle { a, b }
            | Self::Inversion {
                point: a,
                circle: b,
            }
            | Self::ConicPolar { point: a, conic: b }
            | Self::ConicPole { line: a, conic: b }
            | Self::Perpendicular {
                through: a,
                reference: b,
            }
            | Self::Parallel {
                through: a,
                reference: b,
            }
            | Self::LimitingParallel {
                through: a,
                reference: b,
                ..
            }
            | Self::Intersection {
                first: a,
                second: b,
                ..
            }
            | Self::LineAngle {
                first: a,
                second: b,
            }
            | Self::CommonPerpendicular {
                first: a,
                second: b,
            }
            | Self::Locus {
                tracer: a,
                mover: b,
            }
            | Self::Envelope { path: a, mover: b }
            | Self::Parabola {
                focus: a,
                directrix: b,
            }
            | Self::Tangent {
                point: a,
                circle: b,
                ..
            }
            | Self::Horocycle {
                center: a,
                through: b,
            }
            | Self::Hypercycle {
                line: a,
                through: b,
            }
            | Self::Reflect {
                point: a,
                mirror: b,
            }
            | Self::Rotate {
                point: a,
                center: b,
                ..
            }
            | Self::Dilate {
                point: a,
                center: b,
                ..
            }
            | Self::Boost {
                point: a,
                center: b,
                ..
            } => set(&mut [a, b]),
            Self::Center { of: a }
            | Self::Antipode { of: a }
            | Self::Pole { of: a }
            | Self::Polar { of: a }
            | Self::PointAtInfinity { of: a }
            | Self::PointOn { curve: a, .. }
            | Self::TangentAt { point: a }
            | Self::CircleRadius { center: a, .. }
            | Self::NullLine { through: a, .. }
            | Self::Offset { from: a, .. } => set(&mut [a]),
            Self::HarmonicConjugate { a, b, c }
            | Self::TriangleCentre { a, b, c, .. }
            | Self::CircleThroughThree { a, b, c }
            | Self::CircleCompass {
                center: a,
                a: b,
                b: c,
            }
            | Self::AngleBisector { a, vertex: b, b: c }
            | Self::Angle { a, vertex: b, b: c }
            | Self::Arc {
                center: a,
                start: b,
                end: c,
            }
            | Self::Sector {
                center: a,
                start: b,
                end: c,
            }
            | Self::Ellipse {
                f1: a,
                f2: b,
                through: c,
            }
            | Self::Hyperbola {
                f1: a,
                f2: b,
                through: c,
            }
            | Self::Perspectivity {
                point: a,
                center: b,
                line: c,
            }
            | Self::Involution {
                point: a,
                center: b,
                axis: c,
            }
            | Self::Translate {
                point: a,
                from: b,
                to: c,
            } => set(&mut [a, b, c]),
            Self::ProjectiveImage { point, from, to } => {
                *point = new(*point);
                for id in from.iter_mut().chain(to) {
                    *id = new(*id);
                }
            }
            Self::Polygon { vertices: all }
            | Self::ConicFive { points: all }
            | Self::ConicTangents { lines: all }
            | Self::Measure { targets: all, .. } => {
                for id in all {
                    *id = new(*id);
                }
            }
        }
    }
}

impl Constraint {
    fn map_points(&mut self, new: &dyn Fn(ObjectId) -> ObjectId) {
        match self {
            Self::Fixed { point, .. } => *point = new(*point),
            Self::Horizontal { a, b } | Self::Vertical { a, b } | Self::Distance { a, b, .. } => {
                (*a, *b) = (new(*a), new(*b));
            }
            Self::Parallel { a, b, c, d }
            | Self::Perpendicular { a, b, c, d }
            | Self::EqualLength { a, b, c, d } => {
                (*a, *b, *c, *d) = (new(*a), new(*b), new(*c), new(*d));
            }
            Self::OnEllipse {
                point,
                f1: a,
                f2: b,
                through: c,
            }
            | Self::OnHyperbola {
                point,
                f1: a,
                f2: b,
                through: c,
            }
            | Self::OnParabola {
                point,
                focus: a,
                a: b,
                b: c,
            } => {
                (*point, *a, *b, *c) = (new(*point), new(*a), new(*b), new(*c));
            }
            Self::OnConic5 { point, through } => {
                *point = new(*point);
                for id in through {
                    *id = new(*id);
                }
            }
        }
    }
}

/// What [`Construction::duplicate`] added.
pub(crate) struct Duplicated {
    pub objects: Vec<GeometryObject>,
    /// The copies of the objects that were asked for (not of what they are built from).
    pub copies: Vec<ObjectId>,
}

impl Construction {
    /// Copies `ids` together with everything they are built from, so that the copy moves on its own.
    /// The free points (and equation conics) of the copy are shifted by `offset`, or by its mirror
    /// images when that would leave the plane of the geometry. Constraints among copied points are
    /// copied too. Labels are not copied.
    pub(crate) fn duplicate(
        &mut self,
        ids: &[ObjectId],
        offset: Vec2,
    ) -> Result<Duplicated, GeometryError> {
        if !offset.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if let Some(missing) = ids.iter().find(|id| self.get(**id).is_none()) {
            return Err(GeometryError::UnknownObject(*missing));
        }
        let mut wanted: BTreeSet<ObjectId> = ids.iter().copied().collect();
        // Parents come before their children, so one backwards pass finds every ancestor.
        for object in self.objects.iter().rev() {
            if wanted.contains(&object.id) {
                wanted.extend(object.kind.dependencies());
            }
        }
        if self.objects.len() + wanted.len() > MAX_OBJECTS {
            return Err(GeometryError::InvalidProject(format!(
                "project exceeds the {MAX_OBJECTS} object limit"
            )));
        }
        let originals: Vec<GeometryObject> = self
            .objects
            .iter()
            .filter(|o| wanted.contains(&o.id))
            .cloned()
            .collect();
        let offset = self.usable_offset(&originals, offset);
        let mut renamed: HashMap<ObjectId, ObjectId> = HashMap::new();
        let mut objects = Vec::with_capacity(originals.len());
        for original in originals {
            let mut copy = original.clone();
            copy.id = self.allocate_id()?;
            copy.label = None;
            copy.kind.map_dependencies(&|id| renamed[&id]);
            match &mut copy.kind {
                ObjectKind::Point { position }
                | ObjectKind::Text {
                    position,
                    anchor: None,
                    ..
                } => {
                    *position = Vec2::new(position.x + offset.x, position.y + offset.y);
                }
                ObjectKind::ConicMatrix { coefficients } => {
                    *coefficients = shifted_conic(*coefficients, offset);
                }
                _ => {}
            }
            renamed.insert(original.id, copy.id);
            self.objects.push(copy.clone());
            objects.push(copy);
        }
        let copied: Vec<Constraint> = self
            .constraints
            .iter()
            .filter(|c| c.points().iter().all(|id| renamed.contains_key(id)))
            .cloned()
            .map(|mut c| {
                c.map_points(&|id| renamed[&id]);
                if let Constraint::Fixed { x, y, .. } = &mut c {
                    *x += offset.x;
                    *y += offset.y;
                }
                c
            })
            .collect();
        self.constraints.extend(copied);
        let mut seen = BTreeSet::new();
        let copies = ids
            .iter()
            .filter(|id| seen.insert(**id))
            .map(|id| renamed[id])
            .collect();
        Ok(Duplicated { objects, copies })
    }

    /// `offset`, or one of its mirror images, or nothing: the first that keeps every free point of
    /// `objects` a point of this geometry.
    fn usable_offset(&self, objects: &[GeometryObject], offset: Vec2) -> Vec2 {
        let fits = |d: &Vec2| {
            objects.iter().all(|o| match o.kind {
                ObjectKind::Point { position } => {
                    let moved = Vec2::new(position.x + d.x, position.y + d.y);
                    moved.is_valid()
                        && match self.geometry.family {
                            GeometryFamily::Hyperbolic => self.admit_position(moved).is_some(),
                            GeometryFamily::Curvature | GeometryFamily::Mobius => {
                                self.admit_position(moved).is_some()
                            }
                            GeometryFamily::Spherical => {
                                moved.y.abs() <= std::f64::consts::FRAC_PI_2
                            }
                            _ => true,
                        }
                }
                _ => true,
            })
        };
        [
            offset,
            Vec2::new(-offset.x, -offset.y),
            Vec2::new(offset.x, -offset.y),
            Vec2::new(-offset.x, offset.y),
        ]
        .into_iter()
        .find(fits)
        .unwrap_or(Vec2::new(0.0, 0.0))
    }

    /// Hides or shows, and locks or unlocks, a whole drawing layer.
    pub fn set_layer_state(
        &mut self,
        layer: u8,
        hidden: bool,
        locked: bool,
    ) -> Result<(), GeometryError> {
        if layer > MAX_LAYER {
            return Err(GeometryError::InvalidProject(format!(
                "layers go from 0 to {MAX_LAYER}"
            )));
        }
        let bit = 1u16 << layer;
        self.hidden_layers = (self.hidden_layers & !bit) | if hidden { bit } else { 0 };
        self.locked_layers = (self.locked_layers & !bit) | if locked { bit } else { 0 };
        Ok(())
    }

    /// True when the object is on a locked layer: it cannot be moved or deleted.
    pub fn is_locked(&self, id: ObjectId) -> bool {
        self.locked_layers != 0
            && self
                .get(id)
                .is_some_and(|o| self.locked_layers & (1 << o.layer) != 0)
    }

    /// The construction as it is drawn: objects on a hidden layer are marked hidden.
    pub fn shown(&self) -> Cow<'_, Construction> {
        if self.hidden_layers == 0 {
            return Cow::Borrowed(self);
        }
        let mut shown = self.clone();
        for object in &mut shown.objects {
            object.hidden |= self.hidden_layers & (1 << object.layer) != 0;
        }
        Cow::Owned(shown)
    }
}

/// The equation `A x² + B xy + C y² + D x + E y + F = 0` of the conic moved by `d`.
fn shifted_conic([a, b, c, d, e, f]: [f64; 6], by: Vec2) -> [f64; 6] {
    let (x, y) = (by.x, by.y);
    [
        a,
        b,
        c,
        d - 2.0 * a * x - b * y,
        e - b * x - 2.0 * c * y,
        f + a * x * x + b * x * y + c * y * y - d * x - e * y,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    #[test]
    fn a_duplicate_stands_on_its_own_copies_of_what_it_is_built_from() {
        let mut c = Construction::new();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 2.0, 0.0);
        let s = c.add_segment(a, b).unwrap();
        let m = c.add_midpoint(a, b).unwrap();
        let mut history = crate::history::History::new();
        let copies = history
            .record_duplicate(&mut c, &[s, m], Vec2::new(1.0, 3.0))
            .unwrap();
        assert_eq!(copies.len(), 2);
        assert_eq!(c.objects.len(), 8);
        let midpoint = c.point_position(copies[1]).unwrap();
        assert!((midpoint.x - 2.0).abs() < 1e-12 && (midpoint.y - 3.0).abs() < 1e-12);
        // Moving an original leaves the copy where it is.
        c.move_point(a, Vec2::new(-4.0, 0.0)).unwrap();
        assert_eq!(c.point_position(copies[1]).unwrap(), midpoint);
        c.validate().unwrap();
        assert!(history.undo(&mut c));
        assert_eq!(c.objects.len(), 4);
        assert!(history.redo(&mut c));
        assert_eq!(c.objects.len(), 8);
        c.validate().unwrap();
    }

    #[test]
    fn a_conic_given_by_its_equation_is_shifted_with_the_copy() {
        // The unit circle moved by (3, -2).
        let [a, b, c, d, e, f] =
            shifted_conic([1.0, 0.0, 1.0, 0.0, 0.0, -1.0], Vec2::new(3.0, -2.0));
        let at = |x: f64, y: f64| a * x * x + b * x * y + c * y * y + d * x + e * y + f;
        assert!(at(4.0, -2.0).abs() < 1e-12 && at(3.0, -1.0).abs() < 1e-12);
    }

    #[test]
    fn hidden_layers_are_hidden_and_locked_layers_stay_put() {
        let mut c = Construction::new();
        let a = point(&mut c, 0.0, 0.0);
        let b = point(&mut c, 1.0, 0.0);
        c.set_layer(a, 2).unwrap();
        c.set_layer_state(2, true, true).unwrap();
        let shown = c.shown();
        assert!(shown.get(a).unwrap().hidden && !shown.get(b).unwrap().hidden);
        assert!(c.move_point(a, Vec2::new(5.0, 5.0)).is_err());
        c.move_point(b, Vec2::new(5.0, 5.0)).unwrap();
        let mut history = crate::history::History::new();
        assert!(history.record_remove(&mut c, a).is_err());
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert!(back.is_locked(a));
        c.set_layer_state(2, false, false).unwrap();
        history.record_remove(&mut c, a).unwrap();
    }
}
