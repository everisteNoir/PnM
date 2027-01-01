//! The curved surfaces of the Riemannian plane as they stand in space, with their curvature.
//!
//! Each is drawn on the plane by a chart that keeps angles, whose factor is in `conformal`, and is put into space so
//! that every length on it is a length of the plane:
//!
//! * the **wormhole** is a catenoid: two planes joined through a neck, the circle of the chart whose radius is the
//!   size. It can be twisted into a helicoid, with every length and angle kept all the way;
//! * the **saddle** is Enneper's surface, bent most in its middle;
//! * the **ring** is the torus made by turning a circle, whose chart is a rectangle with its sides glued;
//! * the **potter's wheel** turns an outline shaped by hand (see `wheel`). Its size says how much of the tilt of the
//!   outline there is: none is the flat plane, and 1 the surface itself.

use crate::bend::Blockers;
use crate::carry::{turned_arrows, CARRIED_LENGTH};
use crate::conformal::Shape;
use crate::geometry::GeometryFamily;
use crate::geometry::{Corners, SurfaceConfig, SurfaceKind};
use crate::marks::angle_mark;
use crate::quotient::Glue;
use crate::space::{Item, ItemKind, Vec3};
use crate::wheel::{self, Wheel};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};
use std::f64::consts::TAU;
use std::rc::Rc;

/// The width of the chart of a ring; its height follows from the shape.
pub(crate) const RING_WIDTH: f64 = 12.0;
/// How many turns of a twisted wormhole are shown on each side of the one that holds the figure.
const TURNS: i32 = 1;
/// Points of a line of the net between two of its crossings, roughly, and how many lines of each kind there are.
const NET_STEPS: usize = 96;
const NET_AROUND: usize = 24;

/// The distances from the middle of space between which a surface that has no end dissolves. The saddle would pass
/// through itself farther out.
const WORMHOLE_FADE: (f64, f64) = (3.4, 6.2);
const SADDLE_FADE: (f64, f64) = (1.5, 2.6);
/// How far beyond the last node of an outline the cone after it goes before it dissolves.
const WHEEL_FADE: (f64, f64) = (0.3, 1.9);
/// The unit of the picture of a saddle that is flat.
const FLAT_UNIT: f64 = 2.4;
/// The unit of the picture of a potter's wheel, always the same, so that the outline goes where it is dragged to.
const WHEEL_UNIT: f64 = 1.6;
/// Circles round the axis of a wheel, up to where it dissolves.
const WHEEL_ROWS: usize = 26;

/// The rectangle of a ring whose tube has `part` of its radius.
pub(crate) fn ring_glue(part: f64) -> Glue {
    Glue {
        width: RING_WIDTH,
        height: RING_WIDTH * part / (1.0 - part * part).sqrt(),
        twisted: false,
        strip: false,
    }
}

/// How the surface is shown: how far a wormhole is twisted, from 0, the catenoid, to 1, the helicoid, and how far the surface
/// has risen from its flat picture, 0, to what it is, 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub twist: f64,
    pub rise: f64,
}

impl SurfaceConfig {
    /// The sizes a surface can have.
    pub fn sizes(kind: SurfaceKind) -> (f64, f64) {
        match kind {
            // The radius of the neck in the chart; without one there is only the plane.
            SurfaceKind::Wormhole => (0.0, 3.0),
            // One over the distance from the middle at which lengths are doubled.
            SurfaceKind::Saddle => (0.0, 0.5),
            // The radius of the tube as a part of that of the ring.
            SurfaceKind::Ring => (0.2, 0.8),
            // The part of its tilt the outline has.
            SurfaceKind::Wheel => (0.0, 1.0),
        }
    }

    pub fn is_valid(self) -> bool {
        let (least, most) = Self::sizes(self.kind);
        let turned = self.kind == SurfaceKind::Wheel;
        (least..=most).contains(&self.size)
            && turned != self.outline.is_empty()
            && (!turned || self.wheel().is_some())
    }

    /// The surface of an outline turned about its axis.
    pub(crate) fn wheel(&self) -> Option<Rc<Wheel>> {
        let turned = self.kind == SurfaceKind::Wheel;
        turned.then(|| Wheel::of(&self.outline, self.size))?
    }

    pub(crate) fn shape(self) -> Shape {
        match self.kind {
            SurfaceKind::Wormhole => Shape::Neck,
            SurfaceKind::Saddle => Shape::Saddle(self.size),
            SurfaceKind::Ring => Shape::Ring(self.size),
            SurfaceKind::Wheel => Shape::Wheel,
        }
    }

    /// The rectangle of the chart, for the surface that has one.
    pub(crate) fn glue(self) -> Option<Glue> {
        (self.kind == SurfaceKind::Ring).then(|| ring_glue(self.size))
    }

    /// The unit of the picture in space: how long 1 of it is on the surface. As the size goes to nothing it stays as
    /// large as a figure is, so that the flat plane is seen to bend.
    pub(crate) fn unit(self) -> f64 {
        match self.kind {
            SurfaceKind::Wormhole => 1.0 + self.size,
            SurfaceKind::Saddle => FLAT_UNIT / (1.0 + (FLAT_UNIT * self.size).powi(2)).sqrt(),
            SurfaceKind::Ring => RING_WIDTH / TAU,
            SurfaceKind::Wheel => WHEEL_UNIT,
        }
    }

    /// The radius of the neck in space, and the radius in the chart that goes with it. Without a neck the two planes
    /// touch in one point, which is no place for a logarithm.
    fn neck(self) -> (f64, f64) {
        let a = self.size.max(1e-3);
        (2.0 * a / self.unit(), a)
    }

    /// How far the net and the faces go: the logarithm of the distance over the neck's, or the distance itself, on a wheel
    /// along the outline.
    fn reach(self) -> f64 {
        match self.kind {
            SurfaceKind::Wormhole => (WORMHOLE_FADE.1 / self.neck().0).acosh(),
            // On the axes, where it takes the longest to get out of sight.
            SurfaceKind::Saddle => self.unit() * (SADDLE_FADE.1 + 0.1 - self.size * self.unit()),
            SurfaceKind::Ring => 0.0,
            SurfaceKind::Wheel => match (self.wheel(), self.fade()) {
                (Some(wheel), Some((_, end))) => wheel.out_to((end + 0.1) * self.unit()),
                _ => 0.0,
            },
        }
    }

    /// The point of space above `p` of the chart, on its way there from the flat picture.
    pub(crate) fn embed(self, p: Vec2, pose: Pose, turn: i32) -> Vec3 {
        let up = self.place(p, pose.twist, turn);
        if pose.rise >= 1.0 {
            return up;
        }
        if let Some(glue) = self.glue() {
            // Where round the tube the place will be; in the chart it is not that far up everywhere.
            let round = up.z.atan2(up.x.hypot(up.y) - 1.0) / TAU;
            let round = (round + (p.y / glue.height + 0.5).floor()) * glue.height;
            let at = Vec2::new(p.x, p.y + (round - p.y) * pose.rise);
            return glue.rolled(at, self.size, pose.rise);
        }
        let flat = Vec3::new(p.x / self.unit(), p.y / self.unit(), 0.0);
        flat.add(up.sub(flat).scale(pose.rise))
    }

