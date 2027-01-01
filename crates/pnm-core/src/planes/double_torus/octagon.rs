//! The octagon with its opposite sides glued: what is straight on it, what is near, and what a circle is.
//!
//! Its plane has the curvature `flat - 1`. The rest of the curvature that a surface with two holes must have, by the theorem
//! of Gauss and Bonnet, is gathered in the one point that all eight corners are: round it there are `2π(1 + 2·flat)`. So the
//! area is 4π whatever `flat` is. At 0 the corner is a point like any other; at 1 the octagon is one of Euclid.
//!
//! Places are in the chart of [`Kappa`], with the middle of the octagon at the origin. Side `k` has its middle in the
//! direction `kπ/4` and is glued to side `k + 4`; corner `k` stands between the sides `k` and `k + 1`.

use super::super::shared::{angle, cross, dot, heading, left, unit};
use crate::kappa::{conj, times, Circline, Kappa, Line, Ring};
use crate::{Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::f64::consts::{FRAC_PI_4, PI, TAU};

/// How near two places are one, and a place is on a side: lines gather more error than a single step has.
pub(super) const SAME: f64 = 1.0e4 * RELATIVE_TOLERANCE;
/// How much shorter a way has to be to take the place of one that is as long.
const TIE: f64 = 10.0 * RELATIVE_TOLERANCE;
/// How far a line without an end is followed either way, in the unit in which the area is 4π.
const REACH: f64 = 12.0;
/// A circle larger than this lies over the surface too many times to be looked at.
pub(super) const MOST_RADIUS: f64 = 5.0;
const MOST_PIECES: usize = 512;
const MOST_MEETINGS: usize = 64;

const ONE: Vec2 = Vec2::new(1.0, 0.0);

/// A motion of the plane: `z -> (a·z + b) / (conj(a) - k·conj(b)·z)`, where `k` is a quarter of the curvature.
#[derive(Debug, Clone, Copy)]
pub(super) struct Motion {
    a: Vec2,
    b: Vec2,
    k: f64,
}

impl Motion {
    pub fn stay(plane: Kappa) -> Self {
        Self::bringing(plane, Vec2::ZERO)
    }

    /// Takes `p` to the origin without turning.
    pub fn bringing(plane: Kappa, p: Vec2) -> Self {
        Self {
            a: ONE,
            b: p * -1.0,
            k: plane.0 / 4.0,
        }
    }

    pub fn at(self, z: Vec2) -> Vec2 {
        let over = times(self.a, z) + self.b;
        let under = conj(self.a) - times(conj(self.b), z) * self.k;
        times(over, conj(under)) * (1.0 / dot(under, under))
    }

    /// Where a direction at `z` goes, as one of length 1.
    pub fn way(self, z: Vec2, u: Vec2) -> Vec2 {
        let c = self.a - times(self.b, conj(z)) * self.k;
        let w = times(u, times(c, c));
        w * (1.0 / w.length())
    }

    /// This motion after `first`.
    pub fn after(self, first: Self) -> Self {
        let a = times(self.a, first.a) - times(self.b, conj(first.b)) * self.k;
        let b = times(self.a, first.b) + times(self.b, conj(first.a));
        let size = 1.0 / (dot(a, a) + self.k * dot(b, b)).sqrt();
        Self {
            a: a * size,
            b: b * size,
            k: self.k,
        }
    }

    pub fn back(self) -> Self {
        Self {
            a: conj(self.a),
            b: self.b * -1.0,
            k: self.k,
        }
    }

    /// Whether both take every place to the same one.
    pub fn is(self, other: Self) -> bool {
        let both = self.after(other.back());
        both.b.length() <= SAME && both.a.y.abs() <= SAME
    }
}

pub(super) fn times3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// What one copy of a point sees of the directions round it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fan {
    pub at: Vec2,
    /// The direction of its right border, and how far it opens from there.
    from: f64,
    sweep: f64,
    /// How far round the point it begins.
    start: f64,
    /// The side over which the next one lies.
    out: usize,
}

/// The copies of a point, anticlockwise round it. A direction is counted as the first copy has it, and on over the sides.
#[derive(Debug, Clone)]
pub(super) struct Star {
    pub fans: Vec<Fan>,
    pub total: f64,
}

impl Star {
    /// How far round the point the direction `way` of a copy is.
    pub fn turn(&self, copy: usize, way: Vec2) -> f64 {
        let fan = self.fans[copy];
        let past = (angle(way) - fan.from).rem_euclid(TAU);
        // A hair before the right border is on it.
        let past = if past <= fan.sweep {
            past
        } else if past - fan.sweep < TAU - past {
            fan.sweep
        } else {
            0.0
        };
        fan.start + past
    }

