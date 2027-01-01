//! Flat surfaces made by gluing the edges of a rectangle: the torus, the Möbius strip and the Klein bottle.
//!
//! The rectangle `[−w/2, w/2) × [−h/2, h/2)` is the surface. The plane covers it: two points of the plane are one
//! point of the surface when a *deck transformation* `(x, y) → (x + m·w, ±y + n·h)` takes one to the other, the
//! sign being `−` for odd `m` on the two one-sided surfaces. The strip is not glued top to bottom (`n = 0`), so
//! it has a boundary and nothing lies beyond it.
//!
//! A construction is made in the plane and read on the surface:
//!
//! * the line, segment or ray through two points takes the shortest way between them, and a distance is the
//!   least over the copies of the other point;
//! * a line goes out through one edge and in through the glued one; it is followed for [`REACH`] each way and
//!   on to the next side, so that it never stops short inside the rectangle;
//! * two curves can meet many times, and each meeting has an index of its own;
//! * a circle is the image of a circle of the plane, and a polygon must close up without going round the surface.

use crate::export::{arc_run, Scene, ScenePath, ScenePoint};
use crate::geometry::{GeometryConfig, GeometryFamily};
use crate::measure::{Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::space::{Item, ItemKind, Vec3};
use crate::style::Style;
use crate::{
    ArcGeometry, Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2,
    PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;
type Positions = HashMap<ObjectId, Vec2>;

/// How far a line or a ray is followed each way, in world units.
const REACH: f64 = 30.0;
/// What is this close, in world units, is the same place.
const SAME: f64 = 1.0e4 * RELATIVE_TOLERANCE;
/// The most meetings of two curves that are told apart.
pub(crate) const MOST_MEETINGS: usize = 64;
/// Straight pieces a whole circle is drawn with.
const CIRCLE_STEPS: usize = 128;
/// The radius of the middle circle of the embedded surfaces, of the torus' tube and half the strip's width.
const RING: f64 = 1.0;
const TUBE: f64 = 0.42;
const HALF_BAND: f64 = 0.45;

/// Marks between the runs of a drawn outline, as the flat view reads them: the next stretch is not a side of the
/// shape, it is one again, and here begins another run.
const PEN_UP: f64 = 1.0;
const PEN_DOWN: f64 = 2.0;
pub(crate) const NEXT_RUN: f64 = 3.0;

/// How a rectangle is glued.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glue {
    pub width: f64,
    pub height: f64,
    /// Whether going once across turns the surface over.
    pub twisted: bool,
    /// Whether the top and bottom edges are left unglued.
    pub strip: bool,
}

/// One copy of the rectangle in the plane: `m` widths across and `n` heights up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deck {
    pub m: i32,
    pub n: i32,
}

impl Glue {
    pub(crate) fn of(family: GeometryFamily) -> Option<Self> {
        let (height, twisted, strip) = match family {
            GeometryFamily::Torus => (8.0, false, false),
            GeometryFamily::Mobius => (8.0, true, true),
            GeometryFamily::KleinBottle => (8.0, true, false),
            _ => return None,
        };
        Some(Self {
            width: 12.0,
            height,
            twisted,
            strip,
        })
    }

    pub fn flips(self, m: i32) -> bool {
        self.twisted && m.rem_euclid(2) == 1
    }

    /// Where the copy `deck` puts the point `p` of the rectangle.
    pub fn apply(self, deck: Deck, p: Vec2) -> Vec2 {
        let y = if self.flips(deck.m) { -p.y } else { p.y };
        Vec2::new(
            p.x + f64::from(deck.m) * self.width,
            y + f64::from(deck.n) * self.height,
        )
    }

    /// What the copy `deck` makes of a direction.
    pub fn turn(self, deck: Deck, v: Vec2) -> Vec2 {
        Vec2::new(v.x, if self.flips(deck.m) { -v.y } else { v.y })
    }

    /// The point of the rectangle that `p` is taken back to by `deck`: the inverse of [`Glue::apply`].
    fn back(self, deck: Deck, p: Vec2) -> Vec2 {
        let y = p.y - f64::from(deck.n) * self.height;
        Vec2::new(
            p.x - f64::from(deck.m) * self.width,
            if self.flips(deck.m) { -y } else { y },
        )
    }

    /// The copy of the rectangle that `p` lies in.
    fn deck_of(self, p: Vec2) -> Deck {
        let count = |value: f64, size: f64| ((value + size / 2.0) / size).floor() as i32;
        Deck {
            m: count(p.x, self.width),
            n: if self.strip {
                0
            } else {
                count(p.y, self.height)
            },
        }
    }

    /// The point of the surface at `p` of the plane, and the copy it was found in; `None` beyond the edge of
    /// the strip.
    pub fn wrap(self, p: Vec2) -> Option<(Vec2, Deck)> {
        if !p.is_valid() || (self.strip && p.y.abs() > self.height / 2.0 + SAME) {
            return None;
        }
        let deck = self.deck_of(p);
        let mut at = self.back(deck, p);
        if self.strip {
            at.y = at.y.clamp(-self.height / 2.0, self.height / 2.0);
        }
        Some((at, deck))
    }

    /// The copy of `p` nearest to `near`, and which copy it is.
    pub fn nearest(self, p: Vec2, near: Vec2) -> (Vec2, Deck) {
        let guess = ((near.x - p.x) / self.width).round() as i32;
        let mut best = (p, Deck { m: 0, n: 0 }, f64::INFINITY);
        for m in [guess, guess - 1, guess + 1] {
            let mut deck = Deck { m, n: 0 };
            if !self.strip {
                let y = self.apply(deck, p).y;
                deck.n = ((near.y - y) / self.height).round() as i32;
            }
            let at = self.apply(deck, p);
            let distance = at.distance(near);
            if distance < best.2 - SAME {
                best = (at, deck, distance);
            }
        }
        (best.0, best.1)
    }

    pub(crate) fn lift(self, p: Vec2, near: Vec2) -> Vec2 {
        self.nearest(p, near).0
    }

    /// Where `origin + t·direction` next lies on a side of the rectangle, at `t` or farther from the origin.
    fn side_beyond(self, origin: Vec2, direction: Vec2, t: f64) -> f64 {
        let next = |from: f64, step: f64, size: f64| {
            if step.abs() <= SAME {
                return f64::INFINITY;
            }
            // How many sides from the middle one, in the direction the straight is going there.
            let k = (from + step * t - size / 2.0) / size;
            let k = if step * t > 0.0 { k.ceil() } else { k.floor() };
            (k * size + size / 2.0 - from) / step
        };
        let x = next(origin.x, direction.x, self.width);
        let y = next(origin.y, direction.y, self.height);
        let found = if (x - t).abs() < (y - t).abs() { x } else { y };
        if found.is_finite() {
            found
        } else {
            t
        }
    }

    /// How far along `origin + t·direction` the straight is back where it began, going the same way; `None`
    /// when that takes more than `most`, or never happens.
    fn period(self, origin: Vec2, direction: Vec2, most: f64) -> Option<f64> {
        let across = direction.x.abs() > SAME;
        let (step, size) = if across {
            (direction.x.abs(), self.width)
        } else {
            (direction.y.abs(), self.height)
        };
        (1..)
            .map(|k| (k, f64::from(k) * size / step))
            .take_while(|(_, t)| *t <= most)
            .find(|(k, t)| {
                let at = origin + direction * *t;
                let flips = across && self.flips(*k);
                // A copy that turns the surface over turns the direction with it.
                if flips && direction.y.abs() > SAME {
                    return false;
                }
                let off = at.y - if flips { -origin.y } else { origin.y };
                let off = if self.strip {
                    off
                } else {
                    off - (off / self.height).round() * self.height
                };
                off.abs() <= SAME
            })
            .map(|(_, t)| t)
    }

    pub fn distance(self, a: Vec2, b: Vec2) -> f64 {
        a.distance(self.lift(b, a))
    }

    /// The copies of the rectangle that meet the box from `lo` to `hi`.
    pub fn decks(self, lo: Vec2, hi: Vec2) -> Vec<Deck> {
        let range = |lo: f64, hi: f64, size: f64| {
            let first = ((lo - size / 2.0) / size).ceil().max(-64.0) as i32;
            let last = ((hi + size / 2.0) / size).floor().min(64.0) as i32;
            first..=last
        };
        let mut out = Vec::new();
        for m in range(lo.x, hi.x, self.width) {
            if self.strip {
                out.push(Deck { m, n: 0 });
                continue;
            }
            for n in range(lo.y, hi.y, self.height) {
                out.push(Deck { m, n });
            }
        }
        out
    }

