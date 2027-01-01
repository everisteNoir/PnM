use pnm_core::aim::{Catch, Place};
use pnm_core::fold::Folding;
use pnm_core::geometry::{
    Corners, DomainConfig, DomainKind, GaugeConfig, GaugeKind, GeometryFamily, PaperConfig,
    PaperKind, PolyhedronConfig, PolyhedronKind, SurfaceConfig, SurfaceKind,
};
use pnm_core::inversive::{FlowKind, MotionConfig};
use pnm_core::origami::{Crease, FoldCondition};
use pnm_core::pattern::FoldWay;
use pnm_core::places::Drawn;
use pnm_core::planes::PlaneConfig;
use pnm_core::simulate::{Laid, Simulation};
use pnm_core::space::{Item, ItemKind, Space};
use pnm_core::stack::Keep;
use pnm_core::symmetry::{Deck, SymmetryConfig};
use pnm_core::{
    Construction, GeometryError, History, ObjectId, ObjectKind, Ruling, StraightGeometry, Vec2,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct PnmEngine {
    construction: Construction,
    history: History,
    /// Free-point positions before the first live solve of the current drag.
    live_base: Option<Vec<(pnm_core::ObjectId, Vec2)>>,
    /// The document as it was while a turn of the sphere is being shown.
    turn_base: Option<Construction>,
    /// The view while one model is being seen to turn into another.
    model_frame: Option<pnm_core::ViewMap>,
    /// Set while the coordinates the document is kept in are wanted instead of those of the model shown.
    show_stored: bool,
    /// The surface the 3D view of a hyperbolic document shows the plane on, when not the ball.
    surface: Option<pnm_core::Lift>,
    /// Whether the 3D view wants the skin of its surfaces, to shade them (the Manim stage).
    skin: bool,
    /// Whether the 3D view shows the dual of a projective figure too.
    dual: bool,
    /// The points left out of the last [`Self::space_json`], for [`Self::space_lines`].
    lines: Vec<f64>,
    /// The round solids as they were last given to the page, for [`Self::space_edges`].
    round: Vec<pnm_core::solid::RoundSolid>,
    /// The curves as they were last given to the page, on which [`Self::curve_places`] finds places.
    drawn: Vec<(pnm_core::ObjectId, Vec<f64>)>,
    /// The unit of length a flat quadric is shown in, chosen by [`Self::fit_surface`].
    unit: f64,
    /// How far the wormhole of the 3D view is twisted, from the catenoid (0) to the helicoid (1).
    twist: f64,
    /// How far a curved plane has risen from its flat picture, 0, to the surface in space, 1.
    rise: f64,
    /// How far the solid of the 3D view is folded, from its net (0) to closed (1).
    fold: f64,
    /// How the sheet of paper is folded while it is shown so.
    folding: Option<Folding>,
    /// The same on folded paper, or when the paper is to stay folded.
    turning: Option<Rc<Laid>>,
    /// How far everything that is marked on the sheet is folded, and what was worked out for it.
    folded: f64,
    /// Whether the faces between the creases are told apart, for their two colours.
    faces: bool,
    simulation: RefCell<Option<Simulation>>,
    /// The paper that is kept folded as it was last asked for: of which drawing, and how far it was folded.
    kept: RefCell<Option<(Construction, f64, Rc<Laid>)>>,
    /// The angle by which the 3D view turns the space of a spherical document.
    space_turn: f64,
    /// How far from the figure the 3D view shows the copies of a kaleidoscope.
    front: f64,
    /// How the picture of an inversive plane was moved while it goes back.
    motion_base: Option<MotionConfig>,
    /// When set, exports show the presentation at this time instead of the whole document.
    export_time: Option<u32>,
    /// The creases that the page does not show; `None` when it shows them.
    export_unseen: Option<Vec<ObjectId>>,
    /// The fold whose arrows the page shows.
    arrows: Option<pnm_core::fold_arrows::FoldArrows>,
    /// Undo and redo for live 3D objects: snapshots of the object list.
    solid_undo: Vec<(Vec<pnm_core::solid::Solid>, u32)>,
    solid_redo: Vec<(Vec<pnm_core::solid::Solid>, u32)>,
}

/// The straight lines as numbers: `id, origin, direction, min, max` of each.
fn flat_straights(straights: BTreeMap<ObjectId, StraightGeometry>) -> Vec<f64> {
    let flat = |(id, g): (ObjectId, StraightGeometry)| {
        let (o, d) = (g.origin, g.direction);
        [f64::from(id.0), o.x, o.y, d.x, d.y, g.min, g.max]
    };
    straights.into_iter().flat_map(flat).collect()
}

/// A curve as numbers: its `id`, how many points it has, and they.
fn push_run(out: &mut Vec<f64>, id: ObjectId, run: &[Vec2]) {
    out.extend([f64::from(id.0), run.len() as f64]);
    out.extend(run.iter().flat_map(|p| [p.x, p.y]));
}

#[wasm_bindgen]
impl PnmEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            construction: Construction::new(),
            history: History::new(),
            live_base: None,
            turn_base: None,
            model_frame: None,
            show_stored: false,
            surface: None,
            skin: false,
            dual: false,
            drawn: Vec::new(),
            lines: Vec::new(),
            round: Vec::new(),
            unit: 1.0,
            twist: 0.0,
            rise: 1.0,
            fold: 1.0,
            folding: None,
            turning: None,
            folded: 0.0,
            faces: false,
            simulation: RefCell::new(None),
            kept: RefCell::new(None),
            space_turn: 0.0,
            front: f64::MAX,
            motion_base: None,
            export_time: None,
            export_unseen: None,
            arrows: None,
            solid_undo: Vec::new(),
            solid_redo: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&*self.construction.presented()).map_err(js_error)
    }

    pub fn to_json(&self) -> Result<String, JsValue> {
        self.construction.to_json().map_err(js_error)
    }

    pub fn load_json(&mut self, source: &str) -> Result<(), JsValue> {
        let loaded = Construction::from_json(source).map_err(js_error)?;
        self.construction = loaded.opened().map_err(js_error)?;
        (self.folding, self.turning) = (None, None);
        self.folded = 0.0;
        self.history.clear();
        self.solid_undo.clear();
        self.solid_redo.clear();
        Ok(())
    }

    pub fn reset(&mut self) {
        // Nothing of the old document stays: neither it, its history, nor the way it was being shown.
        *self = Self::new();
    }

    pub fn add_point(&mut self, x: f64, y: f64) -> Result<u32, JsValue> {
        let position = self.pointed(x, y);
        self.create(|c| c.add_point(position))
    }

    /// Rounds a position to the nearest multiple of `step`, on the grid as the model shown bends it; returns `[x, y]`.
    pub fn snap_to_grid(&self, x: f64, y: f64, step: f64) -> Vec<f64> {
        let map = self.view();
        let p = match map.conformal() {
            Some(_) => map.point(map.back(Vec2::new(x, y)).snapped(step)),
            None => Vec2::new(x, y).snapped(step),
        };
        vec![p.x, p.y]
    }

    /// The node of that grid next to `(x, y)` on the side `(dx, dy)` points to; returns `[x, y]`.
    pub fn next_on_grid(&self, x: f64, y: f64, dx: f64, dy: f64, step: f64) -> Vec<f64> {
        let map = self.view();
        let (p, toward) = (Vec2::new(x, y), Vec2::new(dx, dy));
        let p = match map.conformal() {
            Some(_) => {
                let at = map.back(p);
                map.point(at.next_node(map.back(p + toward) - at, step))
            }
            None => p.next_node(toward, step),
        };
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

    /// A segment drawn with an arrowhead at `end`.
    pub fn add_vector(&mut self, start: u32, end: u32) -> Result<u32, JsValue> {
        self.create(|c| {
            let id = c.add_segment(pnm_core::ObjectId(start), pnm_core::ObjectId(end))?;
            c.set_style(
                id,
                Some(pnm_core::Style {
                    arrow: true,
                    ..Default::default()
                }),
            )?;
            Ok(id)
        })
    }

    /// The sum of two vectors, by the parallelogram rule or tip to tail; one undo step, as are the two below.
    pub fn add_vector_sum(&mut self, u: u32, v: u32, parallelogram: bool) -> Result<u32, JsValue> {
        self.create_many(|c| c.add_vector_sum(oid(u), oid(v), parallelogram))
    }

    /// The vector `u` times the formula `by` of numbers and sliders, drawn from the point `from`.
    pub fn add_vector_multiple(&mut self, u: u32, from: u32, by: &str) -> Result<u32, JsValue> {
        self.create_many(|c| c.add_vector_multiple(oid(u), oid(from), by))
    }

    /// The projection of the vector `u` onto the line of the vector `v`.
    pub fn add_vector_projection(&mut self, u: u32, v: u32) -> Result<u32, JsValue> {
        self.create_many(|c| c.add_vector_projection(oid(u), oid(v)))
    }

    /// The angle between two lines, from the first one's direction to the second's.
    pub fn add_line_angle(&mut self, first: u32, second: u32) -> Result<u32, JsValue> {
        self.create(|c| {
            let id = c.add_line_angle(oid(first), oid(second))?;
            squared(c, id)
        })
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
        // The lines of a Cayley–Klein chart are drawn like those of the plane, as far as the canvas shows.
        // In its other picture they bend, and are among the curves.
        let straights = if self.construction.is_ck() {
            if self.view().is_plain() {
                self.construction.ck_straights()
            } else {
                Default::default()
            }
        } else if self.construction.is_normed() || self.construction.is_hilbert() {
            self.construction.metric_straights()
        } else {
            self.construction.straight_geometries()
        };
        flat_straights(straights)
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

    /// Flat `[object, parent, object, parent, ...]`: what each object is built from.
    pub fn dependency_pairs(&self) -> Vec<u32> {
        self.construction
            .dependency_pairs()
            .into_iter()
            .flat_map(|(object, parent)| [object.0, parent.0])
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

    /// The points where the graph of a function meets another graph or something straight: of two polynomials all of
    /// them, otherwise the one nearest to `(x, y)`. One undo step.
    pub fn add_graph_intersections(
        &mut self,
        first: u32,
        second: u32,
        x: f64,
        y: f64,
    ) -> Result<Vec<u32>, JsValue> {
        self.history
            .record_many(&mut self.construction, |c| {
                c.add_graph_intersections(oid(first), oid(second), Vec2::new(x, y))
            })
            .map(|made| made.into_iter().map(|id| id.0).collect())
            .map_err(js_error)
    }

    /// On a glued surface, a solid or in a finite plane: the meeting of two curves nearest to `(x, y)`.
    pub fn add_intersection_near(
        &mut self,
        first: u32,
        second: u32,
        x: f64,
        y: f64,
    ) -> Result<u32, JsValue> {
        self.create(|c| {
            c.add_intersection_near(
                pnm_core::ObjectId(first),
                pnm_core::ObjectId(second),
                pnm_core::Vec2::new(x, y),
            )
        })
    }

    /// The rectangle of a glued surface, `[width, height, twisted, strip]`.
    pub fn glued_domain(&self) -> Vec<f64> {
        self.construction.glued_domain()
    }

    /// The point of a glued surface at `(x, y)` of the plane; empty beyond the edge of the strip. On a solid, the place a
    /// point of its net is kept in; empty beside the net.
    pub fn glued_wrap(&self, x: f64, y: f64) -> Vec<f64> {
        self.construction
            .glued_wrap(pnm_core::Vec2::new(x, y))
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    /// The copy of `(bx, by)` nearest to `(ax, ay)`, so that a preview goes the short way.
    pub fn glued_nearest(&self, ax: f64, ay: f64, bx: f64, by: f64) -> Vec<f64> {
        self.construction
            .glued_nearest(pnm_core::Vec2::new(ax, ay), pnm_core::Vec2::new(bx, by))
            .map_or_else(|| vec![bx, by], |p| vec![p.x, p.y])
    }

    /// The place halfway along the short way from `(ax, ay)` to `(bx, by)` on a glued surface or a solid.
    pub fn glued_middle(&self, ax: f64, ay: f64, bx: f64, by: f64) -> Vec<f64> {
        self.construction
            .glued_middle(pnm_core::Vec2::new(ax, ay), pnm_core::Vec2::new(bx, by))
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    /// The rubber band of a two-point tool on a glued surface or a solid.
    pub fn glued_preview(&self, kind: &str, ax: f64, ay: f64, bx: f64, by: f64) -> Vec<f64> {
        self.construction.glued_preview(
            kind,
            pnm_core::Vec2::new(ax, ay),
            pnm_core::Vec2::new(bx, by),
        )
    }

    /// Positions of all currently defined points (free and derived) as a flat
    /// `[id, x, y, id, x, y, ...]` array, ordered by ID. Undefined derived
    /// points are omitted.
    pub fn point_positions(&self) -> Vec<f64> {
        let mut entries: Vec<_> = self
            .construction
            .view_positions(self.view())
            .into_iter()
            .collect();
        entries.sort_by_key(|(id, _)| *id);
        entries
            .into_iter()
            .flat_map(|(id, p)| [f64::from(id.0), p.x, p.y])
            .collect()
    }

    /// Replaces the document with an empty one in the named geometry:
    /// `"euclidean"`, `"curvature"` (a plane whose curvature is then chosen, flat to begin with),
    /// `"minkowski"` (spacetime with one space and one time dimension),
    /// `"hyperbolic"` (the Poincaré disk, curvature -1), `"spherical"` (the unit sphere, curvature +1,
    /// drawn by stereographic projection), `"elliptic"` (that sphere with opposite points counted as one) or
    /// `"projective"` (the real projective plane in an affine chart).
    pub fn new_document(&mut self, family: &str) -> Result<(), JsValue> {
        let fresh = match family {
            "euclidean" => Construction::new(),
            "hyperbolic" => Construction::new_hyperbolic(),
            "spherical" => Construction::new_spherical(),
            "elliptic" => Construction::new_elliptic(),
            "minkowski" => Construction::new_minkowski(),
            "cayley_klein" => Construction::new_cayley_klein(0.0, 0.0).map_err(js_error)?,
            "normed" => Construction::new_normed(GaugeConfig::lp(1.0)).map_err(js_error)?,
            "hilbert" => Construction::new_hilbert(DomainConfig::of(DomainKind::Triangle))
                .map_err(js_error)?,
            "riemannian" => Construction::new_riemannian(),
            "inversive" => Construction::new_inversive(),
            "polyhedral" => Construction::new_polyhedral(),
            "finite" => Construction::new_finite(),
            "origami" => Construction::new_origami(),
            "torus" => Construction::new_glued(GeometryFamily::Torus).map_err(js_error)?,
            "mobius" => Construction::new_glued(GeometryFamily::Mobius).map_err(js_error)?,
            "klein_bottle" => {
                Construction::new_glued(GeometryFamily::KleinBottle).map_err(js_error)?
            }
            "projective" => {
                // The disk is the model the plane is shown in; the affine chart is the other view.
                let mut fresh = Construction::new_projective();
                fresh.set_projective_view(true).map_err(js_error)?;
                fresh
            }
            other => {
                let config = PlaneConfig::family_named(other).and_then(PlaneConfig::usual);
                Construction::new_plane(config.ok_or_else(|| {
                    JsValue::from_str(&format!("{other} geometry is not supported yet"))
                })?)
            }
        };
        self.construction = fresh.opened().map_err(js_error)?;
        (self.folding, self.turning) = (None, None);
        self.folded = 0.0;
        self.history.clear();
        self.solid_undo.clear();
        self.solid_redo.clear();
        Ok(())
    }

    /// The light line through a point: rising to the right (`index` 0) or to the left (1).
    pub fn add_null_line(&mut self, through: u32, index: u8) -> Result<u32, JsValue> {
        self.create(|c| c.add_null_line(oid(through), index))
    }

    /// `point` boosted about `center` by `rapidity`.
    pub fn add_boost(&mut self, point: u32, center: u32, rapidity: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_boost(oid(point), oid(center), rapidity))
    }

    /// The hyperbola a circle of spacetime would be, flat `[x0, y0, ...]` with a NaN point between its two
    /// branches; empty when the second point is on the light cone of the first.
    pub fn minkowski_circle_preview(&self, cx: f64, cy: f64, x: f64, y: f64) -> Vec<f64> {
        self.construction
            .minkowski_circle_preview(Vec2::new(cx, cy), Vec2::new(x, y))
            .into_iter()
            .flat_map(|p| [p.x, p.y])
            .collect()
    }

    /// Takes the flat plane to another metric or other sides (`"euclidean"`, `"minkowski"`, `"torus"`,
    /// `"mobius"` or `"klein_bottle"`), flattening a curved plane on the way; one undo step. Returns what
    /// `bend` returns: what stands in the way leaves the document as it was, unless `remove` deletes it.
    pub fn switch_plane(&mut self, plane: &str, remove: bool) -> Result<JsValue, JsValue> {
        let family = match plane {
            "euclidean" => GeometryFamily::Euclidean,
            "minkowski" => GeometryFamily::Minkowski,
            "torus" => GeometryFamily::Torus,
            "mobius" => GeometryFamily::Mobius,
            "klein_bottle" => GeometryFamily::KleinBottle,
            "cayley_klein" => GeometryFamily::CayleyKlein,
            "normed" => GeometryFamily::Normed,
            "hilbert" => GeometryFamily::Hilbert,
            "riemannian" => GeometryFamily::Riemannian,
            "inversive" => GeometryFamily::Inversive,
            "finite" => GeometryFamily::Finite,
            other => PlaneConfig::family_named(other)
                .ok_or_else(|| JsValue::from_str("unknown plane"))?,
        };
        self.end_turn();
        let solids = self.construction.solids.clone();
        let report = self
            .history
            .switch_plane(&mut self.construction, family, remove)
            .map_err(js_error)?;
        // What was undone and redone in 3D was kept at the old size.
        if self.construction.solids != solids {
            self.solid_undo.clear();
            self.solid_redo.clear();
        }
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// At the ends of the Time slider: keeps a Cayley–Klein plane with `k2 = 1` as the ordinary plane it is (the
    /// elliptic one rather than the sphere when `elliptic`), and an ordinary plane or spacetime as a Cayley–Klein one.
    /// Nothing moves and nothing measures differently. Part of the undo step of a drag under way. Returns what `bend` returns.
    pub fn cross_time(&mut self, elliptic: bool, remove: bool) -> Result<JsValue, JsValue> {
        self.end_turn();
        let report = self
            .history
            .cross_time(&mut self.construction, elliptic, remove)
            .map_err(js_error)?;
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// Bends the Euclidean, hyperbolic, spherical or elliptic plane to the curvature `k` in `[-1, 1]`, the
    /// elliptic plane rather than the sphere at a positive one when `elliptic`. Returns
    /// `{ curvature, blockers: { objects, constraints, solids, scene } }`: what has no meaning at `k` stops
    /// the bend at the boundary it cannot pass, unless `remove` deletes it. One drag (see `begin_action`)
    /// is one undo step.
    /// Shows the plane at curvature `k` without changing the document: what plays an undone or redone bend.
    /// Ended by [`PnmEngine::end_turn`].
    pub fn bend_preview(&mut self, k: f64, elliptic: bool) -> Result<(), JsValue> {
        let base = self
            .turn_base
            .take()
            .unwrap_or_else(|| self.construction.clone());
        let seen = base.seen_at(k, elliptic);
        if let Ok(seen) = &seen {
            self.construction = seen.clone();
        }
        self.turn_base = Some(base);
        seen.map(|_| ()).map_err(js_error)
    }

    /// Bends the plane of a document of chosen curvature; one drag of the slider is one undo step.
    pub fn bend(&mut self, k: f64, elliptic: bool, remove: bool) -> Result<JsValue, JsValue> {
        self.end_turn();
        let solids = self.construction.solids.clone();
        let report = self
            .history
            .bend(&mut self.construction, k, elliptic, remove)
            .map_err(js_error)?;
        // What was undone and redone in 3D was kept at the old size.
        if self.construction.solids != solids {
            self.solid_undo.clear();
            self.solid_redo.clear();
        }
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// Chooses another of the nine Cayley–Klein planes, `k1` and `k2` in `[-1, 1]`; one drag (see
    /// `begin_action`) is one undo step. The lengths drawn keep their measures where the plane has room for
    /// them; returns how many could not be kept.
    pub fn set_signature(&mut self, k1: f64, k2: f64) -> Result<u32, JsValue> {
        self.end_turn();
        self.history
            .set_signature(&mut self.construction, k1, k2)
            .map(|loosened| loosened.try_into().unwrap_or(u32::MAX))
            .map_err(js_error)
    }

    /// Gives a normed plane another norm: `"lp"` with `q = 1/p` in `[0, 1]`, or `"hexagon"`. One drag is one undo step; the
    /// lengths drawn keep their measures where they can. Returns how many could not. `share` below 1 is that part of the way
    /// from the norm it had; calls after one `begin_action` are one undo step.
    pub fn set_gauge(&mut self, kind: &str, q: f64, share: f64) -> Result<u32, JsValue> {
        let gauge = match kind {
            "lp" => GaugeConfig::lp(q),
            "hexagon" => GaugeConfig {
                kind: GaugeKind::Hexagon,
                ..GaugeConfig::lp(0.0)
            },
            _ => return Err(JsValue::from_str("unknown norm")),
        };
        self.end_turn();
        self.history
            .set_gauge(&mut self.construction, gauge, share)
            .map(|loosened| loosened.try_into().unwrap_or(u32::MAX))
            .map_err(js_error)
    }

    /// Lets the wind of a normed plane die down; `share` and the result as in `set_gauge`.
    pub fn still_air(&mut self, share: f64) -> Result<u32, JsValue> {
        self.end_turn();
        self.history
            .still_air(&mut self.construction, share)
            .map(|loosened| loosened.try_into().unwrap_or(u32::MAX))
            .map_err(js_error)
    }

    /// Gives a Hilbert geometry another domain (`"triangle"`, `"square"`, `"hexagon"`, `"disk"`, or `"polygon"`, the one it
    /// has been given by hand), measured by Funk's distance when `funk`. `share` as in `set_gauge`.
    pub fn set_domain(&mut self, kind: &str, funk: bool, share: f64) -> Result<(), JsValue> {
        let kind = match kind {
            "triangle" => DomainKind::Triangle,
            "square" => DomainKind::Square,
            "hexagon" => DomainKind::Hexagon,
            "disk" => DomainKind::Disk,
            "polygon" => DomainKind::Polygon,
            _ => return Err(JsValue::from_str("unknown domain")),
        };
        let corners = match self.construction.geometry.domain {
            Some(now) if kind == DomainKind::Polygon => now.corners,
            _ => Corners::default(),
        };
        let domain = DomainConfig {
            kind,
            funk,
            corners,
        };
        self.end_turn();
        self.history
            .set_domain(&mut self.construction, domain, share)
            .map_err(js_error)
    }

    /// A black hole of the given mass at a free point.
    pub fn add_hole(&mut self, center: u32, mass: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_hole(oid(center), mass))
    }

    /// A fan of light from `source` with its middle ray to `toward`.
    pub fn add_beam(&mut self, source: u32, toward: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_beam(oid(source), oid(toward)))
    }

    /// A black hole at the free point `center`, or at `(x, y)`, still without a mass (see `History::place_hole`).
    pub fn place_hole(&mut self, center: Option<u32>, x: f64, y: f64) -> Result<u32, JsValue> {
        self.end_turn();
        self.history
            .place_hole(&mut self.construction, center.map(oid), Vec2::new(x, y))
            .map(|id| id.0)
            .map_err(js_error)
    }

    /// Takes the plane to a curved surface (`"wormhole"`, `"saddle"`, `"ring"` or `"wheel"`) of the given size, or to the plane of the
    /// black holes (`"holes"`) or of the cosmic strings (`"strings"`); reports what stands in the way as [`Self::switch_plane`] does.
    pub fn enter_surface(
        &mut self,
        kind: &str,
        size: f64,
        remove: bool,
    ) -> Result<JsValue, JsValue> {
        let strings = kind == "strings";
        let kind = match kind {
            "holes" | "strings" => None,
            "wormhole" => Some(SurfaceKind::Wormhole),
            "saddle" => Some(SurfaceKind::Saddle),
            "ring" => Some(SurfaceKind::Ring),
            "wheel" => Some(SurfaceKind::Wheel),
            _ => return Err(JsValue::from_str("unknown surface")),
        };
        self.end_turn();
        let solids = self.construction.solids.clone();
        let first = pnm_core::wheel::outline("vase").unwrap_or_default();
        let surface = kind.map(|kind| SurfaceConfig {
            kind,
            size,
            outline: if kind == SurfaceKind::Wheel {
                first
            } else {
                Default::default()
            },
        });
        let report = self
            .history
            .enter_surface(&mut self.construction, surface, strings, remove)
            .map_err(js_error)?;
        if self.construction.solids != solids {
            self.solid_undo.clear();
            self.solid_redo.clear();
        }
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// Shows a spherical document as space, the 3-sphere, or as the globe; one undo step. Returns what `bend` returns:
    /// objects of the space are in the way of the globe and leave the document as it was, unless `remove` deletes them.
    pub fn set_sphere_space(&mut self, space: bool, remove: bool) -> Result<JsValue, JsValue> {
        self.end_turn();
        let was = self.construction.is_sphere_space();
        let report = self
            .history
            .set_sphere_space(&mut self.construction, space, remove)
            .map_err(js_error)?;
        // What was built in one of them has no place in the other.
        if self.construction.is_sphere_space() != was {
            self.solid_undo.clear();
            self.solid_redo.clear();
        }
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// Turns the space of a spherical document in the 3D view by an angle in radians, `π` to have its far half in the
    /// middle. It is no change of the document. Places in space are given and taken as they are seen then.
    pub fn set_space_turn(&mut self, angle: f64) {
        self.space_turn = if angle.is_finite() { angle } else { 0.0 };
    }

    /// Where the place `(x, y, z)` that the document keeps is seen in the space so turned; empty when it is out of sight.
    pub fn seen_in_space(&self, x: f64, y: f64, z: f64) -> Vec<f64> {
        let place = pnm_core::space::Vec3::new(x, y, z);
        Construction::sphere_space_seen(place, self.space_turn)
            .map_or_else(Vec::new, |p| vec![p.x, p.y, p.z])
    }

    /// The place `[x, y, z]` the document keeps for what is seen at `(x, y, z)` in the space so turned; a place of the
    /// plane, `z = 0`, is one of the plane. Empty when there is none. Functions that take places in space do this already.
    pub fn kept_in_space(&self, x: f64, y: f64, z: f64) -> Vec<f64> {
        let p = self.place_in_space(x, y, z);
        if p.is_valid() {
            vec![p.x, p.y, p.z]
        } else {
            Vec::new()
        }
    }

    /// Gives the surface another size; one drag of the slider is one undo step.
    pub fn set_surface_size(&mut self, size: f64) -> Result<(), JsValue> {
        self.end_turn();
        self.history
            .set_surface_size(&mut self.construction, size)
            .map_err(js_error)
    }

    /// Takes the plane to the surface of a solid, drawn as its net: `"box"` with its length, width and height (or none, for
    /// the usual ones), or a solid with equal edges such as `"tetrahedron"` or `"truncated_octahedron"`; also from one solid to
    /// another. Reports what stands in the way as [`Self::switch_plane`] does.
    pub fn enter_polyhedron(
        &mut self,
        kind: &str,
        size: &[f64],
        remove: bool,
    ) -> Result<JsValue, JsValue> {
        let mut config = PolyhedronConfig::of(match kind {
            "box" => PolyhedronKind::Box,
            "tetrahedron" => PolyhedronKind::Tetrahedron,
            "octahedron" => PolyhedronKind::Octahedron,
            "dodecahedron" => PolyhedronKind::Dodecahedron,
            "icosahedron" => PolyhedronKind::Icosahedron,
            "cuboctahedron" => PolyhedronKind::Cuboctahedron,
            "truncated_octahedron" => PolyhedronKind::TruncatedOctahedron,
            "pyramid" => PolyhedronKind::Pyramid,
            "prism" => PolyhedronKind::Prism,
            _ => return Err(JsValue::from_str("unknown polyhedron")),
        });
        if !size.is_empty() {
            let edges = size.try_into();
            config.size = Some(edges.map_err(|_| JsValue::from_str("a box has three edges"))?);
        }
        self.end_turn();
        let solids = self.construction.solids.clone();
        let report = self
            .history
            .enter_polyhedron(&mut self.construction, config, remove)
            .map_err(js_error)?;
        if self.construction.solids != solids {
            self.solid_undo.clear();
            self.solid_redo.clear();
        }
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// Gives the box another length, width and height; one drag of a slider is one undo step.
    pub fn set_box_size(&mut self, length: f64, width: f64, height: f64) -> Result<(), JsValue> {
        self.end_turn();
        self.history
            .set_box_size(&mut self.construction, [length, width, height])
            .map_err(js_error)
    }

    /// Folds the solid of the 3D view, from its net (0) to closed (1). Every length on it stays, so it belongs to the view
    /// and not to the document.
    pub fn set_fold(&mut self, fold: f64) {
        self.fold = fold.clamp(0.0, 1.0);
    }

    /// The net of the solid: its kind and edges, the corners of its faces, the edges it is folded about, and the edges it is
    /// cut along with the edge each of them is glued to. Undefined in another geometry.
    pub fn polyhedron_net(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.construction.polyhedron_net()).map_err(js_error)
    }

    /// The place on the net nearest to `(x, y)`, for a point that is dragged beside it, and how far `(x, y)` is from the net;
    /// empty in another geometry.
    pub fn polyhedron_place(&self, x: f64, y: f64) -> Vec<f64> {
        self.construction
            .polyhedron_place(Vec2::new(x, y))
            .map_or_else(Vec::new, |(p, away)| vec![p.x, p.y, away])
    }

    /// Where else in the net the points are that lie on an edge it is cut along: `id, x, y` of each such place.
    pub fn polyhedron_twins(&self) -> Vec<f64> {
        let twins = self.construction.polyhedron_twins();
        let flat = |(id, p): (ObjectId, Vec2)| [f64::from(id.0), p.x, p.y];
        twins.into_iter().flat_map(flat).collect()
    }

    /// Puts a sheet of paper under the figure, or another one: `"square"`, `"rectangle"` (`ratio` is its width by its
    /// height), `"triangle"`, `"right_triangle"`, `"pentagon"`, `"hexagon"`, `"octagon"`, `"circle"` or `"drawn"`. Reports
    /// what stands in the way as [`Self::switch_plane`] does.
    pub fn enter_paper(
        &mut self,
        kind: &str,
        ratio: Option<f64>,
        remove: bool,
    ) -> Result<JsValue, JsValue> {
        let kind: PaperKind =
            serde_json::from_value(kind.into()).map_err(|_| JsValue::from_str("unknown paper"))?;
        let mut paper = PaperConfig::of(kind);
        if let Some(ratio) = ratio {
            paper.ratio = Some(ratio);
        }
        if let Some(before) = &self.construction.geometry.paper {
            paper.colours = before.colours;
            // A sheet of one's own begins as the one that lies there, if that has corners.
            if kind == PaperKind::Drawn && before.corner_count() > 0 {
                paper.corners = Corners::new(&before.corners()).unwrap_or(paper.corners);
            }
        }
        self.end_turn();
        (self.folding, self.turning) = (None, None);
        let solids = self.construction.solids.clone();
        let report = self
            .history
            .enter_paper(&mut self.construction, paper, remove)
            .map_err(js_error)?;
        if self.construction.solids != solids {
            self.solid_undo.clear();
            self.solid_redo.clear();
        }
        serde_wasm_bindgen::to_value(&report).map_err(js_error)
    }

    /// Gives the sheet the size, proportion, colours and corners of `paper`, which is the `geometry.paper` of a snapshot
    /// with some of them changed; one drag is one undo step.
    pub fn set_paper(&mut self, paper: JsValue) -> Result<(), JsValue> {
        let paper = serde_wasm_bindgen::from_value(paper).map_err(js_error)?;
        (self.folding, self.turning) = (None, None);
        self.history
            .set_paper(&mut self.construction, paper)
            .map_err(js_error)
    }

    /// The outline of the sheet, `[x0, y0, ...]` anticlockwise; empty in another geometry.
    pub fn paper_outline(&self) -> Vec<f64> {
        let sheet = self.construction.paper_sheet();
        sheet.map_or_else(Vec::new, |s| flat(&s.outline))
    }

    /// The place of the sheet nearest to `(x, y)`; empty in another geometry.
    pub fn paper_place(&self, x: f64, y: f64) -> Vec<f64> {
        let sheet = self.construction.paper_sheet();
        sheet.map_or_else(Vec::new, |s| flat(&[s.nearest(Vec2::new(x, y))]))
    }

    /// Every fold that does what the conditions say, as the JSON of `{ axiom, folds }`: the number of the Huzita–Justin axiom, if they
    /// are one, and each crease with its number, its normal and offset, whether it goes across the paper and whether what is
    /// brought somewhere lands on the paper.
    ///
    /// On paper that is kept folded, `places` says where each line of the conditions was pointed at, `[id, x, y, ...]`.
    pub fn fold_choices(&self, conditions: JsValue, places: &[f64]) -> Result<String, JsValue> {
        let conditions = fold_conditions(conditions)?;
        let (on, pieces) = self.fold_on(places);
        let choices = self
            .construction
            .fold_choices_on(&conditions, &on, &pieces)
            .map_err(js_error)?;
        let folds: Vec<_> = choices
            .iter()
            .map(|c| {
                serde_json::json!({
                    "index": c.index,
                    "crease": [c.crease.normal.x, c.crease.normal.y, c.crease.offset],
                    "cuts": c.cuts,
                    "lands": c.lands,
                    "ends": c.ends.map(|e| flat(&e)),
                    "images": flat(&c.images),
                })
            })
            .collect();
        let axiom = self.construction.fold_axiom(&conditions);
        Ok(serde_json::json!({ "axiom": axiom, "folds": folds }).to_string())
    }

    /// Why the folds that do what the conditions say are where they are, as the JSON of `{ curves, touches }`: the curves such
    /// creases touch, or a point runs round, each with its name and its runs on the paper, and for the crease `[nx, ny, d]`,
    /// if one is given, the places `[px, py, x, y, qx, qy]` of a point, of where the crease touches, and of where it lands.
    pub fn fold_reasons(&self, conditions: JsValue, crease: &[f64]) -> Result<String, JsValue> {
        let conditions = fold_conditions(conditions)?;
        let crease = match *crease {
            [x, y, offset] => Some(Crease {
                normal: Vec2::new(x, y),
                offset,
            }),
            _ => None,
        };
        let why = self.construction.fold_reasons(&conditions, crease.as_ref());
        let curves: Vec<_> = why
            .curves
            .iter()
            .map(|c| serde_json::json!({ "name": c.name, "runs": c.runs.iter().map(|r| flat(r)).collect::<Vec<_>>() }))
            .collect();
        let touches: Vec<_> = why.touches.iter().map(|t| flat(t)).collect();
        Ok(serde_json::json!({ "curves": curves, "touches": touches }).to_string())
    }

    /// The creases of the families whose envelopes are shown: `id, n` and then `n` creases `ax, ay, bx, by`, and so on.
    pub fn swept_creases(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for (id, creases) in self.construction.swept_creases() {
            out.extend([f64::from(id.0), creases.len() as f64]);
            out.extend(creases.iter().flat_map(|c| flat(c)));
        }
        out
    }

    /// Folds a point onto a line or a circle at a place near `(x, y)` and lets that place run along it: makes the moving
    /// point, its crease and the curve the creases touch, which it returns.
    pub fn add_fold_trace(
        &mut self,
        point: u32,
        target: u32,
        x: f64,
        y: f64,
    ) -> Result<u32, JsValue> {
        self.create_many(|c| c.add_fold_trace(oid(point), oid(target), Vec2::new(x, y)))
    }

    /// The crease `[nx, ny, d]` that takes the place `(px, py)` as near to `(x, y)` as the condition given before allows (or
    /// none, `null`); empty when there is none.
    pub fn fold_toward(
        &self,
        before: JsValue,
        px: f64,
        py: f64,
        x: f64,
        y: f64,
        places: &[f64],
    ) -> Result<Vec<f64>, JsValue> {
        let before: Option<FoldCondition> =
            serde_wasm_bindgen::from_value(before).map_err(js_error)?;
        let (on, pieces) = self.fold_on(places);
        let (from, to) = (Vec2::new(px, py), Vec2::new(x, y));
        let crease = self
            .construction
            .fold_toward(before.as_ref(), from, to, &on, &pieces);
        Ok(crease.map_or_else(Vec::new, |c| vec![c.normal.x, c.normal.y, c.offset]))
    }

    /// What is said of the sheet beside the drawing, as the JSON of `{ axioms, places }`: by crease the number of the axiom that
    /// made it, and by point on a side of the sheet `{ side, ratio, fraction }`.
    pub fn paper_facts(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.paper_facts()).map_err(js_error)
    }

    /// Shows the arrows of a fold in space and in the exports, as [`Self::fold_arrows`] gives them, or no arrows without a
    /// `crease`. `toward` and `share` are as in [`Self::set_folding`], `below` is for a part that goes beneath the rest, and
    /// `grown` how much of each arrow is there, 0 to 1. It belongs to the view and not to the document.
    pub fn set_fold_arrows(
        &mut self,
        crease: Option<u32>,
        toward: &[f64],
        share: f64,
        below: bool,
        grown: f64,
    ) {
        self.arrows = crease.map(|id| pnm_core::fold_arrows::FoldArrows {
            crease: oid(id),
            toward: place_of(toward),
            share,
            below,
            grown,
        });
    }

    /// The arrows from above, `px` being the size of a pixel on the plane: for each the number of its points, the place
    /// where a point comes to lie on a line (NaN without one), and then its points `x, y, ...`, the tip last.
    pub fn fold_arrows(&self, px: f64) -> Vec<f64> {
        let arrows = self.arrows.as_ref();
        let runs = arrows.map_or_else(Vec::new, |a| self.construction.arrow_runs(a, px));
        let mut out = Vec::new();
        for arrow in runs {
            let place = arrow.place.unwrap_or(Vec2::new(f64::NAN, f64::NAN));
            out.extend([arrow.run.len() as f64, place.x, place.y]);
            out.extend(arrow.run.iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }

    /// The crease `[nx, ny, d]` of a fold in the document; empty while there is no such fold.
    pub fn crease(&self, id: u32) -> Vec<f64> {
        self.construction
            .crease(oid(id))
            .map_or_else(Vec::new, |c| vec![c.normal.x, c.normal.y, c.offset])
    }

    /// Makes the crease with the number `index` among those [`Self::fold_choices`] gives. Returns it, and then the same
    /// crease in other layers of folded paper. With a `way` the paper stays folded, the part that `toward` is on (`[x, y]`, or
    /// empty for the smaller one) having gone beneath the rest (1) or over it (2), `layers` of it or all (0).
    pub fn add_fold(
        &mut self,
        conditions: JsValue,
        index: u8,
        places: &[f64],
        toward: &[f64],
        way: u8,
        layers: u8,
    ) -> Result<Vec<u32>, JsValue> {
        let conditions = fold_conditions(conditions)?;
        let (on, pieces) = self.fold_on(places);
        let keep = keep_of(way, layers);
        if on.is_empty() && keep.is_none() {
            return Ok(vec![self.create(|c| c.add_fold(conditions, index))?]);
        }
        let toward = place_of(toward);
        let made = self
            .history
            .record_folded(&mut self.construction, |c| {
                c.add_folded(conditions, index, on, pieces, keep, toward)
            })
            .map_err(js_error)?;
        Ok(made.into_iter().map(|id| id.0).collect())
    }

    /// What is on the paper as it lies within `reach` of a place, for an end of a crease that is drawn: `[x, y, kind]`, a corner (0),
    /// another point (1), a crossing (2), a middle (3) or a line (4); empty where there is nothing.
    pub fn caught(&self, x: f64, y: f64, reach: f64) -> Vec<f64> {
        let on = self.fold_on(&[]).0;
        let caught = self.construction.caught(&on, Vec2::new(x, y), reach);
        caught.map_or_else(Vec::new, |c| {
            let kind = match c.what {
                Catch::Place(Place::Point(id)) if self.construction.is_paper_corner(id) => 0.0,
                Catch::Place(Place::Point(_)) => 1.0,
                Catch::Place(Place::Crossing(..)) => 2.0,
                Catch::Middle(..) => 3.0,
                Catch::Curve(_) => 4.0,
            };
            vec![c.lies.x, c.lies.y, kind]
        })
    }

    /// The crease through two places of the paper as it lies, `[nx, ny, d, ax, ay, bx, by]`, and from where to where it goes over
    /// the paper; empty when it misses it. Its normal is to the part that turns: the one that `toward` is on (`[x, y]`), or the
    /// smaller one when it is empty.
    pub fn drawn_crease(&self, ax: f64, ay: f64, bx: f64, by: f64, toward: &[f64]) -> Vec<f64> {
        let on = self.fold_on(&[]).0;
        let (a, b) = (Vec2::new(ax, ay), Vec2::new(bx, by));
        let drawn = self.construction.drawn_crease(&on, a, b, place_of(toward));
        let Some((crease, ends)) = drawn else {
            return Vec::new();
        };
        let mut out = vec![crease.normal.x, crease.normal.y, crease.offset];
        out.extend(flat(&ends));
        out
    }

    /// Folds the paper as it lies along the line drawn between two places `[ax, ay, reach, bx, by, reach]`, each caught as
    /// [`Self::caught`] says. The rest is as in [`Self::add_fold`]. Returns the crease, the same one in other layers, and the
    /// points it made.
    pub fn draw_fold(
        &mut self,
        ends: &[f64],
        toward: &[f64],
        way: u8,
        layers: u8,
    ) -> Result<Vec<u32>, JsValue> {
        let &[ax, ay, a, bx, by, b] = ends else {
            return Err(JsValue::from_str("a crease is drawn between two places"));
        };
        let ends = [(Vec2::new(ax, ay), a), (Vec2::new(bx, by), b)];
        let (on, keep, toward) = (self.fold_on(&[]).0, keep_of(way, layers), place_of(toward));
        let plain = on.is_empty() && keep.is_none();
        let draw = |c: &mut Construction| c.draw_fold(ends, on, keep, toward);
        let made = if plain {
            self.history.record_many(&mut self.construction, draw)
        } else {
            self.history.record_folded(&mut self.construction, draw)
        };
        Ok((made.map_err(js_error)?.into_iter())
            .map(|id| id.0)
            .collect())
    }

    /// Repeats what is folded in the parallelogram with these corners, the first beside the two others, over the paper.
    pub fn add_repeat(&mut self, at: u32, along: u32, up: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_repeat([at, along, up].map(oid)))
    }

    /// How many columns and rows a repeated cell has, 0 for as many as the paper takes.
    pub fn set_repeat(&mut self, id: u32, columns: u16, rows: u16) -> Result<(), JsValue> {
        self.history
            .record_slid(&mut self.construction, oid(id), |c| {
                c.set_repeat(oid(id), columns, rows)
            })
            .map_err(js_error)
    }

    /// The corners of the cell that an object repeats, as `[x, y, ...]`; empty while it has none.
    pub fn repeated_cell(&self, id: u32) -> Vec<f64> {
        let cell = self.construction.repeated_cell(oid(id));
        cell.map_or_else(Vec::new, |corners| flat(&corners))
    }

    /// Cuts the paper as it lies, through all its layers, along the line through two places `[ax, ay, bx, by]`, and takes the
    /// smaller part away. Each place is that of a point, or gets one.
    pub fn add_cut(
        &mut self,
        ends: &[f64],
        from: Option<u32>,
        to: Option<u32>,
    ) -> Result<u32, JsValue> {
        let &[ax, ay, bx, by] = ends else {
            return Err(JsValue::from_str("a cut has two ends"));
        };
        let on = self.fold_on(&[]).0;
        let ends = [
            (from.map(oid), Vec2::new(ax, ay)),
            (to.map(oid), Vec2::new(bx, by)),
        ];
        self.history
            .record_many(&mut self.construction, |c| c.cut_between(ends, on))
            .map(|id| id.0)
            .map_err(js_error)
    }

    /// Keeps what a cut took away, and takes the rest away.
    pub fn turn_cut(&mut self, id: u32) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| c.turn_cut(oid(id)))
            .map_err(js_error)
    }

    /// What a cut through two places of the paper as it lies would take away: `[ax, ay, bx, by, n, x, y, ..., n, ...]`, from
    /// where to where it goes over the paper, and the outline of each part with `n` numbers; empty when it misses the paper.
    pub fn cut_off(&self, ax: f64, ay: f64, bx: f64, by: f64) -> Vec<f64> {
        let on = self.fold_on(&[]).0;
        let (a, b) = (Vec2::new(ax, ay), Vec2::new(bx, by));
        let Some(off) = self.construction.cut_off(&on, a, b) else {
            return Vec::new();
        };
        let mut out = flat(&off.ends);
        for ring in &off.rings {
            out.push(2.0 * ring.len() as f64);
            out.extend(flat(ring));
        }
        out
    }

    /// The paper that is kept folded, as the JSON of `{ folds, crease, way, layers, deep, high, points }`: its folds with the oldest
    /// first, how the last one was made, how many layers lie on each other and how high, and `[id, x, y, ...]`, where the
    /// points have come to. `null` when it is not, or when something else on it is folded.
    pub fn kept_paper(&self) -> String {
        let kept = self.construction.kept_paper().map(|kept| {
            let Crease { normal, offset } = kept.last;
            let points = kept.points.iter();
            serde_json::json!({
                "folds": kept.folds.iter().map(|id| id.0).collect::<Vec<_>>(),
                "crease": [normal.x, normal.y, offset],
                "way": way_number(Some(kept.keep.way)),
                "layers": kept.keep.layers.unwrap_or(0),
                "deep": kept.deep,
                "high": kept.high,
                "points": points.flat_map(|(id, p)| [f64::from(id.0), p.x, p.y]).collect::<Vec<_>>(),
            })
        });
        serde_json::json!(kept).to_string()
    }

    /// The place under a ray in space on the paper as it lies kept folded: what of it is met first, or with `table` the plane it
    /// lies on, also beside it.
    pub fn kept_under(&self, ray: &[f64], table: bool) -> Vec<f64> {
        let [ox, oy, oz, dx, dy, dz] = *ray else {
            return Vec::new();
        };
        let origin = pnm_core::space::Vec3::new(ox, oy, oz);
        let direction = pnm_core::space::Vec3::new(dx, dy, dz);
        let on = (self.rested().filter(|_| !table)).and_then(|laid| {
            let place = laid.met(origin, direction)?;
            laid.carried(place)
        });
        on.or_else(|| Construction::table_under(origin, direction))
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    /// Shows the sheet folded along a crease `[nx, ny, d]` of the paper as it lies, `share` of the way round; an empty crease opens it.
    /// The part that `toward` is on turns, or the smaller one when it is empty. `way` and `layers` say how it stays folded, as in
    /// [`Self::add_fold`], and `folds` how many of the kept folds lie under this one. Returns whether the paper can go
    /// there; where it would tear it stays as it was shown last.
    pub fn set_folding(
        &mut self,
        crease: &[f64],
        toward: &[f64],
        share: f64,
        way: u8,
        layers: u8,
        folds: usize,
    ) -> bool {
        let [x, y, offset] = *crease else {
            (self.folding, self.turning) = (None, None);
            return false;
        };
        let crease = Crease {
            normal: Vec2::new(x, y),
            offset,
        };
        let (toward, keep) = (place_of(toward), keep_of(way, layers));
        if folds == 0 && keep.is_none() && !self.construction.is_cut() {
            self.turning = None;
            self.folding = self.construction.folding(crease, toward, share);
            return self.folding.is_some();
        }
        let on = if folds > 0 {
            self.construction.kept()
        } else {
            Vec::new()
        };
        let turned = on.get(..folds).and_then(|on| {
            let crease = self.construction.turning(on, crease, toward)?;
            let next = (crease, keep.unwrap_or(Keep::THROUGH), share);
            self.construction.stacked(on, 1.0, Some(next))
        });
        let goes = turned.is_some();
        if goes {
            (self.folding, self.turning) = (None, turned.map(Rc::new));
        }
        goes
    }

    /// Folds everything that is marked on the sheet `share` of the way, 0 to 1. It belongs to the view and not to the document.
    /// Returns whether anything is marked.
    pub fn set_folded(&mut self, share: f64) -> bool {
        self.folded = share.clamp(0.0, 1.0);
        self.construction.is_folded()
    }

    /// Works out a little of how the paper folds ahead of time; whether there is more to do.
    pub fn prepare_fold(&self) -> bool {
        self.construction
            .prepare_fold(&mut self.simulation.borrow_mut())
    }

    /// Tells the faces between the creases apart in the 3D view, or no longer.
    pub fn set_faces(&mut self, on: bool) {
        self.faces = on;
    }

    /// What the folded creases make: `[flat, n, x0, y0, ..., x, y, ...]`, whether the paper folds flat (1), stops short of it
    /// because some of the creases do (2) or cannot be folded so (0), the `n` corners round which it does not and the places
    /// where a crease ends inside the paper, all where they have come to. Empty when nothing is folded.
    pub fn pattern_state(&self) -> Vec<f64> {
        let laid = self.laid();
        let known = self.simulation.borrow();
        let Some(pattern) = self.construction.folded_pattern(known.as_ref()) else {
            return Vec::new();
        };
        let stiff: Vec<Vec2> = (pattern.stiff().iter())
            .map(|i| pattern.corners[*i])
            .collect();
        let seen = |p: &Vec2| laid.as_ref().and_then(|l| l.carried(*p)).unwrap_or(*p);
        let stiff: Vec<Vec2> = stiff.iter().map(seen).collect();
        let loose: Vec<Vec2> = pattern.loose.iter().map(seen).collect();
        let state = match stiff.is_empty() && pattern.loose.is_empty() {
            true if pattern.edges.iter().any(|e| e.angle.is_some()) => 2.0,
            true => 1.0,
            false => 0.0,
        };
        [vec![state, stiff.len() as f64], flat(&stiff), flat(&loose)].concat()
    }

    /// The parts of every line that is folded somewhere, on the flat sheet: `[id, way, n, ax, ay, bx, by, ...]` with `n`
    /// numbers, `way` being 0 for those that are not folded, 1 for a mountain and 2 for a valley.
    pub fn folded_parts(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for (id, way, parts) in self.construction.folded_parts() {
            out.extend([f64::from(id.0), way_number(way), 4.0 * parts.len() as f64]);
            out.extend(parts.iter().flat_map(|[a, b]| [a.x, a.y, b.x, b.y]));
        }
        out
    }

    /// The part of the line `id` nearest to a place, `[way, ax, ay, bx, by]`; empty where nothing can be folded.
    pub fn crease_part_at(&self, id: u32, x: f64, y: f64) -> Vec<f64> {
        let part = self.construction.crease_part_at(oid(id), Vec2::new(x, y));
        part.map_or_else(Vec::new, |p| {
            let [a, b] = p.ends;
            vec![way_number(p.way), a.x, a.y, b.x, b.y]
        })
    }

    /// Marks that part, or all of the line with `whole`, as a mountain (1), a valley (2) or not folded (0).
    pub fn fold_part(
        &mut self,
        id: u32,
        x: f64,
        y: f64,
        way: u8,
        whole: bool,
    ) -> Result<(), JsValue> {
        let way = match way {
            1 => Some(FoldWay::Mountain),
            2 => Some(FoldWay::Valley),
            _ => None,
        };
        let id = oid(id);
        self.history
            .record_edit(&mut self.construction, id, |c| {
                if whole {
                    c.fold_line(id, way)
                } else {
                    c.fold_part(id, Vec2::new(x, y), way)
                }
            })
            .map_err(js_error)
    }

    /// Says how far the folded parts of a line are folded when all is, in degrees: 180, where the paper lies on itself, or less.
    pub fn fold_to(&mut self, id: u32, angle: f64) -> Result<(), JsValue> {
        let id = oid(id);
        self.history
            .record_edit(&mut self.construction, id, |c| c.fold_to(id, angle))
            .map_err(js_error)
    }

    /// Every corner that is checked, as the JSON of a list of `{ id, x, y, rays, sums, mountains, valleys, verdict }`: each ray
    /// is the direction of a crease in radians with its way as above, and the sums are those of every other angle in degrees.
    pub fn corner_checks(&self) -> String {
        let checks = self.construction.corner_checks().into_iter();
        let list: Vec<_> = checks
            .map(|(id, at, fan)| {
                let [mountains, valleys] = fan.count();
                serde_json::json!({
                    "id": id.0, "x": at.x, "y": at.y,
                    "rays": fan.rays.iter().map(|(angle, way)| [*angle, way_number(*way)]).collect::<Vec<_>>(),
                    "sums": fan.sums().map(f64::to_degrees),
                    "mountains": mountains, "valleys": valleys,
                    "verdict": fan.verdict().name(),
                })
            })
            .collect();
        serde_json::json!(list).to_string()
    }

    /// Makes the paper fold flat round a point: `[added, turned, marked]`, the crease that was added and the one that was
    /// turned (0 for none), and how many are marked another way now.
    pub fn flatten_corner(&mut self, id: u32) -> Result<Vec<u32>, JsValue> {
        let mended = self
            .history
            .flatten_corner(&mut self.construction, oid(id))
            .map_err(js_error)?;
        let of = |id: Option<ObjectId>| id.map_or(0, |id| id.0);
        Ok(vec![
            of(mended.added),
            of(mended.turned),
            mended.marked.len() as u32,
        ])
    }

    /// The faces between the creases as `[back, n, x0, y0, ...]`, in two colours: `back` is 1 for those that show the back of
    /// the paper when all is folded.
    pub fn two_colours(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for (back, ring) in self.construction.two_colours().0 {
            out.extend([f64::from(u8::from(back)), 2.0 * ring.len() as f64]);
            out.extend(flat(&ring));
        }
        out
    }

    /// The place of the sheet seen at `(x, y)` while it is folded; empty beside it. Flat, it is the place itself.
    pub fn paper_beneath(&self, x: f64, y: f64) -> Vec<f64> {
        let p = Vec2::new(x, y);
        let cut = self.construction.is_cut();
        match self.rested().filter(|laid| cut || laid.share > 0.0) {
            None => vec![x, y],
            Some(laid) => laid.beneath(p).map_or_else(Vec::new, |p| vec![p.x, p.y]),
        }
    }

    /// The sheet as it is folded now, seen from above, as records `kind, id, under, n` with `n` numbers after them: 0 a part of
    /// the sheet, the last on top (`under` is 1 when its back is seen), first how much lighter or darker it is and whether it has the second of two colours; 1 a stroke with
    /// NaN between its runs, 2 a point, 3 an inside, first the number of the part it is on, 4 a mountain and 5 a valley, like
    /// strokes. `under` of these is 1 when paper is over them. The strokes of `unseen` may be left out, for they are not shown.
    pub fn folded_view(&self, unseen: Option<Vec<u32>>) -> Vec<f64> {
        let unseen: Vec<ObjectId> = unseen.into_iter().flatten().map(oid).collect();
        let view = match self.laid() {
            Some(laid) => self.construction.laid_view_without(&laid, &unseen),
            None => self.construction.folded_view(self.folding.as_ref()),
        };
        let mut out: Vec<f64> = Vec::new();
        let mut put = |kind: f64, id: u32, under: bool, list: &[f64]| {
            out.extend([
                kind,
                f64::from(id),
                f64::from(u8::from(under)),
                list.len() as f64,
            ]);
            out.extend(list);
        };
        for face in &view.faces {
            put(
                0.0,
                0,
                face.back,
                &[
                    &[face.shade, f64::from(u8::from(face.other))],
                    &flat(&face.ring)[..],
                ]
                .concat(),
            );
        }
        for (id, under, run) in &view.strokes {
            put(1.0, id.0, *under, run);
        }
        for (id, under, p) in &view.points {
            put(2.0, id.0, *under, &[p.x, p.y]);
        }
        for (face, (id, under, ring)) in &view.fills {
            put(
                3.0,
                id.0,
                *under,
                &[&[*face as f64], &flat(ring)[..]].concat(),
            );
        }
        for (way, (id, under, run)) in &view.creases {
            put(way_number(Some(*way)) + 3.0, id.0, *under, run);
        }
        out
    }

    /// The kept folds that the next one is made on, when the paper lies folded, and for each place `[id, x, y, ...]` of a line on it
    /// the layer in which that line is meant.
    fn fold_on(&self, places: &[f64]) -> (Vec<ObjectId>, Vec<(ObjectId, u32)>) {
        if self.folded < 1.0 {
            return (Vec::new(), Vec::new());
        }
        let on = self.construction.kept();
        let pieces = places.as_chunks::<3>().0.iter().filter_map(|p| {
            let line = oid(p[0] as u32);
            let layer = (self.construction).piece_at(&on, line, Vec2::new(p[1], p[2]))?;
            Some((line, layer))
        });
        let pieces = if on.is_empty() {
            Vec::new()
        } else {
            pieces.collect()
        };
        (on, pieces)
    }

    /// The sheet with everything that is marked folded, as far as [`Self::set_folded`] says; `None` when it lies flat and its
    /// faces need not be told apart, or while a single fold is tried.
    fn laid(&self) -> Option<Rc<Laid>> {
        if self.turning.is_some() {
            return self.turning.clone();
        }
        self.rested().filter(|_| self.folding.is_none())
    }

    /// The same but for a single fold that is tried on it.
    fn rested(&self) -> Option<Rc<Laid>> {
        let whole = !self.faces && !self.construction.is_cut();
        if self.folded <= 0.0 && whole || !self.construction.is_origami() {
            return None;
        }
        let kept = self.construction.kept();
        if self.folded > 0.0 && !kept.is_empty() {
            // The paper lies as it is while the pointer moves over it.
            let mut last = self.kept.borrow_mut();
            if let Some((of, share, laid)) = last.as_ref() {
                if *share == self.folded && *of == self.construction {
                    return Some(laid.clone());
                }
            }
            let laid = Rc::new(self.construction.stacked(&kept, self.folded, None)?);
            *last = Some((self.construction.clone(), self.folded, laid.clone()));
            return Some(laid);
        }
        self.construction
            .folded_all(&mut self.simulation.borrow_mut(), self.folded, self.faces)
    }

    /// Lets a finite plane count by the prime `p`, from 3 to 23; one drag of the slider is one undo step. Free points outside
    /// the new square go to its side, and come back when the same drag makes it larger again.
    pub fn set_modulus(&mut self, p: u32) -> Result<(), JsValue> {
        self.end_turn();
        self.history
            .set_modulus(&mut self.construction, i64::from(p))
            .map_err(js_error)
    }

    /// Gives a geometry that has a module of its own (see `pnm_core::planes`) other settings, written as in a file:
    /// `{"moulton":{"bend":2}}`. One drag of a slider is one undo step.
    pub fn set_plane(&mut self, config_json: &str) -> Result<(), JsValue> {
        self.end_turn();
        let config: PlaneConfig = serde_json::from_str(config_json).map_err(js_error)?;
        self.history
            .set_plane(&mut self.construction, config)
            .map_err(js_error)
    }

    /// What only such a geometry can tell (see `Plane::ask`); empty in the others and for what it does not know.
    pub fn ask_plane(&self, what: &str, with: &[f64]) -> Vec<f64> {
        self.construction.ask_plane(what, with)
    }

    /// Adds objects that only such a geometry has, a JSON list of their kinds, as one undo step.
    pub fn add_built(&mut self, kinds_json: &str) -> Result<Vec<u32>, JsValue> {
        let kinds = ObjectKind::list_from_json(kinds_json).map_err(js_error)?;
        let made = self
            .history
            .add_built(&mut self.construction, kinds)
            .map_err(js_error)?;
        Ok(made.into_iter().map(|id| id.0).collect())
    }

    /// Gives an object that only such a geometry has other numbers, as many as it has. One drag of a slider is one undo step.
    pub fn set_numbers(&mut self, id: u32, numbers: Vec<f64>) -> Result<(), JsValue> {
        self.history
            .record_slid(&mut self.construction, oid(id), |c| {
                c.set_numbers(oid(id), numbers)
            })
            .map_err(js_error)
    }

    /// Turns the direction of a circle or line of the plane of Laguerre round.
    pub fn turn_round(&mut self, id: u32) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| c.turn_round(oid(id)))
            .map_err(js_error)
    }

    /// Pulls such an object by a place on it: `[fromX, fromY, toX, toY]` from where it was taken hold of at the beginning of
    /// the drag, within `reach`, to where the pointer is now. One drag is one undo step.
    pub fn pull_built(&mut self, id: u32, way: &[f64], reach: f64) -> Result<(), JsValue> {
        let [x, y, to_x, to_y] = *way else {
            return Err(JsValue::from_str("a pull needs two places"));
        };
        let (from, to) = (Vec2::new(x, y), Vec2::new(to_x, to_y));
        self.history
            .pull_built(&mut self.construction, oid(id), from, to, reach)
            .map_err(js_error)
    }

    /// The points of the lines, circles and conics of a finite plane: `[id, count of numbers, x0, y0, x1, y1, ..., id,
    /// ...]`. The strokes of the lines are in [`Self::hyperbolic_curves`]. Empty in other geometries.
    pub fn finite_dots(&self) -> Vec<f64> {
        packed(self.construction.finite_dots())
    }

    /// The line through two places of a finite plane, or the circle about the first through the second, while the second is
    /// still being chosen: how many numbers its strokes have, those as in [`Self::hyperbolic_curves`], then its points.
    pub fn finite_preview(&self, circle: bool, x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<f64> {
        let [strokes, points] =
            self.construction
                .finite_preview(circle, Vec2::new(x0, y0), Vec2::new(x1, y1));
        [vec![strokes.len() as f64], strokes, points].concat()
    }

    /// The point `[x, y]` of a finite plane nearest to `(x, y)`, where a point put there goes; empty in other geometries.
    pub fn finite_nearest(&self, x: f64, y: f64) -> Vec<f64> {
        if !self.construction.is_finite_plane() {
            return Vec::new();
        }
        let p = self.construction.finite_nearest(Vec2::new(x, y));
        vec![p.x, p.y]
    }

    /// Repeats the figure in the kaleidoscope of the numbers `p` and `q`, with its mirrors or only its turns, and its tiles
    /// drawn or not (`plain`); `p = 0` ends it. The plane must have the curvature the numbers ask for
    /// ([`Self::symmetry_curvature`]).
    pub fn set_symmetry(&mut self, p: u8, q: u8, turns: bool, plain: bool) -> Result<(), JsValue> {
        self.end_turn();
        let symmetry = (p > 0).then_some(SymmetryConfig { p, q, turns, plain });
        self.history
            .set_symmetry(&mut self.construction, symmetry)
            .map_err(js_error)
    }

    /// How far from the figure the 3D view shows copies: they spread out from it.
    pub fn set_symmetry_front(&mut self, front: f64) {
        self.front = front;
    }

    /// The curvature a kaleidoscope of two numbers needs: 1, 0 or -1.
    pub fn symmetry_curvature(&self, p: u8, q: u8) -> i8 {
        let (turns, plain) = (false, false);
        SymmetryConfig { p, q, turns, plain }.curvature()
    }

    /// The mirrors round the first tile, for a picture of all of them: three times `(a, b, c)`, positive inside on the
    /// point `(2x, 2y, 1 - k(x² + y²))` of the document, and then the middle of the tile, written so with its size 1.
    pub fn symmetry_tile(&self) -> Vec<f64> {
        self.construction
            .kaleidoscope()
            .map_or_else(Vec::new, |g| g.tile().concat())
    }

    /// How a place of the document is drawn just now: magnified by the first number, and by how much the picture is that of
    /// the Klein disk, the half plane and the gnomonic view.
    pub fn view_weights(&self) -> Vec<f64> {
        self.view().weights().to_vec()
    }

    /// The copies seen in the view `[x0, y0, x1, y1]`, drawn with `scale` pixels for a unit, that are at least `least`
    /// pixels for a unit of the plane: first the size below which there are none, and then for each the 9 numbers of its
    /// matrix, that size, its distance from the figure and whether it is a mirror image. The largest come first, no
    /// more than `most`.
    pub fn symmetry_copies(&self, view: &[f64], scale: f64, least: f64, most: usize) -> Vec<f32> {
        let [x0, y0, x1, y1] = *view else {
            return Vec::new();
        };
        let (low, high) = (Vec2::new(x0, y0), Vec2::new(x1, y1));
        let (least, copies) =
            self.construction
                .symmetry_copies(self.view(), low, high, scale, least, most);
        let numbers = copies.iter().flat_map(|c| {
            let more = [c.size, c.away, f64::from(u8::from(c.mirrored))];
            c.deck.0.concat().into_iter().chain(more)
        });
        std::iter::once(least)
            .chain(numbers)
            .map(|v| v as f32)
            .collect()
    }

    /// The largest `most` copies seen in the view `[x0, y0, x1, y1]` as far from the figure as `front`, as curves in the
    /// drawing, for a page without WebGL: packed like [`Self::symmetry_runs`], the mirrors with the ID 0.
    pub fn symmetry_lines(&self, view: &[f64], scale: f64, most: usize, front: f64) -> Vec<f64> {
        let [x0, y0, x1, y1] = *view else {
            return Vec::new();
        };
        let frame = (Vec2::new(x0, y0), Vec2::new(x1, y1));
        packed(
            self.construction
                .symmetry_lines(self.view(), frame, scale, most, front),
        )
    }

    /// Whether an exported picture leaves out copies that belong in it.
    pub fn export_leaves_copies_out(&self) -> bool {
        self.construction.export_leaves_copies_out()
    }

    /// The curves of the figure as they are kept in the document, in pieces no longer than `step` in the plane, for
    /// the copies: packed like [`Self::hyperbolic_curves`].
    pub fn symmetry_runs(&self, step: f64) -> Vec<f64> {
        packed(self.construction.symmetry_runs(step))
    }

    /// The insides of polygons and sectors as triangles, for the copies: `[id, count, x0, y0, ...]`, one after another.
    pub fn symmetry_fills(&self, step: f64, cells: usize) -> Vec<f64> {
        packed(self.construction.symmetry_fills(step, cells))
    }

    /// The point of the figure of which a copy lies at the view's `(x, y)` or no farther than `reach` from it in the plane:
    /// its ID and the matrix that leads there, or nothing.
    pub fn symmetry_point(&self, x: f64, y: f64, reach: f64) -> Vec<f64> {
        self.construction
            .symmetry_point(self.pointed(x, y), reach)
            .map_or_else(Vec::new, |(id, deck)| {
                std::iter::once(id.0 as f64)
                    .chain(deck.0.concat())
                    .collect()
            })
    }

    /// Every place of the figure of which a copy lies at the view's `(x, y)`: for each its place in the view, how much
    /// larger the plane is drawn there, and the 9 numbers of the matrix that leads there.
    pub fn symmetry_sources(&self, x: f64, y: f64) -> Vec<f64> {
        let view = self.view();
        self.construction
            .symmetry_sources(self.pointed(x, y))
            .into_iter()
            .flat_map(|(p, ratio, deck)| {
                let p = view.point(p);
                [p.x, p.y, ratio].into_iter().chain(deck.0.concat())
            })
            .collect()
    }

    /// Where the matrix of a copy takes the view's `(x, y)`.
    pub fn symmetry_moved(&self, deck: &[f64], x: f64, y: f64) -> Vec<f64> {
        let (Some(group), &[a, b, c, d, e, f, g, h, i]) = (self.construction.kaleidoscope(), deck)
        else {
            return Vec::new();
        };
        let p = group.moved(Deck([[a, b, c], [d, e, f], [g, h, i]]), self.pointed(x, y));
        let p = self.view().point(p);
        vec![p.x, p.y]
    }

    /// Twists the wormhole of the 3D view open, from the catenoid (0) to the helicoid (1). Every length on it stays, so
    /// it belongs to the view and not to the document.
    pub fn set_twist(&mut self, twist: f64) {
        self.twist = twist.clamp(0.0, 1.0);
    }

    /// Shows a curved plane on its way from its flat picture (0) to the surface in space (1), for the change between the two
    /// views. It belongs to the view and not to the document.
    pub fn set_rise(&mut self, rise: f64) {
        self.rise = rise.clamp(0.0, 1.0);
    }

    /// How the flat picture lies in space when the surface has not risen yet: how many units of the plane one of space is, 1
    /// when it stands upright, else 0, and `x, y` of the place in the middle; empty for a plane that does not rise (see
    /// `Construction::flat_in_space`).
    pub fn flat_in_space(&self) -> Vec<f64> {
        self.construction
            .flat_in_space()
            .map_or_else(Vec::new, |(unit, upright, middle)| {
                // The quadric keeps the unit it was opened in.
                let unit = if self.construction.on_quadric() {
                    self.unit
                } else {
                    unit
                };
                vec![unit, f64::from(upright), middle.x, middle.y]
            })
    }

    fn pose(&self) -> pnm_core::Pose {
        pnm_core::Pose {
            twist: self.twist,
            rise: self.rise,
        }
    }

    /// The curvature over a view, `rows` of `columns` from the lower left corner, from -1 to 1 (see
    /// `Construction::riemann_tint`).
    pub fn riemann_tint(&self, view: &[f64], columns: usize, rows: usize) -> Vec<f64> {
        let [x0, y0, x1, y1] = *view else {
            return Vec::new();
        };
        self.construction.riemann_tint(
            Vec2::new(x0, y0),
            Vec2::new(x1, y1),
            columns.min(512),
            rows.min(512),
        )
    }

    /// Gives the potter's wheel one of the outlines to begin with: `"cone"`, `"bowl"`, `"bell"`, `"vase"` or `"horn"`. It belongs
    /// to one undo step with the sizes given before and after.
    pub fn set_outline(&mut self, name: &str) -> Result<(), JsValue> {
        self.end_turn();
        self.history
            .set_outline(&mut self.construction, name)
            .map_err(js_error)
    }

    /// Which of those the outline is; empty when it has been shaped by hand.
    pub fn outline_name(&self) -> String {
        self.construction.outline_name().unwrap_or_default().into()
    }

    /// The outline of the potter's wheel in units of the picture in space, `r` from the axis and `z` up: how many points the curve
    /// has, then `r, z` of each, then `r, z, kind` of each place it can be taken hold of, as in [`Self::shape_handles`].
    pub fn outline(&self) -> Vec<f64> {
        let Some((curve, handles)) = self.construction.outline() else {
            return Vec::new();
        };
        let points = curve.iter().flat_map(|p| [p.x, p.y]);
        let places = handles
            .iter()
            .flat_map(|h| [h.at.x, h.at.y, h.kind as u8 as f64]);
        std::iter::once(curve.len() as f64)
            .chain(points)
            .chain(places)
            .collect()
    }

    /// Drags one of those places to `(r, z)`; returns where it is then, empty when there is none.
    pub fn drag_outline(&mut self, handle: u32, r: f64, z: f64) -> Vec<f64> {
        self.end_turn();
        self.history
            .drag_outline(&mut self.construction, handle as usize, Vec2::new(r, z))
            .map_or_else(Vec::new, |at| vec![at.x, at.y])
    }

    /// The `(r, z)` under a ray of the 3D view, in the plane through the axis that faces it; empty when it looks along the axis.
    pub fn outline_under(&self, ray: &[f64]) -> Vec<f64> {
        let [ox, oy, oz, dx, dy, dz] = *ray else {
            return Vec::new();
        };
        let (origin, direction) = (
            pnm_core::space::Vec3::new(ox, oy, oz),
            pnm_core::space::Vec3::new(dx, dy, dz),
        );
        self.construction
            .outline_under(origin, direction)
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    /// `[kind, size, twist, rise, ...]` of the curved surface of the 3D view, then the nodes of its outline; empty when there is none.
    pub fn surface_state(&self) -> Vec<f64> {
        let mut state = self.construction.ask_plane("flat", &[]);
        if state.is_empty() {
            return self.construction.curved_surface_state(self.pose());
        }
        state.push(self.rise);
        state
    }

    /// The curved surface of the 3D view as places in rows, to fill it with colour (see
    /// `Construction::curved_surface_mesh`).
    pub fn surface_mesh(&self) -> Vec<f64> {
        if self.construction.has_own_plane() {
            return self.construction.plane_skin(self.rise);
        }
        self.construction.curved_surface_mesh(self.pose())
    }

    /// Gives black holes another mass; one drag of the slider is one undo step.
    pub fn set_masses(&mut self, holes: Vec<u32>, mass: f64) -> Result<(), JsValue> {
        self.end_turn();
        let holes: Vec<ObjectId> = holes.into_iter().map(ObjectId).collect();
        self.history
            .set_masses(&mut self.construction, &holes, mass)
            .map_err(js_error)
    }

    /// Each black hole as `[id, count, x, y, mass, x0, y0, ...]`: the line round which light circles it for ever
    /// follows the mass, and `count` numbers follow `count` itself.
    pub fn riemann_holes(&self) -> Vec<f64> {
        packed(self.construction.riemann_holes())
    }

    /// How far each line goes round each hole, as `[id, count, turn, ...]` (see `Construction::riemann_sides`).
    pub fn riemann_sides(&self) -> Vec<f64> {
        packed(self.construction.riemann_sides())
    }

    /// The grid of rays of light in view (see `Construction::riemann_grid`).
    pub fn riemann_grid(
        &self,
        view: &[f64],
        step: f64,
        pixels_per_unit: f64,
    ) -> Result<Vec<f64>, JsValue> {
        let (min, max) = corners(view)?;
        Ok(self
            .construction
            .riemann_grid(min, max, step, pixels_per_unit))
    }

    /// The `segment`, `ray`, `line` or `circle` from `(ax, ay)` through `(bx, by)`, before it is made.
    pub fn riemann_preview(
        &self,
        ax: f64,
        ay: f64,
        bx: f64,
        by: f64,
        kind: &str,
        pixels_per_unit: f64,
    ) -> Vec<f64> {
        let (a, b) = (Vec2::new(ax, ay), Vec2::new(bx, by));
        self.construction
            .riemann_preview(a, b, kind, pixels_per_unit)
    }

    /// Adds objects that only inversive geometry has, given as a JSON list of their kinds, in one undo step; a flow takes the
    /// place of the one there is. Returns their IDs.
    pub fn add_inversive(&mut self, kinds_json: &str) -> Result<Vec<u32>, JsValue> {
        let kinds = ObjectKind::list_from_json(kinds_json).map_err(js_error)?;
        let made = self
            .history
            .add_inversive(&mut self.construction, kinds)
            .map_err(js_error)?;
        Ok(made.into_iter().map(|id| id.0).collect())
    }

    /// A flow between two new points of the picture, for a plane that has none (see `History::place_flow`).
    pub fn place_flow(&mut self, ax: f64, ay: f64, bx: f64, by: f64) -> Result<u32, JsValue> {
        let (from, to) = (self.pointed(ax, ay), self.pointed(bx, by));
        self.history
            .place_flow(&mut self.construction, from, to)
            .map(|id| id.0)
            .map_err(js_error)
    }

    /// The numbers of the circles that touch three circles or points (see `Construction::touching_circles`).
    pub fn touching_circles(&self, to: &[u32]) -> Vec<u8> {
        let to: Vec<ObjectId> = to.iter().map(|id| oid(*id)).collect();
        self.construction.touching_circles(&to)
    }

    /// Sets how many circles a chain has and the angle of the first, or how deep a packing goes; one drag of the slider is
    /// one undo step.
    pub fn set_circle_count(&mut self, id: u32, number: u8, start: f64) -> Result<(), JsValue> {
        self.history
            .set_circle_count(&mut self.construction, oid(id), number, start)
            .map_err(js_error)
    }

    /// Moves the picture of an inversive plane along its flow, to `flow` in `[-1, 1]`, as a `"turn"`, `"spiral"` or
    /// `"stretch"`. The document does not change.
    pub fn set_flow(&mut self, flow: f64, kind: &str) -> Result<(), JsValue> {
        let kind = match kind {
            "turn" => FlowKind::Turn,
            "spiral" => FlowKind::Spiral,
            "stretch" => FlowKind::Stretch,
            _ => return Err(JsValue::from_str("unknown flow")),
        };
        self.motion_base = None;
        let motion = self.construction.geometry.motion.unwrap_or_default();
        self.construction
            .set_motion(MotionConfig {
                flow,
                kind,
                ..motion
            })
            .map_err(js_error)
    }

    /// Turns the Riemann sphere so that what is under one direction from its centre comes under another, both `[x, y, z]`.
    pub fn drag_ball(&mut self, from: &[f64], to: &[f64]) -> Result<(), JsValue> {
        let place = |p: &[f64]| match p {
            [x, y, z] => Ok(pnm_core::space::Vec3::new(*x, *y, *z)),
            _ => Err(JsValue::from_str("a direction has three numbers")),
        };
        self.motion_base = None;
        let motion = self.construction.geometry.motion.unwrap_or_default();
        self.construction
            .set_motion(motion.dragged(place(from)?, place(to)?))
            .map_err(js_error)
    }

    /// Shows the picture `share` of the way from where it is moved to now back to where nothing is moved; at 1 it stays there.
    pub fn settle_motion(&mut self, share: f64) -> Result<(), JsValue> {
        let now = self.construction.geometry.motion.unwrap_or_default();
        let base = *self.motion_base.get_or_insert(now);
        if share >= 1.0 {
            self.motion_base = None;
        }
        self.construction
            .set_motion(base.settled(share.clamp(0.0, 1.0)))
            .map_err(js_error)
    }

    /// How many units of distance one unit of the picture is worth in view (see `Construction::metric_density`).
    pub fn metric_density(&self, view: &[f64]) -> Result<f64, JsValue> {
        let (min, max) = corners(view)?;
        Ok(self.construction.metric_density(min, max))
    }

    /// The circles at equal steps about the point `about`, or the middle, of a normed plane or a Hilbert geometry (see
    /// `Construction::metric_rings`).
    pub fn metric_rings(
        &self,
        about: Option<u32>,
        view: &[f64],
        step: f64,
        finer: f64,
        pixels_per_unit: f64,
        share: f64,
    ) -> Result<Vec<f64>, JsValue> {
        let ruling = ruling(view, step, finer, pixels_per_unit)?;
        Ok(self
            .construction
            .metric_rings(about.map(oid), &ruling, share))
    }

    /// The net of a Hilbert geometry (see `Construction::metric_grid`).
    pub fn metric_grid(
        &self,
        view: &[f64],
        step: f64,
        finer: f64,
        pixels_per_unit: f64,
    ) -> Result<Vec<f64>, JsValue> {
        let ruling = ruling(view, step, finer, pixels_per_unit)?;
        Ok(self.construction.metric_grid(&ruling))
    }

    /// The grid of an inversive plane in view (see `Construction::inversive_grid`).
    pub fn inversive_grid(
        &self,
        view: &[f64],
        step: f64,
        pixels_per_unit: f64,
    ) -> Result<Vec<f64>, JsValue> {
        let (min, max) = corners(view)?;
        Ok(self
            .construction
            .inversive_grid(min, max, step, pixels_per_unit))
    }

    /// A `line`, `segment`, `ray` or `circle` before it is made, through two places `[x, y, ...]` of the picture, or the circle
    /// through three. A NaN place is infinity.
    pub fn inversive_preview(&self, places: &[f64], kind: &str, pixels_per_unit: f64) -> Vec<f64> {
        let places: Vec<Vec2> = places
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| self.pointed(p[0], p[1]))
            .collect();
        self.construction
            .inversive_preview(&places, kind, self.view().motion(), pixels_per_unit)
    }

    /// Where the points at infinity are marked on the edge of the part of the picture that is shown, as `[id, x, y, ...]` (see
    /// `Construction::rim_points`).
    pub fn rim_points(&self, view: &[f64]) -> Result<Vec<f64>, JsValue> {
        let (min, max) = corners(view)?;
        Ok(self
            .construction
            .rim_points(self.view().motion(), min, max)
            .into_iter()
            .flat_map(|(id, p)| [f64::from(id.0), p.x, p.y])
            .collect())
    }

    /// Every cross-ratio of an inversive plane that is defined, a complex number, as `[id, real, imaginary, ...]`.
    pub fn cross_ratios(&self) -> Vec<f64> {
        let ratio = |o: &pnm_core::GeometryObject| {
            let value = self.construction.cross_ratio(o.id)?;
            Some([f64::from(o.id.0), value.x, value.y])
        };
        self.construction
            .objects()
            .iter()
            .filter_map(ratio)
            .flatten()
            .collect()
    }

    /// The edge of a Hilbert geometry's domain as a closed polyline `[x0, y0, ...]`; empty for any other.
    pub fn metric_boundary(&self) -> Vec<f64> {
        self.construction.metric_boundary()
    }

    /// Where the shape of a normed plane or of a Hilbert geometry can be taken hold of, as `[x, y, kind, ...]`: 0 a corner,
    /// 1 the middle of a side, 2 the place that says what `p` is. The unit circle is the one drawn about `(cx, cy)` with the
    /// radius `r`; a domain is where it is, for `(0, 0)` and 1.
    pub fn shape_handles(&self, cx: f64, cy: f64, r: f64) -> Vec<f64> {
        self.construction
            .shape_handles()
            .into_iter()
            .flat_map(|h| [cx + r * h.at.x, cy + r * h.at.y, h.kind as u8 as f64])
            .collect()
    }

    /// Drags one of those handles to `(x, y)` (see `History::drag_shape`); returns where it is then, empty when there is no
    /// such handle.
    pub fn drag_shape(
        &mut self,
        handle: u32,
        cx: f64,
        cy: f64,
        r: f64,
        x: f64,
        y: f64,
    ) -> Vec<f64> {
        self.end_turn();
        let to = Vec2::new((x - cx) / r, (y - cy) / r);
        self.history
            .drag_shape(&mut self.construction, handle as usize, to)
            .map(|at| vec![cx + r * at.x, cy + r * at.y])
            .unwrap_or_default()
    }

    /// The unit circle of a normed plane drawn about `(cx, cy)` with the radius `r`, closed: `[x0, y0, ...]`.
    pub fn unit_circle(&self, cx: f64, cy: f64, r: f64, pixels_per_unit: f64) -> Vec<f64> {
        let gauge = self.construction.geometry.gauge.and_then(|g| g.gauge());
        gauge.map_or_else(Vec::new, |gauge| {
            gauge
                .outline(r * pixels_per_unit, 0.25)
                .into_iter()
                .flat_map(|p| [cx + r * p.x, cy + r * p.y])
                .collect()
        })
    }

    /// The circle of a normed plane or Hilbert geometry with centre `(cx, cy)` through `(x, y)`, as a closed
    /// polyline `[x0, y0, ...]`; empty where there is none.
    pub fn metric_circle_preview(
        &self,
        cx: f64,
        cy: f64,
        x: f64,
        y: f64,
        pixels_per_unit: f64,
    ) -> Vec<f64> {
        self.construction
            .metric_circle_preview(Vec2::new(cx, cy), Vec2::new(x, y), pixels_per_unit)
    }

    /// The points of a Hilbert geometry outside its domain, where they have no metric.
    pub fn metric_outside(&self) -> Vec<u32> {
        self.construction
            .metric_outside()
            .into_iter()
            .map(|id| id.0)
            .collect()
    }

    /// `[k1, k2]` of a Cayley–Klein document; empty for any other.
    pub fn signature(&self) -> Vec<f64> {
        self.construction
            .signature()
            .map_or_else(Vec::new, |s| vec![s.k1, s.k2])
    }

    /// The absolute of a Cayley–Klein plane as a polyline `[x0, y0, ...]`, NaN between two pieces; empty
    /// when it has no real point in the chart.
    pub fn ck_absolute(&self, pixels_per_unit: f64) -> Vec<f64> {
        self.construction.ck_absolute(self.view(), pixels_per_unit)
    }

    /// The square grid of a Cayley–Klein chart in the picture that keeps angles, as far as `reach` from its middle:
    /// `[x0, y0, ...]`, a NaN and 0 or 1 before each line, 1 for every other one. Empty in the chart itself.
    pub fn ck_grid(&self, step: f64, reach: f64, pixels_per_unit: f64) -> Vec<f64> {
        self.construction
            .ck_grid(self.view(), step, reach, pixels_per_unit, 5.0)
    }

    /// How far the two axes of a Cayley–Klein plane reach from the origin in the model shown, `[x, y]`.
    pub fn ck_axis_ends(&self) -> Vec<f64> {
        let far = pnm_core::MAX_ABS_COORDINATE;
        let ends = [Vec2::new(far, 0.0), Vec2::new(0.0, far)];
        ends.map(|p| self.view().point(p).length()).to_vec()
    }

    /// The circle of a Cayley–Klein plane with centre `(cx, cy)` through `(x, y)` as a polyline `[x0, y0, ...]`,
    /// NaN between two pieces; empty where there is none.
    pub fn ck_circle_preview(
        &self,
        cx: f64,
        cy: f64,
        x: f64,
        y: f64,
        pixels_per_unit: f64,
    ) -> Vec<f64> {
        self.construction.ck_circle_preview(
            self.pointed(cx, cy),
            self.pointed(x, y),
            self.view(),
            pixels_per_unit,
        )
    }

    /// The two light directions `[x0, y0, x1, y1]` at `(x, y)` in a Cayley–Klein spacetime; empty where
    /// there are none.
    pub fn ck_light(&self, x: f64, y: f64) -> Vec<f64> {
        self.construction
            .ck_light(self.pointed(x, y), self.view())
            .map_or_else(Vec::new, |[a, b]| vec![a.x, a.y, b.x, b.y])
    }

    /// The points of a Cayley–Klein document outside its absolute, where they have no metric.
    pub fn ck_outside(&self) -> Vec<u32> {
        self.construction
            .ck_outside()
            .into_iter()
            .map(|id| id.0)
            .collect()
    }

    /// The radius of the boundary (negative curvature) or of the equator (positive); `undefined` when flat
    /// or when the curvature is not chosen.
    pub fn curvature_rim(&self) -> Option<f64> {
        self.construction.curvature_rim()
    }

    /// The bent grid of a plane of chosen curvature out to `extent` from the origin, flat:
    /// `[count, strength, x0, y0, ..., count, strength, ...]`.
    pub fn curvature_grid(&self, extent: f64, pixels_per_unit: f64) -> Vec<f64> {
        let mut out = Vec::new();
        for (strength, run) in self
            .construction
            .kappa_grid(self.view(), extent, pixels_per_unit)
        {
            out.push((run.len() / 2) as f64);
            out.push(strength);
            out.extend(run);
        }
        out
    }

    /// The polar grid of the same plane, in the form of [`Self::curvature_grid`]:
    /// `[count, strength, x0, y0, ..., count, strength, ...]`.
    pub fn curvature_polar_grid(&self, extent: f64, pixels_per_unit: f64) -> Vec<f64> {
        let mut out = Vec::new();
        for (strength, run) in
            self.construction
                .kappa_polar_grid(self.view(), extent, pixels_per_unit)
        {
            out.push((run.len() / 2) as f64);
            out.push(strength);
            out.extend(run);
        }
        out
    }

    /// Lines, segments and polygon outlines of a hyperbolic or spherical document as polylines, flat:
    /// `[id, count, x0, y0, x1, y1, ..., id, count, ...]`. `pixels_per_unit` is the screen
    /// scale; the polyline stays within `tolerance_px` of the true geodesic.
    pub fn hyperbolic_curves(&mut self, pixels_per_unit: f64, tolerance_px: f64) -> Vec<f64> {
        let curves = self
            .construction
            .view_curves(self.view(), pixels_per_unit, tolerance_px);
        let mut out = Vec::new();
        for (id, points) in &curves {
            out.push(f64::from(id.0));
            out.push((points.len() / 2) as f64);
            out.extend(points);
        }
        self.drawn = curves;
        out
    }

    /// Where the names of curves stand in a picture of the rectangle `frame` (`[x0, y0, x1, y1]`). `wanted` is `[id, half
    /// width, half height, along, away, ...]`: the size of each name and how far it was moved, in pixels. The answer is `[id, x, y,
    /// along, side, ...]`: the middle of the name, the direction of the curve beside it in radians, and 1 if it stands to the
    /// left of the curve or -1. A curve that is not seen has none. Where lines are not straight, the curves are those of the
    /// last [`Self::hyperbolic_curves`].
    pub fn curve_places(&self, frame: &[f64], pixels_per_unit: f64, wanted: &[f64]) -> Vec<f64> {
        let Some(drawn) = self.picture(frame, pixels_per_unit) else {
            return Vec::new();
        };
        wanted
            .as_chunks::<5>()
            .0
            .iter()
            .filter_map(|w| {
                let place = drawn.name(oid(w[0] as u32), Vec2::new(w[1], w[2]), [w[3], w[4]])?;
                Some([w[0], place.at.x, place.at.y, place.along, place.side])
            })
            .flatten()
            .collect()
    }

    /// The strokes of the marks at the middle of lines, in the picture of [`Self::curve_places`]. `wanted` is `[id, ticks, arrows, turn,
    /// ...]`: how many there are, parts of one too while it grows, and which way the arrows point, from 1 for forth to -1 for
    /// back, or NaN for as they are to. The answer is `[id, turn, n, x1, y1, ... xn, yn, ...]`: which way they are to point, and the strokes, with NaN between two.
    pub fn curve_marks(&self, frame: &[f64], pixels_per_unit: f64, wanted: &[f64]) -> Vec<f64> {
        let Some(drawn) = self.picture(frame, pixels_per_unit) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for [id, ticks, arrows, turn] in wanted.as_chunks::<4>().0 {
            let marks = drawn.marks(
                oid(*id as u32),
                *ticks,
                *arrows,
                (!turn.is_nan()).then_some(*turn),
            );
            let Some((usual, strokes)) = marks else {
                continue;
            };
            let points = strokes.join(&Vec2::new(f64::NAN, f64::NAN));
            out.extend([*id, usual, points.len() as f64]);
            out.extend(points.iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }

    /// Where the names of [`Self::space_names`] stand in the rectangle `frame` (`[x0, y0, x1, y1]`) of the screen, in pixels, y up. `lines` is
    /// `[id, half width, half height, along, away, middle, x inside, y inside, n, x1, y1, ... xn, yn, ...]`, each line as it is seen,
    /// and the answer is that of [`Self::curve_places`].
    pub fn names_beside(&self, frame: &[f64], lines: &[f64]) -> Vec<f64> {
        let [x0, y0, x1, y1] = *frame else {
            return Vec::new();
        };
        let frame = (Vec2::new(x0, y0), Vec2::new(x1, y1));
        let (mut rest, mut out) = (lines, Vec::new());
        while let [id, w, h, forth, away, middle, x, y, n, points @ ..] = rest {
            let Some((flat, next)) = points.split_at_checked(2 * *n as usize) else {
                break;
            };
            rest = next;
            let run = flat
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| Vec2::new(p[0], p[1]))
                .collect();
            let name = pnm_core::places::Name {
                half: Vec2::new(*w, *h),
                moved: [*forth, *away],
                middle: *middle != 0.0,
                inside: Some(Vec2::new(*x, *y)).filter(|p| p.is_finite()),
            };
            if let Some(place) = name.beside(&[run], frame, 1.0) {
                out.extend([*id, place.at.x, place.at.y, place.along, place.side]);
            }
        }
        out
    }

    /// The names that stand beside lines in the 3D view, as JSON.
    pub fn space_names(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.space_names()).map_err(js_error)
    }

    /// Shows or hides the names of curves on the figure. One without a name gets the next free letter.
    pub fn show_names(&mut self, ids: Vec<u32>, shown: bool) -> Result<(), JsValue> {
        for id in ids.into_iter().map(oid) {
            self.history
                .record_edit(&mut self.construction, id, |c| c.show_name(id, shown))
                .map_err(js_error)?;
        }
        Ok(())
    }

    /// Every angle as `[id, vertex_x, vertex_y, first, sweep, size, right, ...]`:
    /// the first arm leaves at `first` radians and the arc opens counter-clockwise by `sweep` radians; `size`
    /// is what the angle measures, which differs from `sweep` in a model that bends angles; `right` is 1 for a right
    /// angle and 0 for any other.
    pub fn hyperbolic_angles(&self) -> Vec<f64> {
        self.construction
            .view_angles(self.view())
            .into_iter()
            .flat_map(|(id, vertex, first, sweep, size)| {
                let right = f64::from(self.construction.is_right_angle(size));
                [
                    f64::from(id.0),
                    vertex.x,
                    vertex.y,
                    first,
                    sweep,
                    size,
                    right,
                ]
            })
            .collect()
    }

    /// Polyline `[x0, y0, x1, y1, ...]` of the hyperbolic `line`, `segment` or `ray` through two loose
    /// points `[x0, y0, x1, y1]`, for the rubber band; empty when it cannot be drawn.
    pub fn hyperbolic_preview(
        &self,
        ends: &[f64],
        kind: &str,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<f64> {
        let [x0, y0, x1, y1] = *ends else {
            return Vec::new();
        };
        let (a, b) = (self.pointed(x0, y0), self.pointed(x1, y1));
        if self.construction.geometry.family == GeometryFamily::Projective {
            return Construction::projective_disk_preview(a, b);
        }
        if self.construction.is_ck() {
            let view = self.view();
            return self
                .construction
                .ck_straight_preview(kind, a, b, view, pixels_per_unit);
        }
        if self.construction.geometry.family == GeometryFamily::Elliptic {
            let segment = kind == "segment";
            let outline =
                Construction::elliptic_preview(a, b, segment, pixels_per_unit, tolerance_px);
            let view = self.view();
            return view.marked_outline(&outline, pixels_per_unit, tolerance_px);
        }
        // Outlines are made as fine as the view magnifies them.
        let fine = pixels_per_unit * self.view().stretch();
        let outline = if self.construction.geometry.family == GeometryFamily::Spherical {
            Construction::spherical_preview(a, b, kind, fine, tolerance_px)
        } else if kind == "ray" {
            Construction::hyperbolic_ray_preview(a, b, fine, tolerance_px)
        } else {
            Construction::hyperbolic_preview(a, b, kind == "segment", fine, tolerance_px)
        };
        self.view().outline(&outline, pixels_per_unit, tolerance_px)
    }

    /// The hyperbolic circle about the first point of `ends` `[x0, y0, x1, y1]` through the second, for the
    /// rubber band: `[cx, cy, radius]` where it is drawn as a circle, and a polyline `[x0, y0, ...]` where the
    /// model shown draws it otherwise; empty when there is no such circle.
    pub fn hyperbolic_circle_preview(&self, ends: &[f64], pixels_per_unit: f64) -> Vec<f64> {
        let [x0, y0, x1, y1] = *ends else {
            return Vec::new();
        };
        let (a, b) = (self.pointed(x0, y0), self.pointed(x1, y1));
        if self.construction.geometry.family == GeometryFamily::Elliptic {
            // A circle that reaches over the rim comes in from the other side, so it is always a polyline.
            let outline = Construction::elliptic_circle_preview(a, b, pixels_per_unit, 0.25);
            let view = self.view();
            return view.marked_outline(&outline, pixels_per_unit, 0.25);
        }
        let preview = if self.construction.geometry.family == GeometryFamily::Spherical {
            Construction::spherical_circle_preview(a, b)
        } else {
            Construction::hyperbolic_circle_preview(a, b)
        };
        let view = self.view();
        preview.map_or_else(Vec::new, |(center, radius)| {
            if view.is_plain() {
                vec![center.x, center.y, radius]
            } else {
                view.circle(center, radius, pixels_per_unit, 0.25)
            }
        })
    }

    /// A measurement (`distance`, `length`, `perimeter`, `area`, `radius` or `slope`) of the given objects.
    pub fn add_measure(&mut self, quantity: &str, targets: &[u32]) -> Result<u32, JsValue> {
        let quantity = pnm_core::measure::Quantity::parse(quantity)
            .ok_or_else(|| JsValue::from_str("unknown measurement"))?;
        let ids = targets.iter().copied().map(pnm_core::ObjectId).collect();
        self.create(|c| c.add_measure(quantity, ids))
    }

    /// Adds a region under a graph or between two, given as the kind of its object in JSON. The names in its formulas are
    /// looked up in the figure.
    pub fn add_graph_area(&mut self, kind: &str) -> Result<u32, JsValue> {
        let area = graph_area(kind)?;
        self.create(|c| c.add_graph_area(area))
    }

    /// Gives the region `id` other ends, another rule or another number: `kind` is what it becomes.
    pub fn set_graph_area(&mut self, id: u32, kind: &str) -> Result<(), JsValue> {
        let area = graph_area(kind)?;
        self.history
            .record_edit(&mut self.construction, oid(id), |c| {
                c.set_graph_area(oid(id), area)
            })
            .map_err(js_error)
    }

    /// The outlines of the region `id` in the box, which is `cols` places wide: each run of points is followed by a NaN and by
    /// what it is: 0 a piece above, 1 a piece below, 2 and 3 the same for the strips of a sum, 4 the line at an end, 5 the
    /// points whose heights the strips have. Nothing while the region has no ends or strips.
    pub fn graph_area(
        &self,
        id: u32,
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
        cols: u32,
    ) -> Option<Vec<f64>> {
        let frame = (Vec2::new(x_min, y_min), Vec2::new(x_max, y_max));
        let drawn = (self.construction).graph_area(oid(id), frame, cols as usize)?;
        let strip = if drawn.strips { 2.0 } else { 0.0 };
        let mut flat = Vec::new();
        for (below, ring) in &drawn.pieces {
            flat.extend(ring.iter().flat_map(|p| [p.x, p.y]));
            flat.extend([f64::NAN, strip + f64::from(u8::from(*below))]);
        }
        for end in &drawn.ends {
            flat.extend(end.iter().flat_map(|p| [p.x, p.y]));
            flat.extend([f64::NAN, 4.0]);
        }
        if !drawn.chosen.is_empty() {
            flat.extend(drawn.chosen.iter().flat_map(|p| [p.x, p.y]));
            flat.extend([f64::NAN, 5.0]);
        }
        Some(flat)
    }

    /// Two opposite corners `[x, y, x, y]` of what a view should show of the region `id`.
    pub fn graph_area_frame(&self, id: u32) -> Option<Vec<f64>> {
        let corners = self.construction.graph_area_frame(oid(id))?;
        Some(corners.iter().flat_map(|p| [p.x, p.y]).collect())
    }

    /// Why the region `id` has no number now.
    pub fn graph_area_problem(&self, id: u32) -> Option<String> {
        self.construction.graph_area_problem(oid(id))
    }

    /// What is written before the number of a measurement: `d`, or `u·v` for a dot product; for a region which number it is.
    pub fn measure_name(&self, id: u32) -> String {
        self.construction.measure_name(oid(id))
    }

    /// Whether a figure of this geometry can be tried in other positions.
    pub fn can_try(&self) -> bool {
        self.construction.can_try()
    }

    /// What held in many positions of the figure and not by how it is made: `[{ relation, objects }]`, with `line`, `point` or
    /// `circle` for what the objects have in common.
    pub fn always_true(&self) -> Result<String, JsValue> {
        let found = self.construction.always_true().unwrap_or_default();
        serde_json::to_string(&found).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// The regions of places nearest to some points, or with `links` lines between those whose regions touch.
    pub fn add_nearest(&mut self, points: Vec<u32>, links: bool) -> Result<u32, JsValue> {
        let ids: Vec<_> = points.into_iter().map(oid).collect();
        self.create(|c| c.add_nearest(ids, links))
    }

    /// Every diagram of nearest places: `id, cells, [point, x, y, n, [x, y] * n] * cells, runs, [n, [x, y] * n] * runs`.
    pub fn nearest_regions(&self) -> Vec<f64> {
        let flat = |run: &[pnm_core::Vec2], out: &mut Vec<f64>| {
            out.push(run.len() as f64);
            out.extend(run.iter().flat_map(|p| [p.x, p.y]));
        };
        let mut out = Vec::new();
        for (id, regions) in self.construction.nearest_regions(self.view()) {
            out.extend([f64::from(id.0), regions.cells.len() as f64]);
            for (point, at, ring) in &regions.cells {
                out.extend([f64::from(point.0), at.x, at.y]);
                flat(ring, &mut out);
            }
            out.push(regions.runs.len() as f64);
            regions.runs.iter().for_each(|run| flat(run, &mut out));
        }
        out
    }

    /// Every arrow carried round a polygon, per measurement: `id, n, [x, y, dx, dy] * n`, where it is on its way and where
    /// it points.
    pub fn carried_arrows(&self) -> Vec<f64> {
        self.construction
            .carried_arrows(self.view())
            .into_iter()
            .flat_map(|(id, arrows)| {
                [f64::from(id.0), (arrows.len() / 4) as f64]
                    .into_iter()
                    .chain(arrows)
            })
            .collect()
    }

    /// Every measurement as a flat list, per measurement: `id, value, x, y, n, [x, y] * n, m0, [x, y] * m0, m1, [x, y] * m1`.
    /// The value is NaN when currently undefined and `(x, y)` is where its label belongs. `n` is the
    /// number of points of its dimension line (0 when it has none), followed by the two gauge lines
    /// that join the ends of the measured segment to it. `pixels_per_unit` is the view scale.
    pub fn measurements(&self, pixels_per_unit: f64) -> Vec<f64> {
        let mut flat = Vec::new();
        for m in self
            .construction
            .view_measurements(self.view(), pixels_per_unit)
        {
            flat.extend([
                f64::from(m.id.0),
                m.value.unwrap_or(f64::NAN),
                m.anchor.x,
                m.anchor.y,
            ]);
            match &m.dimension {
                None => flat.push(0.0),
                Some(dimension) => {
                    for path in std::iter::once(&dimension.line).chain(dimension.feet.iter()) {
                        flat.push(path.len() as f64);
                        for p in path {
                            flat.extend([p.x, p.y]);
                        }
                    }
                }
            }
        }
        flat
    }

    /// Start one undoable gesture before a sequence of point-move events.
    pub fn begin_action(&mut self) {
        self.history.begin_gesture();
    }

    pub fn move_point(&mut self, id: u32, x: f64, y: f64) -> Result<(), JsValue> {
        // The ends of a flow stand still in it.
        let position = if !self.show_stored && self.construction.is_flow_pole(oid(id)) {
            self.construction.pole_back(Vec2::new(x, y))
        } else if self.construction.is_text(oid(id)) {
            self.text_pointed(x, y)
        } else {
            self.pointed(x, y)
        };
        if let Some(paper) = self.construction.paper_with_corner(oid(id), position) {
            return self
                .history
                .set_paper(&mut self.construction, paper)
                .map_err(js_error);
        }
        self.history
            .move_point(&mut self.construction, pnm_core::ObjectId(id), position)
            .map_err(js_error)
    }

    /// `[moving, staying]`: how many free objects move when `ids` are moved as one, and how many of theirs are
    /// pinned or on a locked layer.
    pub fn movable(&self, ids: Vec<u32>) -> Vec<u32> {
        let ids: Vec<_> = ids.into_iter().map(oid).collect();
        let (moving, held) = self.construction.movable(&ids);
        vec![moving.len() as u32, held as u32]
    }

    /// Moves `ids` as one, by `(dx, dy)` from where the drag began (see `begin_action`).
    pub fn move_many(&mut self, ids: Vec<u32>, dx: f64, dy: f64) -> Result<(), JsValue> {
        let ids: Vec<_> = ids.into_iter().map(oid).collect();
        self.history
            .move_many(&mut self.construction, &ids, Vec2::new(dx, dy))
            .map_err(js_error)
    }

    /// Copies objects with what they are built from, shifted by `(dx, dy)`; returns the copies.
    pub fn duplicate(&mut self, ids: Vec<u32>, dx: f64, dy: f64) -> Result<Vec<u32>, JsValue> {
        let ids: Vec<_> = ids.into_iter().map(pnm_core::ObjectId).collect();
        self.history
            .record_duplicate(&mut self.construction, &ids, Vec2::new(dx, dy))
            .map(|copies| copies.into_iter().map(|id| id.0).collect())
            .map_err(js_error)
    }

    /// Hides and locks a drawing layer (not an undo step: it changes no object).
    pub fn set_layer_state(
        &mut self,
        layer: u8,
        hidden: bool,
        locked: bool,
    ) -> Result<(), JsValue> {
        self.construction
            .set_layer_state(layer, hidden, locked)
            .map_err(js_error)
    }

    /// A text whose lower left corner is at `(x, y)`.
    pub fn add_text(&mut self, content: &str, x: f64, y: f64) -> Result<u32, JsValue> {
        let position = self.text_pointed(x, y);
        self.create(|c| c.add_text(content, position, None))
    }

    pub fn set_text(&mut self, id: u32, content: &str) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| {
                c.set_text(oid(id), content)
            })
            .map_err(js_error)
    }

    /// A text with formulas as plain words.
    pub fn plain_text(&self, text: &str) -> String {
        pnm_core::tex::plain_text(text)
    }

    /// Each of `texts` in the letters of the TrueType file `font`, as SVG path data in sizes of the letters; `?` where the
    /// font does not have them all.
    pub fn letter_outlines(
        &self,
        font: Vec<u8>,
        texts: Vec<String>,
    ) -> Result<Vec<String>, JsValue> {
        let font = pnm_core::pdf_font::TrueType::parse(font).map_err(|e| JsValue::from_str(&e))?;
        Ok(texts
            .iter()
            .map(|text| font.written(text).unwrap_or_else(|| "?".into()))
            .collect())
    }

    /// What each text with values in it says now, as JSON `[[id, shown, problem, space], ...]`; `problem` says why there is a
    /// `?` in it, or is null, and `space` whether it writes a value of something in space.
    pub fn live_texts(&self) -> Result<String, JsValue> {
        let texts: Vec<_> = self
            .construction
            .live_texts()
            .into_iter()
            .map(|(id, text)| (id.0, text.shown, text.problem, text.space))
            .collect();
        serde_json::to_string(&texts).map_err(js_error)
    }

    /// The lower left corner of each text, as flat `[id, x, y, ...]`.
    pub fn text_positions(&self) -> Vec<f64> {
        self.construction
            .text_positions()
            .into_iter()
            .map(|(id, p)| (id, self.view().text_place(p)))
            .flat_map(|(id, p)| [f64::from(id.0), p.x, p.y])
            .collect()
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

    /// Makes exports show the presentation frame at `time_ms`; a negative value restores the whole document. `unseen` are the
    /// creases of a sheet of paper that the page has hidden, when it hides them.
    pub fn set_export_time(&mut self, time_ms: f64, unseen: Option<Vec<u32>>) {
        self.export_time = (time_ms >= 0.0).then_some(time_ms as u32);
        self.export_unseen = unseen.map(|ids| ids.into_iter().map(oid).collect());
    }

    /// `format` is `svg` or `tikz`; `theme` is `print`, `universe` or `manim`. Paper that is folded is drawn as it lies.
    /// `typeset` holds the texts with formulas as the page has laid them out (JSON of `pnm_core::typeset::Typeset`);
    /// without it they are read as plain words.
    pub fn export_text(
        &self,
        format: &str,
        theme: &str,
        grid: bool,
        axes: bool,
        labels: bool,
        typeset: Option<String>,
    ) -> Result<String, JsValue> {
        let mut options = export_options(theme, grid, axes, labels, typeset)?;
        options.folded = self.folded_paper();
        options.arrows = self.arrows;
        match format {
            "svg" => pnm_core::export::to_svg(&self.export_source(), &options),
            "tikz" => pnm_core::export::to_tikz(&self.export_source(), &options),
            other => return Err(js_error(format!("unknown text export format {other}"))),
        }
        .map_err(js_error)
    }

    /// `face` is `helvetica`, `times` or `courier`.
    pub fn export_pdf(
        &self,
        theme: &str,
        grid: bool,
        axes: bool,
        labels: bool,
        face: &str,
        typeset: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let mut options = export_options(theme, grid, axes, labels, typeset)?;
        options.face = pdf_face(face);
        options.folded = self.folded_paper();
        options.arrows = self.arrows;
        pnm_core::export::to_pdf(&self.export_source(), &options).map_err(js_error)
    }

    /// A PDF whose labels use the given TrueType font file, embedded in the document.
    pub fn export_pdf_with_font(
        &self,
        theme: &str,
        grid: bool,
        axes: bool,
        labels: bool,
        font: Vec<u8>,
        typeset: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let font = pnm_core::pdf_font::TrueType::parse(font).map_err(|e| JsValue::from_str(&e))?;
        let mut options = export_options(theme, grid, axes, labels, typeset)?;
        options.folded = self.folded_paper();
        options.arrows = self.arrows;
        pnm_core::export::to_pdf_embedded(&self.export_source(), &options, &font).map_err(js_error)
    }

    /// The 3D view as TikZ, from what the page has drawn of it (JSON of `pnm_core::picture::Picture`).
    pub fn picture_tikz(&self, picture: &str) -> Result<String, JsValue> {
        let picture: pnm_core::picture::Picture =
            serde_json::from_str(picture).map_err(js_error)?;
        let options = export_options("print", false, false, true, None)?;
        picture.to_tikz(&options).map_err(js_error)
    }

    /// The same as PDF; `face`, `font` and `typeset` are as for a figure of the plane.
    pub fn picture_pdf(
        &self,
        picture: &str,
        face: &str,
        font: Option<Vec<u8>>,
        typeset: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let picture: pnm_core::picture::Picture =
            serde_json::from_str(picture).map_err(js_error)?;
        let mut options = export_options("print", false, false, true, typeset)?;
        options.face = pdf_face(face);
        let font = font
            .map(pnm_core::pdf_font::TrueType::parse)
            .transpose()
            .map_err(|e| JsValue::from_str(&e))?;
        picture.to_pdf(&options, font.as_ref()).map_err(js_error)
    }

    /// Replaces the document with a GeoGebra construction (`geogebra.xml` text). Returns the
    /// compatibility report as JSON; on error the current document is left untouched.
    pub fn import_geogebra(
        &mut self,
        xml: &str,
        file_name: Option<String>,
    ) -> Result<String, JsValue> {
        let imported = pnm_import::geogebra::import(xml, file_name.as_deref()).map_err(js_error)?;
        self.take_in(imported)
    }

    /// Replaces the document with the crease pattern of a FOLD file, in the same way.
    pub fn import_fold(
        &mut self,
        text: &str,
        file_name: Option<String>,
    ) -> Result<String, JsValue> {
        let imported = pnm_import::fold::import(text, file_name.as_deref()).map_err(js_error)?;
        self.take_in(imported)
    }

    /// Every defined circle as a flat `[id, cx, cy, radius, ...]` array.
    pub fn circle_geometries(&self) -> Vec<f64> {
        self.construction
            .view_circles(self.view())
            .into_iter()
            .flat_map(|(id, (center, radius))| [f64::from(id.0), center.x, center.y, radius])
            .collect()
    }

    pub fn add_point_on(&mut self, curve: u32, x: f64, y: f64) -> Result<u32, JsValue> {
        let near = self.pointed(x, y);
        self.create(|c| c.add_point_on(oid(curve), near))
    }

    pub fn add_arc(&mut self, center: u32, start: u32, end: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_arc(oid(center), oid(start), oid(end)))
    }

    pub fn add_sector(&mut self, center: u32, start: u32, end: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_sector(oid(center), oid(start), oid(end)))
    }

    pub fn add_semicircle(&mut self, a: u32, b: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_semicircle(oid(a), oid(b)))
    }

    pub fn add_ellipse(&mut self, f1: u32, f2: u32, through: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_ellipse(oid(f1), oid(f2), oid(through)))
    }

    /// The angle at `vertex`: the inner one between the rays to `a` and `b`, or the one anticlockwise from the first to the second.
    pub fn add_angle(&mut self, a: u32, vertex: u32, b: u32, inner: bool) -> Result<u32, JsValue> {
        self.create(|c| {
            let id = c.add_angle(oid(a), oid(vertex), oid(b))?;
            c.set_angle_inner(id, inner)?;
            squared(c, id)
        })
    }

    pub fn set_angle_inner(&mut self, id: u32, inner: bool) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| {
                c.set_angle_inner(oid(id), inner)
            })
            .map_err(js_error)
    }

    pub fn add_locus(&mut self, tracer: u32, mover: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_locus(oid(tracer), oid(mover)))
    }

    pub fn add_envelope(&mut self, path: u32, mover: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_envelope(oid(path), oid(mover)))
    }

    pub fn add_hyperbola(&mut self, f1: u32, f2: u32, through: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_hyperbola(oid(f1), oid(f2), oid(through)))
    }

    pub fn add_parabola(&mut self, focus: u32, directrix: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_parabola(oid(focus), oid(directrix)))
    }

    pub fn add_conic_five(&mut self, ids: Vec<u32>) -> Result<u32, JsValue> {
        let points: Vec<pnm_core::ObjectId> = ids.into_iter().map(oid).collect();
        self.create(|c| c.add_conic_through(&points))
    }

    pub fn add_conic_tangents(&mut self, ids: Vec<u32>) -> Result<u32, JsValue> {
        let lines: Vec<pnm_core::ObjectId> = ids.into_iter().map(oid).collect();
        self.create(|c| c.add_conic_touching(&lines))
    }

    pub fn add_tangent_at(&mut self, point: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_tangent_at(oid(point)))
    }

    /// Flat `[id, count, x0, y0, x1, y1, ...]` per conic outline.
    pub fn conic_geometries(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for (id, run) in self.construction.view_conics(self.view()) {
            push_run(&mut out, id, &run);
        }
        out
    }

    /// The dual of a projective figure, each part under the number of the object it is of: how many points there are, then
    /// `id, x, y` of each; how many lines of the chart, each as in [`Self::straight_geometries`]; then its curves, as in
    /// [`Self::conic_geometries`].
    pub fn projective_dual(&self) -> Vec<f64> {
        let dual = self.construction.projective_dual();
        let mut out = vec![dual.points.len() as f64];
        out.extend(
            dual.points
                .iter()
                .flat_map(|(id, p)| [f64::from(id.0), p.x, p.y]),
        );
        out.push(dual.straights.len() as f64);
        out.extend(flat_straights(dual.straights));
        for (id, run) in &dual.curves {
            push_run(&mut out, *id, run);
        }
        out
    }

    /// Whether the 3D view shows the dual of a projective figure too.
    pub fn set_dual(&mut self, on: bool) {
        self.dual = on;
    }

    /// A regular polygon on the side `a` to `b` with `sides` sides.
    pub fn add_regular_polygon(&mut self, a: u32, b: u32, sides: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_regular_polygon(oid(a), oid(b), sides))
    }

    pub fn add_compass(&mut self, center: u32, a: u32, b: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_compass(oid(center), oid(a), oid(b)))
    }

    pub fn add_function(&mut self, expression: &str) -> Result<u32, JsValue> {
        self.create(|c| c.add_function(expression))
    }

    /// A function `y = f(x)`, an equation of a curve such as `x^2 + y^2 = 1`, or a system of inequalities such as
    /// `x >= 0, x + 2y < 4`: one object for each, in one undo step. Returns the last.
    pub fn add_formula(&mut self, text: &str) -> Result<u32, JsValue> {
        self.create_many(|c| c.add_formula(text))
    }

    /// Gives a point that was made by its coordinates other ones; both are formulas.
    pub fn set_point_at(&mut self, id: u32, x: &str, y: &str) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| {
                c.set_point_at(oid(id), x, y)
            })
            .map_err(js_error)
    }

    /// The curve of an equation, or the border of an inequality, inside the box: flat `[x, y, ...]`, with a NaN pair
    /// between two pieces.
    #[allow(clippy::too_many_arguments)]
    pub fn implicit_runs(
        &self,
        id: u32,
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
        cols: u32,
        rows: u32,
    ) -> Result<Vec<f64>, JsValue> {
        let frame = (Vec2::new(x_min, y_min), Vec2::new(x_max, y_max));
        self.construction
            .implicit_runs(oid(id), frame, (cols as usize, rows as usize))
            .map(flat_runs)
            .map_err(js_error)
    }

    /// The equations and inequalities that name something which is not defined now: they have no curve.
    pub fn undefined_equations(&self) -> Vec<u32> {
        let ids = self.construction.undefined_equations();
        ids.into_iter().map(|id| id.0).collect()
    }

    /// What the inequalities `ids` have in common inside the box, as closed outlines in the form of `implicit_runs`.
    #[allow(clippy::too_many_arguments)]
    pub fn region(
        &self,
        ids: Vec<u32>,
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
        cols: u32,
        rows: u32,
    ) -> Result<Vec<f64>, JsValue> {
        let ids: Vec<_> = ids.into_iter().map(oid).collect();
        let frame = (Vec2::new(x_min, y_min), Vec2::new(x_max, y_max));
        self.construction
            .region(&ids, frame, (cols as usize, rows as usize))
            .map(flat_runs)
            .map_err(js_error)
    }

    /// The texture of what the inequalities `ids` have in common, with strokes `gap` apart: the middles of the crosses
    /// on what is left out, a NaN pair, then the strokes of the hatching in the form of `implicit_runs`.
    #[allow(clippy::too_many_arguments)]
    pub fn region_texture(
        &self,
        ids: Vec<u32>,
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
        cols: u32,
        rows: u32,
        gap: f64,
    ) -> Result<Vec<f64>, JsValue> {
        let ids: Vec<_> = ids.into_iter().map(oid).collect();
        let frame = (Vec2::new(x_min, y_min), Vec2::new(x_max, y_max));
        let texture = self
            .construction
            .region_texture(&ids, frame, (cols as usize, rows as usize), gap)
            .map_err(js_error)?;
        let mut flat = flat_runs(vec![texture.crosses]);
        flat.extend([f64::NAN, f64::NAN]);
        flat.extend(flat_runs(
            texture.hatching.into_iter().map(Vec::from).collect(),
        ));
        Ok(flat)
    }

    /// Puts a point on every corner of the common region of the shown inequalities, in which `(x, y)` must lie.
    /// Returns the new points.
    pub fn add_region_corners(&mut self, x: f64, y: f64) -> Result<Vec<u32>, JsValue> {
        self.history
            .record_many(&mut self.construction, |c| {
                c.add_region_corners(Vec2::new(x, y))
            })
            .map(|ids| ids.into_iter().map(|id| id.0).collect())
            .map_err(js_error)
    }

    /// The built-in functions and constants of the formula language, as JSON.
    pub fn function_reference(&self) -> Result<String, JsValue> {
        serde_json::to_string(&pnm_core::expr::reference()).map_err(js_error)
    }

    /// Flat `[id, cx, cy, radius, start, sweep]` per arc, sector or semicircle.
    pub fn arc_geometries(&self) -> Vec<f64> {
        self.construction
            .view_arcs(self.view())
            .into_iter()
            .flat_map(|(id, (c, r, start, sweep))| [f64::from(id.0), c.x, c.y, r, start, sweep])
            .collect()
    }

    /// Flat `[x0, y0, x1, y1, ...]`; `y` is NaN where the function is undefined.
    pub fn function_samples(
        &self,
        id: u32,
        x_min: f64,
        x_max: f64,
        count: u32,
    ) -> Result<Vec<f64>, JsValue> {
        let samples = self
            .construction
            .function_samples(oid(id), x_min, x_max, count as usize)
            .map_err(js_error)?;
        Ok(samples.into_iter().flat_map(|(x, y)| [x, y]).collect())
    }

    /// Completions for the word being typed in a formula, as JSON.
    pub fn suggest(&self, prefix: &str, limit: u32) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.suggest(prefix, limit as usize)).map_err(js_error)
    }

    /// `{"ok":true}` or `{"ok":false,"message":..,"position":..,"suggestion":..}` for a formula.
    pub fn check_expression(&self, source: &str) -> Result<String, JsValue> {
        match self.construction.check_formula(source) {
            Ok(()) => Ok("{\"ok\":true}".into()),
            Err(error) => {
                let mut value = serde_json::to_value(&error).map_err(js_error)?;
                value["ok"] = false.into();
                Ok(value.to_string())
            }
        }
    }

    pub fn parameters_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.parameters).map_err(js_error)
    }

    pub fn set_parameter(
        &mut self,
        name: &str,
        value: f64,
        min: f64,
        max: f64,
        step: Option<f64>,
    ) -> Result<(), JsValue> {
        self.construction
            .set_parameter(pnm_core::Parameter {
                name: name.to_string(),
                value,
                min,
                max,
                step,
            })
            .map_err(js_error)
    }

    /// Moves a slider: one with a step to the nearest of its places, while the ends of another give way.
    pub fn slide(&mut self, name: &str, value: f64) -> Result<(), JsValue> {
        self.construction.slide(name, value).map_err(js_error)
    }

    /// Makes a slider, or sets the one with this name; all but another value can be undone.
    pub fn add_slider(
        &mut self,
        name: &str,
        value: f64,
        min: f64,
        max: f64,
        step: Option<f64>,
    ) -> Result<(), JsValue> {
        let slider = pnm_core::Parameter {
            name: name.to_string(),
            value,
            min,
            max,
            step,
        };
        self.history
            .record_slider(&mut self.construction, slider)
            .map_err(js_error)
    }

    /// Removes a slider, which can be undone. One that a formula needs is refused.
    pub fn remove_parameter(&mut self, name: &str) -> Result<(), JsValue> {
        self.history
            .record_slider_removal(&mut self.construction, name)
            .map_err(js_error)
    }

    /// The 3D items of the document as JSON: imported static geometry plus the live objects
    /// (those carry an `id`). Its polylines and polygons are empty, and [`Self::space_lines`] gives their points;
    /// polygons that differ in nothing else are one there.
    pub fn space_json(&mut self) -> Result<String, JsValue> {
        // Thousands of points on every move of the pointer: as text they cost more than everything else.
        self.lines.clear();
        self.round = self.construction.round_solids();
        let mut items: Vec<Item> = Vec::new();
        for mut item in self.space_items() {
            let runs = match &mut item.kind {
                ItemKind::Polyline { runs } => std::mem::take(runs),
                ItemKind::Polygon { ring } => vec![std::mem::take(ring)],
                _ => Vec::new(),
            };
            let face = matches!(item.kind, ItemKind::Polygon { .. });
            let drawn = face || matches!(item.kind, ItemKind::Polyline { .. });
            if face && items.last() == Some(&item) {
                self.lines.pop(); // one more face of the same
            } else {
                items.push(item);
            }
            for run in runs.iter().filter(|run| !run.is_empty()) {
                self.lines.push(run.len() as f64);
                self.lines.extend(run.iter().flat_map(|p| [p.x, p.y, p.z]));
            }
            if drawn {
                self.lines.push(0.0);
            }
        }
        serde_json::to_string(&Space { items }).map_err(js_error)
    }

    fn space_items(&self) -> Vec<Item> {
        if let Some(lift) = self.lift() {
            // The plane on a surface, with the space fading while the ball comes or goes.
            let mut items = self.construction.hyperbolic_surface_items(lift);
            if self.skin {
                items.extend(lift.skin());
            }
            return items;
        }
        let curved = self.construction.on_curved_surface();
        if !curved && !self.construction.glued_domain().is_empty() {
            return self.construction.glued_surface_items(self.rise);
        }
        // A curved surface, a Cayley–Klein plane or spacetime on its quadric, each point of it a pair of opposite
        // points, or the Riemann sphere above the flat picture.
        if self.construction.is_inversive() {
            let mut items = self.construction.riemann_sphere_items();
            items = self.construction.rising(items, self.rise);
            items.extend(self.construction.riemann_sphere_shadow());
            return items;
        }
        if self.construction.is_finite_plane() {
            return self.construction.finite_items(self.rise);
        }
        if self.construction.has_own_plane() {
            return self.construction.plane_items(self.rise);
        }
        if curved {
            return self.construction.curved_surface_items(self.pose());
        }
        if self.construction.is_polyhedral() {
            return self.construction.polyhedron_items(self.fold);
        }
        if self.construction.is_origami() {
            let mut items = match self.laid() {
                Some(laid) => self.construction.laid_items(&laid),
                None => self.construction.paper_items(self.folding.as_ref()),
            };
            let arrows = self.arrows.as_ref();
            items.extend(arrows.map_or_else(Vec::new, |a| self.construction.arrow_items(a)));
            return items;
        }
        if self.construction.on_quadric() {
            let items = self.construction.ck_surface_items(self.unit);
            return self.construction.rising(items, self.rise);
        }
        if self.construction.is_sphere_space() {
            let mut items = self.construction.sphere_solid_items(self.space_turn);
            items.extend(self.construction.sphere_plane_items(self.space_turn));
            return items;
        }
        let mut items = self.construction.space.items.clone();
        let reach = 1.0e5; // lines are cut to the screen by the viewer, so they can be as long as they like
        items.extend(self.construction.solid_items(reach));
        if self.construction.geometry.family == GeometryFamily::Hyperbolic {
            // The boundary of the ball the space is shown in.
            items.extend(pnm_core::hyperbolic_boundary());
            if self.skin {
                items.extend(pnm_core::ball_skin());
            }
        }
        if self.construction.geometry.family == GeometryFamily::Spherical {
            // A spherical document is shown as a globe: the sphere's graticule with the figure on it.
            items.extend(self.construction.spherical_items());
        } else if self.construction.geometry.family == GeometryFamily::Elliptic {
            // An elliptic one as a hemisphere whose rim is glued to itself.
            items.extend(self.construction.elliptic_items());
        } else if self.construction.geometry.family == GeometryFamily::Projective {
            // A projective one as the sphere model: points are pairs of opposite points, lines great circles.
            items.extend(self.construction.projective_items(self.dual));
        }
        self.construction.rising(items, self.rise)
    }

    /// The copies of a kaleidoscope on the surface shown, for the graphics card: how many groups there are, for each its ID
    /// (0 for the mirrors), its size beside the figure, its strength, 1 for points or 0 for curves and the number of its
    /// places, and then the places of them all: `x, y, z`, and 1 where a curve runs on to it from the place before.
    /// They are on the globe, so that the space of a spherical document has none.
    pub fn space_copies(&self) -> Vec<f32> {
        if self.construction.is_sphere_space() {
            return vec![0.0];
        }
        let disk = pnm_core::Surface::Disk;
        let lift = self.lift();
        let lift = lift.unwrap_or_else(|| pnm_core::Lift::between(disk, disk, 1.0));
        let groups = self.construction.space_copies(lift, self.front);
        let places: usize = groups.iter().map(|g| g.places.len()).sum();
        let mut out = Vec::with_capacity(1 + 5 * groups.len() + 4 * places);
        out.push(groups.len() as f32);
        for g in &groups {
            let points = f32::from(u8::from(g.points));
            out.extend([g.id as f32, g.size as f32, g.strength as f32, points]);
            out.push(g.places.len() as f32);
        }
        for (p, on) in groups.iter().flat_map(|g| &g.places) {
            let p = self.construction.risen(*p, self.rise);
            out.extend([p.x as f32, p.y as f32, p.z as f32, f32::from(u8::from(*on))]);
        }
        out
    }

    /// The polylines and polygons left out of the last [`Self::space_json`], one after another: for each run or face
    /// the number of its points and their `x, y, z`, and a 0 after the last of each.
    pub fn space_lines(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.lines)
    }

    /// The lines of the round solids of the last [`Self::space_json`] as they are seen from a place: for each piece the
    /// number of its solid, whether that solid hides it (1 or 0), how many points it has, and their `x, y, z`.
    pub fn space_edges(&self, x: f64, y: f64, z: f64) -> Vec<f64> {
        let eye = pnm_core::space::Vec3::new(x, y, z);
        let mut out = Vec::new();
        for round in &self.round {
            for run in round.edges(eye) {
                out.extend([
                    f64::from(round.id),
                    f64::from(u8::from(run.hidden)),
                    run.points.len() as f64,
                ]);
                out.extend(run.points.iter().flat_map(|p| [p.x, p.y, p.z]));
            }
        }
        out
    }

    /// Why round solids are not there now: JSON of pairs of the number of one and the reason.
    pub fn missing_round_solids(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.missing_round_solids()).map_err(js_error)
    }

    /// Whether `space_json` also gives the skin of the surface shown (polygons labelled `skin`), for a view
    /// that shades surfaces.
    pub fn set_skin(&mut self, on: bool) {
        self.skin = on;
    }

    /// The plane position `[x, y]` of the globe point in direction `(x, y, z)`, or an empty array when
    /// there is none (the south pole). A click on the globe is turned into a plane click with it.
    pub fn globe_to_plane(&self, x: f64, y: f64, z: f64) -> Vec<f64> {
        let found = if self.construction.is_inversive() {
            let place = self.construction.riemann_sphere_to_plane(x, y, z);
            place.map(|p| (p.x, p.y))
        } else if self.construction.geometry.family == GeometryFamily::Elliptic {
            Construction::elliptic_click_to_plane(x, y, z)
        } else if self.construction.geometry.family == GeometryFamily::Projective {
            self.construction.sphere_click_to_plane(x, y, z)
        } else {
            Construction::globe_direction_to_plane(x, y, z)
        };
        found.map(|(px, py)| vec![px, py]).unwrap_or_default()
    }

    /// Shows the 3D view of a hyperbolic document `fraction` of the way from the surface `from` to `to`
    /// (`"ball"`, `"hemisphere"`, `"hyperboloid"` or `"pseudosphere"`; or from `"plane"`, its flat picture); arriving at the ball shows the space again.
    pub fn set_surface(&mut self, from: &str, to: &str, fraction: f64) -> Result<(), JsValue> {
        let named = |name: &str| match name {
            "ball" => Ok(pnm_core::Surface::Disk),
            "hemisphere" => Ok(pnm_core::Surface::Hemisphere),
            "hyperboloid" => Ok(pnm_core::Surface::Hyperboloid),
            "pseudosphere" => Ok(pnm_core::Surface::Pseudosphere),
            other => Err(JsValue::from_str(&format!("{other} is not a surface"))),
        };
        let lift = if from == "plane" {
            pnm_core::Lift::rising(named(to)?, fraction)
        } else {
            pnm_core::Lift::between(named(from)?, named(to)?, fraction)
        };
        self.surface = (!lift.is_flat()).then_some(lift);
        Ok(())
    }

    /// The disk position `[x, y]` under the ray from `(ox, oy, oz)` along `(dx, dy, dz)` on the surface
    /// shown, for a click on it; empty when the ray misses. Where one spot shows several places of the
    /// plane, `near` (`[x, y]`, or empty) picks the closest to it.
    pub fn surface_to_plane(&self, ray: &[f64], near: &[f64]) -> Vec<f64> {
        if let ([ox, oy, oz, dx, dy, dz], true) = (ray, self.construction.on_curved_surface()) {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            return self
                .construction
                .curved_surface_under(origin, direction, self.pose())
                .map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        if let ([ox, oy, oz, dx, dy, dz], false) =
            (ray, self.construction.glued_domain().is_empty())
        {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            return self
                .construction
                .glued_under(origin, direction)
                .map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        if let ([ox, oy, oz, dx, dy, dz], true) = (ray, self.construction.is_polyhedral()) {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            return self
                .construction
                .polyhedron_under(origin, direction, self.fold)
                .map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        if let ([ox, oy, oz, dx, dy, dz], true) = (ray, self.construction.is_origami()) {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            // What is dragged goes over the table the sheet lies on, also beside it and under the part that is lifted.
            let cut = self.construction.is_cut();
            let under = if let Some(laid) = self.laid().filter(|laid| cut || laid.share > 0.0) {
                laid.met(origin, direction)
            } else if near.is_empty() {
                self.construction
                    .paper_under(origin, direction, self.folding.as_ref())
            } else {
                Construction::table_under(origin, direction)
            };
            return under.map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        if let ([ox, oy, oz, dx, dy, dz], true) = (ray, self.construction.has_own_plane()) {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            let c = &self.construction;
            let found = match near {
                [x, y] => c.plane_under_held(origin, direction, Vec2::new(*x, *y)),
                _ => c.plane_under(origin, direction),
            };
            return found.map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        if let ([ox, oy, oz, dx, dy, dz], true) = (ray, self.construction.is_finite_plane()) {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            return self
                .construction
                .finite_under(origin, direction)
                .map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        if let ([ox, oy, oz, dx, dy, dz], true) = (ray, self.construction.on_quadric()) {
            let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
            let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
            return self
                .construction
                .ck_under(origin, direction, self.unit)
                .map_or_else(Vec::new, |p| vec![p.x, p.y]);
        }
        let ([ox, oy, oz, dx, dy, dz], Some(lift)) = (ray, self.lift()) else {
            return Vec::new();
        };
        let origin = pnm_core::space::Vec3::new(*ox, *oy, *oz);
        let direction = pnm_core::space::Vec3::new(*dx, *dy, *dz);
        let near = match near {
            [x, y] => Some(pnm_core::Vec2::new(*x, *y)),
            _ => None,
        };
        lift.under(origin, direction, near)
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    /// The heights `[from, to]` between which the surface shown fades out; empty when all of it is there.
    pub fn surface_fade(&self) -> Vec<f64> {
        self.lift()
            .and_then(pnm_core::Lift::fade)
            .map_or_else(Vec::new, |(from, to)| vec![from, to])
    }

    /// The distances `[from, to]` from the centre between which the quadric of a Cayley–Klein plane dissolves, or the
    /// space of a spherical document; empty elsewhere.
    pub fn surface_reach(&self) -> Vec<f64> {
        self.construction
            .ck_surface_fade()
            .or_else(|| self.construction.curved_surface_fade())
            .or_else(|| self.construction.sphere_space_fade())
            .map_or_else(Vec::new, |(from, to)| vec![from, to])
    }

    /// Shows the two flat sheets of a plane at K = 0 in a unit that brings the figure into what is seen of them. Asked
    /// for when the view opens, not while a point is dragged, which would move the plane under the pointer.
    pub fn fit_surface(&mut self) {
        self.unit = self.construction.ck_surface_unit();
    }

    /// The grid on the quadric of a Cayley–Klein plane as `x, y, z` triples, NaN between two lines. It changes
    /// only with the signature.
    pub fn surface_grid(&self) -> Vec<f64> {
        let mut out = Vec::new();
        let net = if self.construction.on_curved_surface() {
            self.construction.curved_surface_net(self.pose())
        } else {
            self.construction.rising_grid(self.rise)
        };
        for run in net {
            out.extend(run.iter().flat_map(|p| [p.x, p.y, p.z]));
            out.extend([f64::NAN; 3]);
        }
        out
    }

    /// How many points the surface shown does not reach.
    pub fn surface_hidden_points(&self) -> usize {
        self.lift()
            .map_or(0, |lift| self.construction.surface_hidden_count(lift))
    }

    /// Number of 3D items (imported plus live), without building JSON.
    pub fn space_item_count(&self) -> usize {
        if self.lift().is_some()
            || self.construction.on_quadric()
            || self.construction.on_curved_surface()
            || self.construction.is_inversive()
            || self.construction.is_polyhedral()
            || self.construction.is_finite_plane()
            || self.construction.has_own_plane()
        {
            // The plane on a surface: what is built in it, counted without laying it there.
            let shown = self.construction.objects().iter().filter(|o| !o.hidden);
            return shown.count();
        }
        self.construction.space.items.len()
            + self.construction.solids.len()
            + match self.construction.geometry.family {
                GeometryFamily::Spherical => self.construction.spherical_items().len(),
                GeometryFamily::Projective => self.construction.projective_items(false).len(),
                GeometryFamily::Elliptic => self.construction.elliptic_items().len(),
                _ => 0,
            }
    }

    /// `[x, y, z]` of a live 3D point, or an empty array when `id` is not a visible point. Replaces
    /// parsing the whole scene as JSON on every pointer move.
    pub fn space_point(&self, id: u32) -> Vec<f64> {
        if self.construction.is_sphere_space() {
            let seen = self.construction.sphere_point_seen(id, self.space_turn);
            return seen.map_or_else(Vec::new, |p| vec![p.x, p.y, p.z]);
        }
        self.construction
            .solid_items(1.0e5)
            .iter()
            .find(|item| item.id == Some(id))
            .and_then(|item| match &item.kind {
                pnm_core::space::ItemKind::Point { position } => {
                    Some(vec![position.x, position.y, position.z])
                }
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The live 3D objects with their definitions, as JSON.
    pub fn solids_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.solids).map_err(js_error)
    }

    /// Remembers the live 3D objects so the next edit can be undone (call before a drag starts).
    pub fn solid_checkpoint(&mut self) {
        self.solid_undo.push((
            self.construction.solids.clone(),
            self.construction.next_solid_id,
        ));
        if self.solid_undo.len() > 500 {
            self.solid_undo.remove(0);
        }
        self.solid_redo.clear();
    }

    /// Adds a live 3D object given as JSON (`{"type":"segment","data":{"a":1,"b":2}}`).
    pub fn add_solid(&mut self, kind_json: &str) -> Result<u32, JsValue> {
        let kind = pnm_core::solid::SolidKind::from_json(kind_json).map_err(js_error)?;
        self.solid_edit(|c| c.add_solid(kind))
    }

    /// The spheres that touch a plane and a cone, with the circles and the points at which they do, as one undo step.
    /// Returns the first sphere.
    pub fn add_dandelin(&mut self, plane: u32, cone: u32) -> Result<u32, JsValue> {
        self.solid_edit(|c| Ok(c.add_dandelin(plane, cone)?[0]))
    }

    /// A pyramid on these corners, or a prism, as high as they are far apart, as one undo step. Returns its apex, or the first
    /// corner of its top, and the solid.
    pub fn raise_solid(&mut self, base: Vec<u32>, prism: bool) -> Result<Vec<u32>, JsValue> {
        self.solid_edit(|c| c.raise(base, prism))
            .map(|made| made.to_vec())
    }

    pub fn add_solid_point(&mut self, x: f64, y: f64, z: f64) -> Result<u32, JsValue> {
        let position = self.place_in_space(x, y, z);
        self.solid_edit(|c| c.add_solid_point(position))
    }

    /// A point on a 3D object where the viewing ray from `(ex, ey, ez)` along `(dx, dy, dz)` points.
    #[allow(clippy::too_many_arguments)]
    pub fn add_solid_point_on(
        &mut self,
        object: u32,
        ex: f64,
        ey: f64,
        ez: f64,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> Result<u32, JsValue> {
        use pnm_core::space::Vec3;
        let (eye, look, turn) = (
            Vec3::new(ex, ey, ez),
            Vec3::new(dx, dy, dz),
            self.space_turn,
        );
        self.solid_edit(|c| c.add_turned_point_on(object, eye, look, turn))
    }

    /// Slides a point on a 3D object; call `solid_checkpoint` once when the drag starts.
    #[allow(clippy::too_many_arguments)]
    pub fn slide_solid_point(
        &mut self,
        id: u32,
        ex: f64,
        ey: f64,
        ez: f64,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> Result<(), JsValue> {
        use pnm_core::space::Vec3;
        self.construction
            .slide_turned_point(
                id,
                Vec3::new(ex, ey, ez),
                Vec3::new(dx, dy, dz),
                self.space_turn,
            )
            .map_err(js_error)
    }

    /// Moves a free 3D point; call `solid_checkpoint` once when the drag starts.
    pub fn move_solid_point(&mut self, id: u32, x: f64, y: f64, z: f64) -> Result<(), JsValue> {
        let position = self.place_in_space(x, y, z);
        self.construction
            .move_solid_point(id, position)
            .map_err(js_error)
    }

    /// Deletes a live 3D object and what depends on it; returns the removed ids.
    pub fn delete_solid(&mut self, id: u32) -> Result<Vec<u32>, JsValue> {
        let before = (
            self.construction.solids.clone(),
            self.construction.next_solid_id,
        );
        let removed = self.construction.delete_solid(id).map_err(js_error)?;
        self.solid_undo.push(before);
        self.solid_redo.clear();
        Ok(removed)
    }

    /// Deletes several 3D objects and their dependants as one undo step.
    pub fn delete_solids(&mut self, ids: Vec<u32>) -> Result<Vec<u32>, JsValue> {
        let before = (
            self.construction.solids.clone(),
            self.construction.next_solid_id,
        );
        let mut removed = Vec::new();
        for id in ids {
            if removed.contains(&id) {
                continue; // went with an earlier one
            }
            removed.extend(self.construction.delete_solid(id).map_err(js_error)?);
        }
        if !removed.is_empty() {
            self.solid_undo.push(before);
            self.solid_redo.clear();
        }
        Ok(removed)
    }

    /// Copies 3D objects with what they are built from, shifted by `(dx, dy, dz)`, as one undo step;
    /// returns the copies.
    pub fn duplicate_solids(
        &mut self,
        ids: Vec<u32>,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> Result<Vec<u32>, JsValue> {
        let before = (
            self.construction.solids.clone(),
            self.construction.next_solid_id,
        );
        let copies = self
            .construction
            .duplicate_solids(&ids, pnm_core::space::Vec3::new(dx, dy, dz))
            .map_err(js_error)?;
        self.solid_undo.push(before);
        self.solid_redo.clear();
        Ok(copies)
    }

    pub fn set_solid_hidden(&mut self, id: u32, hidden: bool) -> Result<(), JsValue> {
        self.solid_edit(|c| c.set_solid_hidden(id, hidden))
    }

    /// Opens a solid with flat faces to its net, from 0, the solid, to 1; call `solid_checkpoint` once when it begins.
    pub fn set_solid_unfold(&mut self, id: u32, share: f64) -> Result<(), JsValue> {
        self.construction
            .set_solid_unfold(id, share)
            .map_err(js_error)
    }

    /// Names a 3D object; an empty name takes its name away.
    pub fn set_solid_label(&mut self, id: u32, label: Option<String>) -> Result<(), JsValue> {
        let label = label.filter(|text| !text.is_empty());
        self.solid_edit(|c| c.set_solid_label(id, label))
    }

    /// Shows or hides the names of lines of space. One without a name gets the next free letter.
    pub fn show_solid_names(&mut self, ids: Vec<u32>, shown: bool) -> Result<(), JsValue> {
        self.solid_edit(|c| ids.iter().try_for_each(|id| c.show_solid_name(*id, shown)))
    }

    /// Moves the name of a line of space `[along, away]` from its usual place, or puts it back there.
    pub fn move_solid_name(&mut self, id: u32, offset: &[f64]) -> Result<(), JsValue> {
        self.solid_edit(|c| c.move_solid_name(id, offset.try_into().ok()))
    }

    /// How many steps each undo stack holds: `[2D, 3D]`, so the page can interleave them in time order.
    pub fn history_depths(&self) -> Vec<u32> {
        vec![self.history.undo_len() as u32, self.solid_undo.len() as u32]
    }

    pub fn can_undo_solid(&self) -> bool {
        !self.solid_undo.is_empty()
    }

    pub fn can_redo_solid(&self) -> bool {
        !self.solid_redo.is_empty()
    }

    pub fn undo_solid(&mut self) -> bool {
        let Some((solids, next)) = self.solid_undo.pop() else {
            return false;
        };
        let now = self.construction.swap_solids(solids, next);
        self.solid_redo.push(now);
        true
    }

    pub fn redo_solid(&mut self) -> bool {
        let Some((solids, next)) = self.solid_redo.pop() else {
            return false;
        };
        let now = self.construction.swap_solids(solids, next);
        self.solid_undo.push(now);
        true
    }

    /// The presentation timeline as JSON.
    pub fn timeline_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.construction.timeline).map_err(js_error)
    }

    pub fn set_timeline(&mut self, json: &str) -> Result<(), JsValue> {
        let steps = serde_json::from_str(json).map_err(js_error)?;
        self.construction.set_timeline(steps).map_err(js_error)
    }

    /// The frame at `time_ms` as JSON: `{alpha: {id: 0..1}, highlight: [ids], camera, caption, ...}`.
    #[allow(clippy::too_many_arguments)]
    pub fn timeline_frame(
        &self,
        time_ms: u32,
        x: f64,
        y: f64,
        zoom: f64,
        yaw: f64,
        pitch: f64,
        orbit_zoom: f64,
    ) -> Result<String, JsValue> {
        let frame = pnm_core::timeline::evaluate(
            &self.construction.timeline,
            time_ms,
            pnm_core::timeline::Camera { x, y, zoom },
            pnm_core::timeline::Orbit {
                yaw,
                pitch,
                zoom: orbit_zoom,
            },
        );
        serde_json::to_string(&frame).map_err(js_error)
    }

    pub fn add_circle_radius(&mut self, center: u32, radius: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_circle_radius(oid(center), radius))
    }

    pub fn add_offset(&mut self, from: u32, length: f64, degrees: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_offset(oid(from), length, degrees))
    }

    /// Spherical only: the point opposite another.
    pub fn add_antipode(&mut self, of: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_antipode(oid(of)))
    }

    /// Spherical only: turns the whole sphere so that a point is at the centre of the plane view. One undo step.
    pub fn recentre_sphere(&mut self, on: u32) -> Result<(), JsValue> {
        self.end_turn();
        self.history
            .record_constraints(&mut self.construction, |c| c.recentre_sphere(oid(on)))
            .map_err(js_error)
    }

    /// Spherical only: shows the turn of [`Self::recentre_sphere`] `fraction` of the way. The document is
    /// put back by `end_turn` or by the turn itself; nothing else may be edited in between.
    pub fn turn_sphere_frame(&mut self, on: u32, fraction: f64) -> Result<(), JsValue> {
        let base = self
            .turn_base
            .take()
            .unwrap_or_else(|| self.construction.clone());
        let frame = base.turned_sphere(oid(on), fraction);
        self.turn_base = Some(base);
        self.construction = frame.map_err(js_error)?;
        Ok(())
    }

    pub fn end_turn(&mut self) {
        if let Some(base) = self.turn_base.take() {
            self.construction = base;
        }
    }

    /// The boundary of the model shown as a polyline where it is not the unit circle (empty when there is none
    /// to draw), and `undefined` when the unit circle is it.
    pub fn model_boundary(&self, pixels_per_unit: f64) -> Option<Vec<f64>> {
        self.view().boundary(pixels_per_unit, 0.25)
    }

    /// The points of a hyperbolic document that lie at infinity.
    pub fn ideal_points(&self) -> Vec<u32> {
        self.construction
            .ideal_points()
            .into_iter()
            .map(|id| id.0)
            .collect()
    }

    /// How many points the model shown leaves out.
    pub fn hidden_points(&self) -> usize {
        self.construction.view_hidden_count(self.view())
    }

    /// Projective only: the point at infinity of a line.
    pub fn add_point_at_infinity(&mut self, of: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_point_at_infinity(oid(of)))
    }

    /// Projective only: the harmonic conjugate of `c` with respect to `a` and `b` (three collinear points).
    pub fn add_perspectivity(
        &mut self,
        point: u32,
        center: u32,
        line: u32,
    ) -> Result<u32, JsValue> {
        self.create(|c| c.add_perspectivity(oid(point), oid(center), oid(line)))
    }

    pub fn add_involution(&mut self, point: u32, center: u32, axis: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_involution(oid(point), oid(center), oid(axis)))
    }

    pub fn add_harmonic_conjugate(&mut self, a: u32, b: u32, c: u32) -> Result<u32, JsValue> {
        self.create(|d| d.add_harmonic_conjugate(oid(a), oid(b), oid(c)))
    }

    /// Projective only: the image of `point` under the projectivity taking the four points `from` to the four
    /// points `to`.
    pub fn add_projective_image(
        &mut self,
        point: u32,
        from: &[u32],
        to: &[u32],
    ) -> Result<u32, JsValue> {
        let ids = |list: &[u32]| list.iter().map(|id| oid(*id)).collect::<Vec<_>>();
        self.create(|c| c.add_projective_image(oid(point), ids(from), ids(to)))
    }

    /// Chooses the model the document is drawn in (`"poincare_disk"`, `"klein_disk"`, `"upper_half_plane"`,
    /// `"sphere"`, `"gnomonic"`, `"projective_homogeneous"` for the affine chart, `"projective_disk"`). The
    /// document does not change.
    pub fn set_model(&mut self, model: &str) -> Result<(), JsValue> {
        self.model_frame = None;
        self.construction
            .set_model(model_named(model)?)
            .map_err(js_error)
    }

    /// Shows the figure `fraction` of the way from the model `from` to the model the document is now in, until
    /// `end_model_frame`.
    pub fn model_frame(&mut self, from: &str, fraction: f64) -> Result<(), JsValue> {
        self.model_frame = Some(self.construction.view_between(
            model_named(from)?,
            self.construction.geometry.model,
            fraction,
        ));
        Ok(())
    }

    pub fn end_model_frame(&mut self) {
        self.model_frame = None;
    }

    /// While on, positions and curves are given, and input is taken, in the coordinates the document is kept
    /// in, whatever model is shown (the 3D views work in them).
    pub fn show_stored(&mut self, on: bool) {
        self.show_stored = on;
    }

    /// Projective only: the polar line of a point with respect to a conic (its tangent when it is on the conic).
    pub fn add_conic_polar(&mut self, point: u32, conic: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_conic_polar(oid(point), oid(conic)))
    }

    /// The pole of a line with respect to a conic (projective), or a circle or conic (plane).
    pub fn add_conic_pole(&mut self, line: u32, conic: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_conic_pole(oid(line), oid(conic)))
    }

    /// Spherical only: the pole of a line (great circle).
    pub fn add_pole(&mut self, of: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_pole(oid(of)))
    }

    /// Spherical only: the great circle whose pole is the point.
    pub fn add_polar(&mut self, of: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_polar(oid(of)))
    }

    pub fn add_center(&mut self, of: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_center(oid(of)))
    }

    pub fn add_horocycle(&mut self, center: u32, through: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_horocycle(oid(center), oid(through)))
    }

    pub fn add_hypercycle(&mut self, line: u32, through: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_hypercycle(oid(line), oid(through)))
    }

    pub fn add_limiting_parallel(
        &mut self,
        through: u32,
        reference: u32,
        index: u8,
    ) -> Result<u32, JsValue> {
        self.create(|c| c.add_limiting_parallel(oid(through), oid(reference), index))
    }

    /// Hyperbolic only: the common perpendicular of two lines that never meet.
    pub fn add_common_perpendicular(&mut self, first: u32, second: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_common_perpendicular(oid(first), oid(second)))
    }

    pub fn add_tangent(&mut self, point: u32, circle: u32, index: u8) -> Result<u32, JsValue> {
        self.create(|c| c.add_tangent(oid(point), oid(circle), index))
    }

    /// `style_json` is a `Style` object, or empty/`null` to reset to the theme.
    pub fn set_style(&mut self, ids: Vec<u32>, style_json: &str) -> Result<(), JsValue> {
        let style: Option<pnm_core::Style> =
            if style_json.trim().is_empty() || style_json.trim() == "null" {
                None
            } else {
                Some(serde_json::from_str(style_json).map_err(js_error)?)
            };
        for id in ids {
            self.history
                .record_edit(&mut self.construction, oid(id), |c| {
                    c.set_style(oid(id), style.clone())
                })
                .map_err(js_error)?;
        }
        Ok(())
    }

    pub fn set_hidden(&mut self, id: u32, hidden: bool) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| {
                c.set_hidden(oid(id), hidden)
            })
            .map_err(js_error)
    }

    /// The construction as GeoGebra's `geogebra.xml`, with the list of what could not be written. GeoGebra has no
    /// hyperbolic, spherical, elliptic or projective plane, so a document of those would be written as a Euclidean one and mean
    /// something else: it is refused.
    pub fn export_geogebra(&self) -> Result<String, JsValue> {
        if self.construction.geometry.family != GeometryFamily::Euclidean {
            return Err(JsValue::from_str(
                "GeoGebra has no geometry other than the Euclidean plane: save as .pnm.json",
            ));
        }
        let out = pnm_import::ggb_export::export_geogebra(&self.construction);
        Ok(serde_json::json!({ "xml": out.xml, "skipped": out.skipped }).to_string())
    }

    /// The crease pattern of the sheet of paper as a FOLD file, with the list of what could not be written.
    pub fn export_fold(&self) -> Result<String, JsValue> {
        let out = pnm_import::fold::export(&self.construction).map_err(js_error)?;
        Ok(serde_json::json!({ "text": out.text, "skipped": out.skipped }).to_string())
    }

    pub fn set_layer(&mut self, id: u32, layer: u8) -> Result<(), JsValue> {
        self.history
            .record_edit(&mut self.construction, oid(id), |c| {
                c.set_layer(oid(id), layer)
            })
            .map_err(js_error)
    }

    pub fn set_label(&mut self, id: u32, label: Option<String>) -> Result<(), JsValue> {
        let label = label.filter(|text| !text.is_empty());
        self.history
            .record_label(&mut self.construction, oid(id), label)
            .map_err(js_error)
    }

    /// `kind`: fixed, horizontal, vertical, distance, parallel, perpendicular, equal_length.
    /// `ids` are free points; `value` is the distance (distance) or ignored. Returns the solve
    /// report as JSON with `applied` false when the constraint was rejected as inconsistent.
    pub fn add_constraint(
        &mut self,
        kind: &str,
        ids: Vec<u32>,
        value: f64,
    ) -> Result<String, JsValue> {
        let constraint =
            build_constraint(&self.construction, kind, &ids, value).map_err(js_error)?;
        let report = self
            .history
            .record_constraints(&mut self.construction, |c| c.add_constraint(constraint))
            .map_err(js_error)?;
        report_json(
            &report,
            report.status != pnm_core::SolveStatus::Inconsistent,
        )
    }

    pub fn remove_constraint(&mut self, index: usize) -> Result<(), JsValue> {
        self.history
            .record_constraints(&mut self.construction, |c| c.remove_constraint(index))
            .map_err(js_error)
    }

    /// Solves the constraints for display while a point is being dragged. Nothing is recorded in
    /// the history; `end_live_solve` restores the other points so the final solve is one undo step.
    pub fn live_solve(&mut self) {
        if self.construction.constraints.is_empty() {
            return;
        }
        if self.live_base.is_none() {
            self.live_base = Some(free_points(&self.construction));
        }
        self.construction.solve_constraints();
    }

    /// Undoes the live solves: every free point goes back to where it was, and the dragged point
    /// to the cursor position, ready for the one recorded `solve_constraints`.
    pub fn end_live_solve(&mut self, dragged: u32, x: f64, y: f64) {
        if let Some(base) = self.live_base.take() {
            for (id, position) in base {
                let _ = self.construction.move_point(id, position);
            }
            let position = self.pointed(x, y);
            let _ = self.construction.move_point(oid(dragged), position);
        }
    }

    /// The same after a selection was moved by `(dx, dy)`.
    pub fn end_live_move(&mut self, ids: Vec<u32>, dx: f64, dy: f64) -> Result<(), JsValue> {
        if let Some(base) = self.live_base.take() {
            for (id, position) in base {
                let _ = self.construction.move_point(id, position);
            }
            self.move_many(ids, dx, dy)?;
        }
        Ok(())
    }

    pub fn solve_constraints(&mut self) -> Result<String, JsValue> {
        let report = self
            .history
            .record_constraints(&mut self.construction, |c| Ok(c.solve_constraints()))
            .map_err(js_error)?;
        report_json(
            &report,
            report.status != pnm_core::SolveStatus::Inconsistent,
        )
    }

    pub fn add_perpendicular_bisector(&mut self, a: u32, b: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_perpendicular_bisector(oid(a), oid(b)))
    }

    pub fn add_angle_bisector(&mut self, a: u32, vertex: u32, b: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_angle_bisector(oid(a), oid(vertex), oid(b)))
    }

    pub fn add_circle_three(&mut self, a: u32, b: u32, c3: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_circle_three(oid(a), oid(b), oid(c3)))
    }

    pub fn add_polygon(&mut self, vertices: Vec<u32>) -> Result<u32, JsValue> {
        let ids: Vec<_> = vertices.into_iter().map(oid).collect();
        self.create(|c| c.add_polygon(&ids))
    }

    /// The image of a point under inversion in a circle.
    pub fn add_inversion(&mut self, point: u32, circle: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_inversion(oid(point), oid(circle)))
    }

    /// `centre` is `centroid`, `circumcentre`, `incentre` or `orthocentre`.
    pub fn add_triangle_centre(
        &mut self,
        a: u32,
        b: u32,
        c3: u32,
        centre: &str,
    ) -> Result<u32, JsValue> {
        let kind = pnm_core::euclid::CentreKind::parse(centre)
            .ok_or_else(|| js_error(format!("unknown triangle centre {centre}")))?;
        self.create(|c| c.add_triangle_centre(oid(a), oid(b), oid(c3), kind))
    }

    pub fn add_reflection(&mut self, point: u32, mirror: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_reflection(oid(point), oid(mirror)))
    }

    pub fn add_rotation(&mut self, point: u32, center: u32, degrees: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_rotation(oid(point), oid(center), degrees))
    }

    pub fn add_translation(&mut self, point: u32, from: u32, to: u32) -> Result<u32, JsValue> {
        self.create(|c| c.add_translation(oid(point), oid(from), oid(to)))
    }

    pub fn add_dilation(&mut self, point: u32, center: u32, factor: f64) -> Result<u32, JsValue> {
        self.create(|c| c.add_dilation(oid(point), oid(center), factor))
    }

    /// Point scaled about `center` by a formula of numbers and sliders, such as `2k`.
    pub fn add_dilation_by(&mut self, point: u32, center: u32, by: &str) -> Result<u32, JsValue> {
        self.create(|c| c.add_dilation_by(oid(point), oid(center), by))
    }
}

