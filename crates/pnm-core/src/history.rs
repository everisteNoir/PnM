//! Operation-based undo/redo.
//!
//! Instead of keeping a full copy of the construction for every step, the
//! history stores the small operation that was applied (an added object, the
//! objects a deletion removed, or a point move) and undoes or redoes it by
//! applying the inverse. Memory therefore grows with the size of the *edits*,
//! not with the size of the document.

use crate::geometry::{GeometryConfig, GeometryFamily};
use crate::{Constraint, Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};
use std::collections::BTreeSet;

/// Most operations kept for undo.
pub const HISTORY_LIMIT: usize = 500;
/// Most objects the history may retain inside deletion records.
pub const HISTORY_OBJECT_BUDGET: usize = 500_000;

#[derive(Debug, Clone, PartialEq)]
enum Operation {
    Add {
        object: GeometryObject,
        next_id_before: u32,
    },
    /// Copies made together, with the constraint lists from before and after.
    AddMany {
        added: Vec<GeometryObject>,
        next_id_before: u32,
        constraints_before: Vec<Constraint>,
        constraints_after: Vec<Constraint>,
    },
    /// Removed objects with their original positions, ascending by index.
    Remove {
        removed: Vec<(usize, GeometryObject)>,
        /// The full constraint list from before the deletion, when the deletion dropped any.
        constraints: Option<Vec<Constraint>>,
    },
    /// A label or visibility edit.
    Replace {
        before: Box<GeometryObject>,
        after: Box<GeometryObject>,
    },
    /// A constraint edit or solve, with the free points it moved (id, from, to).
    Constraints {
        before: Vec<Constraint>,
        after: Vec<Constraint>,
        moves: Vec<(ObjectId, Vec2, Vec2)>,
    },
    Move {
        id: ObjectId,
        from: Vec2,
        to: Vec2,
    },
    /// The plane bent from one curvature to another.
    Curvature {
        from: f64,
        to: f64,
    },
    /// The construction taken from one glued surface to another.
    Surface {
        from: GeometryFamily,
        to: GeometryFamily,
    },
}