    /// A polyline of the plane as runs inside the rectangle, in the order it is travelled.
    fn reduce(self, points: &[Vec2]) -> Vec<Vec<Vec2>> {
        let mut runs: Vec<Vec<Vec2>> = Vec::new();
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let d = b - a;
            // Where the piece crosses from one copy to another.
            let mut cuts = vec![0.0, 1.0];
            let mut cross = |from: f64, step: f64, size: f64| {
                if step.abs() <= f64::EPSILON {
                    return;
                }
                let (lo, hi) = (from.min(from + step), from.max(from + step));
                let mut edge = ((lo - size / 2.0) / size).ceil() * size + size / 2.0;
                while edge <= hi && cuts.len() < 256 {
                    cuts.push((edge - from) / step);
                    edge += size;
                }
            };
            cross(a.x, d.x, self.width);
            cross(a.y, d.y, self.height);
            cuts.retain(|t| (0.0..=1.0).contains(t));
            cuts.sort_by(f64::total_cmp);
            for span in cuts.windows(2) {
                if span[1] - span[0] <= PARAMETER_TOLERANCE {
                    continue;
                }
                let middle = a + d * ((span[0] + span[1]) / 2.0);
                if self.strip && middle.y.abs() > self.height / 2.0 {
                    continue;
                }
                let deck = self.deck_of(middle);
                let from = self.back(deck, a + d * span[0]);
                let to = self.back(deck, a + d * span[1]);
                match runs.last_mut() {
                    Some(run) if run.last().is_some_and(|p| p.distance(from) <= SAME) => {
                        run.push(to)
                    }
                    _ => runs.push(vec![from, to]),
                }
            }
        }
        runs
    }

    /// Whether the piece from `a` to `b` runs along an edge of the rectangle.
    fn along_edge(self, a: Vec2, b: Vec2) -> bool {
        let on =
            |u: f64, v: f64, half: f64| (u.abs() - half).abs() <= SAME && (v - u).abs() <= SAME;
        on(a.x, b.x, self.width / 2.0) || on(a.y, b.y, self.height / 2.0)
    }

    /// The parts of a polygon of the plane that fall in each copy of the rectangle, taken back into it.
    fn pieces(self, corners: &[Vec2]) -> Vec<Vec<Vec2>> {
        let Some((lo, hi)) = bounds(corners) else {
            return Vec::new();
        };
        let (w, h) = (self.width / 2.0, self.height / 2.0);
        // The four sides of the rectangle as `normal · p <= limit`.
        let sides = [
            (Vec2::new(1.0, 0.0), w),
            (Vec2::new(-1.0, 0.0), w),
            (Vec2::new(0.0, 1.0), h),
            (Vec2::new(0.0, -1.0), h),
        ];
        let mut out = Vec::new();
        for deck in self.decks(lo, hi) {
            let mut ring: Vec<Vec2> = corners.iter().map(|p| self.back(deck, *p)).collect();
            for (normal, limit) in sides {
                let over = |p: Vec2| p.x * normal.x + p.y * normal.y - limit;
                let mut kept = Vec::new();
                for i in 0..ring.len() {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    let (da, db) = (over(a), over(b));
                    if da <= 0.0 {
                        kept.push(a);
                    }
                    if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                        kept.push(a + (b - a) * (da / (da - db)));
                    }
                }
                ring = kept;
                if ring.is_empty() {
                    break;
                }
            }
            if ring.len() > 2 && signed_area(&ring).abs() > SAME {
                out.push(ring);
            }
        }
        out
    }

    /// A drawn curve (`x0, y0, x1, y1, …` with NaN between its pieces) as runs inside the rectangle, with the marks the flat
    /// view reads.
    pub(crate) fn brought_back(self, curve: &[f64]) -> Vec<f64> {
        let points: Vec<Vec2> = curve.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        let mut out = Vec::new();
        for run in points
            .split(|p| p.x.is_nan())
            .flat_map(|piece| self.reduce(piece))
        {
            if !out.is_empty() {
                out.extend([f64::NAN, NEXT_RUN]);
            }
            out.extend(run.iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }

    /// The outline of a polygon of the plane in each copy of the rectangle, with the marks that leave the edges of the
    /// rectangle undrawn.
    pub(crate) fn region(self, corners: &[Vec2]) -> Vec<f64> {
        let mark = |out: &mut Vec<f64>, kind: f64| out.extend([f64::NAN, kind]);
        let mut out: Vec<f64> = Vec::new();
        for ring in self.pieces(corners) {
            if !out.is_empty() {
                mark(&mut out, NEXT_RUN);
            }
            out.extend([ring[0].x, ring[0].y]);
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let edge = self.along_edge(a, b);
                if edge {
                    mark(&mut out, PEN_UP);
                }
                out.extend([b.x, b.y]);
                if edge {
                    mark(&mut out, PEN_DOWN);
                }
            }
        }
        out
    }

    /// A dimension line as it is drawn. Only the rectangle is shown: what a dimension line or a number has beyond a side
    /// comes in on the glued one.
    pub(crate) fn dimension(self, d: &crate::measure::Dimension) -> crate::measure::Dimension {
        let cut = |line: &[Vec2]| -> Vec<Vec2> {
            let mut out: Vec<Vec2> = Vec::new();
            for run in self.reduce(line) {
                if !out.is_empty() {
                    out.push(Vec2::new(f64::NAN, f64::NAN));
                }
                out.extend(run);
            }
            out
        };
        crate::measure::Dimension {
            line: cut(&d.line),
            feet: [cut(&d.feet[0]), cut(&d.feet[1])],
            middle: self.wrap(d.middle).map_or(d.middle, |(at, _)| at),
        }
    }

    /// The point of the embedded torus or strip above `p`; the plane is taken to it evenly, whichever copy
    /// `p` is in. Lengths are not kept: no such picture of a flat surface can keep them in this space.
    pub fn embed(self, p: Vec2) -> Vec3 {
        let u = TAU * p.x / self.width;
        if self.strip {
            let s = HALF_BAND * p.y / (self.height / 2.0);
            let out = RING + s * (u / 2.0).cos();
            Vec3::new(out * u.cos(), out * u.sin(), s * (u / 2.0).sin())
        } else {
            let v = TAU * p.y / self.height;
            let out = RING + TUBE * v.cos();
            Vec3::new(out * u.cos(), out * u.sin(), TUBE * v.sin())
        }
    }

    /// The same place while the surface is rolled up out of the flat picture, 0, to what it is, 1 (see `rise`).
    pub fn risen(self, p: Vec2, rise: f64) -> Vec3 {
        if rise >= 1.0 {
            self.embed(p)
        } else if self.strip {
            self.wound(p, HALF_BAND, rise)
        } else {
            self.rolled(p, TUBE, rise)
        }
    }

    /// The point of the surface under the ray from `origin` along `direction`, found on a fine mesh of the
    /// embedded surface.
    pub fn under(self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        const ACROSS: usize = 192;
        let up = if self.strip { 12 } else { 64 };
        let at = |i: usize, j: usize| {
            Vec2::new(
                self.width * (i as f64 / ACROSS as f64 - 0.5),
                self.height * (j as f64 / up as f64 - 0.5),
            )
        };
        // Every corner belongs to six triangles.
        let corners: Vec<Vec3> = (0..=ACROSS)
            .flat_map(|i| (0..=up).map(move |j| self.embed(at(i, j))))
            .collect();
        let mut best: Option<(f64, Vec2)> = None;
        for i in 0..ACROSS {
            for j in 0..up {
                let square = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
                    let flat = [square[a], square[b], square[c]];
                    let [p, q, r] = flat.map(|(i, j)| corners[i * (up + 1) + j]);
                    let (e, f) = (q.sub(p), r.sub(p));
                    let h = direction.cross(f);
                    let det = e.dot(h);
                    if det.abs() <= 1e-14 {
                        continue;
                    }
                    let s = origin.sub(p);
                    let k = s.cross(e);
                    let (u, v) = (s.dot(h) / det, direction.dot(k) / det);
                    let t = f.dot(k) / det;
                    if u < -1e-9 || v < -1e-9 || u + v > 1.0 + 1e-9 || t <= 0.0 {
                        continue;
                    }
                    if best.is_none_or(|(nearest, _)| t < nearest) {
                        let [p, q, r] = flat.map(|(i, j)| at(i, j));
                        let found = p + (q - p) * u + (r - p) * v;
                        best = Some((t, found));
                    }
                }
            }
        }
        best.and_then(|(_, p)| self.wrap(p)).map(|(p, _)| p)
    }
}

fn bounds(points: &[Vec2]) -> Option<(Vec2, Vec2)> {
    points.iter().fold(None, |found, p| {
        let (lo, hi) = found.unwrap_or((*p, *p));
        Some((
            Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
            Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
        ))
    })
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn signed_area(ring: &[Vec2]) -> f64 {
    (0..ring.len())
        .map(|i| cross(ring[i], ring[(i + 1) % ring.len()]))
        .sum::<f64>()
        / 2.0
}

/// A curve in the plane, before it is read on the surface.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Shape {
    Straight {
        origin: Vec2,
        direction: Vec2,
        lo: f64,
        hi: f64,
    },
    Circle {
        center: Vec2,
        radius: f64,
    },
}

impl Shape {
    fn point(self, t: f64) -> Vec2 {
        match self {
            Self::Straight {
                origin, direction, ..
            } => origin + direction * t,
            Self::Circle { center, radius } => center + Vec2::new(t.cos(), t.sin()) * radius,
        }
    }

    /// The curve as a polyline of the plane.
    fn samples(self) -> Vec<Vec2> {
        match self {
            Self::Straight { lo, hi, .. } => vec![self.point(lo), self.point(hi)],
            Self::Circle { .. } => (0..=CIRCLE_STEPS)
                .map(|i| self.point(TAU * i as f64 / CIRCLE_STEPS as f64))
                .collect(),
        }
    }

    /// A straight that comes round on itself, cut to the one time round that draws all of it.
    fn once(self, glue: Glue) -> Self {
        let Shape::Straight {
            origin,
            direction,
            lo,
            hi,
        } = self
        else {
            return self;
        };
        let start = origin + direction * lo;
        match glue.period(start, direction, hi - lo) {
            Some(around) => Shape::Straight {
                origin,
                direction,
                lo,
                hi: lo + around,
            },
            None => self,
        }
    }

    fn bounds(self) -> (Vec2, Vec2) {
        match self {
            Self::Straight { lo, hi, .. } => {
                let (a, b) = (self.point(lo), self.point(hi));
                (
                    Vec2::new(a.x.min(b.x), a.y.min(b.y)),
                    Vec2::new(a.x.max(b.x), a.y.max(b.y)),
                )
            }
            Self::Circle { center, radius } => (
                center - Vec2::new(radius, radius),
                center + Vec2::new(radius, radius),
            ),
        }
    }

    /// The parameter of the point of the curve nearest to `p`, and how far it is.
    fn closest(self, p: Vec2) -> (f64, f64) {
        let t = match self {
            Self::Straight {
                origin,
                direction,
                lo,
                hi,
            } => (dot(p - origin, direction) / dot(direction, direction)).clamp(lo, hi),
            Self::Circle { center, .. } => (p.y - center.y).atan2(p.x - center.x),
        };
        (t, self.point(t).distance(p))
    }

    /// The same curve in the copy `deck`. A parameter keeps naming the same point of a straight one.
    fn moved(self, glue: Glue, deck: Deck) -> Self {
        match self {
            Self::Straight {
                origin,
                direction,
                lo,
                hi,
            } => Self::Straight {
                origin: glue.apply(deck, origin),
                direction: glue.turn(deck, direction),
                lo,
                hi,
            },
            Self::Circle { center, radius } => Self::Circle {
                center: glue.apply(deck, center),
                radius,
            },
        }
    }

    /// Whether the parameter is on the curve.
    fn holds(self, t: f64) -> bool {
        match self {
            Self::Straight { lo, hi, .. } => {
                t >= lo - PARAMETER_TOLERANCE && t <= hi + PARAMETER_TOLERANCE
            }
            Self::Circle { .. } => true,
        }
    }
}

/// The places where two curves of the plane cross or touch, as parameters of the first.
fn crossings(first: Shape, second: Shape) -> Vec<f64> {
    use Shape::{Circle, Straight};
    let on_second = |p: Vec2| second.closest(p).1 <= 10.0 * SAME;
    match (first, second) {
        (
            Straight {
                origin, direction, ..
            },
            Straight {
                origin: other,
                direction: along,
                ..
            },
        ) => {
            let det = cross(direction, along);
            if det.abs() <= 1e-12 * direction.length() * along.length() {
                return Vec::new();
            }
            let t = cross(other - origin, along) / det;
            let s = cross(other - origin, direction) / det;
            (first.holds(t) && second.holds(s))
                .then_some(t)
                .into_iter()
                .collect()
        }
        (
            Straight {
                origin, direction, ..
            },
            Circle { center, radius },
        ) => {
            let from = origin - center;
            let a = dot(direction, direction);
            let half = dot(direction, from);
            let under = half * half - a * (dot(from, from) - radius * radius);
            if under < -SAME * a {
                return Vec::new();
            }
            let root = under.max(0.0).sqrt();
            let mut out = vec![(-half - root) / a, (-half + root) / a];
            if root / a.sqrt() <= SAME {
                out.truncate(1);
            }
            out.retain(|t| first.holds(*t));
            out
        }
        (
            Circle { center, radius },
            Circle {
                center: other,
                radius: reach,
            },
        ) => {
            let between = other - center;
            let d = between.length();
            if d <= SAME || d > radius + reach + SAME || d < (radius - reach).abs() - SAME {
                return Vec::new();
            }
            let along = (radius * radius - reach * reach + d * d) / (2.0 * d);
            let across = (radius * radius - along * along).max(0.0).sqrt();
            let base = between.y.atan2(between.x);
            let turn = across.atan2(along);
            if across <= SAME {
                vec![base + turn]
            } else {
                vec![base + turn, base - turn]
            }
        }
        (Circle { center, radius }, Straight { .. }) => {
            let Straight {
                origin, direction, ..
            } = second
            else {
                return Vec::new();
            };
            crossings(second, first)
                .into_iter()
                .map(|s| origin + direction * s - center)
                .map(|v| v.y.atan2(v.x))
                .filter(|t| on_second(center + Vec2::new(t.cos(), t.sin()) * radius))
                .collect()
        }
    }
}