    /// The point of space above `p` of the chart. `twist` goes from 0, the catenoid, to 1, the helicoid, on which
    /// the place `turn` times round the neck is another one.
    fn place(self, p: Vec2, twist: f64, turn: i32) -> Vec3 {
        match self.kind {
            SurfaceKind::Wormhole => {
                let (c, a) = self.neck();
                let v = (p.length() / a).ln();
                let u = p.y.atan2(p.x);
                let (sin, cos) = (twist * TAU / 4.0).sin_cos();
                let (s, t) = u.sin_cos();
                Vec3::new(
                    c * (cos * v.cosh() * t + sin * v.sinh() * s),
                    c * (cos * v.cosh() * s - sin * v.sinh() * t),
                    c * (cos * v + sin * (u + TAU * f64::from(turn))),
                )
            }
            SurfaceKind::Saddle => {
                let (u, v) = (p.x / self.unit(), p.y / self.unit());
                let k = self.size * self.unit();
                Vec3::new(
                    u * (1.0 + k * k * (v * v - u * u / 3.0)),
                    v * (1.0 + k * k * (u * u - v * v / 3.0)),
                    k * (u * u - v * v),
                )
            }
            SurfaceKind::Ring => {
                let u = p.x / self.unit();
                let part = self.size;
                let root = (1.0 - part * part).sqrt();
                let (sin, cos) = (p.y / self.unit() * root / part).sin_cos();
                // Where the circle of the tube is at this height of the chart.
                let below = 1.0 - part * cos;
                let out = root * root / below;
                Vec3::new(out * u.cos(), out * u.sin(), part * root * sin / below)
            }
            SurfaceKind::Wheel => {
                let spot = self
                    .wheel()
                    .map_or_else(Default::default, |w| w.at(p.length()));
                let out = p * (spot.factor() / self.unit());
                Vec3::new(out.x, out.y, spot.z / self.unit())
            }
        }
    }

    /// The distances from the middle of space between which the surface dissolves; `None` for the ring, all of which
    /// is there.
    pub(crate) fn fade(self) -> Option<(f64, f64)> {
        match self.kind {
            SurfaceKind::Wormhole => Some(WORMHOLE_FADE),
            SurfaceKind::Saddle => Some(SADDLE_FADE),
            SurfaceKind::Ring => None,
            SurfaceKind::Wheel => {
                let far = self.wheel()?.extent / self.unit();
                Some((far + WHEEL_FADE.0, far + WHEEL_FADE.1))
            }
        }
    }

    /// Which turns of the surface are shown: one, or several once it has begun to twist open.
    pub(crate) fn turns(self, pose: Pose) -> std::ops::RangeInclusive<i32> {
        if self.kind == SurfaceKind::Wormhole && pose.twist > 0.0 {
            -TURNS..=TURNS
        } else {
            0..=0
        }
    }

    /// Lines of the chart that lie along the surface: rays and circles round the neck or the axis, or two families of straight
    /// lines. With a view and a step, as far as they are in it, otherwise as far as the surface is seen in space.
    pub(crate) fn net(self, view: Option<(Vec2, Vec2, f64)>) -> Vec<Vec<Vec2>> {
        let mut out = Vec::new();
        match self.kind {
            SurfaceKind::Wormhole => {
                let (_, a) = self.neck();
                // Even steps of the logarithm make squares of the picture on both sides of the neck.
                let far = match view {
                    Some((lo, hi, _)) => {
                        let corner =
                            Vec2::new(lo.x.abs().max(hi.x.abs()), lo.y.abs().max(hi.y.abs()));
                        (corner.length() / a).ln().clamp(1.0, 12.0)
                    }
                    None => self.reach(),
                };
                let step = TAU / NET_AROUND as f64;
                let rows = (far / step).ceil() as i32;
                let end = f64::from(rows) * step;
                let at = |v: f64, u: f64| Vec2::new(u.cos(), u.sin()) * (a * v.exp());
                for k in 0..NET_AROUND {
                    let u = k as f64 * step - TAU / 2.0;
                    out.push(if view.is_some() {
                        vec![at(-end, u), at(end, u)]
                    } else {
                        (0..=NET_STEPS)
                            .map(|i| at(end * (2.0 * i as f64 / NET_STEPS as f64 - 1.0), u))
                            .collect()
                    });
                }
                for row in -rows..=rows {
                    let v = f64::from(row) * step;
                    // Not quite round: at the end of a turn a twisted surface goes on elsewhere.
                    out.push(
                        (0..=NET_STEPS)
                            .map(|i| {
                                let part = i as f64 / NET_STEPS as f64 - 0.5;
                                at(v, TAU * part * (1.0 - 1e-12))
                            })
                            .collect(),
                    );
                }
            }
            SurfaceKind::Saddle => {
                let (step, lo, hi) = match view {
                    Some((lo, hi, step)) => (step, lo, hi),
                    None => {
                        let far = self.reach();
                        (far / 14.0, Vec2::new(-far, -far), Vec2::new(far, far))
                    }
                };
                let count =
                    |from: f64, to: f64| (from / step).ceil() as i32..=(to / step).floor() as i32;
                let line = |from: Vec2, to: Vec2| -> Vec<Vec2> {
                    let steps = if view.is_some() { 1 } else { NET_STEPS };
                    (0..=steps)
                        .map(|i| from + (to - from) * (i as f64 / steps as f64))
                        .collect()
                };
                for k in count(lo.x, hi.x) {
                    let x = f64::from(k) * step;
                    out.push(line(Vec2::new(x, lo.y), Vec2::new(x, hi.y)));
                }
                for k in count(lo.y, hi.y) {
                    let y = f64::from(k) * step;
                    out.push(line(Vec2::new(lo.x, y), Vec2::new(hi.x, y)));
                }
            }
            SurfaceKind::Ring => {
                let Some(glue) = self.glue() else {
                    return out;
                };
                let (w, h) = (glue.width / 2.0, glue.height / 2.0);
                let rows = (glue.height / glue.width * NET_AROUND as f64)
                    .round()
                    .max(4.0) as usize;
                let line = |from: Vec2, to: Vec2| -> Vec<Vec2> {
                    let steps = if view.is_some() { 1 } else { NET_STEPS };
                    (0..=steps)
                        .map(|i| from + (to - from) * (i as f64 / steps as f64))
                        .collect()
                };
                for k in 0..NET_AROUND {
                    let x = glue.width * k as f64 / NET_AROUND as f64 - w;
                    out.push(line(Vec2::new(x, -h), Vec2::new(x, h)));
                }
                for k in 0..rows {
                    let y = glue.height * k as f64 / rows as f64 - h;
                    out.push(line(Vec2::new(-w, y), Vec2::new(w, y)));
                }
            }
            SurfaceKind::Wheel => {
                let Some(wheel) = self.wheel() else {
                    return out;
                };
                let far = match view {
                    Some((lo, hi, _)) => {
                        let corner =
                            Vec2::new(lo.x.abs().max(hi.x.abs()), lo.y.abs().max(hi.y.abs()));
                        wheel.at(corner.length()).s
                    }
                    None => self.reach(),
                };
                // Even steps along the outline: in the drawing the circles are as far apart as the surface is stretched.
                let step = match view {
                    Some((_, _, step)) => step.max(far / 60.0),
                    None => far / WHEEL_ROWS as f64,
                };
                let at = |s: f64, u: f64| Vec2::new(u.cos(), u.sin()) * wheel.at_length(s).rho;
                for k in 0..NET_AROUND {
                    let u = TAU * k as f64 / NET_AROUND as f64;
                    let steps = if view.is_some() { 1 } else { NET_STEPS };
                    // Every third goes to the middle: more would only fill it.
                    let from = if k % 3 == 0 { 0.0 } else { step.min(far) };
                    out.push(
                        (0..=steps)
                            .map(|i| at(from + (far - from) * i as f64 / steps as f64, u))
                            .collect(),
                    );
                }
                for row in 1..=(far / step).floor() as i32 {
                    let s = f64::from(row) * step;
                    out.push(
                        (0..=NET_STEPS)
                            .map(|i| at(s, TAU * i as f64 / NET_STEPS as f64))
                            .collect(),
                    );
                }
            }
        }
        out
    }