fn report_json(report: &pnm_core::SolveReport, applied: bool) -> Result<String, JsValue> {
    let mut value = serde_json::to_value(report).map_err(js_error)?;
    value["applied"] = serde_json::Value::Bool(applied);
    serde_json::to_string(&value).map_err(js_error)
}

fn build_constraint(
    construction: &Construction,
    kind: &str,
    ids: &[u32],
    value: f64,
) -> Result<pnm_core::Constraint, GeometryError> {
    use pnm_core::Constraint as C;
    let need = |n: usize| {
        if ids.len() == n {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(format!(
                "{kind} needs {n} points"
            )))
        }
    };
    let p = |i: usize| oid(ids[i]);
    Ok(match kind {
        "fixed" => {
            need(1)?;
            let at = construction
                .point_position(p(0))
                .ok_or(GeometryError::ExpectedPoint(p(0)))?;
            C::Fixed {
                point: p(0),
                x: at.x,
                y: at.y,
            }
        }
        "horizontal" => {
            need(2)?;
            C::Horizontal { a: p(0), b: p(1) }
        }
        "vertical" => {
            need(2)?;
            C::Vertical { a: p(0), b: p(1) }
        }
        "distance" => {
            need(2)?;
            C::Distance {
                a: p(0),
                b: p(1),
                value,
            }
        }
        "parallel" => {
            need(4)?;
            C::Parallel {
                a: p(0),
                b: p(1),
                c: p(2),
                d: p(3),
            }
        }
        "perpendicular" => {
            need(4)?;
            C::Perpendicular {
                a: p(0),
                b: p(1),
                c: p(2),
                d: p(3),
            }
        }
        "equal_length" => {
            need(4)?;
            C::EqualLength {
                a: p(0),
                b: p(1),
                c: p(2),
                d: p(3),
            }
        }
        "on_ellipse" | "on_hyperbola" => {
            need(4)?;
            let (point, f1, f2, through) = (p(0), p(1), p(2), p(3));
            if kind == "on_ellipse" {
                C::OnEllipse {
                    point,
                    f1,
                    f2,
                    through,
                }
            } else {
                C::OnHyperbola {
                    point,
                    f1,
                    f2,
                    through,
                }
            }
        }
        "on_conic5" => {
            need(6)?;
            C::OnConic5 {
                point: p(0),
                through: [p(1), p(2), p(3), p(4), p(5)],
            }
        }
        "on_parabola" => {
            need(4)?;
            C::OnParabola {
                point: p(0),
                focus: p(1),
                a: p(2),
                b: p(3),
            }
        }
        other => {
            return Err(GeometryError::InvalidProject(format!(
                "unknown constraint {other}"
            )))
        }
    })
}