/// One meeting of two curves on the surface.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Meeting {
    /// Where it is on the first curve.
    pub t: f64,
    /// The same point of the plane.
    pub at: Vec2,
    /// The copy of the second curve that goes through it.
    pub deck: Deck,
}

/// The meetings of two curves, in the order their indices count them: outwards along the first curve from where
/// it starts (round a circle, outwards from angle zero). A line carried across an edge is the same line, so the
/// order does not change when a point that defines it goes over.
fn meetings(glue: Glue, first: Shape, second: Shape) -> Vec<Meeting> {
    let (lo, hi) = first.bounds();
    let (other_lo, other_hi) = second.bounds();
    // The copies of the second curve that can reach the first.
    let reach = |a: f64, b: f64, size: f64| {
        let first = ((a) / size).floor().max(-32.0) as i32;
        let last = ((b) / size).ceil().min(32.0) as i32;
        first..=last
    };
    let across = other_lo.x.abs().max(other_hi.x.abs());
    let high = other_lo.y.abs().max(other_hi.y.abs());
    let mut found: Vec<Meeting> = Vec::new();
    for m in reach(lo.x - across, hi.x + across, glue.width) {
        let ups = if glue.strip {
            0..=0
        } else {
            reach(lo.y - high, hi.y + high, glue.height)
        };
        for n in ups {
            let deck = Deck { m, n };
            let copy = second.moved(glue, deck);
            let (a, b) = copy.bounds();
            if a.x > hi.x + SAME || b.x < lo.x - SAME || a.y > hi.y + SAME || b.y < lo.y - SAME {
                continue;
            }
            for t in crossings(first, copy) {
                let at = first.point(t);
                if glue.strip && at.y.abs() > glue.height / 2.0 + SAME {
                    continue;
                }
                found.push(Meeting { t, at, deck });
            }
        }
    }
    let rank = |m: &Meeting| {
        let t = match first {
            Shape::Straight { .. } => m.t,
            Shape::Circle { .. } => (m.t + PI).rem_euclid(TAU) - PI,
        };
        (t.abs(), t < 0.0)
    };
    found.sort_by(|a, b| {
        let (ra, rb) = (rank(a), rank(b));
        ra.0.total_cmp(&rb.0).then(ra.1.cmp(&rb.1))
    });
    // A curve that comes back to a place it has been is not a second meeting there.
    let mut kept: Vec<Meeting> = Vec::new();
    for meeting in found {
        if kept
            .iter()
            .all(|k| glue.distance(k.at, meeting.at) > 10.0 * SAME)
        {
            kept.push(meeting);
            if kept.len() == MOST_MEETINGS {
                break;
            }
        }
    }
    kept
}

/// The point a straight object is measured from, and its direction. Parallels and perpendiculars are followed
/// back to the line they copy, without recursion.
fn heading(glue: Glue, index: &Index, id: ObjectId, positions: &Positions) -> Option<(Vec2, Vec2)> {
    let at = |id: &ObjectId| positions.get(id).copied();
    let mut current = id;
    let mut turns: Vec<(ObjectId, bool)> = Vec::new();
    let (mut base, mut direction) = loop {
        if turns.len() > index.len() {
            return None;
        }
        match &index.get(&current)?.kind {
            ObjectKind::Line { start, end } | ObjectKind::Segment { start, end } => {
                let a = at(start)?;
                break (a, glue.lift(at(end)?, a) - a);
            }
            ObjectKind::Ray { start, through } => {
                let a = at(start)?;
                break (a, glue.lift(at(through)?, a) - a);
            }
            ObjectKind::PerpendicularBisector { a, b } => {
                let a = at(a)?;
                let d = glue.lift(at(b)?, a) - a;
                break (a + d * 0.5, Vec2::new(-d.y, d.x));
            }
            ObjectKind::AngleBisector { a, vertex, b } => {
                let v = at(vertex)?;
                let (a, b) = (glue.lift(at(a)?, v), glue.lift(at(b)?, v));
                break (v, crate::angle_bisector_direction(a, v, b)?);
            }
            ObjectKind::Tangent {
                point,
                circle,
                index: which,
            } => {
                let p = at(point)?;
                let Shape::Circle { center, radius } = shape(glue, index, *circle, positions)?
                else {
                    return None;
                };
                // To the copy of the circle nearest the point.
                let direction = crate::tangent_direction(p, glue.lift(center, p), radius, *which)?;
                break (p, direction);
            }
            ObjectKind::TangentAt { point } => {
                let ObjectKind::PointOn {
                    curve, parameter, ..
                } = &index.get(point)?.kind
                else {
                    return None;
                };
                let ring = shape(glue, index, *curve, positions)?;
                let Shape::Circle { center, .. } = ring else {
                    return None;
                };
                let touch = ring.point(*parameter);
                let (p, deck) = glue.wrap(touch)?;
                let v = touch - center;
                break (p, glue.turn(deck, Vec2::new(-v.y, v.x)));
            }
            ObjectKind::Perpendicular { through, reference } => {
                turns.push((*through, true));
                current = *reference;
            }
            ObjectKind::Parallel { through, reference } => {
                turns.push((*through, false));
                current = *reference;
            }
            _ => return None,
        }
    };
    if direction.length() <= SAME {
        return None;
    }
    for (through, perpendicular) in turns.into_iter().rev() {
        let point = at(&through)?;
        // As the line is seen from the copy of it nearest the point.
        direction = glue.turn(glue.nearest(base, point).1, direction);
        if perpendicular {
            direction = Vec2::new(-direction.y, direction.x);
        }
        base = point;
    }
    Some((base, direction))
}

/// The curve an object draws, in the plane.
fn shape(glue: Glue, index: &Index, id: ObjectId, positions: &Positions) -> Option<Shape> {
    let at = |id: &ObjectId| positions.get(id).copied();
    let straight = |lo: Option<f64>, hi: Option<f64>| {
        let (origin, direction) = heading(glue, index, id, positions)?;
        let far = REACH / direction.length();
        // An end that is not given runs on to a side of the rectangle.
        let mut lo = lo.unwrap_or_else(|| glue.side_beyond(origin, direction, -far));
        let mut hi = hi.unwrap_or_else(|| glue.side_beyond(origin, direction, far));
        // The strip ends at its edges.
        if glue.strip && direction.y.abs() > SAME {
            let edge = |side: f64| (side * glue.height / 2.0 - origin.y) / direction.y;
            let (a, b) = (edge(-1.0), edge(1.0));
            lo = lo.max(a.min(b));
            hi = hi.min(a.max(b));
        }
        (hi > lo).then_some(Shape::Straight {
            origin,
            direction,
            lo,
            hi,
        })
    };
    let ring = |center: Vec2, radius: f64| {
        (radius > SAME && radius <= REACH).then_some(Shape::Circle { center, radius })
    };
    match &index.get(&id)?.kind {
        ObjectKind::Line { .. }
        | ObjectKind::Perpendicular { .. }
        | ObjectKind::Parallel { .. }
        | ObjectKind::PerpendicularBisector { .. }
        | ObjectKind::AngleBisector { .. }
        | ObjectKind::Tangent { .. }
        | ObjectKind::TangentAt { .. } => straight(None, None),
        ObjectKind::Segment { .. } => straight(Some(0.0), Some(1.0)),
        ObjectKind::Ray { .. } => straight(Some(0.0), None),
        ObjectKind::Circle { center, through } => {
            let c = at(center)?;
            ring(c, glue.distance(c, at(through)?))
        }
        ObjectKind::CircleCompass { center, a, b } => {
            ring(at(center)?, glue.distance(at(a)?, at(b)?))
        }
        ObjectKind::CircleRadius { center, radius } => ring(at(center)?, *radius),
        ObjectKind::CircleThroughThree { a, b, c } => {
            let a = at(a)?;
            let (center, radius) =
                crate::circumcircle(a, glue.lift(at(b)?, a), glue.lift(at(c)?, a))?;
            ring(center, radius)
        }
        _ => None,
    }
}

/// The corners of a polygon in the plane, each the copy nearest the one before; `None` when it does not close
/// up there, because its sides go round the surface.
fn polygon(glue: Glue, positions: &Positions, vertices: &[ObjectId]) -> Option<Vec<Vec2>> {
    let mut corners: Vec<Vec2> = Vec::with_capacity(vertices.len());
    for id in vertices {
        let p = *positions.get(id)?;
        let next = corners.last().map_or(p, |last| glue.lift(p, *last));
        corners.push(next);
    }
    let (first, last) = (*corners.first()?, *corners.last()?);
    (glue.lift(first, last).distance(first) <= SAME).then_some(corners)
}

/// The arc of an `Arc`, `Sector` or `Semicircle` in the plane, its points taken where they are nearest its centre (or the
/// first end of the diameter). It runs anticlockwise as that point sees it in the rectangle: on a surface with one side
/// there is no other way to say which part of the circle is meant.
fn arc(glue: Glue, kind: &ObjectKind, positions: &Positions) -> Option<ArcGeometry> {
    let (ObjectKind::Arc { center: from, .. }
    | ObjectKind::Sector { center: from, .. }
    | ObjectKind::Semicircle { a: from, .. }) = kind
    else {
        return None;
    };
    let near = *positions.get(from)?;
    let seen = kind
        .dependencies()
        .into_iter()
        .filter_map(|id| Some((id, glue.lift(*positions.get(&id)?, near))))
        .collect();
    crate::arc_of(kind, &seen).filter(|(_, radius, ..)| *radius > SAME)
}

/// The outline of a polygon or a sector in the plane.
fn outline(glue: Glue, positions: &Positions, kind: &ObjectKind) -> Option<Vec<Vec2>> {
    match kind {
        ObjectKind::Polygon { vertices } => polygon(glue, positions, vertices),
        ObjectKind::Sector { .. } => {
            let mut corners = arc_run(arc(glue, kind, positions)?, true);
            corners.pop();
            Some(corners)
        }
        _ => None,
    }
}