    /// The surface as small faces, for a picture that fills it: a grid of places of the chart, `rows` of `columns`.
    pub(crate) fn mesh(self) -> (usize, Vec<Vec2>) {
        let (columns, rows) = match self.kind {
            SurfaceKind::Wormhole => (64, 40),
            SurfaceKind::Saddle => (44, 44),
            SurfaceKind::Ring => (72, 36),
            SurfaceKind::Wheel => (64, 56),
        };
        let wheel = self.wheel().map(|w| (w, self.reach()));
        let at = |i: usize, j: usize| {
            let (s, t) = (
                i as f64 / columns as f64 - 0.5,
                j as f64 / rows as f64 - 0.5,
            );
            match self.kind {
                SurfaceKind::Wormhole => {
                    let u = TAU * s * (1.0 - 1e-12);
                    Vec2::new(u.cos(), u.sin()) * (self.neck().1 * (2.0 * t * self.reach()).exp())
                }
                SurfaceKind::Saddle => Vec2::new(s, t) * (2.0 * self.reach()),
                SurfaceKind::Ring => {
                    let glue = self.glue().map_or((0.0, 0.0), |g| (g.width, g.height));
                    Vec2::new(glue.0 * s, glue.1 * t)
                }
                SurfaceKind::Wheel => {
                    let out = |(w, far): &(Rc<Wheel>, f64)| w.at_length((t + 0.5) * far).rho;
                    let u = TAU * s;
                    Vec2::new(u.cos(), u.sin()) * wheel.as_ref().map_or(0.0, out)
                }
            }
        };
        let places = (0..=rows)
            .flat_map(|j| (0..=columns).map(move |i| (i, j)))
            .map(|(i, j)| at(i, j))
            .collect();
        (columns + 1, places)
    }

    /// The place of the chart under the ray from `origin` along `direction`, the nearest that is well seen.
    pub(crate) fn under(self, origin: Vec3, direction: Vec3, pose: Pose) -> Option<Vec2> {
        let (columns, places) = self.mesh();
        let seen = self
            .fade()
            .map_or(f64::INFINITY, |(from, to)| 0.5 * (from + to));
        let mut best: Option<(f64, Vec2)> = None;
        for turn in self.turns(pose) {
            let up: Vec<Vec3> = places.iter().map(|p| self.embed(*p, pose, turn)).collect();
            for j in 0..places.len() / columns - 1 {
                for i in 0..columns - 1 {
                    let k = j * columns + i;
                    for [a, b, c] in [
                        [k, k + 1, k + columns + 1],
                        [k, k + columns + 1, k + columns],
                    ] {
                        let (p, e, f) = (up[a], up[b].sub(up[a]), up[c].sub(up[a]));
                        let h = direction.cross(f);
                        let det = e.dot(h);
                        if det.abs() <= 1e-14 {
                            continue;
                        }
                        let s = origin.sub(p);
                        let q = s.cross(e);
                        let (u, v) = (s.dot(h) / det, direction.dot(q) / det);
                        let t = f.dot(q) / det;
                        let hit = u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 && t > 0.0;
                        if !hit || p.length() > seen || best.is_some_and(|(near, _)| near <= t) {
                            continue;
                        }
                        let (a, b, c) = (places[a], places[b], places[c]);
                        best = Some((t, a + (b - a) * u + (c - a) * v));
                    }
                }
            }
        }
        // From the flat face to the surface itself, by Newton's method across the ray.
        let (_, mut at) = best?;
        let across = {
            let side = if direction.x.abs() < 0.6 * direction.length() {
                Vec3::new(1.0, 0.0, 0.0)
            } else {
                Vec3::new(0.0, 1.0, 0.0)
            };
            let one = direction.cross(side).normalized()?;
            (one, direction.cross(one).normalized()?)
        };
        // The turn the face was on does not matter: a step is small, and all turns are the same surface.
        let turn = self.turns(pose).min_by(|m, n| {
            let off = |turn: i32| {
                let gap = self.embed(at, pose, turn).sub(origin);
                gap.dot(across.0).hypot(gap.dot(across.1))
            };
            off(*m).total_cmp(&off(*n))
        })?;
        let miss = |p: Vec2| {
            let gap = self.embed(p, pose, turn).sub(origin);
            Vec2::new(gap.dot(across.0), gap.dot(across.1))
        };
        for _ in 0..8 {
            let h = 1e-5 * at.length().max(self.size.max(1e-3));
            let off = miss(at);
            let (x, y) = (
                (miss(at + Vec2::new(h, 0.0)) - off) * (1.0 / h),
                (miss(at + Vec2::new(0.0, h)) - off) * (1.0 / h),
            );
            let det = x.x * y.y - x.y * y.x;
            let step =
                Vec2::new(off.x * y.y - off.y * y.x, x.x * off.y - x.y * off.x) * (1.0 / det);
            // Where the ray only grazes the surface the face is as good as it gets.
            if !step.is_finite() || step.length() > 0.2 * at.length().max(1.0) {
                break;
            }
            at = at - step;
        }
        match self.glue() {
            Some(glue) => glue.wrap(at).map(|(p, _)| p),
            None => at.is_valid().then_some(at),
        }
    }
}

/// The arc of an angle in space, how far beyond it its size is written, and how far a dimension line stands off.
pub(crate) const ANGLE_ARC: f64 = 0.24;
pub(crate) const ANGLE_WORDS: f64 = 1.7;
pub(crate) const DIMENSION_OFFSET: f64 = 0.16;
/// How far a curve on a surface may be from the pieces it is drawn in, and how long a piece may be, in space.
const FLAT: f64 = 0.002;
const LONG: f64 = 0.5;
/// How many squares the inside of a polygon is cut into each way.
const PAVING: usize = 18;

/// The part of a polygon where one coordinate is between two values.
pub(crate) fn between(ring: &[Vec2], of: impl Fn(&Vec2) -> f64, lo: f64, hi: f64) -> Vec<Vec2> {
    let cut = |ring: &[Vec2], keep: f64, limit: f64| -> Vec<Vec2> {
        let mut out = Vec::with_capacity(ring.len() + 2);
        for (i, a) in ring.iter().enumerate() {
            let b = &ring[(i + 1) % ring.len()];
            let (s, t) = ((of(a) - limit) * keep, (of(b) - limit) * keep);
            if s >= 0.0 {
                out.push(*a);
            }
            if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
                out.push(*a + (*b - *a) * (s / (s - t)));
            }
        }
        out
    };
    cut(&cut(ring, 1.0, lo), -1.0, hi)
}

impl SurfaceConfig {
    /// The place in space above `p` that goes on from a place at the angle `near` round the neck, and its own angle: a
    /// surface that is twisted goes on to its next turn.
    fn follow(self, p: Vec2, pose: Pose, near: f64) -> (Vec3, f64) {
        let u = p.y.atan2(p.x);
        let turn = ((near - u) / TAU).round();
        (self.embed(p, pose, turn as i32), u + TAU * turn)
    }

    /// A curve of the chart laid on the surface, beginning on the given turn, in steps so small that it bends with it.
    fn lay(self, run: &[Vec2], pose: Pose, turn: i32) -> Vec<Vec3> {
        let Some(first) = run.first() else {
            return Vec::new();
        };
        let start = first.y.atan2(first.x) + TAU * f64::from(turn);
        let mut last = self.follow(*first, pose, start);
        let mut out = vec![last.0];
        for w in run.windows(2) {
            let next = self.follow(w[1], pose, last.1);
            self.bend([w[0], w[1]], [last, next], pose, 6, &mut out);
            out.push(next.0);
            last = next;
        }
        out
    }