    /// The copy a direction leaves from, and its angle there.
    pub fn way(&self, turn: f64) -> (Vec2, f64) {
        let from = self.fans[0].start;
        let past = from + (turn - from).rem_euclid(self.total);
        let after = self.fans.partition_point(|f| f.start <= past);
        let fan = self.fans[after.saturating_sub(1)];
        (fan.at, fan.from + past - fan.start)
    }
}

/// The part of a straight way inside the octagon.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    pub at: Vec2,
    pub to: Vec2,
    pub way: Vec2,
    /// How far along the way it begins, and its length.
    pub start: f64,
    pub length: f64,
    /// Takes the octagon to where it is when it is unfolded along the way, as seen from the octagon the way began in.
    pub deck: Motion,
}

/// Why a way went no farther.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Corner,
    /// It came back to where it was.
    Closed,
    Reached,
}

/// A way that is straight, or two straight ones that meet at the corner; by its length from where it starts.
#[derive(Debug, Clone)]
pub(super) struct Straight {
    pub pieces: Vec<Piece>,
    /// How long a parameter of 1 is.
    pub unit: f64,
    pub closed: bool,
    /// Whether it goes through the corner, where it may bend.
    pub bent: bool,
}

impl Straight {
    pub fn range(&self) -> (f64, f64) {
        let last = self.pieces[self.pieces.len() - 1];
        (self.pieces[0].start, last.start + last.length)
    }

    /// The place and the direction there at a length along the way.
    pub fn at(&self, plane: Kappa, s: f64) -> (Vec2, Vec2) {
        let (lo, hi) = self.range();
        let s = if self.closed {
            (s - lo).rem_euclid(hi - lo) + lo
        } else {
            s.clamp(lo, hi)
        };
        let after = self.pieces.partition_point(|p| p.start <= s);
        let piece = self.pieces[after.saturating_sub(1)];
        piece.place(plane, (s - piece.start).clamp(0.0, piece.length))
    }
}

/// The direction at `to` of the way that left `at` in the direction `way`.
fn arriving(plane: Kappa, at: Vec2, way: Vec2, to: Vec2) -> Vec2 {
    let from = Motion::bringing(plane, at * -1.0);
    from.way(plane.to(at, to), way)
}

impl Piece {
    pub fn place(&self, plane: Kappa, t: f64) -> (Vec2, Vec2) {
        let to = plane.along(self.at, self.way, t);
        (to, arriving(plane, self.at, self.way, to))
    }

    fn turned(self, plane: Kappa) -> Self {
        Self {
            at: self.to,
            to: self.at,
            way: arriving(plane, self.at, self.way, self.to) * -1.0,
            start: -(self.start + self.length),
            ..self
        }
    }

    pub fn line(&self, plane: Kappa) -> Option<Line> {
        Line::new(plane, self.at, self.way, 1.0)
    }
}

/// The part of a circle inside the octagon that one copy of its centre draws, or that goes on round the corner.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arc {
    /// How far round the circle it begins, counted from where its parameter does.
    pub start: f64,
    pub from: f64,
    pub sweep: f64,
    pub radius: f64,
    /// Takes the middle of the arc from the origin to where it is seen from this octagon.
    deck: Motion,
}

impl Arc {
    pub fn at(&self, plane: Kappa, past: f64) -> Vec2 {
        let out = 2.0 * plane.tn(self.radius / 2.0);
        self.deck.at(heading(self.from + past) * out)
    }

    /// How far along the arc the direction of `p` from the middle is, if it is there.
    pub fn past(&self, p: Vec2) -> Option<f64> {
        let w = self.deck.back().at(p);
        let past = (angle(w) - self.from).rem_euclid(TAU);
        let slack = SAME / self.radius.min(1.0);
        if past <= self.sweep + slack {
            Some(past.min(self.sweep))
        } else {
            (past >= TAU - slack).then_some(0.0)
        }
    }

    pub fn form(&self, plane: Kappa) -> Option<Circline> {
        Ring::new(plane, self.deck.at(Vec2::ZERO), self.radius).map(|ring| ring.form)
    }
}

/// Every place that is reached by going `radius` straight from the centre, in every direction. Behind the corner, where the
/// directions part, the circle goes on round the corner.
#[derive(Debug, Clone)]
pub(super) struct Round {
    pub center: Vec2,
    pub radius: f64,
    pub star: Star,
    pub arcs: Vec<Arc>,
    /// The whole way round, in the parameter of a place on it.
    pub total: f64,
}

impl Round {
    pub fn length(&self, plane: Kappa) -> f64 {
        self.arcs.iter().map(|a| a.sweep * plane.sn(a.radius)).sum()
    }