/// The vertex and the two arms of an angle, in the rectangle.
fn arms(
    glue: Glue,
    index: &Index,
    object: &GeometryObject,
    positions: &Positions,
) -> Option<(Vec2, Vec2, Vec2)> {
    match &object.kind {
        ObjectKind::Angle { a, vertex, b, .. } => {
            let v = *positions.get(vertex)?;
            let u = glue.lift(*positions.get(a)?, v) - v;
            let w = glue.lift(*positions.get(b)?, v) - v;
            (u.length() > SAME && w.length() > SAME).then_some((v, u, w))
        }
        ObjectKind::LineAngle { first, second } => {
            let f = shape(glue, index, *first, positions)?;
            let g = shape(glue, index, *second, positions)?;
            let meeting = *meetings(glue, f, g).first()?;
            let (Shape::Straight { direction: u, .. }, Shape::Straight { direction: w, .. }) =
                (f, g)
            else {
                return None;
            };
            let (vertex, home) = glue.wrap(meeting.at)?;
            // Both arms as they are seen at the vertex inside the rectangle.
            let seen = |v: Vec2| glue.turn(home, v);
            Some((vertex, seen(u), seen(glue.turn(meeting.deck, w))))
        }
        _ => None,
    }
}

impl Construction {
    pub(crate) fn glue(&self) -> Option<Glue> {
        Glue::of(self.geometry.family)
    }

    /// An empty torus, Möbius strip or Klein bottle.
    pub fn new_glued(family: GeometryFamily) -> Result<Self, GeometryError> {
        if Glue::of(family).is_none() {
            return Err(GeometryError::InvalidProject(
                "only a torus, a Möbius strip and a Klein bottle are glued".into(),
            ));
        }
        let mut construction = Self::new();
        construction.geometry = GeometryConfig::new(family);
        Ok(construction)
    }

