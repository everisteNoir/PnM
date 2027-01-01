//! Operation-based undo/redo.
//!
//! Instead of keeping a full copy of the construction for every step, the
//! history stores the small operation that was applied (an added object, the
//! objects a deletion removed, or a point move) and undoes or redoes it by
//! applying the inverse. Memory therefore grows with the size of the *edits*,
//! not with the size of the document.

use crate::bend::{is_flat_variant, settle_curvature, Blockers, LengthPlan, MIN_CURVATURE};
use crate::geometry::{GaugeConfig, GeometryFamily, Passing};
use crate::{
    Constraint, Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Parameter, Vec2,
};
use std::collections::{BTreeSet, HashMap};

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
    /// Several objects that changed together, each before and after.
    ReplaceMany(Vec<(GeometryObject, GeometryObject)>),
    /// A slider that was made, or removed from its place in the list. Its value is no part of what is undone.
    /// A slider made, removed, or given another range or step.
    Slider {
        before: Option<Parameter>,
        after: Option<Parameter>,
        at: usize,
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
    /// A selection moved as one: what the moved objects were, and how far they went.
    MoveMany {
        ids: Vec<ObjectId>,
        from: Vec<(ObjectId, ObjectKind)>,
        by: Vec2,
    },
    /// A change of curvature, which may change coordinates, engines and, when asked to, what there is.
    Bend {
        before: Box<Construction>,
        after: Box<Construction>,
    },
}

impl Operation {
    fn cost(&self) -> usize {
        match self {
            Self::Remove { removed, .. } => removed.len(),
            Self::AddMany { added, .. } => added.len(),
            Self::MoveMany { from, .. } => from.len(),
            Self::ReplaceMany(changed) => 2 * changed.len(),
            Self::Bend { before, after } => before.objects.len() + after.objects.len(),
            _ => 1,
        }
    }
}

/// Where a bend arrived, and what stood in the way of going all of it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct BendReport {
    pub curvature: f64,
    pub blockers: Blockers,
    /// How many of the lengths drawn could not be kept as they measured (see `Construction::bent_counting`).
    pub loosened: usize,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Operation>,
    redo: Vec<Operation>,
    /// True while consecutive moves of one point or selection are merged into one step.
    gesture_open: bool,
    /// What the first frame of the bend being dragged decided to keep of the lengths.
    lengths: Option<LengthPlan>,
}

/// Puts a slider back in its place, unless there is one with its name again, or takes it away.
fn put_slider(
    construction: &mut Construction,
    was: &Option<Parameter>,
    now: &Option<Parameter>,
    at: usize,
) {
    let sliders = &mut construction.parameters;
    match (was, now) {
        // What needed it was made after it, and is gone.
        (Some(was), None) => drop(construction.remove_parameter(&was.name)),
        (_, Some(now)) => match sliders.iter_mut().find(|p| p.name == now.name) {
            Some(slider) if was.is_some() => *slider = now.clone(),
            Some(_) => {}
            None => sliders.insert(at.min(sliders.len()), now.clone()),
        },
        (None, None) => {}
    }
}