impl Operation {
    fn cost(&self) -> usize {
        match self {
            Self::Remove { removed, .. } => removed.len(),
            Self::AddMany { added, .. } => added.len(),
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Operation>,
    redo: Vec<Operation>,
    /// True while consecutive moves of one point are merged into one step.
    gesture_open: bool,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Number of undoable steps.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.gesture_open = false;
    }

    /// Runs a creation on `construction` and records it as one undoable step.
    /// If the creation fails, nothing is recorded and the error is returned.
    pub fn record_add(
        &mut self,
        construction: &mut Construction,
        create: impl FnOnce(&mut Construction) -> Result<ObjectId, GeometryError>,
    ) -> Result<ObjectId, GeometryError> {
        let next_id_before = construction.next_id;
        let id = create(construction)?;
        let object = construction
            .get(id)
            .cloned()
            .expect("a created object exists");
        if !construction.kind_supported(&object.kind) {
            // Undo the creation: this kind has no meaning in the document's geometry.
            construction.objects.retain(|o| o.id != id);
            construction.next_id = next_id_before;
            return Err(GeometryError::InvalidProject(
                "this object is not available in the document's geometry".into(),
            ));
        }
        self.push(Operation::Add {
            object,
            next_id_before,
        });
        Ok(id)
    }

    /// Copies objects (see [`Construction::duplicate`]) as one undoable step; returns the copies.
    pub fn record_duplicate(
        &mut self,
        construction: &mut Construction,
        ids: &[ObjectId],
        offset: Vec2,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        let next_id_before = construction.next_id;
        let constraints_before = construction.constraints.clone();
        let made = construction.duplicate(ids, offset)?;
        if !made.objects.is_empty() {
            self.push(Operation::AddMany {
                added: made.objects,
                next_id_before,
                constraints_before,
                constraints_after: construction.constraints.clone(),
            });
        }
        Ok(made.copies)
    }

    /// Removes an object and its dependants as one undoable step.
    pub fn record_remove(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        self.record_remove_many(construction, &[id])
    }

    /// Removes several objects and everything built from them as one undo
    /// step. Nothing changes if any ID is unknown.
    pub fn record_remove_many(
        &mut self,
        construction: &mut Construction,
        ids: &[ObjectId],
    ) -> Result<Vec<ObjectId>, GeometryError> {
        if let Some(missing) = ids.iter().find(|id| construction.get(**id).is_none()) {
            return Err(GeometryError::UnknownObject(*missing));
        }
        let graph = construction.dependency_graph();
        let mut doomed: BTreeSet<ObjectId> = ids.iter().copied().collect();
        for id in ids {
            doomed.extend(graph.descendants(*id));
        }
        if doomed.iter().any(|id| construction.is_locked(*id)) {
            return Err(GeometryError::Locked);
        }
        let removed: Vec<(usize, GeometryObject)> = construction
            .objects
            .iter()
            .enumerate()
            .filter(|(_, object)| doomed.contains(&object.id))
            .map(|(index, object)| (index, object.clone()))
            .collect();
        let constraints_before = construction.constraints.clone();
        for id in ids {
            // An object may already be gone with an earlier root's dependants.
            if construction.get(*id).is_some() {
                construction.remove_object(*id)?;
            }
        }
        if !removed.is_empty() {
            let constraints =
                (construction.constraints != constraints_before).then_some(constraints_before);
            self.push(Operation::Remove {
                removed,
                constraints,
            });
        }
        Ok(doomed.into_iter().collect())
    }

    /// Edits an object's label or visibility as one undoable step.
    pub fn record_edit(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
        edit: impl FnOnce(&mut Construction) -> Result<(), GeometryError>,
    ) -> Result<(), GeometryError> {
        let before = construction
            .get(id)
            .cloned()
            .ok_or(GeometryError::UnknownObject(id))?;
        edit(construction)?;
        let after = construction
            .get(id)
            .cloned()
            .ok_or(GeometryError::UnknownObject(id))?;
        if before != after {
            self.push(Operation::Replace {
                before: Box::new(before),
                after: Box::new(after),
            });
        }
        Ok(())
    }

    /// Runs a constraint edit or solve and records the constraints and every free point it moved
    /// as one undoable step. Nothing is recorded if nothing changed.
    pub fn record_constraints<R>(
        &mut self,
        construction: &mut Construction,
        edit: impl FnOnce(&mut Construction) -> Result<R, GeometryError>,
    ) -> Result<R, GeometryError> {
        let before = construction.constraints.clone();
        let free = |c: &Construction| -> Vec<(ObjectId, Vec2)> {
            c.objects
                .iter()
                .filter_map(|o| match o.kind {
                    ObjectKind::Point { position } => Some((o.id, position)),
                    _ => None,
                })
                .collect()
        };
        let start = free(construction);
        let result = edit(construction)?;
        let moves: Vec<_> = start
            .iter()
            .zip(free(construction))
            .filter(|((_, from), (_, to))| from != to)
            .map(|((id, from), (_, to))| (*id, *from, to))
            .collect();
        if moves.is_empty() && before == construction.constraints {
            return Ok(result);
        }
        self.push(Operation::Constraints {
            before,
            after: construction.constraints.clone(),
            moves,
        });
        Ok(result)
    }

    /// Ends the current drag: the next move starts a new undo step.
    pub fn begin_gesture(&mut self) {
        self.gesture_open = false;
    }

    /// Moves a free point. Consecutive moves of the same point (one drag) are
    /// merged into a single undo step until `begin_gesture` or another edit.
    pub fn move_point(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
        position: Vec2,
    ) -> Result<(), GeometryError> {
        let from = match construction.get(id).map(|object| &object.kind) {
            Some(ObjectKind::Point { position }) => *position,
            Some(ObjectKind::Text { .. }) => *construction
                .text_positions()
                .get(&id)
                .ok_or(GeometryError::UndefinedPoint(id))?,
            // A point on an object is restored by position: projecting it again gives its parameter.
            Some(ObjectKind::PointOn { .. }) => construction
                .point_position(id)
                .ok_or(GeometryError::UndefinedPoint(id))?,
            Some(_) => return Err(GeometryError::ExpectedPoint(id)),
            None => return Err(GeometryError::UnknownObject(id)),
        };
        construction.move_point(id, position)?;
        if self.gesture_open {
            if let Some(Operation::Move { id: last, to, .. }) = self.undo.last_mut() {
                if *last == id {
                    *to = position;
                    self.redo.clear();
                    return Ok(());
                }
            }
        }
        self.push(Operation::Move {
            id,
            from,
            to: position,
        });
        self.gesture_open = true;
        Ok(())
    }

    /// Undoes the latest step. Returns false if there is nothing to undo.
    pub fn undo(&mut self, construction: &mut Construction) -> bool {
        let Some(operation) = self.undo.pop() else {
            return false;
        };
        self.gesture_open = false;
        match &operation {
            Operation::Add {
                object,
                next_id_before,
            } => {
                construction.objects.retain(|other| other.id != object.id);
                construction.next_id = *next_id_before;
            }
            Operation::AddMany {
                added,
                next_id_before,
                constraints_before,
                ..
            } => {
                let gone: BTreeSet<ObjectId> = added.iter().map(|o| o.id).collect();
                construction.objects.retain(|o| !gone.contains(&o.id));
                construction.next_id = *next_id_before;
                construction.constraints = constraints_before.clone();
            }
            Operation::Remove {
                removed,
                constraints,
            } => {
                for (index, object) in removed {
                    let at = (*index).min(construction.objects.len());
                    construction.objects.insert(at, object.clone());
                }
                if let Some(list) = constraints {
                    construction.constraints = list.clone();
                }
            }
            Operation::Replace { before, .. } => replace_object(construction, before),
            Operation::Constraints { before, moves, .. } => {
                construction.constraints = before.clone();
                for (id, from, _) in moves {
                    set_position(construction, *id, *from);
                }
            }
            Operation::Move { id, from, .. } => set_position(construction, *id, *from),
            Operation::Curvature { from, .. } => construction.geometry.curvature = Some(*from),
            Operation::Surface { from, .. } => construction.geometry = GeometryConfig::new(*from),
        }
        self.redo.push(operation);
        true
    }

    /// Re-applies the latest undone step. Returns false if there is nothing to redo.
    pub fn redo(&mut self, construction: &mut Construction) -> bool {
        let Some(operation) = self.redo.pop() else {
            return false;
        };
        self.gesture_open = false;
        match &operation {
            Operation::Add { object, .. } => {
                construction.objects.push(object.clone());
                construction.next_id = object.id.0 + 1;
            }
            Operation::AddMany {
                added,
                constraints_after,
                ..
            } => {
                construction.objects.extend(added.iter().cloned());
                if let Some(last) = added.last() {
                    construction.next_id = last.id.0 + 1;
                }
                construction.constraints = constraints_after.clone();
            }
            Operation::Remove { removed, .. } => {
                let doomed: BTreeSet<ObjectId> =
                    removed.iter().map(|(_, object)| object.id).collect();
                construction
                    .objects
                    .retain(|object| !doomed.contains(&object.id));
                construction
                    .constraints
                    .retain(|c| c.points().iter().all(|id| !doomed.contains(id)));
            }
            Operation::Replace { after, .. } => replace_object(construction, after),
            Operation::Constraints { after, moves, .. } => {
                construction.constraints = after.clone();
                for (id, _, to) in moves {
                    set_position(construction, *id, *to);
                }
            }
            Operation::Move { id, to, .. } => set_position(construction, *id, *to),
            Operation::Curvature { to, .. } => construction.geometry.curvature = Some(*to),
            Operation::Surface { to, .. } => construction.geometry = GeometryConfig::new(*to),
        }
        self.undo.push(operation);
        true
    }

    /// Bends a plane of chosen curvature. Consecutive changes (one drag of the slider) are one undo step.
    pub fn set_curvature(
        &mut self,
        construction: &mut Construction,
        k: f64,
    ) -> Result<(), GeometryError> {
        let from = construction
            .curvature()
            .ok_or(GeometryError::InvalidProject(
                "this geometry has a fixed curvature".into(),
            ))?;
        construction.set_curvature(k)?;
        if self.gesture_open {
            if let Some(Operation::Curvature { to, .. }) = self.undo.last_mut() {
                *to = k;
                self.redo.clear();
                return Ok(());
            }
        }
        if from != k {
            self.push(Operation::Curvature { from, to: k });
            self.gesture_open = true;
        }
        Ok(())
    }

    /// Takes a construction from one glued surface to another, as one step.
    pub fn set_surface(
        &mut self,
        construction: &mut Construction,
        family: GeometryFamily,
    ) -> Result<(), GeometryError> {
        let from = construction.geometry.family;
        construction.set_surface(family)?;
        if from != family {
            self.push(Operation::Surface { from, to: family });
        }
        Ok(())
    }

    fn push(&mut self, operation: Operation) {
        self.undo.push(operation);
        self.redo.clear();
        self.gesture_open = false;
        let mut retained: usize = self.undo.iter().map(Operation::cost).sum();
        while self.undo.len() > HISTORY_LIMIT || retained > HISTORY_OBJECT_BUDGET {
            if self.undo.is_empty() {
                break;
            }
            retained -= self.undo.remove(0).cost();
        }
    }
}

fn replace_object(construction: &mut Construction, object: &GeometryObject) {
    if let Some(slot) = construction.objects.iter_mut().find(|o| o.id == object.id) {
        *slot = object.clone();
    }
}

fn set_position(construction: &mut Construction, id: ObjectId, position: Vec2) {
    let _ = construction.move_point(id, position);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small deterministic generator so the randomized tests need no dependency.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
        fn coord(&mut self) -> f64 {
            (self.below(2001) as f64 - 1000.0) / 100.0
        }
    }