    pub(crate) fn glued_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Offset { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. }
                | ObjectKind::Arc { .. }
                | ObjectKind::Sector { .. }
                | ObjectKind::Semicircle { .. }
                | ObjectKind::Tangent { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::Rotate { .. }
                | ObjectKind::Translate { .. }
                | ObjectKind::Dilate { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Locus { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        )
    }

    pub(crate) fn validate_glued(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported on a glued surface"
            )))
        };
        if !self
            .constraints
            .iter()
            .all(|c| c.applies_in(self.geometry.family))
        {
            return unsupported("some of these constraints");
        }
        if !self.space.is_empty() || !self.solids.is_empty() {
            return unsupported("3D objects");
        }
        if !self
            .objects
            .iter()
            .all(|o| Self::glued_kind_supported(&o.kind))
        {
            return unsupported("some of these objects");
        }
        Ok(())
    }

    fn glued_parts(&self) -> (Glue, Positions, Index<'_>) {
        let glue = self.glue().unwrap_or(Glue {
            width: 12.0,
            height: 8.0,
            twisted: false,
            strip: false,
        });
        let positions = self.glued_positions();
        let index = self.objects.iter().map(|o| (o.id, o)).collect();
        (glue, positions, index)
    }

    /// Every defined point, inside the rectangle.
    pub(crate) fn glued_positions(&self) -> Positions {
        let Some(glue) = self.glue() else {
            return HashMap::new();
        };
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut positions: Positions = HashMap::new();
        for object in ordered {
            let at = |id: &ObjectId| positions.get(id).copied();
            let found = match &object.kind {
                ObjectKind::Point { position } => Some(*position),
                ObjectKind::Midpoint { a, b } => {
                    at(a).zip(at(b)).map(|(a, b)| (a + glue.lift(b, a)) * 0.5)
                }
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                } => at(from).map(|p| {
                    let (sin, cos) = degrees.to_radians().sin_cos();
                    p + Vec2::new(cos, sin) * *length
                }),
                ObjectKind::Center { of } => match shape(glue, &index, *of, &positions) {
                    Some(Shape::Circle { center, .. }) => Some(center),
                    _ => None,
                },
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                    ..
                } => shape(glue, &index, *first, &positions)
                    .zip(shape(glue, &index, *second, &positions))
                    .and_then(|(f, g)| meetings(glue, f, g).get(usize::from(*which)).copied())
                    .map(|m| m.at),
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => shape(glue, &index, *curve, &positions).map(|s| match s {
                    Shape::Straight { lo, hi, .. } => s.point(parameter.clamp(lo, hi)),
                    Shape::Circle { .. } => s.point(*parameter),
                }),
                ObjectKind::Reflect { point, mirror } => at(point)
                    .zip(heading(glue, &index, *mirror, &positions))
                    .map(|(p, (base, direction))| {
                        // In the copy of the mirror nearest the point.
                        let (o, deck) = glue.nearest(base, p);
                        let d = glue.turn(deck, direction);
                        let v = p - o;
                        o + d * (2.0 * dot(v, d) / dot(d, d)) - v
                    }),
                ObjectKind::Rotate {
                    point,
                    center,
                    degrees,
                } => at(point).zip(at(center)).map(|(p, c)| {
                    let (sin, cos) = degrees.to_radians().sin_cos();
                    let r = glue.lift(p, c) - c;
                    c + Vec2::new(r.x * cos - r.y * sin, r.x * sin + r.y * cos)
                }),
                ObjectKind::Translate { point, from, to } => match (at(point), at(from), at(to)) {
                    (Some(p), Some(f), Some(t)) => {
                        let v = glue.lift(t, f) - f;
                        // The step as it is seen from the copy of its start nearest the point.
                        Some(p + glue.turn(glue.nearest(f, p).1, v))
                    }
                    _ => None,
                },
                ObjectKind::Dilate {
                    point,
                    center,
                    factor,
                    by,
                } => at(point)
                    .zip(at(center))
                    .zip(self.scale_factor(*factor, by.as_deref()))
                    .map(|((p, c), k)| c + (glue.lift(p, c) - c) * k),
                _ => None,
            };
            if let Some((p, _)) = found.and_then(|p| glue.wrap(p)) {
                positions.insert(object.id, p);
            }
        }
        positions
    }

    /// How many meetings the two curves have now.
    pub(crate) fn glued_meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let (glue, positions, index) = self.glued_parts();
        shape(glue, &index, first, &positions)
            .zip(shape(glue, &index, second, &positions))
            .map_or_else(Vec::new, |(f, g)| {
                meetings(glue, f, g)
                    .into_iter()
                    .filter_map(|m| glue.wrap(m.at).map(|(p, _)| p))
                    .collect()
            })
    }

    /// The point where the two curves meet nearest to `near`, whichever of their meetings that is.
    pub fn add_intersection_near(
        &mut self,
        first: ObjectId,
        second: ObjectId,
        near: Vec2,
    ) -> Result<ObjectId, GeometryError> {
        let meetings = if self.glue().is_some() {
            self.glued_meetings(first, second)
        } else if self.is_riemannian() {
            self.riemann_meetings(first, second)
        } else if self.is_inversive() {
            self.inversive_meetings(first, second)
        } else if self.is_polyhedral() {
            self.polyhedron_meetings(first, second)
        } else if self.is_finite_plane() {
            self.finite_meetings(first, second)
        } else if let Some(plane) = self.own_plane() {
            plane.meetings(self, first, second)
        } else {
            return Err(GeometryError::InvalidProject(
                "this geometry does not choose a meeting by place".into(),
            ));
        };
        let away = |p: Vec2| {
            self.sheet()
                .map_or(p.distance(near), |g| g.distance(p, near))
        };
        let index = meetings
            .iter()
            .enumerate()
            .min_by(|a, b| away(*a.1).total_cmp(&away(*b.1)))
            .map(|(i, _)| i as u8)
            .ok_or(GeometryError::NoIntersection)?;
        self.add_intersection(first, second, index)
    }

    pub(crate) fn glued_curve_defined(&self, id: ObjectId) -> bool {
        let (glue, positions, index) = self.glued_parts();
        shape(glue, &index, id, &positions).is_some()
    }

    pub(crate) fn glued_object_defined(&self, id: ObjectId) -> bool {
        let (glue, positions, index) = self.glued_parts();
        let Some(object) = index.get(&id).copied() else {
            return false;
        };
        match &object.kind {
            kind if kind.is_point() => positions.contains_key(&id),
            ObjectKind::Polygon { vertices } => polygon(glue, &positions, vertices).is_some(),
            kind if kind.is_arc() => arc(glue, kind, &positions).is_some(),
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                arms(glue, &index, object, &positions).is_some()
            }
            ObjectKind::Measure { .. } | ObjectKind::Locus { .. } | ObjectKind::Text { .. } => true,
            _ => shape(glue, &index, id, &positions).is_some(),
        }
    }

    /// The parameter of the point of the curve nearest to `near` on the surface.
    pub(crate) fn glued_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let (glue, positions, index) = self.glued_parts();
        let shape = shape(glue, &index, curve, &positions)?;
        let (near, _) = glue.wrap(near)?;
        let (lo, hi) = shape.bounds();
        let half = Vec2::new(glue.width, glue.height);
        glue.decks(lo - half, hi + half)
            .into_iter()
            .map(|deck| shape.closest(glue.apply(deck, near)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(t, _)| t)
    }

    /// The parameters that lead along all of the curve once.
    pub(crate) fn glued_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let (glue, positions, index) = self.glued_parts();
        Some(match shape(glue, &index, id, &positions)?.once(glue) {
            Shape::Straight { lo, hi, .. } => (lo, hi),
            Shape::Circle { .. } => (0.0, TAU),
        })
    }

    /// Every line, circle, arc and polygon as it lies in the rectangle: runs one after another with marks between
    /// them (a NaN `x`, the kind of break in `y`).
    pub(crate) fn glued_curves(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let (glue, positions, index) = self.glued_parts();
        let traces = self.trace_geometries();
        self.objects
            .iter()
            .filter_map(|object| {
                let mut out: Vec<f64> = Vec::new();
                if let Some(trace) = traces.get(&object.id) {
                    let flat: Vec<f64> = trace.iter().flat_map(|p| [p.x, p.y]).collect();
                    out = glue.brought_back(&flat);
                } else if let Some(corners) = outline(glue, &positions, &object.kind) {
                    out = glue.region(&corners);
                } else {
                    let samples = match arc(glue, &object.kind, &positions) {
                        Some(arc) => arc_run(arc, false),
                        None => shape(glue, &index, object.id, &positions)?
                            .once(glue)
                            .samples(),
                    };
                    for run in glue.reduce(&samples) {
                        if !out.is_empty() {
                            out.extend([f64::NAN, NEXT_RUN]);
                        }
                        out.extend(run.iter().flat_map(|p| [p.x, p.y]));
                    }
                }
                (out.len() >= 4).then_some((object.id, out))
            })
            .collect()
    }

    /// Every angle as `(id, vertex, first arm, anticlockwise sweep, the same sweep)`.
    pub(crate) fn glued_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let (glue, positions, index) = self.glued_parts();
        self.objects
            .iter()
            .filter_map(|object| {
                let (vertex, u, v) = arms(glue, &index, object, &positions)?;
                let (first, sweep) = object.kind.arc(u.y.atan2(u.x), v.y.atan2(v.x));
                Some((object.id, vertex, first, sweep, sweep))
            })
            .collect()
    }

    pub(crate) fn glued_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let (glue, positions, index) = self.glued_parts();
        let at = |id: &ObjectId| positions.get(id).copied();
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let ring = match shape(glue, &index, target, &positions) {
                Some(Shape::Circle { center, radius }) => Some((center, radius)),
                _ => None,
            };
            let ends = match (quantity, kind) {
                (Quantity::Distance, _) => at(&targets[0]).zip(at(&targets[1])),
                (Quantity::Length, Some(ObjectKind::Segment { start, end })) => {
                    at(start).zip(at(end))
                }
                _ => None,
            };
            let corners = match kind {
                Some(ObjectKind::Polygon { vertices }) => polygon(glue, &positions, vertices),
                _ => None,
            };
            // An arc, how long it is, and the place `share` of the way out to its middle.
            let bend = kind.and_then(|kind| arc(glue, kind, &positions));
            let middle = |(c, r, from, sweep): ArcGeometry, share: f64| {
                let half = from + sweep / 2.0;
                c + Vec2::new(half.cos(), half.sin()) * (r * share)
            };
            let centre_of = |corners: &[Vec2]| {
                corners.iter().fold(Vec2::ZERO, |sum, c| sum + *c) * (1.0 / corners.len() as f64)
            };
            let mut dimension = None;
            let (value, anchor) = match quantity {
                Quantity::Length if bend.is_some() => {
                    bend.map_or((None, None), |a| (Some(a.1 * a.3), Some(middle(a, 1.0))))
                }
                Quantity::Area if bend.is_some() => bend.map_or((None, None), |a| {
                    (Some(a.1 * a.1 * a.3 / 2.0), Some(middle(a, 0.5)))
                }),
                Quantity::Distance | Quantity::Length => match (ends, ring) {
                    (Some((a, b)), _) => {
                        let b = glue.lift(b, a);
                        dimension = self.flat_dimension(a, b, offset);
                        (Some(a.distance(b)), Some((a + b) * 0.5))
                    }
                    (None, Some((c, r))) => (Some(TAU * r), Some(c + Vec2::new(0.0, r))),
                    _ => (None, None),
                },
                Quantity::Perimeter => corners.map_or((None, None), |c| {
                    let total = (0..c.len())
                        .map(|i| c[i].distance(c[(i + 1) % c.len()]))
                        .sum();
                    (Some(total), Some(centre_of(&c)))
                }),
                Quantity::Area => match (corners, ring) {
                    (Some(c), _) => (Some(signed_area(&c).abs()), Some(centre_of(&c))),
                    (None, Some((c, r))) => (Some(PI * r * r), Some(c + Vec2::new(0.0, -r / 2.0))),
                    _ => (None, None),
                },
                Quantity::Radius => ring.map_or((None, None), |(c, r)| {
                    (Some(r), Some(c + Vec2::new(r / 2.0, 0.0)))
                }),
                _ => (None, None),
            };
            let inside = |p: Vec2| glue.wrap(p).map_or(p, |(at, _)| at);
            let dimension = dimension.map(|d: crate::measure::Dimension| glue.dimension(&d));
            let anchor = dimension
                .as_ref()
                .map(|d| d.middle)
                .or_else(|| anchor.map(inside));
            out.push(Measurement {
                id: object.id,
                value,
                anchor: anchor.unwrap_or(Vec2::ZERO),
                dimension,
            });
        }
        out
    }

    /// The rectangle the document is drawn in: of a glued surface, or the chart of a ring.
    pub(crate) fn sheet(&self) -> Option<Glue> {
        self.glue()
            .or_else(|| self.geometry.surface.and_then(|s| s.glue()))
    }

    /// Where a place of this document is on the glued surface `to`: from one such surface to another it stays where it is
    /// in the rectangle, which is as wide on all of them but not as high.
    pub(crate) fn carried_to(&self, to: Option<Glue>) -> impl Fn(Vec2) -> Vec2 {
        let heights = self
            .sheet()
            .zip(to)
            .map(|(was, now)| (was.height, now.height));
        move |p| heights.map_or(p, |(was, now)| Vec2::new(p.x, p.y / was * now))
    }

    /// The copy of `b` nearest `a`, for a rubber band or an animation that goes the short way.
    pub fn glued_nearest(&self, a: Vec2, b: Vec2) -> Option<Vec2> {
        self.sheet().map(|glue| glue.lift(b, a))
    }

    /// The place in the rectangle halfway along the short way from `a` to `b`.
    pub fn glued_middle(&self, a: Vec2, b: Vec2) -> Option<Vec2> {
        if self.is_polyhedral() {
            return self.polyhedron_middle(a, b);
        }
        let glue = self.sheet()?;
        glue.wrap((a + glue.lift(b, a)) * 0.5).map(|(at, _)| at)
    }

    /// The rectangle of a glued surface or of a ring as `[width, height, twisted, strip]`; empty for other documents.
    pub fn glued_domain(&self) -> Vec<f64> {
        self.sheet().map_or_else(Vec::new, |g| {
            vec![
                g.width,
                g.height,
                f64::from(u8::from(g.twisted)),
                f64::from(u8::from(g.strip)),
            ]
        })
    }

    /// What a `"line"`, `"segment"`, `"ray"` or `"circle"` through two loose points would look like, for the
    /// rubber band: runs `x0, y0, x1, y1, …` with a `NaN` pair between them.
    pub fn glued_preview(&self, kind: &str, a: Vec2, b: Vec2) -> Vec<f64> {
        if self.is_polyhedral() {
            return self.polyhedron_preview(kind, a, b);
        }
        let Some(glue) = self.glue() else {
            return Vec::new();
        };
        let direction = glue.lift(b, a) - a;
        if direction.length() <= SAME {
            return Vec::new();
        }
        let far = REACH / direction.length();
        let straight = |lo: f64, hi: f64| Shape::Straight {
            origin: a,
            direction,
            lo,
            hi,
        };
        let ahead = glue.side_beyond(a, direction, far);
        let shape = match kind {
            "line" => straight(glue.side_beyond(a, direction, -far), ahead),
            "ray" => straight(0.0, ahead),
            "segment" => straight(0.0, 1.0),
            "circle" => Shape::Circle {
                center: a,
                radius: direction.length(),
            },
            _ => return Vec::new(),
        };
        let mut out = Vec::new();
        for run in glue.reduce(&shape.once(glue).samples()) {
            if !out.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            out.extend(run.iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }

    /// The point of the surface at `p` of the plane; `None` where there is none.
    pub fn glued_wrap(&self, p: Vec2) -> Option<Vec2> {
        if self.is_polyhedral() {
            return self.polyhedron_home(p);
        }
        self.sheet()?.wrap(p).map(|(at, _)| at)
    }

    /// The point of the embedded torus or strip under a ray of the 3D view.
    pub fn glued_under(&self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        self.glue()?.under(origin, direction)
    }

    /// The rectangle as it is exported: its edges with the marks that say how they are glued, and the figure
    /// in it.
    pub(crate) fn glued_scene(&self) -> Scene {
        let (glue, positions, _) = self.glued_parts();
        let (w, h) = (glue.width / 2.0, glue.height / 2.0);
        let margin = Vec2::new(0.8, 0.8);
        let mut scene = Scene {
            min: Vec2::new(-w, -h) - margin,
            max: Vec2::new(w, h) + margin,
            regions: Vec::new(),
            textures: Vec::new(),
            points: Vec::new(),
            lines: Vec::new(),
            circles: Vec::new(),
            polygons: Vec::new(),
            paths: Vec::new(),
            texts: Vec::new(),
            shapes: Vec::new(),
        };
        let edge = Style {
            width: Some(1.2),
            opacity: Some(0.55),
            ..Style::default()
        };
        let mut border = vec![
            vec![Vec2::new(-w, -h), Vec2::new(w, -h)],
            vec![Vec2::new(-w, h), Vec2::new(w, h)],
            vec![Vec2::new(-w, -h), Vec2::new(-w, h)],
            vec![Vec2::new(w, -h), Vec2::new(w, h)],
        ];
        // Arrow heads on the glued edges: one for the top and bottom, two for the sides, pointing as the edges
        // are laid onto each other.
        let mut arrow = |tip: Vec2, along: Vec2| {
            let side = Vec2::new(-along.y, along.x) * 0.18;
            let back = tip - along * 0.3;
            border.push(vec![back + side, tip, back - side]);
        };
        if !glue.strip {
            for y in [-h, h] {
                arrow(Vec2::new(0.15, y), Vec2::new(1.0, 0.0));
            }
        }
        for (x, way) in [(-w, 1.0), (w, if glue.twisted { -1.0 } else { 1.0 })] {
            for shift in [0.0, 0.35] {
                arrow(Vec2::new(x, way * shift), Vec2::new(0.0, way));
            }
        }
        scene.paths.push(ScenePath {
            runs: border,
            filled: false,
            style: edge,
        });

        let curves: HashMap<ObjectId, Vec<f64>> = self.glued_curves().into_iter().collect();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let style = object.style.clone().unwrap_or_default();
            if let Some(corners) = outline(glue, &positions, &object.kind) {
                for mut ring in glue.pieces(&corners) {
                    ring.push(ring[0]);
                    scene.paths.push(ScenePath {
                        runs: vec![ring],
                        filled: true,
                        style: Style {
                            opacity: Some(style.opacity.unwrap_or(1.0) * 0.12),
                            ..style.clone()
                        },
                    });
                }
            }
            if let Some(flat) = curves.get(&object.id) {
                let mut runs = vec![Vec::new()];
                let mut up = false;
                for p in flat.chunks(2) {
                    if p[0].is_nan() {
                        up = p[1] == PEN_UP;
                        if p[1] == NEXT_RUN {
                            runs.push(Vec::new());
                        }
                        continue;
                    }
                    if up {
                        runs.push(Vec::new());
                    }
                    if let Some(run) = runs.last_mut() {
                        run.push(Vec2::new(p[0], p[1]));
                    }
                }
                runs.retain(|run| run.len() > 1);
                scene.paths.push(ScenePath {
                    runs,
                    filled: false,
                    style: style.clone(),
                });
            }
            if object.kind.is_point() {
                if let Some(position) = positions.get(&object.id) {
                    scene.points.push(ScenePoint {
                        label: object
                            .label
                            .clone()
                            .unwrap_or_else(|| format!("P{}", object.id.0)),
                        position: *position,
                        derived: !matches!(object.kind, ObjectKind::Point { .. }),
                        style,
                    });
                }
            }
        }
        scene
    }

    /// The torus or the strip as 3D items: a grid of the rectangle laid on it and the figure drawn there, all of it `rise` of
    /// the way from the flat picture.
    pub fn glued_surface_items(&self, rise: f64) -> Vec<Item> {
        let (glue, positions, _) = self.glued_parts();
        let place = |p: Vec2| glue.risen(p, rise);
        let lay = |run: &[Vec2]| -> Vec<Vec3> {
            let mut out = Vec::new();
            for pair in run.windows(2) {
                let d = pair[1] - pair[0];
                let steps = (d.length() * 8.0).ceil().max(1.0) as usize;
                out.extend((0..steps).map(|i| place(pair[0] + d * (i as f64 / steps as f64))));
            }
            out.extend(run.last().map(|p| place(*p)));
            out
        };
        let (w, h) = (glue.width / 2.0, glue.height / 2.0);
        let mut out = Vec::new();
        let grid: Vec<Vec<Vec3>> = (0..glue.width as i32)
            .map(|i| {
                let x = -w + f64::from(i);
                lay(&[Vec2::new(x, -h), Vec2::new(x, h)])
            })
            .chain((0..=glue.height as i32).map(|j| {
                let y = -h + f64::from(j);
                lay(&[Vec2::new(-w, y), Vec2::new(w, y)])
            }))
            .collect();
        let mut lines = Item::polyline(None, grid);
        lines.opacity = 0.22;
        lines.color = Some("#8aa0b8".into());
        out.push(lines);
        if glue.strip {
            // The one edge of the strip goes round twice; it is two while the strip is not closed.
            let rim = if rise < 1.0 {
                let side = |y: f64| lay(&[Vec2::new(-w, y), Vec2::new(w, y)]);
                vec![side(h), side(-h)]
            } else {
                vec![lay(&[Vec2::new(-w, h), Vec2::new(w + glue.width, h)])]
            };
            let mut edge = Item::polyline(Some("boundary".into()), rim);
            edge.opacity = 0.5;
            edge.color = Some("#d8e1ee".into());
            out.push(edge);
        }

        let curves: HashMap<ObjectId, Vec<f64>> = self.glued_curves().into_iter().collect();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            let opacity = object.style.as_ref().and_then(|s| s.opacity);
            let mut item = if let Some(flat) = curves.get(&object.id) {
                let mut runs = vec![Vec::new()];
                let mut up = false;
                for p in flat.chunks(2) {
                    if p[0].is_nan() {
                        up = p[1] == PEN_UP;
                        if p[1] == NEXT_RUN {
                            runs.push(Vec::new());
                        }
                        continue;
                    }
                    if up {
                        runs.push(Vec::new());
                    }
                    if let Some(run) = runs.last_mut() {
                        run.push(Vec2::new(p[0], p[1]));
                    }
                }
                let runs: Vec<Vec<Vec3>> = runs
                    .iter()
                    .filter(|r| r.len() > 1)
                    .map(|r| lay(r))
                    .collect();
                Item::polyline(None, runs)
            } else if let Some(at) = positions.get(&object.id) {
                let mut point = Item::point(Some(format!("P{}", object.id.0)), place(*at));
                point.label = object.label.clone().or(point.label);
                point
            } else {
                continue;
            };
            item.id = Some(object.id.0);
            item.color = color.clone();
            if let Some(opacity) = opacity {
                item.opacity = opacity;
            }
            out.push(item);
            let inside = match &object.kind {
                ObjectKind::Polygon { vertices } => polygon(glue, &positions, vertices)
                    .map_or_else(Vec::new, |mut rim| {
                        let sum = rim.iter().fold(Vec2::ZERO, |sum, c| sum + *c);
                        let centre = sum * (1.0 / rim.len() as f64);
                        rim.push(rim[0]);
                        fill(centre, &rim)
                    }),
                ObjectKind::Sector { .. } => {
                    arc(glue, &object.kind, &positions).map_or_else(Vec::new, |a| {
                        let run = arc_run(a, false);
                        // A few of the places along the arc are enough: the light in it is faint.
                        let rim: Vec<Vec2> = run.iter().step_by(4).copied().collect();
                        fill(a.0, &rim)
                    })
                }
                _ => Vec::new(),
            };
            for ring in inside {
                out.push(Item {
                    id: Some(object.id.0),
                    label: None,
                    hidden: false,
                    color: color.clone(),
                    opacity: opacity.map_or(0.16, |o| o * 0.5),
                    detail: 0,
                    kind: ItemKind::Polygon {
                        ring: ring.iter().map(|p| place(*p)).collect(),
                    },
                });
            }
        }
        for m in self.glued_measurements(100.0) {
            let Some(object) = self.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, .. } = &object.kind else {
                continue;
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            if let Some(dimension) = &m.dimension {
                // The gaps where it goes over a side are no places on the surface.
                let runs = std::iter::once(&dimension.line)
                    .chain(dimension.feet.iter())
                    .flat_map(|run| run.split(|p| p.x.is_nan()))
                    .filter(|run| run.len() > 1)
                    .map(lay)
                    .collect();
                let mut line = Item::polyline(None, runs);
                line.id = Some(m.id.0);
                line.color = color.clone();
                line.opacity = 0.7;
                out.push(line);
            }
            let text = format!(
                "{} = {}",
                quantity.symbol(),
                m.value
                    .map_or("undefined".into(), crate::sconstruct::measure_number)
            );
            out.push(Item {
                id: Some(m.id.0),
                label: Some(text),
                hidden: false,
                color,
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Label {
                    position: place(m.anchor),
                },
            });
        }
        let (texts, live) = (self.text_positions(), self.live_texts());
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let (ObjectKind::Text { content, .. }, Some(at)) =
                (&object.kind, texts.get(&object.id))
            else {
                continue;
            };
            let shown = live.get(&object.id).map_or(content, |text| &text.shown);
            out.push(Item {
                id: Some(object.id.0),
                label: Some(shown.clone()),
                hidden: false,
                color: object.style.as_ref().and_then(|s| s.color.clone()),
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Label {
                    position: place(*at),
                },
            });
        }
        out
    }
}

