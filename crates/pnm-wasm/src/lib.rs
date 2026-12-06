use pnm_core::{Construction, GeometryError, History, Vec2};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct PnmEngine {
    construction: Construction,
    history: History,
}

#[wasm_bindgen]
impl PnmEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            construction: Construction::new(),
            history: History::new(),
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
        self.history.clear();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.construction = Construction::new();
        self.history.clear();
    }

    pub fn add_point(&mut self, x: f64, y: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_point(Vec2::new(x, y)))
    }

    /// Rounds a position to the nearest multiple of `step`; returns `[x, y]`.
    pub fn snap_to_grid(&self, x: f64, y: f64, step: f64) -> Vec<f64> {
        let p = Vec2::new(x, y).snapped(step);
        vec![p.x, p.y]
    }

    /// Nearest point on a line, segment, ray or circle within `tolerance`
    /// (world units) of `(x, y)` as `[x, y]`, or an empty array. Objects that
    /// are `exclude` or depend on it are ignored.
    pub fn snap_to_object(&self, x: f64, y: f64, tolerance: f64, exclude: Option<u32>) -> Vec<f64> {
        self.construction
            .snap_to_object(Vec2::new(x, y), tolerance, exclude.map(pnm_core::ObjectId))
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    pub fn add_line(&mut self, start: u32, end: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_line(pnm_core::ObjectId(start), pnm_core::ObjectId(end)))
    }

    pub fn add_circle(&mut self, center: u32, through: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_circle(pnm_core::ObjectId(center), pnm_core::ObjectId(through)))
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
        self.history.begin_gesture();
    }

    pub fn move_point(&mut self, id: u32, x: f64, y: f64) -> Result<(), JsValue> {
        self.history
            .move_point(
                &mut self.construction,
                pnm_core::ObjectId(id),
                Vec2::new(x, y),
            )
            .map_err(js_error)
    }

    pub fn delete_object(&mut self, id: u32) -> Result<(), JsValue> {
        self.history
            .record_remove(&mut self.construction, pnm_core::ObjectId(id))
            .map(|_| ())
            .map_err(js_error)
    }

    /// Deletes several objects and their dependants as one undoable step.
    pub fn delete_objects(&mut self, ids: Vec<u32>) -> Result<(), JsValue> {
        let ids: Vec<_> = ids.into_iter().map(pnm_core::ObjectId).collect();
        self.history
            .record_remove_many(&mut self.construction, &ids)
            .map(|_| ())
            .map_err(js_error)
    }

    pub fn undo(&mut self) -> bool {
        self.history.undo(&mut self.construction)
    }

    pub fn redo(&mut self) -> bool {
        self.history.redo(&mut self.construction)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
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
        self.history
            .record_add(&mut self.construction, build)
            .map(|id| id.0)
            .map_err(js_error)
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