    /// The places between two of a curve where it leaves the straight way between them.
    fn bend(
        self,
        chart: [Vec2; 2],
        ends: [(Vec3, f64); 2],
        pose: Pose,
        depth: usize,
        out: &mut Vec<Vec3>,
    ) {
        let along = ends[1].0.sub(ends[0].0);
        let long = along.length() > LONG;
        // Where the straight way between them comes nearest to the middle of space: beyond the fade nothing is seen.
        let hidden = self.fade().is_some_and(|(_, end)| {
            let t =
                (-ends[0].0.dot(along) / along.dot(along).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            ends[0].0.add(along.scale(t)).length() > end + if long { LONG } else { 0.0 }
        });
        if depth == 0 || hidden {
            return;
        }
        let at = (chart[0] + chart[1]) * 0.5;
        let middle = self.follow(at, pose, 0.5 * (ends[0].1 + ends[1].1));
        let straight = ends[0].0.add(ends[1].0).scale(0.5);
        if middle.0.sub(straight).length() < FLAT && !long {
            return;
        }
        self.bend([chart[0], at], [ends[0], middle], pose, depth - 1, out);
        out.push(middle.0);
        self.bend([at, chart[1]], [middle, ends[1]], pose, depth - 1, out);
    }

    /// The inside of an outline of the chart as triangles on the surface: it is cut along the lines of a square grid,
    /// so that they bend with it.
    fn paved(self, outline: &[Vec2], pose: Pose, turn: i32) -> Vec<Vec<Vec3>> {
        let (mut lo, mut hi) = (outline[0], outline[0]);
        for p in outline {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let mut out = Vec::new();
        let step = (hi - lo) * (1.0 / PAVING as f64);
        for j in 0..PAVING {
            let y = lo.y + step.y * j as f64;
            let row = between(outline, |p| p.y, y, y + step.y);
            for i in 0..PAVING {
                let x = lo.x + step.x * i as f64;
                let piece = between(&row, |p| p.x, x, x + step.x);
                let Some(first) = piece.first() else { continue };
                let near = first.y.atan2(first.x) + TAU * f64::from(turn);
                let up: Vec<Vec3> = piece
                    .iter()
                    .map(|p| self.follow(*p, pose, near).0)
                    .collect();
                let hidden = |p: &Vec3| self.fade().is_some_and(|(_, end)| p.length() > end);
                if up.iter().all(hidden) {
                    continue;
                }
                out.extend((2..up.len()).map(|k| vec![up[0], up[k - 1], up[k]]));
            }
        }
        out
    }

    /// A run in space without what has dissolved.
    fn seen(self, run: Vec<Vec3>, out: &mut Vec<Vec<Vec3>>) {
        let Some((_, end)) = self.fade() else {
            out.push(run);
            return;
        };
        // A point beyond is kept next to one that is seen, so that the line dissolves rather than stops.
        let near: Vec<bool> = run.iter().map(|p| p.length() < end).collect();
        let kept = |i: usize| near[i.saturating_sub(1)..(i + 2).min(near.len())].contains(&true);
        let mut start = None;
        for i in 0..=run.len() {
            let on = i < run.len() && kept(i);
            match (start, on) {
                (None, true) => start = Some(i),
                (Some(from), false) => {
                    if i - from > 1 {
                        out.push(run[from..i].to_vec());
                    }
                    start = None;
                }
                _ => {}
            }
        }
    }

    /// Runs of the chart on every turn that is shown.
    fn laid<'a>(
        self,
        runs: impl Iterator<Item = &'a [Vec2]> + Clone,
        pose: Pose,
    ) -> Vec<Vec<Vec3>> {
        let mut out = Vec::new();
        for turn in self.turns(pose) {
            for run in runs.clone() {
                self.seen(self.lay(run, pose, turn), &mut out);
            }
        }
        out
    }
}

impl Construction {
    /// The same construction on a surface of the Riemannian plane, or on the plane of the black holes or of the cosmic strings, every point where
    /// it was in the chart, or in the rectangle when both are glued. Refused when something has no meaning or no place there; with `remove`, that is deleted
    /// instead, with what is built on it.
    pub(crate) fn on_surface(
        &self,
        surface: Option<SurfaceConfig>,
        strings: bool,
        remove: bool,
    ) -> Result<Result<Self, Blockers>, GeometryError> {
        let mut out = if self.is_riemannian() {
            self.clone()
        } else {
            match self.switched(GeometryFamily::Riemannian, remove)? {
                Ok(out) => out,
                Err(blockers) => return Ok(Err(blockers)),
            }
        };
        if surface.is_some() || out.geometry.strings != strings {
            out.leave_holes()?;
        }
        if let Some(glue) = surface.and_then(|s| s.glue()) {
            let mut outside = Vec::new();
            let (carried, glued) = (self.carried_to(Some(glue)), self.sheet().is_some());
            for object in &mut out.objects {
                match &mut object.kind {
                    ObjectKind::Point { position } | ObjectKind::Text { position, .. } if glued => {
                        let at = carried(*position);
                        *position = glue.wrap(at).map_or(at, |(p, _)| p);
                    }
                    ObjectKind::Point { position }
                        if glue.wrap(*position).map(|(p, _)| p) != Some(*position) =>
                    {
                        outside.push(object.id);
                    }
                    ObjectKind::Text { position, .. } => {
                        *position = glue.wrap(*position).map_or(*position, |(p, _)| p);
                    }
                    _ => {}
                }
            }
            if !remove && !outside.is_empty() {
                return Ok(Err(Blockers {
                    objects: outside,
                    ..Blockers::default()
                }));
            }
            for id in outside {
                if out.get(id).is_some() {
                    out.remove_object(id)?;
                }
            }
        }
        out.geometry.surface = surface;
        out.geometry.strings = strings;
        out.validate()?;
        Ok(Ok(out))
    }

    /// Leaves the black holes behind, which are another metric. A centre goes with its hole unless something else is built
    /// on it.
    pub(crate) fn leave_holes(&mut self) -> Result<(), GeometryError> {
        let centers: Vec<ObjectId> = self
            .objects
            .iter()
            .filter_map(|o| match o.kind {
                ObjectKind::Hole { center, .. } => Some(center),
                _ => None,
            })
            .collect();
        self.objects
            .retain(|o| !matches!(o.kind, ObjectKind::Hole { .. }));
        for center in centers {
            let used = |o: &GeometryObject| o.kind.dependencies().contains(&center);
            if self.get(center).is_some() && !self.objects.iter().any(used) {
                self.remove_object(center)?;
            }
        }
        Ok(())
    }

    /// Gives the surface another size. On a ring the points keep their place round the tube.
    pub(crate) fn with_surface_size(&self, size: f64) -> Result<Self, GeometryError> {
        let mut out = self.clone();
        let Some(surface) = &mut out.geometry.surface else {
            return Err(GeometryError::InvalidProject(
                "this plane has no surface to change".into(),
            ));
        };
        let was = surface.glue();
        surface.size = size;
        if let (Some(was), Some(now)) = (was, surface.glue()) {
            for object in &mut out.objects {
                if let ObjectKind::Point { position } | ObjectKind::Text { position, .. } =
                    &mut object.kind
                {
                    position.y *= now.height / was.height;
                }
            }
        }
        out.validate()?;
        Ok(out)
    }

    /// The nodes of the outline of the potter's wheel.
    pub(crate) fn outline_nodes(&self) -> Option<&Corners> {
        let surface = self.geometry.surface.as_ref()?;
        (surface.kind == SurfaceKind::Wheel).then_some(&surface.outline)
    }

    /// Gives the potter's wheel another outline.
    pub(crate) fn with_outline(&self, outline: Corners) -> Result<Self, GeometryError> {
        let mut out = self.clone();
        match &mut out.geometry.surface {
            Some(surface) if surface.kind == SurfaceKind::Wheel => surface.outline = outline,
            _ => {
                return Err(GeometryError::InvalidProject(
                    "this plane has no outline to change".into(),
                ))
            }
        }
        out.validate()?;
        Ok(out)
    }

    /// The outline of the potter's wheel and where it can be taken hold of, as `(r, z)` in units of the picture in space, the axis
    /// at `r = 0`: points along the curve, up to where the cone after it dissolves, and the handles. Nothing on another surface.
    pub fn outline(&self) -> Option<(Vec<Vec2>, Vec<crate::shape::Handle>)> {
        const POINTS: usize = 160;
        let surface = self.geometry.surface?;
        // Shaped whole, however far it is unrolled just now.
        let whole = SurfaceConfig {
            size: 1.0,
            ..surface
        };
        let (wheel, far) = (whole.wheel()?, whole.reach());
        let curve = (0..=POINTS)
            .map(|i| wheel.at_length(far * i as f64 / POINTS as f64))
            .map(|spot| Vec2::new(spot.r, spot.z) * (1.0 / WHEEL_UNIT))
            .collect();
        let mut handles = wheel::handles(&surface.outline);
        for handle in &mut handles {
            handle.at = handle.at * (1.0 / WHEEL_UNIT);
        }
        Some((curve, handles))
    }

    /// The same document with a handle of the outline dragged to `to`, and where the handle is then.
    pub(crate) fn outlined(&self, handle: usize, to: Vec2) -> Option<(Self, Vec2)> {
        let (outline, at) = wheel::dragged(self.outline_nodes()?, handle, to * WHEEL_UNIT)?;
        Some((self.with_outline(outline).ok()?, at * (1.0 / WHEEL_UNIT)))
    }