fn model_named(name: &str) -> Result<pnm_core::geometry::GeometryModel, JsValue> {
    serde_json::from_value(serde_json::Value::String(name.to_owned()))
        .map_err(|_| JsValue::from_str(&format!("{name} is not a model of this plane")))
}

/// Lists that belong to objects, one after another: `[id, count, ...]`.
fn packed(lists: Vec<(ObjectId, Vec<f64>)>) -> Vec<f64> {
    lists
        .into_iter()
        .flat_map(|(id, list)| {
            let head = [f64::from(id.0), list.len() as f64];
            head.into_iter().chain(list)
        })
        .collect()
}

/// The two corners of a part of the plane, `[x0, y0, x1, y1]`.
fn corners(view: &[f64]) -> Result<(Vec2, Vec2), JsValue> {
    match view {
        [x0, y0, x1, y1] => Ok((Vec2::new(*x0, *y0), Vec2::new(*x1, *y1))),
        _ => Err(JsValue::from_str("a view has four numbers")),
    }
}

fn ruling(view: &[f64], step: f64, finer: f64, pixels: f64) -> Result<Ruling, JsValue> {
    let (low, high) = corners(view)?;
    Ok(Ruling {
        low,
        high,
        step,
        finer,
        pixels,
    })
}

/// Runs of points as one flat list, with a NaN pair between two of them.
fn flat_runs(runs: Vec<Vec<Vec2>>) -> Vec<f64> {
    let mut flat = Vec::new();
    for run in runs {
        if !flat.is_empty() {
            flat.extend([f64::NAN, f64::NAN]);
        }
        flat.extend(run.iter().flat_map(|p| [p.x, p.y]));
    }
    flat
}