    fn random_id(c: &Construction, rng: &mut Rng) -> ObjectId {
        if c.objects.is_empty() || rng.below(10) == 0 {
            return ObjectId(1 + rng.below(40) as u32);
        }
        c.objects[rng.below(c.objects.len())].id
    }

    /// Applies one random edit. Returns the history length change (0 or 1).
    fn random_step(c: &mut Construction, h: &mut History, rng: &mut Rng) {
        let a = random_id(c, rng);
        let b = random_id(c, rng);
        let before = (c.clone(), h.undo_len());
        let result = match rng.below(9) {
            0 | 1 => h
                .record_add(c, |c| c.add_point(Vec2::new(rng.coord(), rng.coord())))
                .map(|_| ()),
            2 => h.record_add(c, |c| c.add_line(a, b)).map(|_| ()),
            3 => h.record_add(c, |c| c.add_segment(a, b)).map(|_| ()),
            4 => h.record_add(c, |c| c.add_midpoint(a, b)).map(|_| ()),
            5 => h.record_add(c, |c| c.add_circle(a, b)).map(|_| ()),
            6 => h.record_add(c, |c| c.add_intersection(a, b, 0)).map(|_| ()),
            7 => h.record_remove(c, a).map(|_| ()),
            _ => {
                h.begin_gesture();
                h.move_point(c, a, Vec2::new(rng.coord(), rng.coord()))
            }
        };
        if result.is_err() {
            assert_eq!(
                c, &before.0,
                "a failed edit must not change the construction"
            );
            assert_eq!(h.undo_len(), before.1, "a failed edit must not be recorded");
        } else {
            assert_eq!(h.undo_len(), (before.1 + 1).min(HISTORY_LIMIT));
        }
    }