    /// The `(r, z)` of the outline that a ray of the 3D view comes nearest to in the plane through the axis that faces it.
    pub fn outline_under(&self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        self.outline_nodes()?;
        let level = direction.x.hypot(direction.y);
        if level <= 0.0 {
            return None;
        }
        let across = Vec2::new(-direction.y / level, direction.x / level);
        let t = -(origin.x * direction.x + origin.y * direction.y) / (level * level);
        let at = origin.add(direction.scale(t));
        let r = (at.x * across.x + at.y * across.y).abs();
        Some(Vec2::new(r, at.z))
    }

    /// Whether the 3D view of this document is a surface of the Riemannian plane.
    pub fn on_curved_surface(&self) -> bool {
        self.geometry.surface.is_some()
    }

    /// The name of the outline of the potter's wheel, when it is one of those to begin with.
    pub fn outline_name(&self) -> Option<&'static str> {
        wheel::named(self.outline_nodes()?)
    }

    /// Which surface the 3D view shows and what of it: its kind, its size, its twist, how far it has risen, and the nodes of its outline. Empty when
    /// it is none of them.
    pub fn curved_surface_state(&self, pose: Pose) -> Vec<f64> {
        self.geometry.surface.map_or_else(Vec::new, |s| {
            let nodes = s.outline.as_slice().iter().flat_map(|p| [p.x, p.y]);
            [f64::from(s.kind as u8), s.size, pose.twist, pose.rise]
                .into_iter()
                .chain(nodes)
                .collect()
        })
    }

    /// The net of the surface in space. It changes only with the surface and its twist.
    pub fn curved_surface_net(&self, pose: Pose) -> Vec<Vec<Vec3>> {
        let Some(surface) = self.geometry.surface else {
            return Vec::new();
        };
        let net = surface.net(None);
        surface.laid(net.iter().map(Vec::as_slice), pose)
    }

    /// The distances from the middle of space between which the surface dissolves.
    pub fn curved_surface_fade(&self) -> Option<(f64, f64)> {
        self.geometry.surface?.fade()
    }

    /// The surface as a grid of places in space, for each turn that is shown: how many there are in a row, and then
    /// `x, y, z` and the curvature (see [`Self::riemann_tint`]) of each.
    pub fn curved_surface_mesh(&self, pose: Pose) -> Vec<f64> {
        let Some(surface) = self.geometry.surface else {
            return Vec::new();
        };
        let (columns, places) = surface.mesh();
        let tint = self.riemann_tints(&places);
        let mut out = vec![columns as f64, places.len() as f64];
        for turn in surface.turns(pose) {
            for (p, k) in places.iter().zip(&tint) {
                let at = surface.embed(*p, pose, turn);
                out.extend([at.x, at.y, at.z, *k]);
            }
        }
        out
    }

    /// The place of the chart under a ray of the 3D view.
    pub fn curved_surface_under(&self, origin: Vec3, direction: Vec3, pose: Pose) -> Option<Vec2> {
        self.geometry.surface?.under(origin, direction, pose)
    }

    /// The figure on the surface as 3D items: lines, points, measurements, angles and texts.
    pub fn curved_surface_items(&self, pose: Pose) -> Vec<Item> {
        let Some(surface) = self.geometry.surface else {
            return Vec::new();
        };
        // How many pixels a unit of the chart has in a picture where one of space has 100.
        let pixels = 100.0 / surface.unit();
        let mut out = Vec::new();
        let curves: std::collections::HashMap<ObjectId, Vec<f64>> =
            self.riemann_curves(pixels, 0.25).into_iter().collect();
        let positions = self.riemann_positions();
        let line = |object: &GeometryObject, runs: &[Vec<Vec2>], opacity: f64| {
            let mut item = Item::polyline(None, surface.laid(runs.iter().map(Vec::as_slice), pose));
            let style = object.style.as_ref();
            item.id = Some(object.id.0);
            item.color = style.and_then(|s| s.color.clone());
            item.opacity = style.and_then(|s| s.opacity).unwrap_or(1.0) * opacity;
            item
        };
        let words = |object: &GeometryObject, words: String, at: Vec2| Item {
            id: Some(object.id.0),
            label: Some(words),
            hidden: false,
            color: object.style.as_ref().and_then(|s| s.color.clone()),
            opacity: 1.0,
            detail: 0,
            kind: ItemKind::Label {
                position: surface.embed(at, pose, 0),
            },
        };
        for object in self.objects.iter().filter(|o| !o.hidden) {
            if let Some(curve) = curves.get(&object.id) {
                for (strength, runs) in drawn_runs(curve) {
                    out.push(line(object, &runs, strength));
                }
                if matches!(object.kind, ObjectKind::Polygon { .. }) {
                    // Its inside, as triangles that are not worth a name each.
                    let outline = self.riemann_outline(object.id, pixels);
                    if outline.len() > 2 {
                        let faces = surface
                            .turns(pose)
                            .flat_map(|turn| surface.paved(&outline, pose, turn))
                            .collect();
                        let mut inside = Item::polyline(Some(FILL.into()), faces);
                        inside.id = Some(object.id.0);
                        inside.color = object.style.as_ref().and_then(|s| s.color.clone());
                        inside.opacity = 0.16;
                        out.push(inside);
                    }
                }
            } else if let (true, Some(at)) = (object.kind.is_point(), positions.get(&object.id)) {
                for turn in surface.turns(pose) {
                    // Its name is written once.
                    let name = object
                        .label
                        .clone()
                        .unwrap_or_else(|| format!("P{}", object.id.0));
                    let mut point =
                        Item::point((turn == 0).then_some(name), surface.embed(*at, pose, turn));
                    point.id = Some(object.id.0);
                    point.color = object.style.as_ref().and_then(|s| s.color.clone());
                    out.push(point);
                }
            }
        }
        for (id, vertex, first, sweep, size) in self.riemann_angles() {
            let Some(object) = self.get(id).filter(|o| !o.hidden) else {
                continue;
            };
            // As large in space wherever it is: the chart is stretched evenly every way.
            let radius = ANGLE_ARC * surface.unit() / self.riemann_factor(vertex);
            let at = |part: f64, radius: f64| {
                let (sin, cos) = (first + sweep * part).sin_cos();
                vertex + Vec2::new(cos, sin) * radius
            };
            let mark = angle_mark(object.style.as_ref(), sweep, self.is_right_angle(size));
            let run = |run: &Vec<(f64, f64)>| {
                run.iter()
                    .map(|(part, distance)| at(*part, radius * distance))
                    .collect()
            };
            let runs: Vec<Vec<Vec2>> = mark.runs.iter().map(run).collect();
            out.push(line(object, &runs, 0.85));
            if object.style.as_ref().is_some_and(|s| s.size_hidden) {
                continue;
            }
            out.push(words(
                object,
                format!("{:.1}°", size.to_degrees()),
                at(0.5, radius * (ANGLE_WORDS + mark.outward)),
            ));
        }
        let texts = self.text_positions();
        let scale = crate::measure::DIMENSION_OFFSET_PX / (DIMENSION_OFFSET * surface.unit());
        for m in self.with_turns(self.riemann_measurements(scale), scale) {
            let Some(object) = self.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let most = CARRIED_LENGTH * surface.unit();
            for (strength, arrows) in turned_arrows(self, *quantity, targets, most) {
                out.push(line(object, &arrows, strength));
            }
            if let Some(d) = &m.dimension {
                let runs: Vec<Vec<Vec2>> = std::iter::once(&d.line)
                    .chain(d.feet.iter())
                    .flat_map(|run| run.split(|p| p.x.is_nan()))
                    .filter(|run| run.len() > 1)
                    .map(<[Vec2]>::to_vec)
                    .collect();
                out.push(line(object, &runs, 0.7));
            }
            out.push(words(object, quantity.written(m.value), m.anchor));
        }
        let live = self.live_texts();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            if let (ObjectKind::Text { content, .. }, Some(at)) =
                (&object.kind, texts.get(&object.id))
            {
                let shown = live.get(&object.id).map_or(content, |text| &text.shown);
                out.push(words(object, shown.clone(), *at));
            }
        }
        out
    }
}