/// What `centre` sees up to the polyline `rim` of the plane as small triangles, fine enough to lie on a curved surface.
pub(crate) fn fill(centre: Vec2, rim: &[Vec2]) -> Vec<[Vec2; 3]> {
    const ROWS: usize = 6;
    let mut out = Vec::new();
    for side in rim.windows(2) {
        let (a, b) = (side[0], side[1]);
        let at = |r: usize, k: usize| {
            if r == 0 {
                return centre;
            }
            let side = a + (b - a) * (k as f64 / r as f64);
            centre + (side - centre) * (r as f64 / ROWS as f64)
        };
        for r in 0..ROWS {
            for k in 0..=r {
                out.push([at(r, k), at(r + 1, k), at(r + 1, k + 1)]);
                if k < r {
                    out.push([at(r, k), at(r + 1, k + 1), at(r, k + 1)]);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};

    const ALL: [GeometryFamily; 3] = [
        GeometryFamily::Torus,
        GeometryFamily::Mobius,
        GeometryFamily::KleinBottle,
    ];

    fn glue(family: GeometryFamily) -> Glue {
        Glue::of(family).unwrap()
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    #[test]
    fn distances_do_not_change_along_the_gluing() {
        for family in ALL {
            let g = glue(family);
            let (a, b) = (Vec2::new(-5.5, 2.0), Vec2::new(4.0, -1.5));
            let d = g.distance(a, b);
            for deck in [
                Deck { m: 1, n: 0 },
                Deck { m: -3, n: 0 },
                Deck { m: 2, n: 1 },
            ] {
                let deck = if g.strip { Deck { n: 0, ..deck } } else { deck };
                let moved = g.apply(deck, a);
                assert!((g.distance(moved, b) - d).abs() < 1e-9, "{family:?}");
                let (back, _) = g.wrap(moved).unwrap();
                assert!(back.distance(a) < 1e-9);
            }
        }
    }

    #[test]
    fn crossing_an_edge_turns_over_on_the_one_sided_surfaces() {
        let near = |a: Vec2, b: Vec2| assert!(a.distance(b) < 1e-9, "{a:?} != {b:?}");
        let across = Vec2::new(7.0, 2.0);
        near(
            glue(GeometryFamily::Torus).wrap(across).unwrap().0,
            Vec2::new(-5.0, 2.0),
        );
        near(
            glue(GeometryFamily::Mobius).wrap(across).unwrap().0,
            Vec2::new(-5.0, -2.0),
        );
        near(
            glue(GeometryFamily::KleinBottle).wrap(across).unwrap().0,
            Vec2::new(-5.0, -2.0),
        );
        assert!(glue(GeometryFamily::Mobius)
            .wrap(Vec2::new(0.0, 4.5))
            .is_none());
    }

    #[test]
    fn a_segment_takes_the_short_way_across_the_edge() {
        let mut c = Construction::new_glued(GeometryFamily::Torus).unwrap();
        let (a, b) = (point(&mut c, -5.0, 0.0), point(&mut c, 5.0, 0.0));
        let side = c.add_segment(a, b).unwrap();
        let middle = c.add_midpoint(a, b).unwrap();
        assert!((c.positions()[&middle].x.abs() - 6.0).abs() < 1e-9);
        let length = c.add_measure(Quantity::Length, vec![side]).unwrap();
        let value = c
            .measurements(50.0)
            .iter()
            .find(|m| m.id == length)
            .unwrap()
            .value;
        assert!((value.unwrap() - 2.0).abs() < 1e-9);
        // It is drawn in two runs, one at each edge.
        let run = &c.glued_curves()[0].1;
        assert_eq!(run.iter().filter(|v| v.is_nan()).count(), 1);
    }

    #[test]
    fn a_given_length_goes_on_over_the_side_and_a_text_comes_back_from_beyond_it() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let a = point(&mut c, 5.0, 1.0);
            let end = c.add_offset(a, 3.0, 0.0).unwrap();
            let g = glue(family);
            let at = c.positions()[&end];
            assert!(at.distance(g.wrap(Vec2::new(8.0, 1.0)).unwrap().0) < 1e-9);
            // Turned towards a place just over the side, it goes there by the short way.
            c.move_point(end, g.wrap(Vec2::new(7.0, 3.0)).unwrap().0)
                .unwrap();
            let (sin, cos) = 45f64.to_radians().sin_cos();
            let there = Vec2::new(5.0 + 3.0 * cos, 1.0 + 3.0 * sin);
            assert!(c.positions()[&end].distance(g.wrap(there).unwrap().0) < 1e-9);
            let text = c.add_text("side", Vec2::new(1.0, 1.0), None).unwrap();
            c.move_point(text, Vec2::new(7.0, 1.0)).unwrap();
            let back = g.wrap(Vec2::new(7.0, 1.0)).unwrap().0;
            assert_eq!(c.text_positions()[&text], back);
            let labels = c.glued_surface_items(1.0);
            assert!(labels.iter().any(|i| i.label.as_deref() == Some("side")));
            let read = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(read.text_positions(), c.text_positions());
        }
    }

    #[test]
    fn two_lines_meet_as_often_as_they_wind() {
        let mut c = Construction::new_glued(GeometryFamily::Torus).unwrap();
        let o = point(&mut c, 0.0, 0.0);
        let flat = point(&mut c, 3.0, 0.0);
        // Winds once across while it goes three times up: slope 2 in the plane (12 by 8).
        let steep = point(&mut c, 1.0, 2.0);
        let base = point(&mut c, 0.0, 1.0);
        let level = point(&mut c, 3.0, 1.0);
        let slanted = c.add_line(o, steep).unwrap();
        let across = c.add_line(base, level).unwrap();
        let meets = c.glued_meetings(slanted, across);
        assert_eq!(meets.len(), 3, "{meets:?}");
        for (i, at) in meets.iter().enumerate() {
            let p = c.add_intersection(slanted, across, i as u8).unwrap();
            assert!(c.positions()[&p].distance(*at) < 1e-9);
            assert!((at.y - 1.0).abs() < 1e-9);
        }
        assert!(c.add_intersection(slanted, across, 3).is_err());
        let near = c
            .add_intersection_near(slanted, across, Vec2::new(4.4, 1.2))
            .unwrap();
        assert!(c.positions()[&near].distance(Vec2::new(4.5, 1.0)) < 1e-9);
        let level = c.add_line(o, flat).unwrap();
        assert!(c.add_intersection(level, across, 0).is_err());
    }

    #[test]
    fn carrying_a_point_over_an_edge_moves_nothing() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let (a, b) = (point(&mut c, -5.0, 1.0), point(&mut c, -3.0, 2.0));
            let (p, q) = (point(&mut c, -4.0, -2.0), point(&mut c, -2.0, 2.0));
            let line = c.add_line(a, b).unwrap();
            let other = c.add_line(p, q).unwrap();
            let meet = c.add_intersection(line, other, 0).unwrap();
            let on = c.add_point_on(line, Vec2::new(-2.0, 2.5)).unwrap();
            let image = c.add_reflection(q, line).unwrap();
            let before = c.positions();
            let g = glue(family);
            // The same points of the surface, written one width further on.
            for id in [a, b, p, q] {
                let at = g.apply(Deck { m: 1, n: 0 }, before[&id]);
                for o in c.objects.iter_mut().filter(|o| o.id == id) {
                    o.kind = ObjectKind::Point { position: at };
                }
            }
            let after = c.positions();
            for id in [meet, on, image] {
                assert!(
                    g.distance(before[&id], after[&id]) < 1e-6,
                    "{family:?} {id:?}"
                );
            }
        }
    }

    #[test]
    fn a_polygon_that_goes_round_the_surface_is_refused() {
        let mut c = Construction::new_glued(GeometryFamily::Torus).unwrap();
        let (a, b, d) = (
            point(&mut c, -5.0, 0.0),
            point(&mut c, 5.0, 0.0),
            point(&mut c, 5.0, 2.0),
        );
        let small = c.add_polygon(&[a, b, d]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![small]).unwrap();
        let value = c
            .measurements(50.0)
            .iter()
            .find(|m| m.id == area)
            .unwrap()
            .value;
        assert!((value.unwrap() - 2.0).abs() < 1e-9);
        let (e, f) = (point(&mut c, -4.0, 1.0), point(&mut c, 0.0, 1.0));
        let g = point(&mut c, 4.0, 1.0);
        assert!(c.add_polygon(&[e, f, g]).is_err());
    }

    #[test]
    fn a_perpendicular_stays_one_in_every_copy() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let (a, b) = (point(&mut c, -1.0, 0.0), point(&mut c, 2.0, 1.0));
            let p = point(&mut c, 5.5, -1.0);
            let line = c.add_line(a, b).unwrap();
            let perp = c.add_perpendicular(p, line).unwrap();
            let parallel = c.add_parallel(p, perp).unwrap();
            let (g, positions, index) = c.glued_parts();
            let direction = |id| heading(g, &index, id, &positions).unwrap().1;
            let (d, q) = (direction(line), direction(perp));
            // Perpendicular to the line as it is, or as it is seen turned over.
            let straight = dot(d, q).abs() < 1e-9;
            let turned = dot(Vec2::new(d.x, -d.y), q).abs() < 1e-9;
            assert!(straight || turned, "{family:?}");
            assert!(cross(q, direction(parallel)).abs() < 1e-9);
        }
    }

    #[test]
    fn the_ray_finds_the_point_of_the_embedded_surface() {
        for family in [GeometryFamily::Torus, GeometryFamily::Mobius] {
            let g = glue(family);
            for p in [
                Vec2::new(0.0, 0.0),
                Vec2::new(2.5, 1.0),
                Vec2::new(-4.0, -2.0),
            ] {
                let at = g.embed(p);
                // Looked at from just outside along the way it faces.
                let normal = g
                    .embed(p + Vec2::new(1e-4, 0.0))
                    .sub(at)
                    .cross(g.embed(p + Vec2::new(0.0, 1e-4)).sub(at))
                    .normalized()
                    .unwrap();
                let origin = at.add(normal.scale(0.05));
                let found = g.under(origin, normal.scale(-1.0)).unwrap();
                assert!(g.distance(found, p) < 0.05, "{family:?} {p:?} {found:?}");
            }
        }
    }

    #[test]
    fn a_line_stops_only_on_a_side_of_the_rectangle() {
        let on_side = |p: Vec2| (p.x.abs() - 6.0).abs() < 1e-6 || (p.y.abs() - 4.0).abs() < 1e-6;
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let (a, b) = (point(&mut c, -1.0, 0.3), point(&mut c, 1.7, 1.4));
            c.add_line(a, b).unwrap();
            let flat = c.glued_curves().remove(0).1;
            let ends: Vec<Vec2> = flat
                .split(|v| v.is_nan())
                .flat_map(|run| {
                    let run: Vec<f64> = run.iter().copied().filter(|v| *v != NEXT_RUN).collect();
                    let n = run.len();
                    [Vec2::new(run[0], run[1]), Vec2::new(run[n - 2], run[n - 1])]
                })
                .collect();
            assert!(ends.len() > 4, "{family:?}");
            assert!(ends.into_iter().all(on_side), "{family:?} {flat:?}");
        }
    }

    #[test]
    fn a_line_that_closes_is_drawn_once() {
        let length = |flat: &[f64]| {
            flat.split(|v| v.is_nan())
                .map(|run| {
                    let run: Vec<f64> = run.iter().copied().filter(|v| *v != NEXT_RUN).collect();
                    run.chunks(2)
                        .collect::<Vec<_>>()
                        .windows(2)
                        .map(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]))
                        .sum::<f64>()
                })
                .sum::<f64>()
        };
        // Level lines: once round the torus is one width, round the Klein bottle two.
        for (family, expected) in [
            (GeometryFamily::Torus, 12.0),
            (GeometryFamily::KleinBottle, 24.0),
        ] {
            let mut c = Construction::new_glued(family).unwrap();
            let (a, b) = (point(&mut c, -1.0, 1.0), point(&mut c, 2.0, 1.0));
            c.add_line(a, b).unwrap();
            let drawn = length(&c.glued_curves()[0].1);
            assert!((drawn - expected).abs() < 1e-6, "{family:?} {drawn}");
        }
    }

    #[test]
    fn a_construction_goes_to_another_surface_and_back() {
        let mut c = Construction::new_glued(GeometryFamily::Torus).unwrap();
        let mut history = crate::history::History::default();
        let (a, b) = (point(&mut c, -1.0, 3.5), point(&mut c, 2.0, 3.0));
        c.add_line(a, b).unwrap();
        let before = c.clone();
        for family in ALL {
            history.switch_plane(&mut c, family, false).unwrap();
            assert_eq!(c.geometry.family, family);
            c.validate().unwrap();
            assert_eq!(c.positions(), before.positions());
        }
        assert!(history.undo(&mut c));
        assert_eq!(c.geometry.family, GeometryFamily::Mobius);
        assert!(history.undo(&mut c));
        assert_eq!(c, before);
        assert!(history.redo(&mut c));
        assert_eq!(c.geometry.family, GeometryFamily::Mobius);
        assert!(history
            .switch_plane(&mut c, GeometryFamily::Hyperbolic, false)
            .is_err());
    }

    #[test]
    fn arcs_and_sectors_go_over_the_sides() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let g = glue(family);
            let centre = point(&mut c, 5.0, 0.5);
            let (start, end) = (point(&mut c, -5.5, 0.5), point(&mut c, 5.0, 3.0));
            let arc = c.add_arc(centre, start, end).unwrap();
            let sector = c.add_sector(centre, start, end).unwrap();
            let half = c.add_semicircle(centre, start).unwrap();
            let (at, near) = (Vec2::new(5.0, 0.5), Vec2::new(-5.5, 0.5));
            let r = g.distance(at, near);
            let first = g.lift(near, at) - at;
            let sweep = PI / 2.0 - first.y.atan2(first.x);
            let measures = [
                (Quantity::Length, arc, r * sweep),
                (Quantity::Length, half, PI * r / 2.0),
                (Quantity::Area, sector, r * r * sweep / 2.0),
            ];
            for (quantity, of, _) in measures {
                c.add_measure(quantity, vec![of]).unwrap();
            }
            let curves: HashMap<ObjectId, Vec<f64>> = c.glued_curves().into_iter().collect();
            let runs = |id| -> Vec<Vec<Vec2>> {
                let points: Vec<Vec2> = curves[&id]
                    .chunks(2)
                    .map(|p| Vec2::new(p[0], p[1]))
                    .collect();
                let run = |r: &[Vec2]| r.to_vec();
                points.split(|p| p.x.is_nan()).map(run).collect()
            };
            for (i, (_, of, value)) in measures.into_iter().enumerate() {
                let found = c.measurements(50.0)[i].value.unwrap();
                assert!(
                    (found - value).abs() < 1e-9,
                    "{family:?} {i}: {found} {value}"
                );
                assert!(runs(of).len() > 1, "{family:?} {i} does not go over a side");
                assert!(runs(of).iter().flatten().all(|p| {
                    p.x.abs() <= g.width / 2.0 + SAME && p.y.abs() <= g.height / 2.0 + SAME
                }));
            }
            let drawn: f64 = runs(arc)
                .iter()
                .flat_map(|run| run.windows(2))
                .map(|p| p[0].distance(p[1]))
                .sum();
            assert!((drawn - r * sweep).abs() < 1e-3);
            let (glue, positions, index) = c.glued_parts();
            let corners = outline(glue, &positions, &index[&sector].kind).unwrap();
            let inside: f64 = glue
                .pieces(&corners)
                .iter()
                .map(|p| signed_area(p).abs())
                .sum();
            assert!((inside - r * r * sweep / 2.0).abs() < 1e-3);
            assert!(c
                .glued_surface_items(1.0)
                .iter()
                .all(|item| match &item.kind {
                    ItemKind::Polyline { runs } => runs.iter().flatten().all(|p| p.x.is_finite()),
                    ItemKind::Polygon { ring } => ring.iter().all(|p| p.x.is_finite()),
                    _ => true,
                }));
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        }
    }

    #[test]
    fn an_arc_is_the_same_when_all_of_it_is_carried_round_the_torus() {
        let lengths = |shift: f64| {
            let mut c = Construction::new_glued(GeometryFamily::Torus).unwrap();
            let g = glue(GeometryFamily::Torus);
            let at = [(1.0, 1.0), (3.0, 1.5), (0.0, 2.0)].map(|(x, y)| {
                let p = g.wrap(Vec2::new(x + shift, y + shift)).unwrap().0;
                point(&mut c, p.x, p.y)
            });
            let arc = c.add_arc(at[0], at[1], at[2]).unwrap();
            c.add_measure(Quantity::Length, vec![arc]).unwrap();
            c.measurements(50.0)[0].value.unwrap()
        };
        for shift in [1.0, 2.7, 4.9, 6.0, 9.5] {
            assert!((lengths(shift) - lengths(0.0)).abs() < 1e-9, "{shift}");
        }
    }

    #[test]
    fn tangents_touch_the_circle_over_a_side() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let centre = point(&mut c, 5.5, 0.5);
            let circle = c.add_circle_radius(centre, 1.0).unwrap();
            let (away, inside) = (point(&mut c, -4.0, 1.0), point(&mut c, 5.2, 0.4));
            let both = [0, 1].map(|which| c.add_tangent(away, circle, which).unwrap());
            assert!(c.add_tangent(inside, circle, 0).is_err());
            let place = c.add_point_on(circle, Vec2::new(-5.6, 0.2)).unwrap();
            let at = c.add_tangent_at(place).unwrap();
            let (g, positions, index) = c.glued_parts();
            assert!(positions[&place].x < 0.0, "it lies beyond the side");
            for line in [both[0], both[1], at] {
                let (base, d) = heading(g, &index, line, &positions).unwrap();
                let v = g.lift(positions[&centre], base) - base;
                let off = cross(v, d).abs() / d.length();
                assert!((off - 1.0).abs() < 1e-9, "{family:?}: {off}");
                assert!(c.glued_object_defined(line));
            }
            // They are lines like the others: something can be built on them.
            c.add_perpendicular(away, at).unwrap();
            c.add_intersection(both[0], both[1], 0).unwrap();
            c.validate().unwrap();
        }
    }

    #[test]
    fn constraints_take_the_short_way_round() {
        use crate::constraints::{plane_distance, SolveStatus};
        use crate::Constraint;
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let (a, b) = (point(&mut c, 5.0, 1.0), point(&mut c, -5.0, 1.4));
            let (p, q) = (point(&mut c, 4.0, -1.0), point(&mut c, 5.5, -2.5));
            let step = |c: &Construction, from: ObjectId, to: ObjectId| {
                let (g, at) = (c.glue().unwrap(), c.positions());
                g.lift(at[&to], at[&from]) - at[&from]
            };
            for constraint in [
                Constraint::Distance { a, b, value: 2.5 },
                Constraint::Horizontal { a, b },
                Constraint::Perpendicular { a, b, c: p, d: q },
                Constraint::EqualLength { a, b, c: p, d: q },
                Constraint::Fixed {
                    point: a,
                    x: 5.0,
                    y: 1.0,
                },
            ] {
                let report = c.add_constraint(constraint).unwrap();
                assert_ne!(report.status, SolveStatus::Inconsistent, "{family:?}");
            }
            c.validate().unwrap();
            let at = c.positions();
            assert!((plane_distance(&c, at[&a], at[&b]).unwrap() - 2.5).abs() < 1e-6);
            assert!((plane_distance(&c, at[&p], at[&q]).unwrap() - 2.5).abs() < 1e-6);
            // Over the side, not back through the rectangle.
            assert!(at[&b].x < 0.0 && step(&c, a, b).x > 2.4, "{family:?}");
            assert!(step(&c, a, b).y.abs() < 1e-6);
            let middle = c.glued_middle(at[&a], at[&b]).unwrap();
            for end in [a, b] {
                assert!((plane_distance(&c, at[&end], middle).unwrap() - 1.25).abs() < 1e-6);
            }
            assert!(step(&c, p, q).x.abs() < 1e-6);
            // Farther than any two points are from one another.
            let before = c.clone();
            let report = c
                .add_constraint(Constraint::Distance {
                    a,
                    b: q,
                    value: 9.0,
                })
                .unwrap();
            assert_eq!(report.status, SolveStatus::Inconsistent);
            assert_eq!(c, before);
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        }
    }

    #[test]
    fn a_constraint_stays_inside_the_strip_and_comes_along_from_the_plane() {
        use crate::constraints::{plane_distance, SolveStatus};
        use crate::Constraint;
        let mut c = Construction::new_glued(GeometryFamily::Mobius).unwrap();
        let (a, b) = (point(&mut c, 0.0, 3.5), point(&mut c, 0.1, 3.9));
        let report = c
            .add_constraint(Constraint::Distance { a, b, value: 3.0 })
            .unwrap();
        assert_ne!(report.status, SolveStatus::Inconsistent);
        let at = c.positions();
        assert!((at[&a].distance(at[&b]) - 3.0).abs() < 1e-6);

        // Nine apart in the plane is three apart on the torus: they are moved until five is the shortest way.
        let mut history = crate::history::History::default();
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, -5.0, 0.0), point(&mut c, 4.0, 0.3));
        c.add_constraint(Constraint::Distance { a, b, value: 5.0 })
            .unwrap();
        c.move_point(a, Vec2::new(-5.0, 0.0)).unwrap();
        c.move_point(b, Vec2::new(4.0, 0.3)).unwrap();
        history
            .switch_plane(&mut c, GeometryFamily::Torus, false)
            .unwrap();
        assert_eq!(c.geometry.family, GeometryFamily::Torus);
        let at = c.positions();
        assert!((plane_distance(&c, at[&a], at[&b]).unwrap() - 5.0).abs() < 1e-6);

        // No two points of the torus are nine apart.
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, -5.0, 0.0), point(&mut c, 4.0, 0.0));
        c.add_constraint(Constraint::Distance { a, b, value: 9.0 })
            .unwrap();
        let blockers = c.switched(GeometryFamily::Torus, false).unwrap();
        assert_eq!(blockers.unwrap_err().constraints, vec![0]);
        let gone = c.switched(GeometryFamily::Torus, true).unwrap().unwrap();
        assert!(gone.constraints.is_empty() && gone.objects.len() == 2);
        // It is named together with whatever else is in the way.
        let far = point(&mut c, 9.0, 0.0);
        let blockers = c.switched(GeometryFamily::Torus, false).unwrap();
        let blockers = blockers.unwrap_err();
        assert_eq!(
            (blockers.objects, blockers.constraints),
            (vec![far], vec![0])
        );
    }

    #[test]
    fn a_locus_goes_on_over_a_side() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let g = glue(family);
            let fixed = point(&mut c, 5.5, 0.5);
            let beyond = g.wrap(Vec2::new(6.4, 0.5)).unwrap().0;
            let centre = point(&mut c, beyond.x, beyond.y);
            let circle = c.add_circle_radius(centre, 1.0).unwrap();
            let mover = c.add_point_on(circle, Vec2::new(-5.0, 0.0)).unwrap();
            let middle = c.add_midpoint(fixed, mover).unwrap();
            // Half as large a circle, about a place near the side.
            let locus = c.add_locus(middle, mover).unwrap();
            let curves: HashMap<ObjectId, Vec<f64>> = c.glued_curves().into_iter().collect();
            let points: Vec<Vec2> = curves[&locus]
                .chunks(2)
                .map(|p| Vec2::new(p[0], p[1]))
                .collect();
            let runs: Vec<&[Vec2]> = points.split(|p| p.x.is_nan()).collect();
            assert!(runs.len() > 1, "{family:?}: it does not go over the side");
            let long: f64 = runs
                .iter()
                .flat_map(|run| run.windows(2))
                .map(|p| p[0].distance(p[1]))
                .sum();
            assert!((long - PI).abs() < 1e-3, "{family:?}: {long}");
            for p in points.iter().filter(|p| p.x.is_finite()) {
                assert!((g.distance(*p, Vec2::new(5.95, 0.5)) - 0.5).abs() < 1e-3);
            }
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        }
    }

    #[test]
    fn arcs_and_tangents_come_along_from_the_plane() {
        let mut c = Construction::new();
        let mut history = crate::history::History::default();
        let at = [(0.0, 0.0), (1.0, 0.0), (0.0, 2.0), (3.0, 0.5)].map(|(x, y)| point(&mut c, x, y));
        c.add_sector(at[0], at[1], at[2]).unwrap();
        c.add_semicircle(at[1], at[2]).unwrap();
        let circle = c.add_circle(at[0], at[1]).unwrap();
        c.add_tangent(at[3], circle, 1).unwrap();
        for family in ALL {
            history.switch_plane(&mut c, family, false).unwrap();
            assert_eq!(c.geometry.family, family);
            assert_eq!(c.objects.len(), 8);
            assert!(c.objects.iter().all(|o| c.glued_object_defined(o.id)));
        }
    }

    #[test]
    fn a_dimension_line_over_a_side_stays_in_the_rectangle() {
        let mut c = Construction::new_glued(GeometryFamily::Torus).unwrap();
        let (a, b) = (point(&mut c, -5.0, 0.0), point(&mut c, 5.0, 0.0));
        let side = c.add_segment(a, b).unwrap();
        c.add_measure(Quantity::Length, vec![side]).unwrap();
        let measured = c.measurements(50.0).remove(0);
        let line = measured.dimension.unwrap().line;
        assert!(line.iter().any(|p| p.x.is_nan()));
        assert!(line.iter().all(|p| p.x.is_nan() || p.x.abs() <= 6.0 + 1e-9));
        assert!(measured.anchor.x.abs() <= 6.0);
        // On the embedded surface every part of it is a real place.
        assert!(c
            .glued_surface_items(1.0)
            .iter()
            .all(|item| match &item.kind {
                ItemKind::Polyline { runs } => runs.iter().flatten().all(|p| p.x.is_finite()),
                _ => true,
            }));
    }

    #[test]
    fn documents_come_back_export_and_keep_to_their_surface() {
        for family in ALL {
            let mut c = Construction::new_glued(family).unwrap();
            let (a, b, d) = (
                point(&mut c, -5.0, 0.0),
                point(&mut c, 5.0, 1.0),
                point(&mut c, 5.5, -1.0),
            );
            c.add_line(a, b).unwrap();
            c.add_circle(a, b).unwrap();
            let triangle = c.add_polygon(&[a, b, d]).unwrap();
            c.add_measure(Quantity::Perimeter, vec![triangle]).unwrap();
            c.add_angle(b, a, d).unwrap();
            c.add_text("words", Vec2::ZERO, None).unwrap();
            let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(again, c);
            let options = ExportOptions::default();
            let svg = to_svg(&c, &options).unwrap();
            assert!(svg.contains("<polyline"), "{family:?}");
            assert!(svg.contains("words"), "{family:?}");
            assert!(to_tikz(&c, &options).unwrap().contains("\\draw"));
            assert!(to_pdf(&c, &options).unwrap().starts_with(b"%PDF"));
            assert!(!c.glued_surface_items(1.0).is_empty());
            // A conic does not close up round a surface.
            let mut conic = c.clone();
            assert!(conic.add_ellipse(a, b, d).is_err() || conic.validate().is_err());
        }
    }
}
