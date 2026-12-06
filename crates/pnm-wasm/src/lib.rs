use pnm_core::{Construction, GeometryError, Vec2};
use wasm_bindgen::prelude::*;

const HISTORY_LIMIT: usize = 100;
// Bound retained snapshot memory as well as the number of undo steps. A
// document with many objects therefore keeps fewer history entries.
const HISTORY_OBJECT_BUDGET: usize = 500_000;

#[wasm_bindgen]
pub struct PnmEngine {
    construction: Construction,
    undo: Vec<Construction>,
    redo: Vec<Construction>,
}

#[wasm_bindgen]
impl PnmEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            construction: Construction::new(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.construction).map_err(js_error)
    }

    pub fn to_json(&self) -> Result<String, JsValue> {
        self.construction.to_json().map_err(js_error)
    }

    pub fn load_json(&mut self, source: &str) -> Result<(), JsValue> {
        let loaded = Construction::from_json(source).map_err(js_error)?;
        self.construction = loaded;
        self.undo.clear();
        self.redo.clear();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.construction = Construction::new();
        self.undo.clear();
        self.redo.clear();
    }

    pub fn add_point(&mut self, x: f64, y: f64) -> Result<u32, JsValue> {
        let previous = self.construction.clone();
        let id = self
            .construction
            .add_point(Vec2::new(x, y))
            .map_err(js_error)?;
        self.push_undo(previous);
        Ok(id.0)
    }

    pub fn add_line(&mut self, start: u32, end: u32) -> Result<u32, JsValue> {
        let previous = self.construction.clone();
        let id = self
            .construction
            .add_line(pnm_core::ObjectId(start), pnm_core::ObjectId(end))
            .map_err(js_error)?;
        self.push_undo(previous);
        Ok(id.0)
    }

    pub fn add_circle(&mut self, center: u32, through: u32) -> Result<u32, JsValue> {
        let previous = self.construction.clone();
        let id = self
            .construction
            .add_circle(pnm_core::ObjectId(center), pnm_core::ObjectId(through))
            .map_err(js_error)?;
        self.push_undo(previous);
        Ok(id.0)
    }

    pub fn add_segment(&mut self, start: u32, end: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_segment(pnm_core::ObjectId(start), pnm_core::ObjectId(end)))
    }

    pub fn add_ray(&mut self, start: u32, through: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_ray(pnm_core::ObjectId(start), pnm_core::ObjectId(through)))
    }

    pub fn add_perpendicular(&mut self, through: u32, reference: u32) -> Result<u32, JsValue> {
        self.create(|c| {
            c.add_perpendicular(pnm_core::ObjectId(through), pnm_core::ObjectId(reference))
        })
    }

    pub fn add_parallel(&mut self, through: u32, reference: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_parallel(pnm_core::ObjectId(through), pnm_core::ObjectId(reference)))
    }

    /// Geometry of every defined straight object (line, segment, ray, derived
    /// line) as a flat `[id, ox, oy, dx, dy, min, max, ...]` array. Points on
    /// the object are `origin + t * direction` for `t` in `min..=max`, where
    /// `min`/`max` may be infinite.
    pub fn straight_geometries(&self) -> Vec<f64> {
        self.construction
            .straight_geometries()
            .into_iter()
            .flat_map(|(id, g)| {
                [
                    f64::from(id.0),
                    g.origin.x,
                    g.origin.y,
                    g.direction.x,
                    g.direction.y,
                    g.min,
                    g.max,
                ]
            })
            .collect()
    }

    /// IDs of the objects `id` is directly built from.
    pub fn parents_of(&self, id: u32) -> Vec<u32> {
        let graph = self.construction.dependency_graph();
        graph
            .parents(pnm_core::ObjectId(id))
            .iter()
            .map(|parent| parent.0)
            .collect()
    }

    /// IDs of the objects directly built from `id`.
    pub fn children_of(&self, id: u32) -> Vec<u32> {
        let graph = self.construction.dependency_graph();
        graph
            .children(pnm_core::ObjectId(id))
            .iter()
            .map(|child| child.0)
            .collect()
    }

    /// IDs of every object that would be deleted together with `id`
    /// (its direct and indirect dependants), excluding `id` itself.
    pub fn descendants_of(&self, id: u32) -> Vec<u32> {
        self.construction
            .dependency_graph()
            .descendants(pnm_core::ObjectId(id))
            .into_iter()
            .map(|descendant| descendant.0)
            .collect()
    }

    pub fn add_midpoint(&mut self, a: u32, b: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_midpoint(pnm_core::ObjectId(a), pnm_core::ObjectId(b)))
    }

    pub fn add_intersection(&mut self, first: u32, second: u32, index: u8) -> Result<u32, JsValue> {
        self.create(|c| {
            c.add_intersection(pnm_core::ObjectId(first), pnm_core::ObjectId(second), index)
        })
    }

    /// Positions of all currently defined points (free and derived) as a flat
    /// `[id, x, y, id, x, y, ...]` array, ordered by ID. Undefined derived
    /// points are omitted.
    pub fn point_positions(&self) -> Vec<f64> {
        let mut entries: Vec<_> = self.construction.positions().into_iter().collect();
        entries.sort_by_key(|(id, _)| *id);
        entries
            .into_iter()
            .flat_map(|(id, p)| [f64::from(id.0), p.x, p.y])
            .collect()
    }

    /// Start one undoable gesture before a sequence of point-move events.
    pub fn begin_action(&mut self) {
        self.checkpoint();
    }

    pub fn move_point(&mut self, id: u32, x: f64, y: f64) -> Result<(), JsValue> {
        self.construction
            .move_point(pnm_core::ObjectId(id), Vec2::new(x, y))
            .map_err(js_error)
    }

    pub fn delete_object(&mut self, id: u32) -> Result<(), JsValue> {
        if self.construction.get(pnm_core::ObjectId(id)).is_none() {
            return Err(js_error(GeometryError::UnknownObject(pnm_core::ObjectId(
                id,
            ))));
        }
        let previous = self.construction.clone();
        self.construction
            .remove_object(pnm_core::ObjectId(id))
            .map_err(js_error)?;
        self.push_undo(previous);
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(self.construction.clone());
            trim_history(&mut self.redo);
            self.construction = previous;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.construction.clone());
            trim_history(&mut self.undo);
            self.construction = next;
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn export_svg(&self) -> Result<String, JsValue> {
        self.construction.to_svg().map_err(js_error)
    }
}

impl PnmEngine {
    fn create(
        &mut self,
        build: impl FnOnce(&mut Construction) -> Result<pnm_core::ObjectId, GeometryError>,
    ) -> Result<u32, JsValue> {
        let previous = self.construction.clone();
        let id = build(&mut self.construction).map_err(js_error)?;
        self.push_undo(previous);
        Ok(id.0)
    }

    fn checkpoint(&mut self) {
        self.push_undo(self.construction.clone());
    }

    fn push_undo(&mut self, previous: Construction) {
        self.undo.push(previous);
        trim_history(&mut self.undo);
        self.redo.clear();
    }
}

fn trim_history(history: &mut Vec<Construction>) {
    let mut retained_objects: usize = history.iter().map(Construction::object_count).sum();
    while history.len() > HISTORY_LIMIT || retained_objects > HISTORY_OBJECT_BUDGET {
        if history.is_empty() {
            break;
        }
        let oldest = history.remove(0);
        retained_objects = retained_objects.saturating_sub(oldest.object_count());
    }
}

impl Default for PnmEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
