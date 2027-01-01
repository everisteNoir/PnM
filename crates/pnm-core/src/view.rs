//! The model a document is drawn in.
//!
//! A document keeps its own coordinates (for hyperbolic geometry, those of the Poincaré disk) and every
//! construction and measurement is computed in them. A model is a map applied to what is shown and,
//! backwards, to what is pointed at, so choosing another model changes the picture and nothing else.
//!
//! [`ViewMap`] can also stand part of the way between two models, which is how one is seen to turn into
//! the other.

use std::collections::{BTreeMap, HashMap};

use crate::ck::{Place, Signature};
use crate::ckconstruct::ck_rim;
use crate::elliptic::{PEN_DOWN, PEN_UP};
use crate::geometry::{GeometryFamily, GeometryModel};
use crate::hyperbolic::{HPoint, IDEAL_TOLERANCE};
use crate::inversive::Mobius;
use crate::measure::Measurement;
use crate::pconstruct::INFINITE_REACH;
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2, RELATIVE_TOLERANCE};

/// Halvings of one piece of an outline while its image still bends away from a straight stroke.
const MAX_SPLITS: u32 = 12;
/// Halvings spent closing in on the place where an outline leaves what a model shows.
const EDGE_SPLITS: u32 = 16;
/// Measurements are laid out in the document's coordinates, which every model magnifies twice at its middle.
const MIDDLE_STRETCH: f64 = 2.0;
/// Outlines stop this close to the one point the half plane sends to infinity, far above any view.
const POLE_GAP: f64 = 1e-2;
/// Outlines stop this close to the equator, which the gnomonic view sends to infinity.
const EQUATOR_GAP: f64 = 5e-3;
/// While one model turns into another, what has flown farther out than this is no longer drawn.
const TURNING_REACH: f64 = 200.0;

/// Whether `model` draws positions elsewhere than where the document keeps them.
fn moves(model: GeometryModel) -> bool {
    matches!(
        model,
        GeometryModel::KleinDisk | GeometryModel::UpperHalfPlane | GeometryModel::Gnomonic
    )
}

/// The most `model` magnifies a length of the document's coordinates in what is normally on screen, so that
/// outlines made for this much larger a scale stay fine enough once they are mapped.
fn stretch(model: GeometryModel) -> f64 {
    match model {
        GeometryModel::UpperHalfPlane | GeometryModel::Gnomonic => 6.0,
        GeometryModel::KleinDisk => 2.0,
        _ => 1.0,
    }
}

/// Where the point kept at `p` is drawn in `model`: [`INFINITE_REACH`] away in its direction when the model
/// has it at infinity, and NaN when the model does not show it at all.
fn chart(model: GeometryModel, p: Vec2) -> Vec2 {
    let r2 = p.x * p.x + p.y * p.y;
    match model {
        GeometryModel::KleinDisk => p * (2.0 / (1.0 + r2)),
        // w = i (1 + z) / (1 - z), which sends the disk above the real axis and the point 1 to infinity.
        GeometryModel::UpperHalfPlane => {
            let away = Vec2::new(1.0 - p.x, p.y);
            if away.length() <= IDEAL_TOLERANCE {
                return Vec2::new(0.0, INFINITE_REACH);
            }
            let d = away.x * away.x + away.y * away.y;
            Vec2::new(-2.0 * p.y / d, (1.0 - r2) / d)
        }
        // The stereographic point p is (2p, 1 - |p|²) / (1 + |p|²) on the sphere; seen from the centre on the
        // plane touching the north pole that is 2p / (1 - |p|²).
        GeometryModel::Gnomonic => {
            let r = r2.sqrt();
            if r > 1.0 + 1e3 * RELATIVE_TOLERANCE {
                Vec2::new(f64::NAN, f64::NAN)
            } else if r >= 1.0 - 1e3 * RELATIVE_TOLERANCE {
                p * (INFINITE_REACH / r)
            } else {
                p * (2.0 / (1.0 - r2))
            }
        }
        _ => p,
    }
}

/// The differential of [`chart`] at `p`, applied to the direction `d`.
fn push(model: GeometryModel, p: Vec2, d: Vec2) -> Vec2 {
    let r2 = p.x * p.x + p.y * p.y;
    let dot = p.x * d.x + p.y * d.y;
    match model {
        GeometryModel::KleinDisk => {
            let s = 1.0 + r2;
            d * (2.0 / s) - p * (4.0 * dot / (s * s))
        }
        // The derivative 2i / (1 - z)², as a multiplication of complex numbers.
        GeometryModel::UpperHalfPlane => {
            let (re, im) = (1.0 - p.x, -p.y);
            let (a, b) = (re * re - im * im, 2.0 * re * im);
            let n = a * a + b * b;
            let (u, v) = (2.0 * b / n, 2.0 * a / n);
            Vec2::new(u * d.x - v * d.y, u * d.y + v * d.x)
        }
        GeometryModel::Gnomonic => {
            let s = 1.0 - r2;
            d * (2.0 / s) + p * (4.0 * dot / (s * s))
        }
        _ => d,
    }
}

/// Two plane vectors multiplied, and divided, as complex numbers.
pub(crate) fn times(a: Vec2, b: Vec2) -> Vec2 {
    Vec2::new(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x)
}

pub(crate) fn divide(a: Vec2, b: Vec2) -> Vec2 {
    let n = b.x * b.x + b.y * b.y;
    Vec2::new((a.x * b.x + a.y * b.y) / n, (a.y * b.x - a.x * b.y) / n)
}

/// The `a`, `b` and `c` of the Möbius map `(a z + b) / (c z + 1)`, `share` of the way from doing nothing to
/// opening the disk into the upper half plane.
fn opening(share: f64) -> (Vec2, Vec2, Vec2) {
    (
        Vec2::new(1.0 - share, share),
        Vec2::new(0.0, share),
        Vec2::new(-share, 0.0),
    )
}