    #[test]
    fn random_edit_sequences_undo_and_redo_exactly() {
        for seed in 1..=40u64 {
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let mut c = Construction::new();
            let mut h = History::new();
            let mut states = vec![c.clone()];
            for _ in 0..120 {
                let steps = h.undo_len();
                random_step(&mut c, &mut h, &mut rng);
                if h.undo_len() != steps {
                    states.push(c.clone());
                }
                assert!(c.validate().is_ok(), "seed {seed}: invalid construction");
            }
            assert!(states.len() > 40, "seed {seed}: too few successful edits");
            let final_state = c.clone();
            for expected in states.iter().rev().skip(1) {
                assert!(h.undo(&mut c), "seed {seed}");
                assert_eq!(&c, expected, "seed {seed}: undo mismatch");
                assert!(c.validate().is_ok());
            }
            assert!(!h.undo(&mut c));
            for expected in states.iter().skip(1) {
                assert!(h.redo(&mut c), "seed {seed}");
                assert_eq!(&c, expected, "seed {seed}: redo mismatch");
            }
            assert!(!h.redo(&mut c));
            assert_eq!(c, final_state);
        }
    }

    #[test]
    fn one_drag_is_one_undo_step() {
        let mut c = Construction::new();
        let mut h = History::new();
        let p = h
            .record_add(&mut c, |c| c.add_point(Vec2::new(1.0, 1.0)))
            .unwrap();
        h.begin_gesture();
        for x in 2..10 {
            h.move_point(&mut c, p, Vec2::new(f64::from(x), 1.0))
                .unwrap();
        }
        assert_eq!(h.undo_len(), 2);
        assert!(h.undo(&mut c));
        assert_eq!(c.point_position(p), Some(Vec2::new(1.0, 1.0)));
        assert!(h.redo(&mut c));
        assert_eq!(c.point_position(p), Some(Vec2::new(9.0, 1.0)));
        // A new drag after begin_gesture is a separate step.
        h.begin_gesture();
        h.move_point(&mut c, p, Vec2::new(0.0, 0.0)).unwrap();
        assert_eq!(h.undo_len(), 3);
    }