/// A new angle has a square where it is a right one; those of older drawings have none.
fn squared(c: &mut Construction, id: ObjectId) -> Result<ObjectId, GeometryError> {
    let style = pnm_core::Style {
        square: true,
        ..Default::default()
    };
    c.set_style(id, Some(style))?;
    Ok(id)
}

fn oid(id: u32) -> pnm_core::ObjectId {
    pnm_core::ObjectId(id)
}

fn export_options(
    theme: &str,
    grid: bool,
    axes: bool,
    labels: bool,
    typeset: Option<String>,
) -> Result<pnm_core::export::ExportOptions, JsValue> {
    let typeset = typeset.map(|text| serde_json::from_str(&text));
    Ok(pnm_core::export::ExportOptions {
        theme: match theme {
            "universe" => pnm_core::export::Theme::Universe,
            "manim" => pnm_core::export::Theme::Manim,
            _ => pnm_core::export::Theme::Print,
        },
        face: pnm_core::export::PdfFace::Helvetica,
        grid,
        axes,
        labels,
        typeset: typeset.transpose().map_err(js_error)?.unwrap_or_default(),
        folded: None,
        arrows: None,
    })
}

fn pdf_face(name: &str) -> pnm_core::export::PdfFace {
    match name {
        "times" => pnm_core::export::PdfFace::Times,
        "courier" => pnm_core::export::PdfFace::Courier,
        _ => pnm_core::export::PdfFace::Helvetica,
    }
}