/// Whether outlines are drawn through `p` in `model`.
fn drawable(model: GeometryModel, p: Vec2) -> bool {
    match model {
        GeometryModel::UpperHalfPlane => p.distance(Vec2::new(1.0, 0.0)) >= POLE_GAP,
        GeometryModel::Gnomonic => p.length() <= 1.0 - EQUATOR_GAP,
        _ => true,
    }
}

/// How far `p` is from the segment `a b`.
pub(crate) fn off_chord(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let length = ab.x * ab.x + ab.y * ab.y;
    let t = if length > 0.0 {
        (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

/// An outline being mapped: the runs drawn so far, NaN between two of them.
#[derive(Default)]
struct Trace {
    out: Vec<Vec2>,
    /// The document position the last point drawn came from.
    last: Option<Vec2>,
}

/// The map from the coordinates a document is kept in to those it is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewMap {
    from: GeometryModel,
    to: GeometryModel,
    /// How far from `from` to `to`, in `[0, 1]`.
    t: f64,
    /// How much a bent plane magnifies the engine's coordinates, in whichever model.
    chart: f64,
    /// How the picture of an inversive plane is moved (see `inversive`). Nothing else changes it then.
    moved: Option<Mobius>,
    /// The Cayley–Klein plane that is drawn. Its pictures are those of [`Signature::pictured`].
    plane: Option<Signature>,
}

impl ViewMap {
    /// Draws the coordinates as they are kept.
    pub const PLAIN: Self = Self {
        from: GeometryModel::PoincareDisk,
        to: GeometryModel::PoincareDisk,
        t: 1.0,
        chart: 1.0,
        moved: None,
        plane: None,
    };

    /// `fraction` of the way from one model to another of the same geometry.
    pub fn between(from: GeometryModel, to: GeometryModel, fraction: f64) -> Self {
        Self {
            from,
            to,
            t: fraction.clamp(0.0, 1.0),
            chart: 1.0,
            moved: None,
            plane: None,
        }
    }

    /// The Cayley–Klein plane that is drawn otherwise than in its chart, and the share the picture that keeps its
    /// angles has in what is seen. At `K = 0` that picture is the chart.
    pub fn conformal(self) -> Option<(Signature, f64)> {
        let share = self.weight(GeometryModel::CayleyKleinConformal);
        self.plane
            .filter(|plane| plane.k1 != 0.0 && share > 0.0)
            .map(|plane| (plane, share))
    }

    /// How the picture of an inversive plane is moved.
    pub fn motion(self) -> Mobius {
        self.moved.unwrap_or(Mobius::IDENTITY)
    }

    /// The magnification of the whole picture: a bent plane is drawn as large as its curvature makes it.
    pub(crate) fn factor(self) -> f64 {
        self.chart
    }

    /// The magnification, and the shares of the Klein disk, the half plane and the gnomonic view in the picture, for a
    /// drawing that maps positions by itself.
    pub fn weights(self) -> [f64; 4] {
        [
            self.factor(),
            self.weight(GeometryModel::KleinDisk),
            self.weight(GeometryModel::UpperHalfPlane),
            self.weight(GeometryModel::Gnomonic),
        ]
    }

    /// Whether this map leaves every position where it is.
    pub fn is_plain(self) -> bool {
        self.conformal().is_none()
            && !moves(self.to)
            && (!moves(self.from) || self.t >= 1.0)
            && self.factor() == 1.0
            && self.moved.is_none()
    }

    /// Whether it draws positions elsewhere than where the document keeps them, but for its magnification.
    pub(crate) fn turns(self) -> bool {
        let (from, to) = self.ends();
        moves(from) || moves(to)
    }

    /// The models that count just now: one of them when the map has arrived at an end.
    fn ends(self) -> (GeometryModel, GeometryModel) {
        if self.t >= 1.0 {
            (self.to, self.to)
        } else if self.t <= 0.0 {
            (self.from, self.from)
        } else {
            (self.from, self.to)
        }
    }

    /// Where the point kept at `p` is drawn: see [`chart`].
    pub fn point(self, p: Vec2) -> Vec2 {
        if self.is_plain() {
            return p;
        }
        if let Some(moved) = self.moved {
            return moved.point(p);
        }
        if let Some((plane, share)) = self.conformal() {
            return plane.pictured(p.into(), share);
        }
        let (from, to) = self.ends();
        let at = if from == to {
            chart(to, p)
        } else {
            self.turned(p)
        };
        at * self.factor()
    }

    /// Where the point at `p` is for a text that is held by it: texts are kept where they are drawn.
    pub(crate) fn anchor(self, p: Vec2) -> Vec2 {
        if self.moved.is_some() {
            p
        } else {
            self.point(p)
        }
    }

    /// Where a text kept at `p` stands: it goes along with the figure only where that is moved.
    pub fn text_place(self, p: Vec2) -> Vec2 {
        self.moved.map_or(p, |moved| moved.point(p))
    }

    fn direction(self, p: Vec2, d: Vec2) -> Vec2 {
        let (from, to) = self.ends();
        if from == to {
            push(to, p, d)
        } else {
            self.turned_push(p, d)
        }
    }

    /// A place and a direction there, of length 1, as the model shows them.
    pub(crate) fn arrow(self, p: Vec2, d: Vec2) -> Option<(Vec2, Vec2)> {
        if self.is_plain() {
            return Some((p, d));
        }
        let (at, way) = (self.drawable(p)).then(|| (self.point(p), self.direction(p, d)))?;
        let size = way.length();
        (placed(at) && size.is_finite() && size > 0.0).then(|| (at, way * (1.0 / size)))
    }

    pub(crate) fn drawable(self, p: Vec2) -> bool {
        let (from, to) = self.ends();
        if from == to {
            drawable(to, p)
        } else {
            placed(self.turned(p))
        }
    }

    /// How much of the picture just now belongs to `model`, in `[0, 1]`.
    fn weight(self, model: GeometryModel) -> f64 {
        let share = |at: GeometryModel, part: f64| if at == model { part } else { 0.0 };
        share(self.from, 1.0 - self.t) + share(self.to, self.t)
    }
    /// Whether the two models turning into one another are of the sphere.
    fn on_sphere(self) -> bool {
        let sphere = |m| {
            matches!(
                m,
                GeometryModel::Sphere | GeometryModel::Gnomonic | GeometryModel::EllipticDisk
            )
        };
        // The flat picture is of whichever plane the other end is of.
        let flat = |m| m == GeometryModel::CurvaturePlane;
        (sphere(self.from) || flat(self.from))
            && (sphere(self.to) || flat(self.to))
            && (sphere(self.from) || sphere(self.to))
    }

    /// Where the point is drawn while one model turns into another: NaN once it has flown out of the picture.
    ///
    /// Every frame is itself a picture of the plane, so that nothing tears on the way. On the sphere the point
    /// the sphere is seen from travels from the south pole to the centre as the screen rises to the north pole,
    /// which gives `2p / ((2 - s) - s |p|²)`. In the hyperbolic plane the disk bulges towards Klein's and a
    /// Möbius map, `I` at first and `z -> i (1 + z) / (1 - z)` at last, opens it into the half plane.
    fn turned(self, p: Vec2) -> Vec2 {
        const GONE: Vec2 = Vec2 {
            x: f64::NAN,
            y: f64::NAN,
        };
        let r2 = p.x * p.x + p.y * p.y;
        let at = if self.on_sphere() {
            let s = self.weight(GeometryModel::Gnomonic);
            let below = (2.0 - s) - s * r2;
            if below <= 0.0 {
                return GONE;
            }
            p * (2.0 / below)
        } else {
            let bulge = self.weight(GeometryModel::KleinDisk);
            let q = p + (chart(GeometryModel::KleinDisk, p) - p) * bulge;
            let (a, b, c) = opening(self.weight(GeometryModel::UpperHalfPlane));
            divide(times(a, q) + b, times(c, q) + Vec2::new(1.0, 0.0))
        };
        if at.length() <= TURNING_REACH {
            at
        } else {
            GONE
        }
    }

    /// The differential of [`ViewMap::turned`] at `p`, applied to the direction `d`.
    fn turned_push(self, p: Vec2, d: Vec2) -> Vec2 {
        if self.on_sphere() {
            let s = self.weight(GeometryModel::Gnomonic);
            let below = (2.0 - s) - s * (p.x * p.x + p.y * p.y);
            let dot = p.x * d.x + p.y * d.y;
            d * (2.0 / below) + p * (4.0 * s * dot / (below * below))
        } else {
            let bulge = self.weight(GeometryModel::KleinDisk);
            let q = p + (chart(GeometryModel::KleinDisk, p) - p) * bulge;
            let bent = d + (push(GeometryModel::KleinDisk, p, d) - d) * bulge;
            let (a, b, c) = opening(self.weight(GeometryModel::UpperHalfPlane));
            let under = times(c, q) + Vec2::new(1.0, 0.0);
            divide(times(a - times(b, c), bent), times(under, under))
        }
    }

    /// The most this view magnifies a length of the document's coordinates in what is normally on screen.
    pub fn stretch(self) -> f64 {
        stretch(self.from).max(stretch(self.to)) * self.chart
    }

    /// [`ViewMap::stretch`] without the magnification of the whole picture.
    pub(crate) fn strain(self) -> f64 {
        stretch(self.from).max(stretch(self.to))
    }

    /// The position in the document's coordinates of what is drawn at `v`, in the model arrived at.
    /// A position outside the model comes back where no point can be put.
    pub fn back(self, v: Vec2) -> Vec2 {
        // Whatever is on the boundary of the model is made exactly ideal.
        let settle = |p: Vec2| {
            let r = p.length();
            if (r - 1.0).abs() <= IDEAL_TOLERANCE {
                p * (1.0 / r)
            } else {
                p
            }
        };
        if let Some(moved) = self.moved {
            return moved.inverse_point(v);
        }
        if let Some((plane, _)) = self.conformal() {
            return plane.unpictured(v).map_or(v, Place::chart);
        }
        let v = v * (1.0 / self.chart);
        match self.to {
            GeometryModel::CurvaturePlane => settle(v),
            GeometryModel::KleinDisk => {
                let r = v.length();
                if r >= 1.0 - IDEAL_TOLERANCE {
                    settle(v)
                } else {
                    v * (1.0 / (1.0 + (1.0 - r * r).sqrt()))
                }
            }
            // z = (w - i) / (w + i); below the axis this lands outside the disk.
            GeometryModel::UpperHalfPlane => {
                let d = v.x * v.x + (v.y + 1.0) * (v.y + 1.0);
                if d <= RELATIVE_TOLERANCE {
                    return Vec2::new(f64::NAN, f64::NAN);
                }
                settle(Vec2::new((v.x * v.x + v.y * v.y - 1.0) / d, -2.0 * v.x / d))
            }
            GeometryModel::Gnomonic => v * (1.0 / (1.0 + (1.0 + v.x * v.x + v.y * v.y).sqrt())),
            _ => v,
        }
    }

    /// The image of the circle of the document's coordinates with this centre and radius (the rubber band of
    /// a circle being made where circles are not circles).
    pub fn circle(
        self,
        center: Vec2,
        radius: f64,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<f64> {
        let flat = arc_outline(
            center,
            radius,
            0.0,
            std::f64::consts::TAU,
            pixels_per_unit * self.stretch(),
            tolerance_px,
        );
        self.outline(&flat, pixels_per_unit, tolerance_px)
    }

    /// The image of the outline `[x0, y0, x1, y1, ...]`, with more pieces wherever it bends. Where the model
    /// does not show all of it, a NaN point stands between the runs.
    pub fn outline(self, flat: &[f64], pixels_per_unit: f64, tolerance_px: f64) -> Vec<f64> {
        if self.is_plain() {
            return flat.to_vec();
        }
        let points: Vec<Vec2> = flat.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        self.path(&points, pixels_per_unit, tolerance_px)
            .into_iter()
            .flat_map(|p| [p.x, p.y])
            .collect()
    }

    /// The point `p` of a bent plane whose boundary has the radius `rim`, as this map shows it.
    pub(crate) fn carried_point(self, p: Vec2, rim: f64) -> Vec2 {
        if self.turns() {
            self.point(p * (1.0 / rim))
        } else {
            p
        }
    }

    /// The same for a whole outline.
    pub(crate) fn carried(self, mut run: Vec<f64>, rim: f64, pixels_per_unit: f64) -> Vec<f64> {
        if !self.turns() {
            return run;
        }
        run.iter_mut().for_each(|v| *v /= rim);
        self.outline(&run, pixels_per_unit, 0.5)
    }

    /// [`ViewMap::outline`] for an outline that may hold gaps and pen marks (see `elliptic`): they stay where
    /// they are in it, and what runs along the rim, which a model may put at infinity, is kept within reach so
    /// that a fill closes far off the picture.
    pub fn marked_outline(self, flat: &[f64], pixels_per_unit: f64, tolerance_px: f64) -> Vec<f64> {
        let (mut out, mut run) = (Vec::new(), Vec::new());
        let mut along_rim = false;
        let mut last = None;
        for pair in flat.chunks(2) {
            if pair[0].is_nan() {
                out.extend(self.outline(&run, pixels_per_unit, tolerance_px));
                run.clear();
                out.extend_from_slice(pair);
                along_rim = pair[1] == PEN_UP;
                if pair[1] == PEN_DOWN {
                    // The side that follows the rim begins at the last point on it.
                    run.extend(last.iter().flat_map(|p: &Vec2| [p.x, p.y]));
                }
                continue;
            }
            let p = Vec2::new(pair[0], pair[1]);
            last = Some(p);
            if along_rim {
                let mut q = self.point(p);
                if !placed(q) || q.length() > TURNING_REACH {
                    q = p * (TURNING_REACH / p.length());
                }
                out.extend([q.x, q.y]);
            } else {
                run.extend_from_slice(pair);
            }
        }
        out.extend(self.outline(&run, pixels_per_unit, tolerance_px));
        out
    }

    fn path(self, points: &[Vec2], pixels_per_unit: f64, tolerance_px: f64) -> Vec<Vec2> {
        if self.is_plain() {
            return points.to_vec();
        }
        let slack = tolerance_px / pixels_per_unit;
        let mut trace = Trace::default();
        for pair in points.windows(2) {
            self.span(pair[0], pair[1], slack, 0, &mut trace);
        }
        trace.out
    }

    /// Draws the piece from `a` to `b` of an outline, halving it while its image bends or leaves the model.
    fn span(self, a: Vec2, b: Vec2, slack: f64, depth: u32, trace: &mut Trace) {
        let middle = (a + b) * 0.5;
        let (first, last) = (self.drawable(a), self.drawable(b));
        // Nothing of a short piece with both ends out of sight is looked for, nor of any piece that the
        // gnomonic view cannot reach: what it shows lies inside the unit circle of the document.
        let beyond = || {
            self.ends() == (GeometryModel::Gnomonic, GeometryModel::Gnomonic)
                && off_chord(Vec2::ZERO, a, b) > 1.0
        };
        if !first && !last && (depth >= 4 || beyond()) {
            return;
        }
        let whole = first && last && self.drawable(middle);
        let (from, to) = (self.point(a), self.point(b));
        if whole && (depth >= MAX_SPLITS || off_chord(self.point(middle), from, to) <= slack) {
            if trace.last != Some(a) {
                if !trace.out.is_empty() {
                    trace.out.push(Vec2::new(f64::NAN, f64::NAN));
                }
                trace.out.push(from);
            }
            trace.out.push(to);
            trace.last = Some(b);
        } else if depth < EDGE_SPLITS {
            self.span(a, middle, slack, depth + 1, trace);
            self.span(middle, b, slack, depth + 1, trace);
        }
    }

    /// The boundary of the model as a polyline where it is not the unit circle: empty when the model has none
    /// that can be drawn, `None` when the unit circle is it.
    pub fn boundary(self, pixels_per_unit: f64, tolerance_px: f64) -> Option<Vec<f64>> {
        if self.plane.is_some() {
            return Some(ck_rim(self, pixels_per_unit, tolerance_px));
        }
        let (from, to) = self.ends();
        let elsewhere = |model| {
            matches!(
                model,
                GeometryModel::UpperHalfPlane | GeometryModel::Gnomonic
            )
        };
        if !elsewhere(from) && !elsewhere(to) && self.factor() == 1.0 {
            return None;
        }
        if from == to && to == GeometryModel::Gnomonic {
            // The equator is at infinity.
            return Some(Vec::new());
        }
        let turn = std::f64::consts::TAU;
        let flat = arc_outline(
            Vec2::ZERO,
            1.0,
            0.0,
            turn,
            pixels_per_unit * 4.0,
            tolerance_px,
        );
        Some(self.outline(&flat, pixels_per_unit, tolerance_px))
    }
}

/// `[x0, y0, ...]` along the arc of a circle, at most `tolerance_px` from it.
fn arc_outline(
    center: Vec2,
    radius: f64,
    start: f64,
    sweep: f64,
    pixels_per_unit: f64,
    tolerance_px: f64,
) -> Vec<f64> {
    let radius_px = radius * pixels_per_unit;
    let step = if radius_px > tolerance_px {
        2.0 * (1.0 - tolerance_px / radius_px).acos()
    } else {
        std::f64::consts::FRAC_PI_4
    };
    let steps = ((sweep.abs() / step.max(1e-3)).ceil() as usize).clamp(32, 2000);
    (0..=steps)
        .flat_map(|i| {
            let a = start + sweep * i as f64 / steps as f64;
            [center.x + radius * a.cos(), center.y + radius * a.sin()]
        })
        .collect()
}

/// Whether a position of a view is one that can be drawn where it is.
fn placed(p: Vec2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

impl Construction {
    /// The map the document is drawn with.
    pub fn view_map(&self) -> ViewMap {
        if matches!(
            self.geometry.family,
            GeometryFamily::Hyperbolic
                | GeometryFamily::Spherical
                | GeometryFamily::Elliptic
                | GeometryFamily::CayleyKlein
        ) {
            self.view_between(self.geometry.model, self.geometry.model, 1.0)
        } else {
            ViewMap {
                moved: self.inversive_motion(),
                ..ViewMap::PLAIN
            }
        }
    }

    /// [`ViewMap::between`] for this document, whose flat picture has its own size.
    pub fn view_between(&self, from: GeometryModel, to: GeometryModel, fraction: f64) -> ViewMap {
        // Only a plane whose curvature has been set is drawn larger than the engine keeps it.
        let bent = self.bends() && self.geometry.curvature.is_some();
        let chart = if bent && self.geometry.family != GeometryFamily::Curvature {
            self.scales().0
        } else {
            1.0
        };
        ViewMap {
            chart,
            plane: self.signature(),
            ..ViewMap::between(from, to, fraction)
        }
    }

    /// Chooses the model a document is drawn in. The document itself does not change.
    pub fn set_model(&mut self, model: GeometryModel) -> Result<(), GeometryError> {
        let chosen = crate::geometry::GeometryConfig {
            model,
            ..self.geometry
        };
        chosen.validate()?;
        self.geometry = chosen;
        Ok(())
    }

    /// Where every point is drawn. A point the model does not show is left out.
    pub fn view_positions(&self, map: ViewMap) -> HashMap<ObjectId, Vec2> {
        if self.is_inversive() {
            return self.inversive_positions(map.motion());
        }
        let mut positions = self.positions();
        if !map.is_plain() {
            positions.values_mut().for_each(|p| *p = map.point(*p));
            positions.retain(|_, p| placed(*p));
        }
        positions
    }

    /// The points on the boundary of a hyperbolic document or of the projective disk, whatever model shows
    /// them.
    pub fn ideal_points(&self) -> Vec<ObjectId> {
        if self.geometry.family != GeometryFamily::Hyperbolic && !self.projective_disk() {
            return Vec::new();
        }
        let mut ids: Vec<_> = self
            .positions()
            .into_iter()
            .filter(|(_, p)| p.length() >= 1.0 - 1e3 * IDEAL_TOLERANCE)
            .map(|(id, _)| id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// How many points the model does not show.
    pub fn view_hidden_count(&self, map: ViewMap) -> usize {
        // What bending has carried past the boundary of a hyperbolic plane is in no model of it.
        let beyond = if self.is_hyperbolic() && self.geometry.curvature.is_some() {
            self.objects
                .iter()
                .filter(|o| {
                    matches!(o.kind, ObjectKind::Point { position }
                        if HPoint::new(position).is_err())
                })
                .count()
        } else {
            0
        };
        if map.is_plain() {
            beyond
        } else {
            beyond
                + self
                    .positions()
                    .values()
                    .filter(|p| !placed(map.point(**p)))
                    .count()
        }
    }

    /// Every curve the document draws as a polyline, `(id, [x0, y0, ...])`. Away from the model the
    /// document is kept in, circles and arcs are no longer circles and are among them.
    pub fn view_curves(
        &self,
        map: ViewMap,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        let spherical = self.geometry.family == GeometryFamily::Spherical;
        if self.glue().is_some() {
            return self.glued_curves();
        }
        if self.geometry.family == GeometryFamily::Projective {
            return self.projective_disk_curves().into_iter().collect();
        }
        if self.geometry.family == GeometryFamily::Curvature {
            return self.kappa_curves(pixels_per_unit, tolerance_px);
        }
        if self.geometry.family == GeometryFamily::CayleyKlein {
            return self.ck_view_curves(map, pixels_per_unit, tolerance_px);
        }
        if self.is_riemannian() {
            return self.riemann_curves(pixels_per_unit, tolerance_px);
        }
        if self.is_inversive() {
            return self.inversive_curves(map.motion(), pixels_per_unit, tolerance_px);
        }
        if self.is_polyhedral() {
            return self.polyhedron_curves();
        }
        if self.is_finite_plane() {
            return self.finite_curves();
        }
        if let Some(plane) = self.own_plane() {
            return plane.curves(self, pixels_per_unit, tolerance_px);
        }
        if self.is_metric_plane() {
            return self.metric_curves(pixels_per_unit, tolerance_px);
        }
        if self.geometry.family == GeometryFamily::Elliptic {
            if map.is_plain() {
                return self.elliptic_curves(pixels_per_unit, tolerance_px);
            }
            let mut curves = self.elliptic_curves(pixels_per_unit * map.stretch(), tolerance_px);
            for (_, run) in &mut curves {
                *run = map.marked_outline(run, pixels_per_unit, tolerance_px);
            }
            curves.retain(|(_, run)| run.len() >= 4);
            return curves;
        }
        if map.is_plain() {
            return if spherical {
                self.spherical_curves(pixels_per_unit, tolerance_px)
            } else {
                self.hyperbolic_curves(pixels_per_unit, tolerance_px)
            };
        }
        let fine = pixels_per_unit * map.stretch();
        let mut curves = self.document_outlines(spherical, fine, tolerance_px);
        for (_, run) in &mut curves {
            *run = map.outline(run, pixels_per_unit, tolerance_px);
        }
        curves.retain(|(_, run)| run.len() >= 4);
        curves
    }

    /// Every line, circle and outline of a hyperbolic document as a closed or open polyline in the disk, for a
    /// picture that draws them all as polylines.
    pub(crate) fn hyperbolic_outlines(
        &self,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        self.document_outlines(false, pixels_per_unit, tolerance_px)
    }

    /// The curves of a hyperbolic or spherical document in its own coordinates.
    pub(crate) fn document_outlines(
        &self,
        spherical: bool,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        let mut curves = if spherical {
            self.spherical_curves(pixels_per_unit, tolerance_px)
        } else {
            self.hyperbolic_curves(pixels_per_unit, tolerance_px)
        };
        // The closing side of an outline is left to the canvas, which would draw it straight.
        for (id, run) in &mut curves {
            let closed = matches!(
                self.get(*id).map(|o| &o.kind),
                Some(ObjectKind::Polygon { .. } | ObjectKind::Sector { .. })
            );
            if closed && run.len() >= 2 {
                run.extend_from_within(0..2);
            }
        }
        let circles = if spherical {
            self.spherical_circle_images()
        } else {
            self.hyperbolic_circle_images()
        };
        for (id, (center, radius)) in circles {
            let turn = std::f64::consts::TAU;
            curves.push((
                id,
                arc_outline(center, radius, 0.0, turn, pixels_per_unit, tolerance_px),
            ));
        }
        for (id, (center, radius, start, sweep)) in self.arc_geometries() {
            curves.push((
                id,
                arc_outline(center, radius, start, sweep, pixels_per_unit, tolerance_px),
            ));
        }
        curves
    }

    /// The circles that are still circles in this view, as `(centre, radius)`.
    pub fn view_circles(&self, map: ViewMap) -> BTreeMap<ObjectId, (Vec2, f64)> {
        if map.is_plain() {
            self.circle_geometries()
        } else {
            BTreeMap::new()
        }
    }

    /// The arcs that are still arcs of circles in this view.
    pub fn view_arcs(&self, map: ViewMap) -> BTreeMap<ObjectId, (Vec2, f64, f64, f64)> {
        if map.is_plain() {
            self.arc_geometries()
        } else {
            BTreeMap::new()
        }
    }

    pub fn view_conics(&self, map: ViewMap) -> BTreeMap<ObjectId, Vec<Vec2>> {
        let mut conics = self.conic_geometries();
        if !map.is_plain() {
            for p in conics.values_mut().flatten() {
                *p = if map.drawable(*p) {
                    map.point(*p)
                } else {
                    Vec2::new(f64::NAN, f64::NAN)
                };
            }
        }
        conics
    }

    /// Every angle as `(id, vertex, first arm, anticlockwise sweep, size)`: the first three say how it is
    /// drawn and the last what it measures, which differ in a model that does not keep angles.
    pub fn view_angles(&self, map: ViewMap) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        if self.geometry.family == GeometryFamily::Minkowski {
            return self.minkowski_angles();
        }
        if self.geometry.family == GeometryFamily::CayleyKlein {
            return self.ck_view_angles(map);
        }
        if self.is_riemannian() {
            return self.riemann_angles();
        }
        if self.is_inversive() {
            return self.inversive_angles(map.motion());
        }
        if self.is_polyhedral() {
            return self.polyhedron_angles();
        }
        if self.is_metric_plane() {
            return Vec::new();
        }
        if let Some(plane) = self.own_plane() {
            return plane.angles(self);
        }
        if self.glue().is_some() {
            return self.glued_angles();
        }
        let angles = match self.geometry.family {
            GeometryFamily::Spherical => self.spherical_angles(),
            GeometryFamily::Elliptic => self.elliptic_angles(),
            GeometryFamily::Curvature => self.kappa_angles(),
            GeometryFamily::Hyperbolic => self.hyperbolic_angles(),
            _ => self.flat_angles(),
        };
        angles
            .into_iter()
            .filter_map(|(id, vertex, first, sweep)| {
                if map.is_plain() {
                    return Some((id, vertex, first, sweep, sweep));
                }
                if !map.drawable(vertex) {
                    return None;
                }
                let heading = |angle: f64| {
                    let d = map.direction(vertex, Vec2::new(angle.cos(), angle.sin()));
                    d.y.atan2(d.x)
                };
                let shown = heading(first);
                let turned = (heading(first + sweep) - shown).rem_euclid(std::f64::consts::TAU);
                Some((id, map.point(vertex), shown, turned, sweep))
            })
            .collect()
    }

    /// Every measurement laid out for the model shown. A number whose place the model does not show has a
    /// NaN anchor, and a dimension line that is not wholly shown is left off.
    pub fn view_measurements(&self, map: ViewMap, pixels_per_unit: f64) -> Vec<Measurement> {
        if self.is_inversive() {
            return self.inversive_measurements(map.motion());
        }
        if map.is_plain() {
            return self.measurements(pixels_per_unit);
        }
        if map.conformal().is_some() {
            return self.ck_view_measurements(map, pixels_per_unit);
        }
        // Sizes on screen are given in pixels, and the view magnifies what is measured.
        let middle = if moves(map.to) { MIDDLE_STRETCH } else { 1.0 };
        let magnified = middle * map.chart;
        let mut measured = self.measurements(pixels_per_unit * magnified);
        for m in &mut measured {
            m.anchor = map.point(m.anchor);
            let whole = m.dimension.as_ref().is_some_and(|d| {
                std::iter::once(&d.line)
                    .chain(d.feet.iter())
                    .flatten()
                    .chain([&d.middle])
                    .all(|p| map.drawable(*p))
            });
            if !whole {
                m.dimension = None;
            }
            if let Some(dimension) = &mut m.dimension {
                dimension.middle = map.point(dimension.middle);
                dimension.line = map.path(&dimension.line, pixels_per_unit, 0.25);
                for foot in &mut dimension.feet {
                    *foot = map.path(foot, pixels_per_unit, 0.25);
                }
            }
        }
        measured
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Quantity;

    fn klein(c: &mut Construction) -> ViewMap {
        c.set_model(GeometryModel::KleinDisk).unwrap();
        c.view_map()
    }

    fn scene() -> (Construction, ObjectId, ObjectId, ObjectId) {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.2)).unwrap();
        let b = c.add_point(Vec2::new(0.6, -0.1)).unwrap();
        let d = c.add_point(Vec2::new(-0.3, -0.5)).unwrap();
        (c, a, b, d)
    }

    #[test]
    fn a_position_comes_back_from_the_klein_disk() {
        let map = ViewMap::between(GeometryModel::KleinDisk, GeometryModel::KleinDisk, 1.0);
        for p in [(0.0, 0.0), (0.3, -0.4), (0.9, 0.1), (0.0, -0.999)] {
            let p = Vec2::new(p.0, p.1);
            assert!(map.back(map.point(p)).distance(p) < 1e-9);
        }
        let rim = Vec2::new(0.6, 0.8);
        assert!((map.back(rim).length() - 1.0).abs() <= IDEAL_TOLERANCE);
        assert!(map.back(Vec2::new(1.2, 0.0)).length() > 1.0);
    }

    #[test]
    fn a_line_is_straight_in_the_klein_disk_and_a_circle_is_not_a_circle() {
        let (mut c, a, b, _) = scene();
        let line = c.add_line(a, b).unwrap();
        let circle = c.add_circle(a, b).unwrap();
        let map = klein(&mut c);
        let curves: BTreeMap<_, _> = c.view_curves(map, 400.0, 0.25).into_iter().collect();
        let run: Vec<Vec2> = curves[&line]
            .chunks(2)
            .map(|p| Vec2::new(p[0], p[1]))
            .collect();
        let (first, last) = (run[0], run[run.len() - 1]);
        let along = last - first;
        for p in &run {
            let off = (along.x * (p.y - first.y) - along.y * (p.x - first.x)) / along.length();
            assert!(off.abs() < 1e-9, "{off}");
        }
        assert!(curves.contains_key(&circle));
        assert!(c.view_circles(map).is_empty());
    }

    #[test]
    fn changing_the_model_changes_neither_the_document_nor_what_it_measures() {
        let (mut c, a, b, d) = scene();
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let angle = c.add_angle(a, d, b).unwrap();
        let (positions, values) = (c.positions(), c.measurements(400.0));
        let map = klein(&mut c);
        assert_eq!(c.positions(), positions);
        let seen = c.view_measurements(map, 400.0);
        assert_eq!(seen[0].value, values[0].value);
        let shown = c.view_positions(map);
        assert!(shown[&a].distance(map.point(positions[&a])) < 1e-12);
        let (id, _, _, sweep, size) = c.view_angles(map)[0];
        assert_eq!(id, angle);
        assert!((size - c.hyperbolic_angles()[0].3).abs() < 1e-12);
        assert!((sweep - size).abs() > 1e-3, "the Klein disk bends angles");
    }

    #[test]
    fn the_angle_drawn_in_the_klein_disk_runs_between_the_straight_arms() {
        let (mut c, a, b, d) = scene();
        c.add_angle(a, d, b).unwrap();
        let map = klein(&mut c);
        let shown = c.view_positions(map);
        let (_, vertex, first, sweep, _) = c.view_angles(map)[0];
        assert!(vertex.distance(shown[&d]) < 1e-12);
        let towards = |p: ObjectId| {
            let v = shown[&p] - vertex;
            v.y.atan2(v.x)
        };
        let turn = std::f64::consts::TAU;
        assert!(
            ((first - towards(a)).rem_euclid(turn)).min((towards(a) - first).rem_euclid(turn))
                < 1e-9
        );
        assert!((sweep - (towards(b) - towards(a)).rem_euclid(turn)).abs() < 1e-9);
    }

    #[test]
    fn part_of_the_way_between_models_is_between_them() {
        let p = Vec2::new(0.4, 0.3);
        let at =
            |t| ViewMap::between(GeometryModel::PoincareDisk, GeometryModel::KleinDisk, t).point(p);
        assert_eq!(at(0.0), p);
        assert!(at(1.0).distance(p * 1.6) < 1e-12);
        assert!(at(0.5).distance(p * 1.3) < 1e-12);
    }

    #[test]
    fn an_export_shows_the_model_the_document_is_in() {
        let (mut c, a, b, _) = scene();
        c.add_circle(a, b).unwrap();
        let circles = |c: &Construction| crate::export::build_scene(c).unwrap();
        // The rim and the hyperbolic circle are circles in the Poincaré disk; in the Klein disk only the rim is.
        assert_eq!(circles(&c).circles.len(), 2);
        klein(&mut c);
        assert_eq!(circles(&c).circles.len(), 1);
    }

    #[test]
    fn only_the_hyperbolic_plane_has_a_klein_disk() {
        for mut c in [
            Construction::new(),
            Construction::new_spherical(),
            Construction::new_projective(),
        ] {
            assert!(c.set_model(GeometryModel::KleinDisk).is_err());
        }
        let (mut c, ..) = scene();
        klein(&mut c);
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.geometry.model, GeometryModel::KleinDisk);
    }

    fn run_of(c: &Construction, map: ViewMap, id: ObjectId) -> Vec<Vec2> {
        let curves: BTreeMap<_, _> = c.view_curves(map, 400.0, 0.25).into_iter().collect();
        curves[&id]
            .chunks(2)
            .map(|p| Vec2::new(p[0], p[1]))
            .collect()
    }

    #[test]
    fn a_position_comes_back_from_the_half_plane_and_the_gnomonic_view() {
        for model in [GeometryModel::UpperHalfPlane, GeometryModel::Gnomonic] {
            let map = ViewMap::between(model, model, 1.0);
            for p in [(0.0, 0.0), (0.3, -0.4), (-0.7, 0.1), (0.0, -0.9)] {
                let p = Vec2::new(p.0, p.1);
                assert!(map.back(map.point(p)).distance(p) < 1e-9, "{model:?} {p:?}");
            }
        }
        let half = ViewMap::between(
            GeometryModel::UpperHalfPlane,
            GeometryModel::UpperHalfPlane,
            1.0,
        );
        assert!(half.point(Vec2::ZERO).distance(Vec2::new(0.0, 1.0)) < 1e-12);
        // The axis is the boundary, and what is below it is outside the plane.
        assert!((half.back(Vec2::new(2.5, 0.0)).length() - 1.0).abs() <= IDEAL_TOLERANCE);
        assert!(half.back(Vec2::new(1.0, -0.5)).length() > 1.0);
        assert_eq!(half.point(Vec2::new(1.0, 0.0)).y, INFINITE_REACH);
    }

    #[test]
    fn lines_of_the_half_plane_are_half_circles_about_the_axis() {
        let (mut c, a, b, _) = scene();
        let line = c.add_line(a, b).unwrap();
        c.set_model(GeometryModel::UpperHalfPlane).unwrap();
        let map = c.view_map();
        let shown = c.view_positions(map);
        let (p, q) = (shown[&a], shown[&b]);
        // The centre on the axis equally far from the two points.
        let x = (q.x * q.x + q.y * q.y - p.x * p.x - p.y * p.y) / (2.0 * (q.x - p.x));
        let radius = p.distance(Vec2::new(x, 0.0));
        let run = run_of(&c, map, line);
        assert!(run.len() > 16);
        for point in run {
            let off = (point.distance(Vec2::new(x, 0.0)) - radius).abs();
            assert!(off < 1e-2 * radius.max(1.0), "{off}");
        }
    }

    #[test]
    fn a_line_to_the_point_at_infinity_runs_far_up_the_half_plane() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::ZERO).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        c.set_model(GeometryModel::UpperHalfPlane).unwrap();
        let run = run_of(&c, c.view_map(), line);
        assert!(run.iter().all(|p| p.x.abs() < 1e-9 && p.y.is_finite()));
        assert!(run.iter().any(|p| p.y > 100.0));
    }

    #[test]
    fn the_gnomonic_view_draws_great_circles_straight_and_one_hemisphere() {
        let mut c = Construction::new_spherical();
        let a = c.add_point(Vec2::new(0.2, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(-0.3, 0.4)).unwrap();
        let south = c.add_point(Vec2::new(2.0, 0.5)).unwrap();
        let line = c.add_line(a, b).unwrap();
        c.set_model(GeometryModel::Gnomonic).unwrap();
        let map = c.view_map();
        let shown = c.view_positions(map);
        assert!(shown.contains_key(&a) && !shown.contains_key(&south));
        assert_eq!(c.view_hidden_count(map), 1);
        let along = shown[&b] - shown[&a];
        for p in run_of(&c, map, line).into_iter().filter(|p| placed(*p)) {
            if p.length() > 6.0 {
                continue;
            }
            let v = p - shown[&a];
            let off = (along.x * v.y - along.y * v.x).abs() / along.length();
            assert!(off < 2e-3, "{off} at {p:?}");
        }
        assert!(map.boundary(400.0, 0.25).unwrap().is_empty());
    }

    #[test]
    fn a_circle_partly_on_the_far_side_is_cut_and_one_wholly_there_is_gone() {
        let mut c = Construction::new_spherical();
        let centre = c.add_point(Vec2::new(0.9, 0.0)).unwrap();
        let through = c.add_point(Vec2::new(0.6, 0.0)).unwrap();
        let cut = c.add_circle(centre, through).unwrap();
        let far = c.add_point(Vec2::new(-3.0, 0.0)).unwrap();
        let far_through = c.add_point(Vec2::new(-2.8, 0.0)).unwrap();
        let gone = c.add_circle(far, far_through).unwrap();
        c.set_model(GeometryModel::Gnomonic).unwrap();
        let curves: BTreeMap<_, _> = c
            .view_curves(c.view_map(), 400.0, 0.25)
            .into_iter()
            .collect();
        assert!(curves.contains_key(&cut) && !curves.contains_key(&gone));
        assert!(curves[&cut]
            .iter()
            .filter(|v| !v.is_nan())
            .all(|v| v.abs() < 3000.0));
    }

    #[test]
    fn a_turn_starts_in_one_model_and_ends_in_the_other() {
        use GeometryModel::{Gnomonic, KleinDisk, PoincareDisk, Sphere, UpperHalfPlane};
        for (from, to) in [
            (PoincareDisk, KleinDisk),
            (KleinDisk, UpperHalfPlane),
            (UpperHalfPlane, PoincareDisk),
            (Sphere, Gnomonic),
            (Gnomonic, Sphere),
        ] {
            for p in [(0.0, 0.0), (0.3, -0.4), (-0.6, 0.2)] {
                let p = Vec2::new(p.0, p.1);
                let near = |t: f64| ViewMap::between(from, to, t).point(p);
                assert!(
                    near(1e-7).distance(chart(from, p)) < 1e-5,
                    "{from:?} {to:?}"
                );
                assert!(
                    near(1.0 - 1e-7).distance(chart(to, p)) < 1e-5,
                    "{from:?} {to:?}"
                );
                // The differential is that of the map.
                let map = ViewMap::between(from, to, 0.4);
                let d = Vec2::new(1e-6, 2e-6);
                let moved = map.point(p + d) - map.point(p);
                assert!(
                    moved.distance(map.direction(p, d)) < 1e-9,
                    "{from:?} {to:?}"
                );
            }
        }
    }

    #[test]
    fn the_far_hemisphere_leaves_the_picture_on_the_way_to_the_gnomonic_view() {
        let mut c = Construction::new_spherical();
        let south = c.add_point(Vec2::new(2.0, 0.5)).unwrap();
        c.set_model(GeometryModel::Gnomonic).unwrap();
        let start = ViewMap::between(GeometryModel::Sphere, GeometryModel::Gnomonic, 0.05);
        assert!(c.view_positions(start).contains_key(&south));
        let late = ViewMap::between(GeometryModel::Sphere, GeometryModel::Gnomonic, 0.9);
        assert!(!c.view_positions(late).contains_key(&south));
    }

    #[test]
    fn ideal_points_stay_known_in_every_model() {
        let mut h = Construction::new_hyperbolic();
        let rim = h.add_point(Vec2::new(1.0, 0.0)).unwrap();
        h.add_point(Vec2::new(0.2, 0.0)).unwrap();
        h.set_model(GeometryModel::UpperHalfPlane).unwrap();
        assert_eq!(h.ideal_points(), vec![rim]);
    }

    #[test]
    fn each_model_belongs_to_one_geometry() {
        assert!(Construction::new_hyperbolic()
            .set_model(GeometryModel::UpperHalfPlane)
            .is_ok());
        assert!(Construction::new_hyperbolic()
            .set_model(GeometryModel::Gnomonic)
            .is_err());
        assert!(Construction::new_spherical()
            .set_model(GeometryModel::UpperHalfPlane)
            .is_err());
    }
}