    #[test]
    fn begin_gesture_without_moving_creates_no_step() {
        let mut c = Construction::new();
        let mut h = History::new();
        h.begin_gesture();
        h.begin_gesture();
        assert!(!h.can_undo());
        assert!(!h.undo(&mut c));
    }

    #[test]
    fn a_new_edit_clears_the_redo_stack() {
        let mut c = Construction::new();
        let mut h = History::new();
        h.record_add(&mut c, |c| c.add_point(Vec2::ZERO)).unwrap();
        h.undo(&mut c);
        assert!(h.can_redo());
        h.record_add(&mut c, |c| c.add_point(Vec2::new(1.0, 0.0)))
            .unwrap();
        assert!(!h.can_redo());
    }

    #[test]
    fn undoing_a_creation_reuses_its_id_like_before() {
        let mut c = Construction::new();
        let mut h = History::new();
        let first = h.record_add(&mut c, |c| c.add_point(Vec2::ZERO)).unwrap();
        h.undo(&mut c);
        let again = h.record_add(&mut c, |c| c.add_point(Vec2::ZERO)).unwrap();
        assert_eq!(first, again);
    }

    #[test]
    fn deleting_restores_dependants_in_their_original_order() {
        let mut c = Construction::new();
        let mut h = History::new();
        let a = h.record_add(&mut c, |c| c.add_point(Vec2::ZERO)).unwrap();
        let b = h
            .record_add(&mut c, |c| c.add_point(Vec2::new(2.0, 0.0)))
            .unwrap();
        let line = h.record_add(&mut c, |c| c.add_line(a, b)).unwrap();
        let mid = h.record_add(&mut c, |c| c.add_midpoint(a, b)).unwrap();
        let before = c.clone();
        let removed = h.record_remove(&mut c, a).unwrap();
        assert_eq!(removed, vec![a, line, mid]);
        assert_eq!(c.object_count(), 1);
        assert!(h.undo(&mut c));
        assert_eq!(c, before);
        assert!(h.redo(&mut c));
        assert_eq!(c.object_count(), 1);
    }