/// The label of the triangles that fill a polygon on a surface.
const FILL: &str = "fill";

/// The pieces of a drawn curve by how strongly they show, without the other marks.
fn drawn_runs(curve: &[f64]) -> Vec<(f64, Vec<Vec<Vec2>>)> {
    let mut out: Vec<(f64, Vec<Vec<Vec2>>)> = vec![(1.0, vec![Vec::new()])];
    for p in curve.chunks(2) {
        if !p[0].is_nan() {
            if let Some(run) = out.last_mut().and_then(|(_, runs)| runs.last_mut()) {
                run.push(Vec2::new(p[0], p[1]));
            }
        } else if p[1] <= 0.0 {
            out.push((-p[1], vec![Vec::new()]));
        } else if let Some((_, runs)) = out.last_mut() {
            runs.push(Vec::new());
        }
    }
    for (_, runs) in &mut out {
        runs.retain(|run| run.len() > 1);
    }
    out.retain(|(_, runs)| !runs.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conformal::Field;
    use crate::measure::Quantity;
    use crate::History;
    use std::f64::consts::PI;

    const ALL: [SurfaceConfig; 5] = [
        surface(SurfaceKind::Wormhole, 1.3),
        surface(SurfaceKind::Saddle, 0.25),
        surface(SurfaceKind::Ring, 0.6),
        surface(SurfaceKind::Ring, 0.2),
        surface(SurfaceKind::Ring, 0.8),
    ];

    fn posed(twist: f64) -> Pose {
        Pose { twist, rise: 1.0 }
    }

    const fn surface(kind: SurfaceKind, size: f64) -> SurfaceConfig {
        SurfaceConfig {
            kind,
            size,
            outline: Corners::NONE,
        }
    }

    fn wheel(name: &str, size: f64) -> SurfaceConfig {
        SurfaceConfig {
            outline: wheel::outline(name).unwrap(),
            ..surface(SurfaceKind::Wheel, size)
        }
    }

    fn wheels() -> Vec<SurfaceConfig> {
        let names = ["cone", "bowl", "bell", "vase", "horn"];
        let mut out: Vec<_> = names.iter().map(|name| wheel(name, 1.0)).collect();
        out.push(wheel("vase", 0.6));
        out
    }

    fn all() -> Vec<SurfaceConfig> {
        [&ALL[..], &wheels()].concat()
    }

    fn field(surface: SurfaceConfig) -> Field {
        let neck = surface.kind == SurfaceKind::Wormhole;
        Field {
            shape: surface.shape(),
            holes: Vec::from_iter(neck.then_some((Vec2::ZERO, surface.size))),
            wheel: surface.wheel(),
        }
    }

    fn plane(surface: SurfaceConfig) -> Construction {
        Construction::new()
            .on_surface(Some(surface), false, false)
            .unwrap()
            .unwrap()
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn value(c: &Construction, id: ObjectId) -> Option<f64> {
        c.measurements(50.0).into_iter().find(|m| m.id == id)?.value
    }

    /// Places spread over the part of the chart that is used, the same ones every time.
    fn places(surface: SurfaceConfig, count: usize) -> Vec<Vec2> {
        let mut seed = 7_u64;
        let mut random = || {
            seed = seed * 16807 % 2_147_483_647;
            seed as f64 / 2_147_483_647.0 - 0.5
        };
        let (w, h) = surface.glue().map_or((9.0, 7.0), |g| (g.width, g.height));
        (0..count)
            .map(|_| Vec2::new(random() * w, random() * h))
            .collect()
    }

    #[test]
    fn lengths_in_space_are_those_of_the_plane_however_far_it_is_twisted() {
        for s in all() {
            let field = field(s);
            for twist in [0.0, 0.3, 1.0].map(posed) {
                for (i, p) in places(s, 40).into_iter().enumerate() {
                    let way = Vec2::new((i as f64).cos(), (i as f64).sin());
                    let h = 1e-5;
                    let (a, b) = (
                        s.embed(p - way * h, twist, 0),
                        s.embed(p + way * h, twist, 0),
                    );
                    let gone = a.sub(b).length() * s.unit() / (2.0 * h);
                    if (p - way * h).y.signum() != (p + way * h).y.signum() {
                        continue; // where one turn ends
                    }
                    let asked = field.factor(p);
                    assert!(
                        (gone / asked - 1.0).abs() < 1e-6,
                        "{s:?} {twist:?} {p:?}: {gone} {asked}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_curvature_of_the_whole_ring_is_nothing_and_its_strongest_is_known() {
        for s in all() {
            let field = field(s);
            let most = field.strongest();
            for p in places(s, 200) {
                assert!(
                    field.curvature(p).abs() <= most * (1.0 + 1e-9),
                    "{s:?} {p:?}"
                );
            }
            let Some(glue) = s.glue() else { continue };
            const N: usize = 400;
            let (sum, size) = (0..N)
                .map(|i| {
                    let p = Vec2::new(0.0, glue.height * (i as f64 / N as f64 - 0.5));
                    field.curvature(p) * field.factor(p).powi(2)
                })
                .fold((0.0, 0.0), |(sum, size), k| (sum + k, size + k.abs()));
            assert!(sum.abs() < 1e-9 * size, "{s:?}: {sum} of {size}");
        }
    }

    #[test]
    fn the_two_planes_of_a_wormhole_are_alike() {
        let s = ALL[0];
        let field = field(s);
        let over = |p: Vec2| p * (s.size * s.size / (p.x * p.x + p.y * p.y));
        let at = places(s, 40);
        for w in at.windows(2) {
            let here = field.join(w[0], w[1]).unwrap().length;
            let there = field.join(over(w[0]), over(w[1])).unwrap().length;
            assert!((here / there - 1.0).abs() < 1e-7, "{here} {there}");
        }
        // The shortest way round the neck is the circle there.
        let mut c = plane(s);
        let a = point(&mut c, s.size, 0.0);
        let b = point(&mut c, 0.0, s.size);
        let d = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let quarter = TAU / 4.0 * 2.0 * s.size;
        assert!((value(&c, d).unwrap() / quarter - 1.0).abs() < 1e-7);
    }

    #[test]
    fn no_ray_reaches_a_point_sooner_than_the_line_to_it() {
        for s in [&ALL[2..], &wheels()].concat() {
            let field = field(s);
            for w in places(s, 16).windows(2) {
                let (a, b) = (w[0], w[1]);
                let line = field.join(a, b).unwrap();
                let back = field.join(b, a).unwrap();
                assert!((line.length / back.length - 1.0).abs() < 1e-7);
                let end = line.nodes[line.nodes.len() - 1].at;
                assert!(field.close(b, end).distance(end) < 1e-8);
                // The first ray of a dense fan that passes close by the end, with what it still had to go.
                const RAYS: usize = 1440;
                let mut best = f64::INFINITY;
                for k in 0..RAYS {
                    let u = TAU * k as f64 / RAYS as f64;
                    let way = Vec2::new(u.cos(), u.sin());
                    for w in field.trace(a, way, line.length * 1.02, true).windows(2) {
                        let b = field.close(b, w[0].at) - w[0].at;
                        let d = w[1].at - w[0].at;
                        let t = ((b.x * d.x + b.y * d.y) / (d.x * d.x + d.y * d.y)).clamp(0.0, 1.0);
                        let off = (d * t).distance(b) * field.factor(end);
                        if off < 0.03 {
                            best = best.min(w[0].s + (w[1].s - w[0].s) * t + off);
                        }
                    }
                }
                assert!(
                    line.length < best * (1.0 + 1e-3),
                    "{s:?} {a:?} {b:?}: {best}"
                );
            }
        }
    }

    #[test]
    fn a_cone_is_paper_beyond_its_tip_and_a_ball_is_a_sphere() {
        let s = wheel("cone", 1.0);
        let field = field(s);
        let turned = s.wheel().unwrap();
        let edge = turned.at_length(turned.out_to(3.9));
        let (open, tip) = (edge.tilt.cos(), edge.r / edge.tilt.cos());
        // On paper: how far from the tip it would have, and the angle there.
        let place = |far: f64, turn: f64| {
            let spot = turned.at_length(edge.s + far);
            (Vec2::new(turn.cos(), turn.sin()) * spot.rho, tip + far)
        };
        for (far, near, turn) in [(3.0, 1.0, 0.9), (9.0, 5.0, 2.0), (6.0, 6.0, 1.7)] {
            let ((a, u), (b, v)) = (place(far, 0.4), place(near, 0.4 + turn));
            let paper = (u * u + v * v - 2.0 * u * v * (turn * open).cos()).sqrt();
            let line = field.join(a, b).unwrap().length;
            assert!((line / paper - 1.0).abs() < 1e-7, "{turn}: {line} {paper}");
        }
        // Round the tip the angles of a triangle are more than two right ones by all its curvature.
        let mut c = plane(s);
        let at = [0.3, 2.3, 4.5].map(|turn| {
            let p = place(8.0, turn).0;
            point(&mut c, p.x, p.y)
        });
        let sum: f64 = (0..3)
            .map(|i| {
                let id = c
                    .add_angle(at[(i + 1) % 3], at[i], at[(i + 2) % 3])
                    .unwrap();
                let (.., size) = *c.riemann_angles().iter().find(|a| a.0 == id).unwrap();
                size.min(TAU - size)
            })
            .sum();
        assert!((sum - PI - TAU * (1.0 - open)).abs() < 1e-6, "{sum} {open}");
        // An outline through eight places of a circle.
        const BIG: f64 = 2.2;
        let nodes = (0..8).map(|k| 0.2 * f64::from(k));
        let nodes: Vec<Vec2> = nodes
            .map(|t: f64| Vec2::new(t.sin(), 1.0 - t.cos()) * BIG)
            .collect();
        let ball = SurfaceConfig {
            outline: Corners::new(&nodes).unwrap(),
            ..s
        };
        let field = super::tests::field(ball);
        let up = |p: Vec2| {
            let q = p * (0.5 / BIG);
            let k = 1.0 / (1.0 + q.x * q.x + q.y * q.y);
            Vec3::new(2.0 * q.x * k, 2.0 * q.y * k, 2.0 * k - 1.0)
        };
        for w in places(ball, 40).windows(2) {
            let (a, b) = (w[0] * 0.4, w[1] * 0.4);
            let round = BIG * up(a).cross(up(b)).length().atan2(up(a).dot(up(b)));
            let line = field.join(a, b).unwrap().length;
            assert!((line - round).abs() < 5e-3, "{a:?} {b:?}: {line} {round}");
        }
    }

    #[test]
    fn a_figure_on_the_ring_does_not_mind_its_sides() {
        let s = ALL[2];
        let glue = s.glue().unwrap();
        let (w, h) = (glue.width / 2.0, glue.height / 2.0);
        // The same figure in the middle of the rectangle and over its left and right sides.
        let numbers: Vec<Vec<f64>> = [0.0, w - 0.1]
            .iter()
            .map(|by| {
                let mut c = plane(s);
                let mut at = |x: f64, y: f64| {
                    let p = glue.wrap(Vec2::new(x + by, y)).unwrap().0;
                    c.add_point(p).unwrap()
                };
                let (a, b, p) = (at(-1.0, -0.5), at(1.2, 0.3), at(0.1, 1.4));
                let triangle = c.add_polygon(&[a, b, p]).unwrap();
                let circle = c.add_circle(a, p).unwrap();
                let line = c.add_line(b, p).unwrap();
                let foot = c.add_perpendicular(a, line).unwrap();
                let x = c
                    .add_intersection_near(foot, line, Vec2::new(0.5 + by, 0.9))
                    .unwrap();
                let measures = [
                    c.add_measure(Quantity::Area, vec![triangle]).unwrap(),
                    c.add_measure(Quantity::Perimeter, vec![triangle]).unwrap(),
                    c.add_measure(Quantity::Length, vec![circle]).unwrap(),
                    c.add_measure(Quantity::Area, vec![circle]).unwrap(),
                    c.add_measure(Quantity::Distance, vec![a, x]).unwrap(),
                ];
                assert!(c.riemann_object_defined(triangle));
                measures.iter().map(|m| value(&c, *m).unwrap()).collect()
            })
            .collect();
        for (here, there) in numbers[0].iter().zip(&numbers[1]) {
            assert!((here / there - 1.0).abs() < 1e-7, "{here} {there}");
        }
        // The inside of one is paved with triangles of its size.
        let square = [
            (-1.0, -1.0),
            (1.0, -1.0),
            (0.2, 0.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ];
        let square = square.map(|(x, y)| Vec2::new(x, y));
        let flat = surface(SurfaceKind::Saddle, 0.0);
        let size: f64 = flat
            .paved(&square, posed(0.0), 0)
            .iter()
            .map(|t| t[1].sub(t[0]).cross(t[2].sub(t[0])).length() * 0.5)
            .sum();
        assert!(
            (size * flat.unit() * flat.unit() - 3.2).abs() < 1e-9,
            "{size}"
        );
        // A line that goes round for ever fades at both ends.
        let mut c = plane(s);
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.7));
        c.add_line(a, b).unwrap();
        let runs = drawn_runs(&c.riemann_curves(50.0, 0.25)[0].1);
        let ends = [runs[0].0, runs[runs.len() - 1].0];
        assert!(ends[0] < 0.2 && ends[1] < 0.2 && runs.iter().any(|r| r.0 == 1.0));
        // A triangle that goes round the ring has no inside.
        let mut c = plane(s);
        let corners = [(-4.0, 0.0), (0.0, 0.4), (4.0, 0.0)].map(|(x, y)| point(&mut c, x, y * h));
        assert!(c.add_polygon(&corners).is_err());
    }

    #[test]
    fn the_angles_of_a_triangle_follow_the_curvature_inside() {
        // Outside, where the ring is curved like a ball, they are more than two right angles; on the others less.
        for (s, sign) in [(ALL[0], -1.0), (ALL[1], -1.0), (ALL[2], 1.0)] {
            let mut c = plane(s);
            let at = [(1.8, -0.8), (3.4, -0.4), (2.5, 0.9)].map(|(x, y)| point(&mut c, x, y));
            let sum: f64 = (0..3)
                .map(|i| {
                    let id = c
                        .add_angle(at[(i + 1) % 3], at[i], at[(i + 2) % 3])
                        .unwrap();
                    let (.., size) = *c.riemann_angles().iter().find(|a| a.0 == id).unwrap();
                    size.min(TAU - size)
                })
                .sum();
            assert!((sum - PI) * sign > 0.01, "{s:?}: {sum}");
        }
    }

    #[test]
    fn a_ray_of_the_view_finds_the_place_it_looks_at() {
        for s in all() {
            for twist in [0.0, 0.5, 1.0].map(posed) {
                for p in places(s, 12) {
                    let at = s.embed(p, twist, 0);
                    if s.fade().is_some_and(|(from, _)| at.length() > from) {
                        continue;
                    }
                    // Looked at from nearby, along no line of the surface.
                    let eye = at.add(Vec3::new(0.07, -0.05, 0.06));
                    let from = at.sub(eye);
                    let found = s.under(eye, from, twist);
                    if let Some(q) = found {
                        let got = s
                            .turns(twist)
                            .map(|turn| s.embed(q, twist, turn).sub(eye))
                            .map(|v| v.cross(from).length() / from.length())
                            .fold(f64::INFINITY, f64::min);
                        assert!(got < 1e-6, "{s:?} {twist:?} {p:?} {q:?}: {got}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_surface_is_entered_in_one_step_and_its_size_joins_it() {
        let mut c = Construction::new();
        let a = point(&mut c, -2.0, 0.5);
        let b = point(&mut c, 2.0, 0.0);
        c.add_segment(a, b).unwrap();
        let far = point(&mut c, 3.0, 5.0);
        let flat = c.clone();
        let mut history = History::default();
        let saddle = surface(SurfaceKind::Saddle, 0.0);
        history
            .enter_surface(&mut c, Some(saddle), false, false)
            .unwrap();
        for size in [0.1, 0.25] {
            history.set_surface_size(&mut c, size).unwrap();
        }
        assert_eq!(c.geometry.surface.unwrap().size, 0.25);
        assert!(history.undo(&mut c));
        assert_eq!(c, flat);
        assert!(history.redo(&mut c));
        // The rectangle of a ring has no room for the far point, which is named and then deleted.
        let ring = Some(surface(SurfaceKind::Ring, 0.6));
        let report = history.enter_surface(&mut c, ring, false, false).unwrap();
        assert_eq!(report.blockers.objects, vec![far]);
        let report = history.enter_surface(&mut c, ring, false, true).unwrap();
        assert!(report.blockers.is_empty() && c.get(far).is_none());
        let height = |c: &Construction| c.positions()[&a].y / c.glued_domain()[1];
        let was = height(&c);
        history.set_surface_size(&mut c, 0.3).unwrap();
        assert!((height(&c) - was).abs() < 1e-12);
        // Black holes have no place on it, and it has none among them.
        assert!(c.add_hole(a, 0.5).is_err());
        history.enter_surface(&mut c, None, false, false).unwrap();
        let hole = history.place_hole(&mut c, Some(a), Vec2::ZERO).unwrap();
        history.set_masses(&mut c, &[hole], 0.5).unwrap();
        // The centre of a hole goes with it when nothing else is built on it.
        let mut left = c.clone();
        left.add_hole(b, 0.3).unwrap();
        let lone = point(&mut left, 0.0, 2.0);
        left.add_hole(lone, 0.3).unwrap();
        let left = left
            .on_surface(Some(saddle), false, false)
            .unwrap()
            .unwrap();
        assert!(left.get(a).is_some() && left.get(b).is_some() && left.get(lone).is_none());
        assert!(history.undo(&mut c));
        assert!(c.on_curved_surface(), "coming among the holes is one step");
        let mut file = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&file).unwrap(), c);
        file = file.replace("\"ring\"", "\"pretzel\"");
        assert!(Construction::from_json(&file).is_err());
    }

    #[test]
    fn a_wheel_is_shaped_and_unrolled_in_single_steps() {
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, -2.0, 0.5), point(&mut c, 2.0, 1.0));
        c.add_segment(a, b).unwrap();
        let flat = c.clone();
        let mut history = History::default();
        history
            .enter_surface(&mut c, Some(wheel("vase", 0.0)), false, false)
            .unwrap();
        history.set_surface_size(&mut c, 1.0).unwrap();
        history.begin_gesture();
        let vase = c.clone();
        let mut at = Vec2::ZERO;
        for k in 1..5 {
            let to = Vec2::new(2.5 + 0.1 * f64::from(k), -0.3) * (1.0 / WHEEL_UNIT);
            at = history.drag_outline(&mut c, 2, to).unwrap();
        }
        let (curve, handles) = c.outline().unwrap();
        assert!(
            at == handles[2].at && at.distance(Vec2::new(2.9, -0.3) * (1.0 / WHEEL_UNIT)) < 1e-12
        );
        assert!(curve.iter().any(|p| p.distance(at) < 0.05));
        // Another outline: unrolled, changed and turned again.
        history.begin_gesture();
        let shaped = c.clone();
        for (size, name) in [(0.0, "bell"), (1.0, "bell")] {
            history.set_outline(&mut c, name).unwrap();
            history.set_surface_size(&mut c, size).unwrap();
        }
        assert_eq!(c.geometry.surface, Some(wheel("bell", 1.0)));
        assert_eq!(c.positions()[&b], flat.positions()[&b]);
        assert!(history.set_outline(&mut c, "teapot").is_err());
        for was in [&shaped, &vase, &flat] {
            assert!(history.undo(&mut c));
            assert_eq!(&c, was);
        }
        // In a file, with its outline and with nothing else.
        let file = vase.to_json().unwrap();
        assert_eq!(Construction::from_json(&file).unwrap(), vase);
        let bad = file.replace("\"wheel\"", "\"saddle\"");
        assert!(bad != file && Construction::from_json(&bad).is_err());
        let mut bare = vase.clone();
        bare.geometry.surface.as_mut().unwrap().outline = Corners::NONE;
        assert!(bare.validate().is_err());
    }

    #[test]
    fn the_flat_and_the_round_torus_keep_every_place_in_the_rectangle() {
        for from in [
            GeometryFamily::Torus,
            GeometryFamily::Mobius,
            GeometryFamily::KleinBottle,
        ] {
            let mut c = Construction::new_glued(from).unwrap();
            // The last one is on the edge of the strip, which the torus glues to the other one.
            let ids = [(-2.0, 0.5), (3.0, -3.5), (1.0, 4.0)].map(|(x, y)| point(&mut c, x, y));
            c.add_segment(ids[0], ids[1]).unwrap();
            let flat = c.clone();
            let mut history = History::default();
            for size in [0.2, 0.8] {
                let ring = Some(surface(SurfaceKind::Ring, size));
                let report = history.enter_surface(&mut c, ring, false, false).unwrap();
                assert!(report.blockers.is_empty(), "{from:?} {size}");
                let high = c.glued_domain()[1];
                for id in &ids[..2] {
                    let (was, now) = (flat.positions()[id], c.positions()[id]);
                    assert_eq!(now.x, was.x);
                    assert!((now.y / high - was.y / 8.0).abs() < 1e-12);
                }
                // The other way, a rectangle twice as high has room for every point too.
                let back = history
                    .switch_plane(&mut c, GeometryFamily::Torus, false)
                    .unwrap();
                assert!(back.blockers.is_empty(), "{from:?} {size}");
                for id in &ids[..2] {
                    assert!((c.positions()[id] - flat.positions()[id]).length() < 1e-12);
                }
                assert!(c.geometry.surface.is_none());
                assert!(history.undo(&mut c) && history.undo(&mut c));
                assert_eq!(c, flat);
            }
            // Coming from the black holes, a hole takes its centre along, as on the way to the other surfaces.
            history.enter_surface(&mut c, None, false, false).unwrap();
            let before = c.objects.len();
            history.place_hole(&mut c, None, Vec2::ZERO).unwrap();
            assert_eq!(c.objects.len(), before + 2);
            history.switch_plane(&mut c, from, false).unwrap();
            assert_eq!(c.objects.len(), before);
        }
    }

    #[test]
    fn the_figure_and_the_net_are_laid_on_the_surface() {
        for s in all() {
            let mut c = plane(s);
            let (a, b, p) = (
                point(&mut c, 1.6, -0.5),
                point(&mut c, -1.5, 0.6),
                point(&mut c, 0.3, 1.0),
            );
            c.add_line(a, b).unwrap();
            c.add_circle(p, a).unwrap();
            c.add_polygon(&[a, b, p]).unwrap();
            c.add_angle(a, p, b).unwrap();
            c.add_measure(Quantity::Distance, vec![a, p]).unwrap();
            for twist in [0.0, 0.7].map(posed) {
                let items = c.curved_surface_items(twist);
                let turns = s.turns(twist).count();
                let points = items
                    .iter()
                    .filter(|i| matches!(i.kind, ItemKind::Point { .. }));
                assert_eq!(points.count(), 3 * turns);
                let labels = items
                    .iter()
                    .filter(|i| matches!(i.kind, ItemKind::Label { .. }));
                assert_eq!(labels.count(), 2);
                for item in &items {
                    if let ItemKind::Polyline { runs } = &item.kind {
                        assert!(runs.iter().all(|r| r.iter().all(|p| p.x.is_finite())));
                        // No piece of a line jumps from one turn to another.
                        for w in runs.iter().flat_map(|r| r.windows(2)) {
                            assert!(w[0].sub(w[1]).length() < 2.0, "{s:?} {twist:?} {w:?}");
                        }
                    }
                }
                let mesh = c.curved_surface_mesh(twist);
                assert_eq!(mesh.len(), 2 + 4 * turns * mesh[1] as usize);
                assert!(mesh.iter().all(|v| v.is_finite()));
                assert!(!c.curved_surface_net(twist).is_empty());
            }
        }
    }
}