impl PnmEngine {
    /// Puts an imported document in place of the one that is open, and returns its report as JSON.
    fn take_in(&mut self, imported: pnm_import::Imported) -> Result<String, JsValue> {
        let report = serde_json::to_string(&imported.report).map_err(js_error)?;
        self.construction = imported.construction;
        self.history.clear();
        self.solid_undo.clear();
        self.solid_redo.clear();
        Ok(report)
    }

    /// The surface the 3D view shows, for a hyperbolic document.
    fn lift(&self) -> Option<pnm_core::Lift> {
        self.surface
            .filter(|_| self.construction.geometry.family == GeometryFamily::Hyperbolic)
    }

    /// The curves as they are drawn in a picture of the rectangle `frame` (`[x0, y0, x1, y1]`).
    fn picture(&self, frame: &[f64], pixels_per_unit: f64) -> Option<Drawn<'_>> {
        let [x0, y0, x1, y1] = *frame else {
            return None;
        };
        let curves: &[_] = if self.construction.is_drawn_straight() {
            &[]
        } else {
            &self.drawn
        };
        let frame = (Vec2::new(x0, y0), Vec2::new(x1, y1));
        Some(Drawn::new(
            &self.construction,
            self.view(),
            frame,
            pixels_per_unit,
            curves,
        ))
    }

    /// The view positions and curves are given in just now.
    fn view(&self) -> pnm_core::ViewMap {
        if self.show_stored {
            pnm_core::ViewMap::PLAIN
        } else {
            self.model_frame
                .unwrap_or_else(|| self.construction.view_map())
        }
    }

    /// Where the document keeps what is pointed at `(x, y)` in the model shown.
    fn pointed(&self, x: f64, y: f64) -> Vec2 {
        if self.show_stored {
            Vec2::new(x, y)
        } else {
            self.construction.view_map().back(Vec2::new(x, y))
        }
    }

    /// The same for a text, which is kept where it is drawn unless the whole figure is moved.
    fn text_pointed(&self, x: f64, y: f64) -> Vec2 {
        if self.construction.is_inversive() {
            self.pointed(x, y)
        } else {
            Vec2::new(x, y)
        }
    }

    fn export_source(&self) -> Construction {
        let source = match self.export_time {
            Some(time) => self.construction.at_time(time),
            None => self.construction.clone(),
        };
        let mut shown = source.shown().into_owned();
        for object in &mut shown.objects {
            object.hidden |= (self.export_unseen.iter().flatten()).any(|id| *id == object.id);
        }
        shown
    }

    /// The sheet of paper as the page shows it folded, for an export; `None` when it lies open.
    fn folded_paper(&self) -> Option<pnm_core::export_folded::FoldedPaper> {
        let (view, folding, two) = match self.laid() {
            Some(laid) => {
                let unseen = self.export_unseen.as_deref().unwrap_or_default();
                let folded = laid.share > 0.0;
                let view = folded.then(|| self.construction.laid_view_without(&laid, unseen))?;
                (view, None, self.faces)
            }
            None => {
                let folding = self.folding.as_ref().filter(|f| f.share() > 0.0)?;
                let view = self.construction.folded_view(Some(folding));
                (view, Some(*folding), false)
            }
        };
        Some(pnm_core::export_folded::FoldedPaper {
            view,
            folding,
            two,
            through: self.export_unseen.is_none(),
        })
    }

    /// The place in space seen at `(x, y, z)`, as the document keeps it.
    fn place_in_space(&self, x: f64, y: f64, z: f64) -> pnm_core::space::Vec3 {
        let p = pnm_core::space::Vec3::new(x, y, z);
        if self.construction.is_sphere_space() {
            Construction::sphere_space_kept(p, self.space_turn)
        } else {
            p
        }
    }

    fn solid_edit<T>(
        &mut self,
        build: impl FnOnce(&mut Construction) -> Result<T, GeometryError>,
    ) -> Result<T, JsValue> {
        let before = (
            self.construction.solids.clone(),
            self.construction.next_solid_id,
        );
        let made = build(&mut self.construction).map_err(js_error)?;
        self.solid_undo.push(before);
        self.solid_redo.clear();
        Ok(made)
    }

    /// Several objects made together: one undo step, and nothing at all when it fails.
    fn create_many(
        &mut self,
        build: impl FnOnce(&mut Construction) -> Result<pnm_core::ObjectId, GeometryError>,
    ) -> Result<u32, JsValue> {
        self.history
            .record_many(&mut self.construction, build)
            .map(|id| id.0)
            .map_err(js_error)
    }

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