    /// The area that the radius goes over.
    pub fn area(&self, plane: Kappa) -> f64 {
        let whole = |a: &Arc| 2.0 * plane.sn(a.radius / 2.0).powi(2) * a.sweep;
        self.arcs.iter().map(whole).sum()
    }

    /// Where the parameter of a place on it begins.
    pub fn start(&self) -> f64 {
        self.star.fans[0].start
    }

    pub fn at(&self, plane: Kappa, turn: f64) -> Option<Vec2> {
        let turn = (turn - self.start()).rem_euclid(self.total);
        let after = self.arcs.partition_point(|a| a.start <= turn);
        let arc = self.arcs.get(after.saturating_sub(1))?;
        Some(arc.at(plane, (turn - arc.start).clamp(0.0, arc.sweep)))
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Curve<'a> {
    Straight(&'a Straight),
    Round(&'a Round),
}

/// The borders of what is seen of an octagon from a point: the right one and the left one.
type Cone = Option<[Vec2; 2]>;

fn sees(cone: Cone, w: Vec2) -> bool {
    cone.is_none_or(|[right, left]| cross(right, w) >= -SAME && cross(w, left) >= -SAME)
}

#[derive(Debug, Clone)]
pub(super) struct Octagon {
    flat: f64,
    pub plane: Kappa,
    pub corners: [Vec2; 8],
    /// Each takes a place on its side to the same place on the side opposite.
    pub sides: [Motion; 8],
    /// A place is inside where the product of its lifted coordinates with each of them is positive.
    normals: [[f64; 3]; 8],
    /// The whole way round the corner.
    pub total: f64,
}

/// The side opposite.
pub(super) fn opposite(k: usize) -> usize {
    (k + 4) % 8
}

/// The corner of the octagon over side `k` that corner `k` is.
fn next_corner(k: usize) -> usize {
    (k + 3) % 8
}

fn side_way(k: usize) -> f64 {
    k as f64 * FRAC_PI_4
}

impl Octagon {
    pub fn new(flat: f64) -> Self {
        let bend = 1.0 - flat;
        let plane = Kappa(-bend);
        // `f(bend·x)/bend`, which is `x` when nothing is bent.
        let per = |f: fn(f64) -> f64, x: f64| if bend > 0.0 { f(bend * x) / bend } else { x };
        // Half a corner, half a side and the middle make a triangle with the angles π/8, π/2 and (1 + 2·flat)π/8.
        let out = 2.0 * (per(f64::sin, FRAC_PI_4) / (flat * FRAC_PI_4).cos()).sqrt();
        let near = (per(f64::tan, PI / 8.0) / ((1.0 + bend) * PI / 8.0).tan()).sqrt();
        let over = 1.0 - bend * near * near;
        let (sn, cs) = (2.0 * near / over, (1.0 + bend * near * near) / over);
        let shift = 4.0 * near / (1.0 + bend * near * near);
        Self {
            flat,
            plane,
            corners: std::array::from_fn(|k| heading(side_way(k) + PI / 8.0) * out),
            sides: std::array::from_fn(|k| Motion::bringing(plane, heading(side_way(k)) * shift)),
            normals: std::array::from_fn(|k| {
                let way = heading(side_way(k));
                [-cs * way.x, -cs * way.y, sn]
            }),
            total: TAU * (1.0 + 2.0 * flat),
        }
    }

    /// Whether the corner is a point where the surface is not smooth.
    pub fn pointed(&self) -> bool {
        self.flat > 0.0
    }

    /// How far inside of a side a place is, as the sine of this curvature has it.
    pub fn depth(&self, side: usize, p: Vec2) -> f64 {
        times3(self.normals[side], self.plane.lift(p))
    }

    /// The same for the place on the ray through `k`, where straight ways are straight.
    pub fn straight_depth(&self, side: usize, k: Vec2) -> f64 {
        times3(self.normals[side], [k.x, k.y, 1.0])
    }

    pub fn holds(&self, p: Vec2) -> bool {
        self.plane.inside(p) && (0..8).all(|k| self.depth(k, p) >= -SAME)
    }

    /// The place inside the octagon that a place of the plane is glued to.
    pub fn home(&self, p: Vec2) -> Option<Vec2> {
        let mut p = p;
        for _ in 0..MOST_PIECES {
            if !self.plane.inside(p) {
                return None;
            }
            let least = (0..8).map(|k| (self.depth(k, p), k));
            let (depth, k) = least.min_by(|a, b| a.0.total_cmp(&b.0))?;
            if depth >= -SAME {
                return Some(p);
            }
            p = self.sides[k].at(p);
        }
        None
    }

    /// How far out the octagon goes in a direction.
    pub fn edge(&self, way: f64) -> f64 {
        let off = (way + PI / 8.0).rem_euclid(FRAC_PI_4) - PI / 8.0;
        let [cs, _, sn] = self.normals[0];
        2.0 * self.plane.tn(self.plane.atn(-sn / cs / off.cos()) / 2.0)
    }

    pub fn star(&self, p: Vec2) -> Star {
        let on: Vec<usize> = (0..8).filter(|k| self.depth(*k, p) <= SAME).collect();
        let fan = |at: Vec2, out: usize, sweep: f64, last: Option<&Fan>| {
            let from = angle(self.plane.to(at, self.corners[out]));
            Fan {
                at,
                from,
                sweep,
                start: last.map_or(from, |last| last.start + sweep),
                out,
            }
        };
        let (fans, total) = match on[..] {
            [] => {
                let whole = Fan {
                    at: p,
                    from: -PI,
                    sweep: TAU,
                    start: -PI,
                    out: 0,
                };
                (vec![whole], TAU)
            }
            [k] => {
                let first = fan(p, k, PI, None);
                let second = fan(self.sides[k].at(p), opposite(k), PI, Some(&first));
                (vec![first, second], TAU)
            }
            _ => {
                // Corner `k` is on the sides `k` and `k + 1`.
                let mut k = if on[0] == 0 && on[1] == 7 { 7 } else { on[0] };
                let mut fans: Vec<Fan> = Vec::new();
                for _ in 0..8 {
                    // Its right border is the next side, and over the left one lies the next octagon.
                    let at = self.corners[k];
                    let from = angle(self.plane.to(at, self.corners[(k + 1) % 8]));
                    let sweep = self.total / 8.0;
                    fans.push(Fan {
                        at,
                        from,
                        sweep,
                        start: fans.last().map_or(from, |last| last.start + sweep),
                        out: k,
                    });
                    k = next_corner(k);
                }
                (fans, self.total)
            }
        };
        Star { fans, total }
    }

    pub fn same(&self, a: Vec2, b: Vec2) -> bool {
        let fans = self.star(a).fans;
        fans.iter().any(|f| f.at.distance(b) <= SAME)
    }

    /// Goes straight from a point in every direction, through octagon after octagon, as long as the next is nearer than
    /// `reach`. `visit` is told the copy of the point, the motion that takes the octagon there to where it is seen from the
    /// point as the origin, and how much of it is seen past the corner; it may bring the reach down.
    fn look(
        &self,
        star: &Star,
        mut reach: f64,
        visit: &mut dyn FnMut(usize, Motion, Cone, &mut f64),
    ) {
        for (copy, fan) in star.fans.iter().enumerate() {
            let mut waiting: Vec<(Motion, Cone)> =
                vec![(Motion::bringing(self.plane, fan.at), None)];
            while let Some((deck, cone)) = waiting.pop() {
                visit(copy, deck, cone, &mut reach);
                let seen = self.corners.map(|c| deck.at(c));
                for k in 0..8 {
                    if cone.is_none() && self.depth(k, fan.at) <= SAME {
                        continue;
                    }
                    let (a, b) = (seen[(k + 7) % 8], seen[k]);
                    let (Some(mut right), Some(mut left)) = (unit(a), unit(b)) else {
                        continue;
                    };
                    if cross(right, left) <= TIE {
                        continue;
                    }
                    if let Some([r, l]) = cone {
                        if cross(r, right) < 0.0 {
                            right = r;
                        }
                        if cross(left, l) < 0.0 {
                            left = l;
                        }
                    }
                    if cross(right, left) <= TIE || self.away(a, b, right, left) > reach {
                        continue;
                    }
                    let next = deck.after(self.sides[opposite(k)]);
                    waiting.push((next, Some([right, left])));
                }
            }
        }
    }

    /// How far from the origin the straight way from `a` to `b` is between two directions.
    fn away(&self, a: Vec2, b: Vec2, right: Vec2, left: Vec2) -> f64 {
        let (a, b) = (self.plane.lift(a), self.plane.lift(b));
        let normal = Vec2::new(a[2] * b[1] - a[1] * b[2], a[0] * b[2] - a[2] * b[0]);
        let offset = a[0] * b[1] - a[1] * b[0];
        let along = |speed: f64| {
            let t = offset / speed;
            if speed > 0.0 && self.plane.root() * t < 1.0 {
                self.plane.atn(t)
            } else {
                f64::INFINITY
            }
        };
        if cross(right, normal) >= 0.0 && cross(normal, left) >= 0.0 {
            along(normal.length())
        } else {
            along(dot(normal, right)).min(along(dot(normal, left)))
        }
    }

    fn nearest_corner(&self, p: Vec2) -> (f64, Vec2) {
        let all = self.corners.map(|c| (self.plane.distance(p, c), c));
        all.into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::INFINITY, p))
    }

    /// The shortest way between two points; `None` when they are one.
    pub fn path(&self, a: Vec2, b: Vec2) -> Option<Straight> {
        let (star, other) = (self.star(a), self.star(b));
        if other.fans.iter().any(|f| f.at.distance(a) <= SAME) {
            return None;
        }
        let (first, second) = (self.nearest_corner(a), self.nearest_corner(b));
        let round = first.0 + second.0;
        // Where the corner is nothing special, a way through it is found as any other.
        let reach = if self.pointed() { round } else { round + SAME };
        let mut best: Option<(f64, usize, Vec2)> = None;
        self.look(&star, reach, &mut |copy, deck, cone, reach| {
            for fan in &other.fans {
                let w = deck.at(fan.at);
                let length = self.plane.distance(Vec2::ZERO, w);
                if length < *reach - TIE && sees(cone, w) {
                    *reach = length;
                    best = Some((length, copy, w));
                }
            }
        });
        if let Some((length, copy, w)) = best {
            let seed = self.seed(star.fans[copy].at, unit(w)?);
            let (mut pieces, _) = self.go_on(&seed, length, true, None);
            pieces.retain(|p| p.length > 0.0);
            return Some(Straight {
                pieces,
                unit: length,
                closed: false,
                bent: false,
            });
        }
        let mut pieces = Vec::new();
        for (from, to, start) in [(a, first.1, 0.0), (second.1, b, first.0)] {
            if let Some((way, length)) = self.plane.way(from, to) {
                pieces.push(Piece {
                    at: from,
                    to,
                    way,
                    start,
                    length,
                    deck: Motion::stay(self.plane),
                });
            }
        }
        (!pieces.is_empty()).then_some(Straight {
            pieces,
            unit: round,
            closed: false,
            bent: true,
        })
    }

    /// Where a way starts that leaves `at` in the direction `way`.
    pub fn seed(&self, at: Vec2, way: Vec2) -> Piece {
        Piece {
            at,
            to: at,
            way,
            start: 0.0,
            length: 0.0,
            deck: Motion::stay(self.plane),
        }
    }

    /// Carries a way straight on from the end of `last` over the sides: exactly to the length `until`, or from there on to
    /// the next side. It ends before that at a corner that is not smooth, or where it comes back to the start of `first`.
    fn go_on(
        &self,
        last: &Piece,
        until: f64,
        exact: bool,
        first: Option<&Piece>,
    ) -> (Vec<Piece>, End) {
        let plane = self.plane;
        let mut out = Vec::new();
        let (mut at, mut deck) = (last.to, last.deck);
        let mut way = arriving(plane, last.at, last.way, last.to);
        let mut start = last.start + last.length;
        while out.len() < MOST_PIECES {
            let (here, ahead) = (plane.lift(at), self.aim(at, way));
            let leaving = (0..8)
                .filter_map(|k| {
                    let speed = -times3(self.normals[k], ahead);
                    let t = times3(self.normals[k], here).max(0.0) / speed;
                    (speed > TIE && plane.root() * t < 1.0).then(|| (plane.atn(t), k))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((mut length, k)) = leaving else {
                break;
            };
            let mut end = None;
            if exact && start + length >= until - SAME {
                (length, end) = (until - start, Some(End::Reached));
            }
            if let Some(first) = first {
                let back = plane.to(at, first.at);
                let along = plane.distance(at, first.at) * dot(back, way).signum();
                let same = cross(way, back).abs() <= SAME
                    && arriving(plane, at, way, first.at).distance(first.way) <= SAME;
                if same && start + along > SAME && along >= -SAME && along <= length + SAME {
                    (length, end) = (along.max(0.0), Some(End::Closed));
                }
            }
            let to = plane.along(at, way, length);
            out.push(Piece {
                at,
                to,
                way,
                start,
                length,
                deck,
            });
            start += length;
            if end.is_none() && self.pointed() && self.nearest_corner(to).0 <= SAME {
                end = Some(End::Corner);
            }
            if end.is_none() && !exact && start >= until {
                end = Some(End::Reached);
            }
            if let Some(end) = end {
                return (out, end);
            }
            let arrived = arriving(plane, at, way, to);
            (at, way) = (self.sides[k].at(to), self.sides[k].way(to, arrived));
            deck = deck.after(self.sides[opposite(k)]);
        }
        (out, End::Reached)
    }

    /// How the lifted coordinates of a place change first when it goes the way `u`.
    fn aim(&self, z: Vec2, u: Vec2) -> [f64; 3] {
        let k = self.plane.0;
        let size = 1.0 + k * dot(z, z) / 4.0;
        let d = dot(z, u);
        [
            u.x - z.x * k * d / (2.0 * size),
            u.y - z.y * k * d / (2.0 * size),
            -k * d / size,
        ]
    }

    /// The whole line that `core` is a part of, or the ray when it is not carried on `both` ways.
    pub fn carried_on(&self, core: &Straight, both: bool) -> Option<Straight> {
        let (first, last) = (core.pieces.first()?, core.pieces.last()?);
        let (ahead, end) = self.go_on(last, REACH, false, Some(first));
        let closed = end == End::Closed;
        let mut pieces = Vec::new();
        if both && !closed {
            let back = self.seed(first.at, first.way * -1.0);
            let (behind, _) = self.go_on(&back, REACH, false, None);
            pieces.extend(behind.into_iter().rev().map(|p| p.turned(self.plane)));
        }
        pieces.extend_from_slice(&core.pieces);
        pieces.extend(ahead);
        pieces.retain(|p| p.length > 0.0);
        (!pieces.is_empty()).then_some(Straight {
            pieces,
            closed,
            ..*core
        })
    }

    /// The line through a place in a direction there.
    pub fn line(&self, at: Vec2, way: Vec2) -> Option<Straight> {
        let core = Straight {
            pieces: vec![self.seed(at, way)],
            unit: 1.0,
            closed: false,
            bent: false,
        };
        self.carried_on(&core, true)
    }

    /// The line through `p` that meets `line` at a right angle. A segment or a ray counts as the line it is part of, but its
    /// own foot goes before one that is only as near beyond its end.
    pub fn perpendicular(&self, p: Vec2, line: &Straight) -> Option<Straight> {
        let whole = if line.closed {
            line.clone()
        } else {
            self.carried_on(line, true)?
        };
        let (lo, hi) = line.range();
        let pieces: Vec<(Piece, Line)> = (whole.pieces.iter())
            .filter_map(|q| Some((*q, q.line(self.plane)?)))
            .collect();
        let star = self.star(p);
        let reach = self.plane.distance(p, pieces.first()?.0.at) + 1.0;
        let mut best: Option<(f64, usize, Vec2)> = None;
        self.look(&star, reach, &mut |copy, deck, cone, reach| {
            let seen = deck.back().at(Vec2::ZERO);
            for (piece, form) in &pieces {
                let t = form.parameter(self.plane, seen);
                if t < -SAME || t > piece.length + SAME {
                    continue;
                }
                let (foot, way) = piece.place(self.plane, t);
                let s = piece.start + t;
                let beyond = (lo - s).max(s - hi).max(0.0);
                let rank = self.plane.distance(seen, foot) + beyond;
                if rank < *reach - TIE && sees(cone, deck.at(foot)) {
                    *reach = rank;
                    // To the left of the line it stands on, whichever side `p` is on.
                    best = Some((rank, copy, deck.way(foot, left(way))));
                }
            }
        });
        let (_, copy, way) = best?;
        self.line(star.fans[copy].at, way)
    }

    pub fn circle(&self, center: Vec2, radius: f64) -> Option<Round> {
        if !(radius > SAME && radius <= MOST_RADIUS) {
            return None;
        }
        let star = self.star(center);
        let (mut arcs, total) = self.spread(&star, star.fans[0].start, star.total, radius);
        arcs.sort_by(|a, b| a.start.total_cmp(&b.start));
        (!arcs.is_empty()).then_some(Round {
            center,
            radius,
            star,
            arcs,
            total,
        })
    }

    /// The arcs `radius` away from a point in the directions from `lo` on as far as `open`, and how far round they go in all.
    fn spread(&self, star: &Star, lo: f64, open: f64, radius: f64) -> (Vec<Arc>, f64) {
        let plane = self.plane;
        let sn = plane.sn(radius);
        let cs = 1.0 - 2.0 * plane.0 * plane.sn(radius / 2.0).powi(2);
        let mut arcs: Vec<Arc> = Vec::new();
        // The corners that are seen: how far round, how far away, and which way the point is from there.
        let mut turns: Vec<(f64, f64, f64)> = Vec::new();
        let corner = self.star(self.corners[0]);
        self.look(star, radius, &mut |copy, deck, cone, _| {
            let seen = self.corners.map(|c| deck.at(c));
            let lifted = seen.map(|c| plane.lift(c));
            let normals: [[f64; 3]; 8] = std::array::from_fn(|k| {
                let (a, b) = (lifted[(k + 7) % 8], lifted[k]);
                [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ]
            });
            let inside = |t: f64| {
                let way = heading(t);
                let at = [sn * way.x, sn * way.y, cs];
                normals.iter().all(|n| times3(*n, at) >= 0.0) && sees(cone, way)
            };
            for (from, to) in openings(&normals, cone, sn, cs, &inside) {
                let sweep = to - from;
                if sweep <= SAME {
                    continue;
                }
                let first = star.turn(copy, heading(from + sweep / 2.0)) - sweep / 2.0;
                let off = (first - lo).rem_euclid(star.total);
                for off in [off, off - star.total] {
                    let (u, v) = (off.max(0.0), (off + sweep).min(open));
                    if v - u > SAME {
                        arcs.push(Arc {
                            start: u,
                            from: from + u - off,
                            sweep: v - u,
                            radius,
                            deck: deck.back(),
                        });
                    }
                }
            }
            if !self.pointed() {
                return;
            }
            for (k, w) in seen.iter().enumerate() {
                let away = plane.distance(Vec2::ZERO, *w);
                if away <= SAME || away >= radius - SAME || !sees(cone, *w) {
                    continue;
                }
                let way = *w * (1.0 / w.length());
                let back = deck.back().way(*w, way * -1.0);
                // The corner belongs to every octagon round it; the one the way comes through counts.
                let fan = corner.fans.iter().position(|f| f.out == k).unwrap_or(0);
                let past = (angle(back) - corner.fans[fan].from).rem_euclid(TAU);
                if past > corner.fans[fan].sweep + SAME && past < TAU - SAME {
                    continue;
                }
                let mut off = (star.turn(copy, way) - lo).rem_euclid(star.total);
                if off > star.total - SAME {
                    off -= star.total;
                }
                if off <= open + SAME {
                    turns.push((off, away, corner.turn(fan, back)));
                }
            }
        });
        turns.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        turns.dedup_by(|a, b| (a.0 - b.0).abs() <= PARAMETER_TOLERANCE.max(SAME));
        let mut total = open;
        let mut behind: Vec<Arc> = Vec::new();
        let mut shifts: Vec<(f64, f64)> = Vec::new();
        for (off, away, back) in turns {
            let (fan, long) = self.spread(&corner, back + PI, self.total - TAU, radius - away);
            let before: f64 = shifts.iter().map(|s| s.1).sum();
            behind.extend(fan.into_iter().map(|arc| Arc {
                start: arc.start + off + before,
                ..arc
            }));
            shifts.push((off, long));
            total += long;
        }
        for arc in &mut arcs {
            let before = shifts.iter().filter(|s| s.0 <= arc.start + SAME);
            arc.start += before.map(|s| s.1).sum::<f64>();
        }
        arcs.extend(behind);
        (arcs, total)
    }

    /// Where two curves meet, in an order that lasts while they move: outwards along the first straight one from where it
    /// starts, or for two circles round the first from the direction of the other's centre.
    pub fn meetings(&self, first: Curve, second: Curve) -> Vec<Vec2> {
        let plane = self.plane;
        let mut found: Vec<((f64, bool), Vec2)> = Vec::new();
        let outward = |line: &Straight, s: f64| {
            let (_, hi) = line.range();
            let s = if line.closed && s > hi / 2.0 {
                s - hi
            } else {
                s
            };
            (s.abs(), s < -SAME)
        };
        let lines = |line: &Straight| -> Vec<(Piece, Line)> {
            self.both_sides(line)
                .into_iter()
                .filter_map(|p| Some((p, p.line(plane)?)))
                .collect()
        };
        let on = |(piece, line): &(Piece, Line), p: Vec2| {
            let t = line.parameter(plane, p);
            (t >= -SAME && t <= piece.length + SAME).then_some(piece.start + t)
        };
        let rings = |round: &Round| -> Vec<(Arc, Circline)> {
            let forms = round.arcs.iter();
            forms.filter_map(|a| Some((*a, a.form(plane)?))).collect()
        };
        match (first, second) {
            (Curve::Straight(a), Curve::Straight(b)) => {
                let others = lines(b);
                for p in lines(a) {
                    for q in &others {
                        for at in p.1.form.common(q.1.form) {
                            if let (true, Some(s), Some(_)) =
                                (plane.inside(at), on(&p, at), on(q, at))
                            {
                                found.push((outward(a, s), at));
                            }
                        }
                    }
                }
                // They may also touch end to end over a side.
                let ends = |line: &Straight| {
                    let (lo, hi) = line.range();
                    let last = line.pieces[line.pieces.len() - 1].to;
                    [(lo, line.pieces[0].at), (hi, last)]
                };
                if !a.closed && !b.closed {
                    for (s, at) in ends(a) {
                        for (_, other) in ends(b) {
                            if at.distance(other) > SAME && self.same(at, other) {
                                found.push((outward(a, s), at));
                            }
                        }
                    }
                }
            }
            (Curve::Straight(line), Curve::Round(round))
            | (Curve::Round(round), Curve::Straight(line)) => {
                let arcs = rings(round);
                for p in lines(line) {
                    for (arc, form) in &arcs {
                        for at in p.1.form.common(*form) {
                            if let (true, Some(s), Some(_)) =
                                (plane.inside(at), on(&p, at), arc.past(at))
                            {
                                found.push((outward(line, s), at));
                            }
                        }
                    }
                }
            }
            (Curve::Round(a), Curve::Round(b)) => {
                let toward = self.path(a.center, b.center).map_or(0.0, |path| {
                    let first = path.pieces[0];
                    let copy = |f: &Fan| f.at.distance(first.at) <= SAME;
                    let copy = a.star.fans.iter().position(copy).unwrap_or(0);
                    a.star.turn(copy, first.way)
                });
                let others = rings(b);
                for (p, form) in rings(a) {
                    for (q, other) in &others {
                        for at in form.common(*other) {
                            if let (true, Some(past), Some(_)) =
                                (plane.inside(at), p.past(at), q.past(at))
                            {
                                let turn = a.start() + p.start + past - toward;
                                let turn = turn.rem_euclid(a.total);
                                let turn = if turn > a.total - SAME { 0.0 } else { turn };
                                found.push(((turn, false), at));
                            }
                        }
                    }
                }
            }
        }
        found.sort_by(|a, b| {
            let ((s, back), (t, other)) = (a.0, b.0);
            s.total_cmp(&t).then(back.cmp(&other))
        });
        let mut kept: Vec<Vec2> = Vec::new();
        for (_, at) in found {
            if self.holds(at) && kept.iter().all(|k| !self.same(*k, at)) {
                kept.push(at);
                if kept.len() == MOST_MEETINGS {
                    break;
                }
            }
        }
        kept
    }

    /// The pieces, those that lie along a side also along the side opposite.
    fn both_sides(&self, line: &Straight) -> Vec<Piece> {
        let mut out = Vec::new();
        for piece in &line.pieces {
            out.push(*piece);
            let along = |k: &usize| {
                self.depth(*k, piece.at).abs() <= SAME && self.depth(*k, piece.to).abs() <= SAME
            };
            if let Some(side) = (0..8).find(along).map(|k| self.sides[k]) {
                out.push(Piece {
                    at: side.at(piece.at),
                    to: side.at(piece.to),
                    way: side.way(piece.at, piece.way),
                    ..*piece
                });
            }
        }
        out
    }

    /// The octagons round the place a way ends at, each by the motion from the one it ends in, with the place there.
    pub fn round_about(&self, at: Vec2) -> Vec<(Motion, Vec2)> {
        let mut deck = Motion::stay(self.plane);
        let mut out = Vec::new();
        for fan in self.star(at).fans {
            out.push((deck, fan.at));
            deck = deck.after(self.sides[opposite(fan.out)]);
        }
        out
    }
}

/// The stretches of directions in which the circle about the origin is inside an octagon and seen.
fn openings(
    normals: &[[f64; 3]; 8],
    cone: Cone,
    sn: f64,
    cs: f64,
    inside: &dyn Fn(f64) -> bool,
) -> Vec<(f64, f64)> {
    let mut cuts: Vec<f64> = Vec::new();
    for n in normals {
        let size = n[0].hypot(n[1]) * sn;
        let level = cs * n[2];
        if level.abs() < size {
            let (middle, half) = (n[1].atan2(n[0]), (-level / size).acos());
            cuts.extend([middle - half, middle + half]);
        }
    }
    if let Some(cone) = cone {
        cuts.extend(cone.map(angle));
    }
    for cut in &mut cuts {
        *cut = cut.rem_euclid(TAU);
    }
    cuts.sort_by(f64::total_cmp);
    let Some(first) = cuts.first().copied() else {
        return if inside(0.0) {
            vec![(0.0, TAU)]
        } else {
            Vec::new()
        };
    };
    cuts.push(first + TAU);
    let mut out: Vec<(f64, f64)> = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if to - from <= RELATIVE_TOLERANCE || !inside((from + to) / 2.0) {
            continue;
        }
        match out.last_mut() {
            Some(last) if from - last.1 <= RELATIVE_TOLERANCE => last.1 = to,
            _ => out.push((from, to)),
        }
    }
    // One that goes over the first cut is a single one.
    if let (Some(last), true) = (out.last().copied(), out.len() > 1) {
        if first + TAU - last.1 <= RELATIVE_TOLERANCE && out[0].0 - first <= RELATIVE_TOLERANCE {
            out[0].0 = last.0 - TAU;
            out.pop();
        }
    }
    out
}