    #[test]
    fn history_is_bounded() {
        let mut c = Construction::new();
        let mut h = History::new();
        for i in 0..(HISTORY_LIMIT + 50) {
            h.record_add(&mut c, |c| c.add_point(Vec2::new(i as f64, 0.0)))
                .unwrap();
        }
        assert_eq!(h.undo_len(), HISTORY_LIMIT);
        let mut undone = 0;
        while h.undo(&mut c) {
            undone += 1;
        }
        assert_eq!(undone, HISTORY_LIMIT);
        assert_eq!(c.object_count(), 50);
    }

    #[test]
    fn move_errors_leave_history_untouched() {
        let mut c = Construction::new();
        let mut h = History::new();
        let a = h.record_add(&mut c, |c| c.add_point(Vec2::ZERO)).unwrap();
        let b = h
            .record_add(&mut c, |c| c.add_point(Vec2::new(1.0, 0.0)))
            .unwrap();
        let mid = h.record_add(&mut c, |c| c.add_midpoint(a, b)).unwrap();
        let steps = h.undo_len();
        assert_eq!(
            h.move_point(&mut c, mid, Vec2::ZERO),
            Err(GeometryError::ExpectedPoint(mid))
        );
        assert_eq!(
            h.move_point(&mut c, ObjectId(99), Vec2::ZERO),
            Err(GeometryError::UnknownObject(ObjectId(99)))
        );
        assert_eq!(
            h.move_point(&mut c, a, Vec2::new(f64::NAN, 0.0)),
            Err(GeometryError::InvalidCoordinate)
        );
        assert_eq!(h.undo_len(), steps);
    }

    #[test]
    fn removing_several_objects_is_one_undo_step() {
        let mut c = Construction::new();
        let mut h = History::new();
        let a = h
            .record_add(&mut c, |c| c.add_point(Vec2::new(0.0, 0.0)))
            .unwrap();
        let b = h
            .record_add(&mut c, |c| c.add_point(Vec2::new(1.0, 0.0)))
            .unwrap();
        let d = h
            .record_add(&mut c, |c| c.add_point(Vec2::new(0.0, 1.0)))
            .unwrap();
        let line = h.record_add(&mut c, |c| c.add_line(a, b)).unwrap();
        let before = c.clone();
        let doomed = h.record_remove_many(&mut c, &[a, line, d]).unwrap();
        assert_eq!(doomed, vec![a, d, line]);
        assert_eq!(c.objects.len(), 1);
        assert!(h.undo(&mut c));
        assert_eq!(c, before);
        assert!(h.redo(&mut c));
        assert_eq!(c.objects.len(), 1);
        // An unknown ID changes nothing and records nothing.
        let undo_len = h.undo_len();
        assert!(h.record_remove_many(&mut c, &[b, ObjectId(99)]).is_err());
        assert_eq!(c.objects.len(), 1);
        assert_eq!(h.undo_len(), undo_len);
    }

    #[test]
    fn creating_an_object_the_geometry_cannot_express_is_rolled_back() {
        let mut c = Construction::new_hyperbolic();
        let mut history = History::new();
        let a = history
            .record_add(&mut c, |c| c.add_point(Vec2::new(0.1, 0.1)))
            .unwrap();
        let b = history
            .record_add(&mut c, |c| c.add_point(Vec2::new(0.4, 0.1)))
            .unwrap();
        let before = c.clone();
        assert!(history
            .record_add(&mut c, |c| c.add_dilation(a, b, 2.0))
            .is_err());
        assert_eq!(
            c, before,
            "the refused dilation leaves no trace, not even a used ID"
        );
        assert!(history.record_add(&mut c, |c| c.add_segment(a, b)).is_ok());
    }
}