/// The region in the JSON of an object's kind.
fn graph_area(kind: &str) -> Result<pnm_core::graph_area::GraphArea, JsValue> {
    let mut kinds = pnm_core::ObjectKind::list_from_json(&format!("[{kind}]")).map_err(js_error)?;
    match kinds.pop() {
        Some(pnm_core::ObjectKind::GraphArea(area)) => Ok(area),
        _ => Err(JsValue::from_str("this is no region under a graph")),
    }
}

/// 0 for a part that is not folded, 1 for a mountain, 2 for a valley.
fn way_number(way: Option<FoldWay>) -> f64 {
    match way {
        None => 0.0,
        Some(FoldWay::Mountain) => 1.0,
        Some(FoldWay::Valley) => 2.0,
    }
}

/// How the paper stays folded: `way` 1 beneath the rest, 2 over it, 0 not at all, and `layers` of it or all of them (0).
fn keep_of(way: u8, layers: u8) -> Option<Keep> {
    let way = match way {
        1 => FoldWay::Mountain,
        2 => FoldWay::Valley,
        _ => return None,
    };
    let layers = Some(layers).filter(|n| *n > 0);
    Some(Keep {
        way,
        layers,
        ..Keep::THROUGH
    })
}

fn place_of(place: &[f64]) -> Option<Vec2> {
    match *place {
        [x, y] => Some(Vec2::new(x, y)),
        _ => None,
    }
}

fn fold_conditions(list: JsValue) -> Result<Vec<FoldCondition>, JsValue> {
    serde_wasm_bindgen::from_value(list).map_err(js_error)
}

fn flat(points: &[Vec2]) -> Vec<f64> {
    points.iter().flat_map(|p| [p.x, p.y]).collect()
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

fn free_points(construction: &Construction) -> Vec<(pnm_core::ObjectId, Vec2)> {
    construction
        .objects
        .iter()
        .filter_map(|o| match o.kind {
            pnm_core::ObjectKind::Point { position } => Some((o.id, position)),
            _ => None,
        })
        .collect()
}