/// Puts another document in the place of one. How the picture of an inversive plane is moved is no part of what is undone,
/// nor are the sliders, and a shape that was still changing has arrived.
fn replace_document(construction: &mut Construction, by: &Construction) {
    let motion = construction.geometry.motion;
    let sliders = std::mem::take(&mut construction.parameters);
    *construction = by.clone();
    construction.parameters = sliders;
    if construction.is_inversive() {
        construction.geometry.motion = motion;
    }
    construction.geometry.passing = None;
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

    /// Runs a creation that may add several objects and records them as one undoable step. If it fails, nothing is
    /// changed.
    pub fn record_many<T>(
        &mut self,
        construction: &mut Construction,
        create: impl FnOnce(&mut Construction) -> Result<T, GeometryError>,
    ) -> Result<T, GeometryError> {
        let mut after = construction.clone();
        let made = create(&mut after)?;
        self.push(Operation::AddMany {
            added: after.objects[construction.objects.len()..].to_vec(),
            next_id_before: construction.next_id,
            constraints_before: construction.constraints.clone(),
            constraints_after: construction.constraints.clone(),
        });
        *construction = after;
        Ok(made)
    }

    /// Makes a slider, or gives the one with its name another range or step, as one undoable step. Its value alone is no step.
    pub fn record_slider(
        &mut self,
        construction: &mut Construction,
        slider: Parameter,
    ) -> Result<(), GeometryError> {
        let sliders = &construction.parameters;
        let at = (sliders.iter().position(|p| p.name == slider.name)).unwrap_or(sliders.len());
        let before = sliders.get(at).cloned();
        construction.set_parameter(slider)?;
        let after = construction.parameters[at].clone();
        let shape = |p: &Parameter| (p.min, p.max, p.step);
        if before.as_ref().map(shape) != Some(shape(&after)) {
            self.push(Operation::Slider {
                before,
                after: Some(after),
                at,
            });
        }
        Ok(())
    }

    /// Removes a slider as one undoable step (see [`Construction::remove_parameter`]).
    pub fn record_slider_removal(
        &mut self,
        construction: &mut Construction,
        name: &str,
    ) -> Result<(), GeometryError> {
        let Some(at) = construction.parameters.iter().position(|p| p.name == name) else {
            return Ok(());
        };
        let slider = construction.parameters[at].clone();
        construction.remove_parameter(name)?;
        self.push(Operation::Slider {
            before: Some(slider),
            after: None,
            at,
        });
        Ok(())
    }

    /// Adds objects of inversive geometry as one undoable step. A flow takes the place of the one there is.
    pub fn add_inversive(
        &mut self,
        construction: &mut Construction,
        kinds: Vec<ObjectKind>,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        let mut after = construction.clone();
        let made = kinds
            .into_iter()
            .map(|kind| after.add_inversive(kind))
            .collect::<Result<Vec<_>, _>>()?;
        if after.objects.len() == construction.objects.len() + made.len() {
            self.push(Operation::AddMany {
                added: after.objects[construction.objects.len()..].to_vec(),
                next_id_before: construction.next_id,
                constraints_before: Vec::new(),
                constraints_after: Vec::new(),
            });
        } else {
            self.push(Operation::Bend {
                before: Box::new(construction.clone()),
                after: Box::new(after.clone()),
            });
        }
        *construction = after;
        Ok(made)
    }

    /// Adds a flow between two new points as one undoable step: that of entering the plane, when that was the last one.
    pub fn place_flow(
        &mut self,
        construction: &mut Construction,
        from: Vec2,
        to: Vec2,
    ) -> Result<ObjectId, GeometryError> {
        let mut after = construction.clone();
        let (from, to) = (after.add_point(from)?, after.add_point(to)?);
        let id = after.add_inversive(ObjectKind::Flow { from, to })?;
        self.furnish(construction, &after, true, Construction::is_inversive);
        *construction = after;
        Ok(id)
    }

    /// Records what a plane is given to begin with: part of the step into it, when that was the last one and it is the
    /// `first`, and otherwise a step of its own.
    fn furnish(
        &mut self,
        construction: &Construction,
        after: &Construction,
        first: bool,
        there: impl Fn(&Construction) -> bool,
    ) {
        match self.undo.last_mut() {
            Some(Operation::Bend {
                before,
                after: last,
            }) if first && !there(before) && **last == *construction => {
                **last = after.clone();
                self.redo.clear();
            }
            _ => self.push(Operation::Bend {
                before: Box::new(construction.clone()),
                after: Box::new(after.clone()),
            }),
        }
    }

    /// Sets how many circles a chain has and where it begins, or how deep a packing goes; one drag of the slider (see
    /// `begin_action`) is one undo step.
    pub fn set_circle_count(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
        number: u8,
        start: f64,
    ) -> Result<(), GeometryError> {
        let dragging = self.gesture_open;
        match self.undo.last_mut() {
            Some(Operation::Replace { after, .. }) if dragging && after.id == id => {
                construction.set_circle_count(id, number, start)?;
                if let Some(object) = construction.get(id) {
                    **after = object.clone();
                }
                self.redo.clear();
                Ok(())
            }
            _ => {
                let steps = self.undo.len();
                self.record_edit(construction, id, |c| c.set_circle_count(id, number, start))?;
                self.gesture_open = self.undo.len() != steps;
                Ok(())
            }
        }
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

    /// The same for a slider that goes on making the edit: one drag (see `begin_action`) is one undo step.
    pub fn record_slid(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
        edit: impl FnOnce(&mut Construction) -> Result<(), GeometryError>,
    ) -> Result<(), GeometryError> {
        let now = |c: &Construction| c.get(id).cloned().ok_or(GeometryError::UnknownObject(id));
        let before = now(construction)?;
        edit(construction)?;
        let after = Box::new(now(construction)?);
        if before == *after {
            return Ok(());
        }
        match self.undo.last_mut() {
            Some(Operation::Replace { after: last, .. }) if self.gesture_open && last.id == id => {
                *last = after;
            }
            _ => self.push(Operation::Replace {
                before: Box::new(before),
                after,
            }),
        }
        self.gesture_open = true;
        Ok(())
    }

    /// Names an object as one undoable step, together with the texts that write a value of it.
    pub fn record_label(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
        label: Option<String>,
    ) -> Result<(), GeometryError> {
        if !construction.is_written(id) && !construction.is_called(id) {
            return self.record_edit(construction, id, |c| c.set_label(id, label));
        }
        let mut after = construction.clone();
        after.set_label(id, label)?;
        let changed: Vec<_> = construction
            .objects
            .iter()
            .zip(&after.objects)
            .filter(|(before, after)| before != after)
            .map(|(before, after)| (before.clone(), after.clone()))
            .collect();
        if !changed.is_empty() {
            self.push(Operation::ReplaceMany(changed));
            *construction = after;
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
            // The curve may have moved away from the place it is held near.
            Some(ObjectKind::PointOn {
                near: Some(near), ..
            }) => *near,
            // A point on an object or at a given distance is restored by position: moving it there again
            // gives its parameter or its direction.
            Some(ObjectKind::PointOn { .. } | ObjectKind::Offset { .. }) => construction
                .point_position(id)
                .ok_or(GeometryError::UndefinedPoint(id))?,
            Some(_) => return Err(GeometryError::ExpectedPoint(id)),
            None => return Err(GeometryError::UnknownObject(id)),
        };
        construction.move_point(id, position)?;
        let position = match construction.get(id).map(|object| &object.kind) {
            Some(ObjectKind::PointOn {
                near: Some(near), ..
            }) => *near,
            _ => position,
        };
        if self.gesture_open {
            if let Some(Operation::Move { id: last, to, .. }) = self.undo.last_mut() {
                if *last == id {
                    *to = position;
                    self.redo.clear();
                    return Ok(());
                }
            }
        }
        // Where points have fixed places a small move is none.
        let steps = construction.is_finite_plane() || construction.has_own_plane();
        if steps && construction.point_position(id) == Some(from) {
            return Ok(());
        }
        self.push(Operation::Move {
            id,
            from,
            to: position,
        });
        self.gesture_open = true;
        Ok(())
    }

    /// Moves what `ids` are built from by `by`, all of it or, when a point would leave the plane, none. Points
    /// that are pinned or locked stay (see [`Construction::movable`]). Within one drag `by` counts from where the
    /// drag began, and the drag is one undo step. Only the Euclidean plane has such a move for every figure.
    pub fn move_many(
        &mut self,
        construction: &mut Construction,
        ids: &[ObjectId],
        by: Vec2,
    ) -> Result<(), GeometryError> {
        if construction.geometry.family != GeometryFamily::Euclidean {
            return Err(GeometryError::InvalidProject(
                "a selection can be moved in the Euclidean plane only".into(),
            ));
        }
        let continued = matches!(self.undo.last(), Some(Operation::MoveMany { ids: last, .. }) if self.gesture_open && last == ids);
        if !continued {
            let from: Vec<_> = (construction.movable(ids).0.into_iter())
                .filter_map(|id| Some((id, construction.get(id)?.kind.clone())))
                .collect();
            if from.is_empty() {
                return Ok(());
            }
            shift_all(construction, &from, by)?;
            self.push(Operation::MoveMany {
                ids: ids.to_vec(),
                from,
                by,
            });
            self.gesture_open = true;
        } else if let Some(Operation::MoveMany { from, by: gone, .. }) = self.undo.last_mut() {
            shift_all(construction, from, by)?;
            *gone = by;
            self.redo.clear();
        }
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
            Operation::ReplaceMany(changed) => {
                for (before, _) in changed {
                    replace_object(construction, before);
                }
            }
            Operation::Constraints { before, moves, .. } => {
                construction.constraints = before.clone();
                for (id, from, _) in moves {
                    set_position(construction, *id, *from);
                }
            }
            Operation::Move { id, from, .. } => set_position(construction, *id, *from),
            Operation::MoveMany { from, .. } => {
                let _ = shift_all(construction, from, Vec2::ZERO);
            }
            Operation::Bend { before, .. } => replace_document(construction, before),
            Operation::Slider { before, after, at } => {
                put_slider(construction, after, before, *at);
            }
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
            Operation::ReplaceMany(changed) => {
                for (_, after) in changed {
                    replace_object(construction, after);
                }
            }
            Operation::Constraints { after, moves, .. } => {
                construction.constraints = after.clone();
                for (id, _, to) in moves {
                    set_position(construction, *id, *to);
                }
            }
            Operation::Move { id, to, .. } => set_position(construction, *id, *to),
            Operation::MoveMany { from, by, .. } => {
                let _ = shift_all(construction, from, *by);
            }
            Operation::Bend { after, .. } => replace_document(construction, after),
            Operation::Slider { before, after, at } => {
                put_slider(construction, before, after, *at);
            }
        }
        self.undo.push(operation);
        true
    }

    /// Bends the plane to curvature `k`, on the elliptic plane rather than the sphere when `elliptic`.
    /// Consecutive bends (one drag of the slider) are one undo step, each computed from where the drag
    /// began. Something without meaning there stops the bend at the boundary it cannot pass, unless
    /// `remove` deletes it.
    pub fn bend(
        &mut self,
        construction: &mut Construction,
        k: f64,
        elliptic: bool,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let continued = match self.undo.last() {
            Some(Operation::Bend { before, .. }) if self.gesture_open => Some((**before).clone()),
            _ => None,
        };
        let merged = continued.is_some();
        let began = continued.unwrap_or_else(|| construction.clone());
        let mut source = began.clone();
        let mut k = settle_curvature(k)?;
        // Another metric or other sides belong to the flat plane: at K = 0 it stays as it is, and it goes
        // back to the Euclidean plane before it bends.
        let variant = is_flat_variant(source.geometry.family);
        if variant && k != 0.0 {
            source = match source.switched(GeometryFamily::Euclidean, remove)? {
                Ok(flat) => flat,
                Err(blockers) => {
                    return Ok(BendReport {
                        curvature: 0.0,
                        blockers,
                        loosened: 0,
                    })
                }
            };
        }
        let stays = variant && k == 0.0;
        if remove && !stays {
            source.remove_blockers(k, elliptic)?;
        }
        let blockers = if stays {
            Blockers::default()
        } else {
            source.bend_blockers(k, elliptic)
        };
        let mut elliptic = elliptic;
        if !blockers.is_empty() {
            let at = source.bend_curvature();
            let flat = source.bend_blockers(0.0, elliptic).is_empty();
            // Short of the boundary: flat where that can be, else as nearly flat as this side gets.
            elliptic = source.geometry.family == GeometryFamily::Elliptic;
            k = if k * at > 0.0 || at == 0.0 {
                at
            } else if flat {
                0.0
            } else {
                MIN_CURVATURE.copysign(at)
            };
        }
        let (after, loosened) = if stays {
            (source, 0)
        } else {
            let mut plan = if merged { self.lengths.take() } else { None };
            let bent = source.bent_planned(k, elliptic, &mut plan);
            self.lengths = plan;
            bent?
        };
        if merged {
            if let Some(Operation::Bend { after: last, .. }) = self.undo.last_mut() {
                **last = after.clone();
                self.redo.clear();
            }
        } else if after != *construction {
            self.push(Operation::Bend {
                before: Box::new(began),
                after: Box::new(after.clone()),
            });
            self.gesture_open = true;
        }
        *construction = after;
        Ok(BendReport {
            curvature: construction.bend_curvature(),
            blockers,
            loosened,
        })
    }

    /// Chooses another signature of a Cayley–Klein plane, keeping the lengths drawn as they measured where the
    /// drag began (see `Construction::resigned_planned`). Consecutive changes (one drag of a slider) are one
    /// undo step. Returns how many lengths could not be kept.
    pub fn set_signature(
        &mut self,
        construction: &mut Construction,
        k1: f64,
        k2: f64,
    ) -> Result<usize, GeometryError> {
        // The slider may have come from a plane that is kept as something else (see `cross_time`).
        let began = match self.undo.last() {
            Some(Operation::Bend { before, .. }) if self.gesture_open => {
                if before.is_ck() {
                    Some((**before).clone())
                } else {
                    before.crossed(false, true).ok().and_then(Result::ok)
                }
            }
            _ => None,
        };
        let merged = began.is_some();
        let mut plan = if merged { self.lengths.take() } else { None };
        let began = began.unwrap_or_else(|| construction.clone());
        let (after, loosened) = began.resigned_planned(k1, k2, &mut plan)?;
        self.lengths = plan;
        if merged {
            if let Some(Operation::Bend { after: last, .. }) = self.undo.last_mut() {
                **last = after.clone();
                self.redo.clear();
            }
        } else if after != *construction {
            self.push(Operation::Bend {
                before: Box::new(began),
                after: Box::new(after.clone()),
            });
            self.gesture_open = true;
        }
        *construction = after;
        Ok(loosened)
    }

    /// Gives a normed plane another norm, or that `share` of the way to it, keeping the lengths drawn where it can; one drag
    /// of the p slider or one such way (see `begin_action`) is one undo step. The wind stays, as far as the new unit circle
    /// has room for it. Returns how many lengths could not be kept.
    pub fn set_gauge(
        &mut self,
        construction: &mut Construction,
        gauge: GaugeConfig,
        share: f64,
    ) -> Result<usize, GeometryError> {
        self.regauge(construction, |had| gauge.in_wind(had.wind), share)
    }

    /// Lets the wind of a normed plane die down, or that `share` of the way, as [`Self::set_gauge`] does its norm.
    pub fn still_air(
        &mut self,
        construction: &mut Construction,
        share: f64,
    ) -> Result<usize, GeometryError> {
        self.regauge(construction, |had| had.in_wind(Vec2::ZERO), share)
    }

    fn regauge(
        &mut self,
        construction: &mut Construction,
        to: impl Fn(GaugeConfig) -> GaugeConfig,
        share: f64,
    ) -> Result<usize, GeometryError> {
        let began = match self.undo.last() {
            Some(Operation::Bend { before, .. }) if self.gesture_open && before.is_normed() => {
                Some((**before).clone())
            }
            _ => None,
        };
        let merged = began.is_some();
        let mut plan = if merged { self.lengths.take() } else { None };
        let began = began.unwrap_or_else(|| construction.clone());
        let gauge = to(began.geometry.gauge.unwrap_or(GaugeConfig::lp(0.5)));
        let (after, loosened) = began.regauged_planned(gauge, share, &mut plan)?;
        self.lengths = plan;
        if merged {
            if let Some(Operation::Bend { after: last, .. }) = self.undo.last_mut() {
                **last = after.clone();
                self.redo.clear();
            }
        } else if after != *construction {
            self.push(Operation::Bend {
                before: Box::new(began),
                after: Box::new(after.clone()),
            });
            self.gesture_open = true;
        }
        *construction = after;
        Ok(loosened)
    }

    /// Drags the handle `handle` of the shape of a normed plane or of a Hilbert geometry to `to` (see
    /// `Construction::shaped`); one drag (see `begin_action`) is one undo step, and handles are counted as they were when it
    /// began. Returns where the handle is then, `None` when there is no such handle.
    pub fn drag_shape(
        &mut self,
        construction: &mut Construction,
        handle: usize,
        to: Vec2,
    ) -> Option<Vec2> {
        self.dragged(construction, Construction::is_metric_plane, |began| {
            began.shaped(handle, to)
        })
    }

    /// Drags the handle `handle` of the outline of a potter's wheel (see `Construction::outline`) to `to`; as
    /// [`Self::drag_shape`].
    pub fn drag_outline(
        &mut self,
        construction: &mut Construction,
        handle: usize,
        to: Vec2,
    ) -> Option<Vec2> {
        let turned = |c: &Construction| c.outline_nodes().is_some();
        self.dragged(construction, turned, |began| began.outlined(handle, to))
    }

    /// A drag that is a function of the document it began with, a `like` one: one step, however often it is moved on.
    fn dragged(
        &mut self,
        construction: &mut Construction,
        like: impl Fn(&Construction) -> bool,
        drag: impl Fn(&Construction) -> Option<(Construction, Vec2)>,
    ) -> Option<Vec2> {
        let began = match self.undo.last() {
            Some(Operation::Bend { before, .. }) if self.gesture_open && like(before) => {
                Some((**before).clone())
            }
            _ => None,
        };
        let merged = began.is_some();
        let began = began.unwrap_or_else(|| construction.clone());
        let (after, at) = drag(&began)?;
        if merged {
            if let Some(Operation::Bend { after: last, .. }) = self.undo.last_mut() {
                **last = after.clone();
                self.redo.clear();
            }
        } else if after != began {
            self.push(Operation::Bend {
                before: Box::new(began),
                after: Box::new(after.clone()),
            });
            self.gesture_open = true;
        }
        *construction = after;
        Some(at)
    }

    /// Puts a black hole at a free point or at `at`. The masses given to it next belong to the same step, and so does
    /// the change to its plane when that has just been made and is still without a hole.
    pub fn place_hole(
        &mut self,
        construction: &mut Construction,
        center: Option<ObjectId>,
        at: Vec2,
    ) -> Result<ObjectId, GeometryError> {
        let (after, id) = construction.with_new_hole(center, at)?;
        let hole = |o: &GeometryObject| matches!(o.kind, ObjectKind::Hole { .. });
        let first = !construction.objects.iter().any(hole);
        self.furnish(construction, &after, first, |c| {
            c.is_riemannian() && !c.on_curved_surface()
        });
        self.gesture_open = true;
        *construction = after;
        Ok(id)
    }

    /// Takes the plane to a curved surface of the Riemannian family, or with `None` to the plane of the black holes or of the `strings`, as one
    /// step. The size given to the surface next belongs to the same step, so that it can be seen to bend. What has no
    /// place there is reported as by [`Self::switch_plane`].
    pub fn enter_surface(
        &mut self,
        construction: &mut Construction,
        surface: Option<crate::geometry::SurfaceConfig>,
        strings: bool,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let blockers = match construction.on_surface(surface, strings, remove)? {
            Ok(after) => {
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    self.gesture_open = true;
                    *construction = after;
                }
                Blockers::default()
            }
            Err(blockers) => blockers,
        };
        Ok(BendReport {
            curvature: 0.0,
            blockers,
            loosened: 0,
        })
    }

    /// Shows a spherical document as space or as the globe, as one step (see `Construction::as_sphere_space`). What has no
    /// place there leaves it as it was and is reported, unless `remove` deletes it.
    pub fn set_sphere_space(
        &mut self,
        construction: &mut Construction,
        space: bool,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let blockers = match construction.as_sphere_space(space, remove)? {
            Ok(after) => {
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    *construction = after;
                }
                Blockers::default()
            }
            Err(blockers) => blockers,
        };
        Ok(BendReport {
            curvature: construction.bend_curvature(),
            blockers,
            loosened: 0,
        })
    }

    /// Repeats the figure in a kaleidoscope, in another one, or no longer. Right after a bend it belongs to the same step.
    pub fn set_symmetry(
        &mut self,
        construction: &mut Construction,
        symmetry: Option<crate::symmetry::SymmetryConfig>,
    ) -> Result<(), GeometryError> {
        let mut after = construction.clone();
        after.geometry.symmetry = symmetry;
        after.geometry.validate()?;
        match self.undo.last_mut() {
            Some(Operation::Bend { after: last, .. }) if self.gesture_open => {
                **last = after.clone();
                self.redo.clear();
            }
            _ if after != *construction => self.push(Operation::Bend {
                before: Box::new(construction.clone()),
                after: Box::new(after.clone()),
            }),
            _ => {}
        }
        *construction = after;
        Ok(())
    }

    /// Gives the surface another size; one drag of the slider (see `begin_action`) is one undo step.
    pub fn set_surface_size(
        &mut self,
        construction: &mut Construction,
        size: f64,
    ) -> Result<(), GeometryError> {
        let after = construction.with_surface_size(size)?;
        self.reshape(construction, after);
        Ok(())
    }

    /// Gives the potter's wheel one of the outlines to begin with. It belongs to the same step as the size given to the
    /// surface before and after, so that it can be unrolled and turned again.
    pub fn set_outline(
        &mut self,
        construction: &mut Construction,
        name: &str,
    ) -> Result<(), GeometryError> {
        let outline = crate::wheel::outline(name)
            .ok_or_else(|| GeometryError::InvalidProject(format!("unknown outline: {name}")))?;
        let after = construction.with_outline(outline)?;
        self.reshape(construction, after);
        Ok(())
    }

    /// Changes the surface, in one step with the change to it just before.
    fn reshape(&mut self, construction: &mut Construction, after: Construction) {
        let kind = |c: &Construction| c.geometry.surface.map(|s| s.kind);
        match self.undo.last_mut() {
            Some(Operation::Bend { after: last, .. })
                if self.gesture_open && kind(last) == kind(&after) =>
            {
                **last = after.clone();
                self.redo.clear();
            }
            _ if after != *construction => {
                self.push(Operation::Bend {
                    before: Box::new(construction.clone()),
                    after: Box::new(after.clone()),
                });
                self.gesture_open = true;
            }
            _ => {}
        }
        *construction = after;
    }

    /// Takes the plane to the surface of a solid with flat faces, or from one solid to another, as one step. What has no
    /// meaning or no place there is reported as by [`Self::switch_plane`].
    pub fn enter_polyhedron(
        &mut self,
        construction: &mut Construction,
        polyhedron: crate::geometry::PolyhedronConfig,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let blockers = match construction.on_polyhedron(polyhedron, remove)? {
            Ok(after) => {
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    *construction = after;
                }
                Blockers::default()
            }
            Err(blockers) => blockers,
        };
        Ok(BendReport {
            curvature: 0.0,
            blockers,
            loosened: 0,
        })
    }

    /// Gives a box other edges; one drag of a slider (see `begin_action`) is one undo step.
    pub fn set_box_size(
        &mut self,
        construction: &mut Construction,
        size: [f64; 3],
    ) -> Result<(), GeometryError> {
        let after = construction.with_box_size(size)?;
        match self.undo.last_mut() {
            Some(Operation::Bend { after: last, .. })
                if self.gesture_open && last.is_polyhedral() =>
            {
                **last = after.clone();
                self.redo.clear();
            }
            _ if after != *construction => {
                self.push(Operation::Bend {
                    before: Box::new(construction.clone()),
                    after: Box::new(after.clone()),
                });
                self.gesture_open = true;
            }
            _ => {}
        }
        *construction = after;
        Ok(())
    }

    /// Puts a sheet of paper under the figure, or another one, as one step. What has no meaning there, or was built on a
    /// corner or side the other sheet does not have, is reported as by [`Self::switch_plane`].
    pub fn enter_paper(
        &mut self,
        construction: &mut Construction,
        paper: crate::geometry::PaperConfig,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let blockers = match construction.on_paper(paper, remove)? {
            Ok(after) => {
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    *construction = after;
                }
                Blockers::default()
            }
            Err(blockers) => blockers,
        };
        Ok(BendReport {
            curvature: 0.0,
            blockers,
            loosened: 0,
        })
    }

    /// Makes the paper fold flat at a corner of the crease pattern, as one step; see [`Construction::flatten_corner`].
    pub fn flatten_corner(
        &mut self,
        construction: &mut Construction,
        point: ObjectId,
    ) -> Result<crate::pattern::Mended, GeometryError> {
        let mut after = construction.clone();
        let mended = after.flatten_corner(point)?;
        self.push(Operation::Bend {
            before: Box::new(construction.clone()),
            after: Box::new(after.clone()),
        });
        *construction = after;
        Ok(mended)
    }

    /// Folds the paper as it lies folded, or so that it stays folded, as one step; see [`Construction::add_folded`].
    pub fn record_folded(
        &mut self,
        construction: &mut Construction,
        build: impl FnOnce(&mut Construction) -> Result<Vec<ObjectId>, GeometryError>,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        let mut after = construction.clone();
        let made = build(&mut after)?;
        self.push(Operation::Bend {
            before: Box::new(construction.clone()),
            after: Box::new(after.clone()),
        });
        *construction = after;
        Ok(made)
    }

    /// Gives the sheet another size, proportion or colour, or moves its corners; one drag (see `begin_action`) is one undo
    /// step. Every step of it is worked out from the sheet as it was when it began.
    pub fn set_paper(
        &mut self,
        construction: &mut Construction,
        paper: crate::geometry::PaperConfig,
    ) -> Result<(), GeometryError> {
        match self.undo.last_mut() {
            Some(Operation::Bend { before, after })
                if self.gesture_open && before.is_origami() && after.is_origami() =>
            {
                **after = before.with_paper(paper)?;
                *construction = (**after).clone();
                self.redo.clear();
            }
            _ => {
                let after = construction.with_paper(paper)?;
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    self.gesture_open = true;
                    *construction = after;
                }
            }
        }
        Ok(())
    }

    /// Lets a finite plane count by another prime; one drag of the slider (see `begin_action`) is one undo step. Every step
    /// of it is worked out from the points as they were when it began, so that those a small square moves come back.
    pub fn set_modulus(
        &mut self,
        construction: &mut Construction,
        p: i64,
    ) -> Result<(), GeometryError> {
        match self.undo.last_mut() {
            Some(Operation::Bend { before, after })
                if self.gesture_open && before.is_finite_plane() =>
            {
                **after = before.with_modulus(p)?;
                *construction = (**after).clone();
                self.redo.clear();
            }
            _ => {
                let after = construction.with_modulus(p)?;
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    self.gesture_open = true;
                    *construction = after;
                }
            }
        }
        Ok(())
    }

    /// Gives a geometry that has a module in `planes` other settings; one drag (see `begin_action`) is one undo step. Every
    /// step of it is worked out from the figure as it was when it began.
    pub fn set_plane(
        &mut self,
        construction: &mut Construction,
        config: crate::planes::PlaneConfig,
    ) -> Result<(), GeometryError> {
        match self.undo.last_mut() {
            Some(Operation::Bend { before, after })
                if self.gesture_open && before.geometry.family == config.family() =>
            {
                **after = before.with_plane(config)?;
                *construction = (**after).clone();
                self.redo.clear();
            }
            _ => {
                let after = construction.with_plane(config)?;
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    self.gesture_open = true;
                    *construction = after;
                }
            }
        }
        Ok(())
    }

    /// Adds what only this geometry can build, all of it as one undoable step.
    pub fn add_built(
        &mut self,
        construction: &mut Construction,
        kinds: Vec<ObjectKind>,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        let mut after = construction.clone();
        let mut made = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let ObjectKind::Built { what, of, numbers } = kind else {
                return Err(GeometryError::InvalidProject(
                    "this is not built in one geometry alone".into(),
                ));
            };
            made.push(after.add_built(what, of, numbers)?);
        }
        self.push(Operation::AddMany {
            added: after.objects[construction.objects.len()..].to_vec(),
            next_id_before: construction.next_id,
            constraints_before: Vec::new(),
            constraints_after: Vec::new(),
        });
        *construction = after;
        Ok(made)
    }

    /// Pulls an object that only this geometry can build by a place on it; one drag (see `begin_action`) is one undo step.
    /// `from` is where it was taken hold of when the drag began, and it is pulled from how it was then.
    pub fn pull_built(
        &mut self,
        construction: &mut Construction,
        id: ObjectId,
        from: Vec2,
        to: Vec2,
        reach: f64,
    ) -> Result<(), GeometryError> {
        let began = match self.undo.last() {
            Some(Operation::Replace { before, .. }) if self.gesture_open && before.id == id => {
                match &before.kind {
                    ObjectKind::Built { numbers, .. } => Some(numbers.clone()),
                    _ => None,
                }
            }
            _ => None,
        };
        self.record_slid(construction, id, |c| {
            c.pull_built(id, began, [from, to], reach)
        })
    }

    /// Gives black holes another mass; one drag of the slider (see `begin_action`) is one undo step.
    pub fn set_masses(
        &mut self,
        construction: &mut Construction,
        holes: &[ObjectId],
        mass: f64,
    ) -> Result<(), GeometryError> {
        let mut after = construction.clone();
        after.set_masses(holes, mass)?;
        match self.undo.last_mut() {
            Some(Operation::Bend { after: last, .. })
                if self.gesture_open && last.is_riemannian() =>
            {
                **last = after.clone();
                self.redo.clear();
            }
            _ if after != *construction => {
                self.push(Operation::Bend {
                    before: Box::new(construction.clone()),
                    after: Box::new(after.clone()),
                });
                self.gesture_open = true;
            }
            _ => {}
        }
        *construction = after;
        Ok(())
    }

    /// Gives a Hilbert geometry another domain, or switches between Hilbert's and Funk's distance, `share` of the way; one
    /// such way (see `begin_action`) is one undo step.
    pub fn set_domain(
        &mut self,
        construction: &mut Construction,
        domain: crate::geometry::DomainConfig,
        share: f64,
    ) -> Result<(), GeometryError> {
        let began = match self.undo.last() {
            Some(Operation::Bend { before, .. }) if self.gesture_open && before.is_hilbert() => {
                Some((**before).clone())
            }
            _ => None,
        };
        let merged = began.is_some();
        let began = began.unwrap_or_else(|| construction.clone());
        let mut after = began.clone();
        after.set_domain(domain)?;
        if after == began && !merged {
            // It is the one there is, or was on its way to.
            construction.geometry.passing = None;
            return Ok(());
        }
        after.geometry.passing = Passing::from(&began.geometry, share);
        if merged {
            if let Some(Operation::Bend { after: last, .. }) = self.undo.last_mut() {
                **last = after.clone();
                self.redo.clear();
            }
        } else {
            self.push(Operation::Bend {
                before: Box::new(began),
                after: Box::new(after.clone()),
            });
            self.gesture_open = true;
        }
        *construction = after;
        Ok(())
    }

    /// Keeps the plane at the end of the Time slider as the ordinary one it is there, or an ordinary one as a
    /// Cayley–Klein plane (see `Construction::crossed`): part of the drag that brought it there, or of the one that
    /// goes on from here. What has no meaning there leaves the document as it was and is reported, unless `remove`
    /// deletes it.
    pub fn cross_time(
        &mut self,
        construction: &mut Construction,
        elliptic: bool,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let blockers = match construction.crossed(elliptic, remove)? {
            Ok(after) => {
                match self.undo.last_mut() {
                    Some(Operation::Bend { after: last, .. }) if self.gesture_open => {
                        **last = after.clone();
                        self.redo.clear();
                    }
                    _ => {
                        self.push(Operation::Bend {
                            before: Box::new(construction.clone()),
                            after: Box::new(after.clone()),
                        });
                        self.gesture_open = true;
                        self.lengths = None;
                    }
                }
                *construction = after;
                Blockers::default()
            }
            Err(blockers) => blockers,
        };
        Ok(BendReport {
            curvature: construction.bend_curvature(),
            blockers,
            loosened: 0,
        })
    }

    /// Takes the flat plane to another metric or other sides, or back, as one step; a curved plane is
    /// flattened on the way. What has no meaning there leaves the document as it was and is reported, unless
    /// `remove` deletes it.
    pub fn switch_plane(
        &mut self,
        construction: &mut Construction,
        target: GeometryFamily,
        remove: bool,
    ) -> Result<BendReport, GeometryError> {
        let blockers = match construction.switched(target, remove)? {
            Ok(after) => {
                if after != *construction {
                    self.push(Operation::Bend {
                        before: Box::new(construction.clone()),
                        after: Box::new(after.clone()),
                    });
                    *construction = after;
                }
                Blockers::default()
            }
            Err(blockers) => blockers,
        };
        Ok(BendReport {
            curvature: construction.bend_curvature(),
            blockers,
            loosened: 0,
        })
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

/// Puts every object of `from` where it was, moved by `by`; nothing changes when one of them has no place there.
fn shift_all(
    construction: &mut Construction,
    from: &[(ObjectId, ObjectKind)],
    by: Vec2,
) -> Result<(), GeometryError> {
    let mut moved = HashMap::with_capacity(from.len());
    for (id, kind) in from {
        let kind = kind.shifted(by).filter(|kind| match kind {
            ObjectKind::Point { position } | ObjectKind::Text { position, .. } => {
                position.is_valid()
            }
            ObjectKind::ConicMatrix { coefficients } => coefficients.iter().all(|c| c.is_finite()),
            _ => true,
        });
        moved.insert(*id, kind.ok_or(GeometryError::InvalidCoordinate)?);
    }
    for object in &mut construction.objects {
        if let Some(kind) = moved.remove(&object.id) {
            object.kind = kind;
        }
    }
    Ok(())
}

fn set_position(construction: &mut Construction, id: ObjectId, position: Vec2) {
    let object = construction.objects.iter_mut().find(|o| o.id == id);
    if let Some(ObjectKind::PointOn {
        near: Some(near), ..
    }) = object.map(|o| &mut o.kind)
    {
        *near = position;
        return;
    }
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
    fn one_drag_of_the_slider_of_a_repeated_cell_is_one_step() {
        let mut c = Construction::new_origami();
        let mut h = History::new();
        let at = |x, y| crate::Vec2::new(x, y);
        let [p, q, r] = [at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0)].map(|p| c.add_point(p).unwrap());
        let line = c.add_segment(p, q).unwrap();
        c.fold_line(line, Some(crate::pattern::FoldWay::Valley))
            .unwrap();
        let id = c.add_repeat([p, q, r]).unwrap();
        let whole = c.clone();
        for to in [1, 2, 3] {
            h.record_slid(&mut c, id, |c| c.set_repeat(id, to, 0))
                .unwrap();
        }
        h.begin_gesture();
        h.record_slid(&mut c, id, |c| c.set_repeat(id, 3, 5))
            .unwrap();
        let end = c.clone();
        assert!(h.undo(&mut c) && h.undo(&mut c) && !h.can_undo());
        assert_eq!(c, whole);
        assert!(h.redo(&mut c) && h.redo(&mut c));
        assert_eq!(c, end);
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
    fn sliders_stay_when_a_change_of_curvature_is_undone() {
        let mut c = Construction::new();
        let mut history = History::new();
        c.add_point(Vec2::new(0.5, 0.5)).unwrap();
        history.bend(&mut c, -0.5, false, false).unwrap();
        let slider = crate::Parameter {
            name: "k".into(),
            value: 2.0,
            min: 0.0,
            max: 3.0,
            step: None,
        };
        c.set_parameter(slider.clone()).unwrap();
        assert!(history.undo(&mut c));
        assert_eq!(c.parameters, vec![slider.clone()]);
        assert!(history.redo(&mut c));
        assert_eq!(c.parameters, vec![slider]);
    }

    #[test]
    fn another_step_of_a_slider_can_be_undone() {
        let slider = |value, max, step| Parameter {
            name: "n".into(),
            value,
            min: 1.0,
            max,
            step,
        };
        let mut c = Construction::new();
        let mut h = History::new();
        h.record_slider(&mut c, slider(3.4, 10.0, None)).unwrap();
        h.record_slider(&mut c, slider(3.4, 10.0, Some(1.0)))
            .unwrap();
        assert_eq!(c.parameters, [slider(3.0, 10.0, Some(1.0))]);
        c.slide("n", 7.0).unwrap();
        h.record_slider(&mut c, slider(7.0, 20.0, Some(0.5)))
            .unwrap();
        assert_eq!(h.undo_len(), 3);
        assert!(h.undo(&mut c));
        assert_eq!(c.parameters, [slider(7.0, 10.0, Some(1.0))]);
        assert!(h.undo(&mut c));
        assert_eq!(c.parameters, [slider(3.4, 10.0, None)]);
        assert!(h.redo(&mut c) && h.redo(&mut c));
        assert_eq!(c.parameters, [slider(7.0, 20.0, Some(0.5))]);
        assert!(h.undo(&mut c) && h.undo(&mut c) && h.undo(&mut c));
        assert!(c.parameters.is_empty());
    }

    #[test]
    fn a_slider_in_use_stays_and_no_undo_leaves_a_formula_without_one() {
        let slider = |value| Parameter {
            name: "k".into(),
            value,
            min: 0.0,
            max: 9.0,
            step: None,
        };
        let opens = |c: &Construction| Construction::from_json(&c.to_json().unwrap()).unwrap();
        let mut c = Construction::new();
        let mut h = History::new();
        h.record_slider(&mut c, slider(2.0)).unwrap();
        // Its value is no step.
        h.record_slider(&mut c, slider(3.0)).unwrap();
        assert_eq!(h.undo_len(), 1);
        for formula in ["k x", "x + k y <= 4", "x^2 + y^2 = k"] {
            let id = h.record_add(&mut c, |c| c.add_formula(formula)).unwrap();
            assert_eq!(
                h.record_slider_removal(&mut c, "k")
                    .unwrap_err()
                    .to_string(),
                format!("the slider k is used by #{}", id.0)
            );
            h.record_remove(&mut c, id).unwrap();
        }
        let curve = |c: &mut Construction, name: &str| {
            c.add_parametric("k cos(t)", "sin(t)", name, 0.0, 1.0)
        };
        let id = h.record_add(&mut c, |c| curve(c, "t")).unwrap();
        assert!(h.record_slider_removal(&mut c, "k").is_err());
        h.record_remove(&mut c, id).unwrap();
        h.record_slider_removal(&mut c, "k").unwrap();
        assert!(c.parameters.is_empty());
        // Made anew and used, then all of it undone and done again: every state on the way is a file that opens.
        h.record_slider(&mut c, slider(5.0)).unwrap();
        h.record_add(&mut c, |c| c.add_formula("k x")).unwrap();
        let last = opens(&c);
        let mut steps = 0;
        while h.undo(&mut c) {
            opens(&c);
            steps += 1;
        }
        assert!(c.parameters.is_empty() && c.objects.is_empty());
        for _ in 0..steps {
            assert!(h.redo(&mut c));
            opens(&c);
        }
        assert_eq!(c, last);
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
