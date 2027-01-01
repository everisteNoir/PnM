//! Spacetimes with one dimension of space that do not change along one of their coordinates: an expanding universe, which is
//! the same everywhere, and the space about a black hole, which is always the same.
//!
//! An event is `(k, s)`, and the metric `A·dk² + 2B·dk·ds + C·ds²` depends on `s` alone. It is negative along the way of a
//! clock, 0 along light and positive between events of one moment. A free path is found by following its equation, and the one
//! between two events by turning its first direction until it arrives.

use super::shared::{cross, dot, packed};
use super::{Built, Drawn, Role};
use crate::measure::{Measurement, Quantity};
use crate::{
    Construction, GeometryError, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE,
    RELATIVE_TOLERANCE,
};
use std::collections::HashMap;

/// How exactly a path is followed.
const EXACT: f64 = 10.0 * RELATIVE_TOLERANCE;
/// The first step along a path, in either coordinate, and the most steps.
const FIRST_STEP: f64 = 0.25;
const MOST_STEPS: usize = 3000;
/// How often a number is looked for between two others, and how far from the first guess the direction of a path that is to
/// arrive somewhere is looked for.
const TRIES: usize = 80;
const MOST_LEAN: f64 = 50.0;
/// Where a path turns round: how small the square of its way along `s` is beside that of what it keeps.
const TURNING: f64 = 1.0e-4;
const MOST_MEETINGS: usize = 64;
/// How closely paths are drawn to see where they meet.
const ROUGH: f64 = 0.05;
/// How often a piece of a path is halved at most to be drawn smoothly.
const HALVINGS: usize = 12;
/// The most signals that a clock sends.
pub(super) const MOST_SIGNALS: f64 = 40.0;

pub(super) trait World {
    /// `A`, `B` and `C`, and how each changes with `s`.
    fn form(&self, s: f64) -> [f64; 6];

    /// Whether there is such an event, not too far out to be followed.
    fn holds(&self, e: Vec2) -> bool;

    /// How far `s` may change in one step, so that nothing is jumped over.
    fn stride(&self, e: Vec2) -> f64;

    /// Where an event is drawn.
    fn lay(&self, e: Vec2) -> Vec2;

    /// The event that is drawn at a place, if there is one.
    fn read(&self, at: Vec2) -> Option<Vec2>;

    /// The directions of light into the future: to the right and to the left.
    fn light(&self, e: Vec2) -> [Vec2; 2];

    /// A number that grows into the future and stays the same along light to the left.
    fn arrival(&self, e: Vec2) -> f64;

    /// Whether there is such a number only in the mirror image of this part of the world, in which `s` changes its sign and
    /// everything else is the same.
    fn mirrored(&self, _e: Vec2) -> bool {
        false
    }

    /// Whether light that has come to an event has come to an end there.
    fn swallows(&self, _e: Vec2) -> bool {
        false
    }

    /// Whether one can go from one event to the other at all.
    fn together(&self, _a: Vec2, _b: Vec2) -> bool {
        true
    }

    /// Whether a path that leaves the world at an event leaves it into the future.
    fn leaves_late(&self, e: Vec2) -> bool;

    /// What only this spacetime makes of an event.
    fn make(&self, what: Built, e: Vec2) -> Option<Made>;

    /// How far off a horizon of an event is at the moment of the event, and where.
    fn horizon(&self, _what: Built, _e: Vec2) -> Option<(f64, Vec2)> {
        None
    }

    /// Beside which of `count` signals what they measure is written, after how much of its way, and how much this place counts
    /// while the picture goes from one to another. Usually it is the last one, for where the first one starts are the clocks
    /// and their names.
    fn beside(&self, count: usize) -> [(usize, f64, f64); 2] {
        let last = (count.saturating_sub(1), 0.5, 0.5);
        [last, last]
    }

    fn product(&self, e: Vec2, u: Vec2, v: Vec2) -> f64 {
        let [a, b, c, ..] = self.form(e.y);
        a * u.x * v.x + b * (u.x * v.y + u.y * v.x) + c * u.y * v.y
    }

    /// What a free path keeps, because nothing changes along `k`.
    fn kept(&self, e: Vec2, v: Vec2) -> f64 {
        self.product(e, Vec2::new(1.0, 0.0), v)
    }

    /// The square of a direction: minus that of the time a clock shows, or that of a length.
    fn square(&self, e: Vec2, v: Vec2) -> f64 {
        self.product(e, v, v)
    }

    /// How the direction of a free path changes.
    fn bends(&self, e: Vec2, v: Vec2) -> Vec2 {
        let [a, b, c, da, db, dc] = self.form(e.y);
        let along = -da * v.y * v.x - db * v.y * v.y;
        let across = (da * v.x * v.x - dc * v.y * v.y) / 2.0;
        let size = a * c - b * b;
        Vec2::new(c * along - b * across, a * across - b * along) * (1.0 / size)
    }
}

/// A place on a path: how far along it is, the event and the direction there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Node {
    pub s: f64,
    pub at: Vec2,
    pub way: Vec2,
}

/// A path through spacetime, by a parameter in which it runs evenly.
#[derive(Debug, Clone)]
pub(super) struct Path {
    pub nodes: Vec<Node>,
    /// Whether it is a free one. The others keep their `s` and go along `k` alone.
    free: bool,
}

/// One step of Dormand and Prince, and how far it may be off.
fn step<W: World + ?Sized>(world: &W, from: Node, h: f64, free: bool) -> (Node, f64) {
    const TABLE: [[f64; 6]; 6] = [
        [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
        [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
        [
            19372.0 / 6561.0,
            -25360.0 / 2187.0,
            64448.0 / 6561.0,
            -212.0 / 729.0,
            0.0,
            0.0,
        ],
        [
            9017.0 / 3168.0,
            -355.0 / 33.0,
            46732.0 / 5247.0,
            49.0 / 176.0,
            -5103.0 / 18656.0,
            0.0,
        ],
        [
            35.0 / 384.0,
            0.0,
            500.0 / 1113.0,
            125.0 / 192.0,
            -2187.0 / 6784.0,
            11.0 / 84.0,
        ],
    ];
    const OFF: [f64; 7] = [
        71.0 / 57600.0,
        0.0,
        -71.0 / 16695.0,
        71.0 / 1920.0,
        -17253.0 / 339_200.0,
        22.0 / 525.0,
        -1.0 / 40.0,
    ];
    if !free {
        let at = from.at + from.way * h;
        let s = from.s + h;
        return (Node { s, at, ..from }, 0.0);
    }
    let mut ways = [from.way; 7];
    let mut bends = [world.bends(from.at, from.way); 7];
    let sum = |parts: &[f64], all: &[Vec2; 7]| {
        let parts = parts.iter().zip(all);
        parts.fold(Vec2::ZERO, |sum, (k, v)| sum + *v * *k) * h
    };
    let mut reached = (from.at, from.way);
    for (i, row) in TABLE.iter().enumerate() {
        reached = (from.at + sum(row, &ways), from.way + sum(row, &bends));
        ways[i + 1] = reached.1;
        bends[i + 1] = world.bends(reached.0, reached.1);
    }
    let node = Node {
        s: from.s + h,
        at: reached.0,
        way: reached.1,
    };
    // A wrong direction is put right after the step. Where the world ends soon it does not lead far either.
    let soon = world.stride(from.at).min(1.0);
    let turned = sum(&OFF, &bends).length() / from.way.length() * soon;
    (node, sum(&OFF, &ways).length().max(turned))
}

/// A direction with what a free path keeps, its [`World::kept`] and its square, put right again after a step: along a path that
/// is nearly light a small error in them would grow. Where the path turns round nothing can be put right.
fn righted<W: World + ?Sized>(world: &W, node: Node, [kept, square]: [f64; 2]) -> Node {
    let [a, b, c, ..] = world.form(node.at.y);
    let v = node.way;
    let (one, two) = (
        Vec2::new(a, b),
        Vec2::new(a * v.x + b * v.y, b * v.x + c * v.y) * 2.0,
    );
    let (p, q) = (kept - dot(one, v), square - dot(two, v) / 2.0);
    let change = Vec2::new(p * two.y - q * one.y, one.x * q - two.x * p) * (1.0 / cross(one, two));
    if v.y * v.y * (b * b - a * c) <= TURNING * kept * kept || !change.is_finite() {
        return node;
    }
    Node {
        way: v + change,
        ..node
    }
}

/// Where a path is followed to.
#[derive(Debug, Clone, Copy)]
enum Until {
    /// A parameter, which may be behind.
    Parameter(f64),
    /// The light to the left with this number, which has to be ahead.
    Light(f64),
}

/// Follows a path, and says whether it got there or left the world before.
fn follow<W: World + ?Sized>(world: &W, from: Node, until: Until, free: bool) -> (Vec<Node>, bool) {
    let mut nodes = vec![from];
    let mut here = from;
    let end = match until {
        Until::Parameter(s) => s,
        Until::Light(_) => f64::INFINITY,
    };
    let forward = (end - from.s).signum();
    let keeps = [
        world.kept(from.at, from.way),
        world.square(from.at, from.way),
    ];
    let mut h = FIRST_STEP / from.way.length();
    for _ in 0..MOST_STEPS {
        if here.s == end {
            return (nodes, true);
        }
        let left = (end - here.s).abs();
        let now = h.min(left).min(world.stride(here.at) / here.way.y.abs());
        let (next, off) = step(world, here, now * forward, free);
        let size = EXACT * (1.0 + here.at.length());
        let good = off <= size && next.at.is_finite() && next.way.is_finite();
        let inside = good && world.holds(next.at);
        if inside {
            let next = if free {
                righted(world, next, keeps)
            } else {
                next
            };
            if let Until::Light(light) = until {
                if world.arrival(next.at) >= light {
                    nodes.push(righted(world, caught(world, here, next, light), keeps));
                    return (nodes, true);
                }
            }
            here = next;
            if now == left {
                here.s = end;
            }
            nodes.push(here);
        } else if now * here.way.length() <= PARAMETER_TOLERANCE {
            break;
        }
        // The next step is as long as this one's error allows, and shorter at the border of the world.
        let scale = if good && !inside {
            0.5
        } else if off > 0.0 && off.is_finite() {
            (0.9 * (size / off).powf(0.2)).clamp(0.1, 4.0)
        } else if good {
            4.0
        } else {
            0.1
        };
        h = now * scale;
    }
    (nodes, false)
}

/// Where a number that grows from below 0 to above it is 0, between two places; each of the two comes with its number there.
fn root(
    mut lo: (f64, f64),
    mut hi: (f64, f64),
    least: f64,
    mut number: impl FnMut(f64) -> f64,
) -> f64 {
    let mut best = if -lo.1 < hi.1 { lo.0 } else { hi.0 };
    for i in 0..TRIES {
        let share = lo.1 / (lo.1 - hi.1);
        // Every third time the middle, so that it does not creep up from one side.
        let share = if i % 3 == 2 || !(share > 0.0 && share < 1.0) {
            0.5
        } else {
            share
        };
        let at = lo.0 + (hi.0 - lo.0) * share;
        if !(at > lo.0 && at < hi.0) {
            break;
        }
        best = at;
        let now = number(at);
        if now.abs() <= least {
            break;
        }
        if now < 0.0 {
            lo = (at, now);
        } else {
            hi = (at, now);
        }
    }
    best
}

/// The place between two neighbouring nodes of a free path where it crosses the light to the left with a number.
fn caught<W: World + ?Sized>(world: &W, from: Node, to: Node, light: f64) -> Node {
    let off = |at: Vec2| world.arrival(at) - light;
    let at = |h: f64| step(world, from, h, true).0;
    let ends = ((0.0, off(from.at)), (to.s - from.s, off(to.at)));
    let least = f64::EPSILON * light.abs();
    at(root(ends.0, ends.1, least, |h| off(at(h).at)))
}

impl Path {
    /// The path from an event in a direction, from the parameter `lo` to `hi`; without an end as far as the world goes.
    pub fn from<W: World + ?Sized>(
        world: &W,
        at: Vec2,
        way: Vec2,
        lo: f64,
        hi: f64,
    ) -> Option<Self> {
        Self::followed(world, at, way, [lo, hi], true)
    }

    /// All events with the same `s`: those of one moment, or those of one place.
    pub fn level<W: World + ?Sized>(world: &W, at: Vec2, lo: f64, hi: f64) -> Option<Self> {
        Self::followed(world, at, Vec2::new(1.0, 0.0), [lo, hi], false)
    }

    fn followed<W: World + ?Sized>(
        world: &W,
        at: Vec2,
        way: Vec2,
        [lo, hi]: [f64; 2],
        free: bool,
    ) -> Option<Self> {
        let size = way.length();
        if !(world.holds(at) && size > 0.0 && size.is_finite()) {
            return None;
        }
        let seed = Node { s: 0.0, at, way };
        let mut nodes = Vec::new();
        if lo < 0.0 {
            nodes = follow(world, seed, Until::Parameter(lo), free).0;
            nodes.reverse();
            nodes.pop();
        }
        if hi > 0.0 {
            nodes.extend(follow(world, seed, Until::Parameter(hi), free).0);
        } else {
            nodes.push(seed);
        }
        (nodes.len() > 1).then_some(Self { nodes, free })
    }

    /// The path between two events, which has the parameter 0 at the first and 1 at the second, and goes on from there as far as
    /// `lo` and `hi`. `None` where no free path joins them.
    pub fn between<W: World + ?Sized>(
        world: &W,
        a: Vec2,
        b: Vec2,
        lo: f64,
        hi: f64,
    ) -> Option<Self> {
        let mut nodes = joined(world, a, b)?;
        if hi > 1.0 {
            let last = nodes.pop()?;
            nodes.extend(follow(world, last, Until::Parameter(hi), true).0);
        }
        if lo < 0.0 {
            let before = follow(world, nodes[0], Until::Parameter(lo), true).0;
            nodes.splice(..1, before.into_iter().rev());
        }
        Some(Self { nodes, free: true })
    }

    pub fn range(&self) -> (f64, f64) {
        (self.nodes[0].s, self.nodes[self.nodes.len() - 1].s)
    }

    pub fn at<W: World + ?Sized>(&self, world: &W, s: f64) -> Node {
        let (lo, hi) = self.range();
        let s = s.clamp(lo, hi);
        let after = self.nodes.partition_point(|n| n.s <= s);
        let node = self.nodes[after.saturating_sub(1)];
        if s == node.s {
            return node;
        }
        step(world, node, s - node.s, self.free).0
    }

    /// The places it is drawn through, near enough to what it is, with their parameters.
    pub fn drawn<W: World + ?Sized>(&self, world: &W, tolerance: f64) -> Vec<(f64, Vec2)> {
        let mut out = Vec::new();
        let place = |n: &Node| (n.s, world.lay(n.at));
        for pair in self.nodes.windows(2) {
            let (a, b) = (place(&pair[0]), place(&pair[1]));
            out.push(a);
            self.halved(world, a, b, tolerance, HALVINGS, &mut out);
        }
        out.extend(self.nodes.last().map(place));
        out
    }

    fn halved<W: World + ?Sized>(
        &self,
        world: &W,
        a: (f64, Vec2),
        b: (f64, Vec2),
        tolerance: f64,
        depth: usize,
        out: &mut Vec<(f64, Vec2)>,
    ) {
        let s = (a.0 + b.0) / 2.0;
        let middle = (s, world.lay(self.at(world, s).at));
        if depth == 0 || away(middle.1, a.1, b.1).0 <= tolerance {
            return;
        }
        self.halved(world, a, middle, tolerance, depth - 1, out);
        out.push(middle);
        self.halved(world, middle, b, tolerance, depth - 1, out);
    }

    /// The parameter of the place that is drawn nearest to `near`.
    pub fn nearest<W: World + ?Sized>(&self, world: &W, near: Vec2) -> f64 {
        let drawn = self.drawn(world, 0.01);
        let mut best = (f64::INFINITY, 0.0);
        for pair in drawn.windows(2) {
            let (away, along) = away(near, pair[0].1, pair[1].1);
            if away < best.0 {
                best = (away, pair[0].0 + (pair[1].0 - pair[0].0) * along);
            }
        }
        best.1
    }

    /// How fast a clock on it goes: the time it shows while the parameter grows by 1. `None` where it is not the way of one.
    fn pace<W: World + ?Sized>(&self, world: &W) -> Option<f64> {
        // At the event it is drawn through, for near the end of a world every clock is nearly as fast as light.
        let node = self.at(world, 0.0);
        let square = -world.square(node.at, node.way);
        let size = node.way.length();
        (square > PARAMETER_TOLERANCE * size * size).then(|| square.sqrt())
    }
}

/// How far a place is from a straight piece, and how much of the piece lies before the nearest place on it.
fn away(p: Vec2, a: Vec2, b: Vec2) -> (f64, f64) {
    let d = b - a;
    let along = (dot(p - a, d) / dot(d, d)).clamp(0.0, 1.0);
    let along = if along.is_finite() { along } else { 0.0 };
    (p.distance(a + d * along), along)
}

/// The free path from `a`, where its parameter is 0, to `b`, where it is 1.
///
/// Along a free path the number of [`World::arrival`] only grows or only falls. So each that leaves `a` upwards to the right of
/// the light to the left crosses the one of `b`, and the more it leans to the left the later it does: there is one direction
/// that crosses it at `b`, and it is found between two others.
fn joined<W: World + ?Sized>(world: &W, a: Vec2, b: Vec2) -> Option<Vec<Node>> {
    let scale = 1.0 + a.length().max(b.length());
    let apart = a.distance(b) > PARAMETER_TOLERANCE * scale;
    if !(apart && world.holds(a) && world.holds(b) && world.together(a, b)) {
        return None;
    }
    if world.mirrored(a) {
        let flip = |e: Vec2| Vec2::new(e.x, -e.y);
        let back = |n: Node| Node {
            at: flip(n.at),
            way: flip(n.way),
            ..n
        };
        let nodes = joined(world, flip(a), flip(b))?;
        return Some(nodes.into_iter().map(back).collect());
    }
    let (from, to) = (world.arrival(a), world.arrival(b));
    let least = RELATIVE_TOLERANCE * (1.0 + from.abs().max(to.abs()));
    let [right, left] = world.light(a);
    if to < from - least || (to <= from + least && (b.y - a.y) * left.y < 0.0) {
        let mut nodes = joined(world, b, a)?;
        nodes.reverse();
        for node in &mut nodes {
            (node.s, node.way) = (1.0 - node.s, node.way * -1.0);
        }
        return Some(nodes);
    }
    let size = |way: Vec2| way * (1.0 / way.length());
    let path = |way: Vec2| {
        let (s, at, way) = (0.0, a, size(way));
        follow(world, Node { s, at, way }, Until::Light(to), true)
    };
    // By how much it crosses too late; without an end where it leaves the world before.
    let onwards = world.light(b)[1].y.signum();
    let late = |(nodes, arrives): &(Vec<Node>, bool)| {
        let end = nodes[nodes.len() - 1].at;
        if *arrives {
            (end.y - b.y) * onwards
        } else if world.leaves_late(end) {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        }
    };
    let close = EXACT * (1.0 + b.y.abs());
    let nodes = if to <= from + least {
        // It is on the light to the left.
        let light = Path::from(world, a, size(left), 0.0, f64::INFINITY)?;
        let end = light.at(world, light.nearest(world, world.lay(b)));
        let before = light.nodes.into_iter().filter(|n| n.s < end.s);
        before.chain([end]).collect()
    } else {
        let light = path(right);
        let off = late(&light);
        if off.abs() <= close {
            light.0
        } else {
            // Later than the light to the right is the future of `a`, earlier is beside it.
            let side = -off.signum();
            // How much of the light to the left is in a direction, as a logarithm.
            let direction = |lean: f64| right + left * lean.exp().copysign(side);
            let late = |lean: f64| late(&path(direction(lean))) * side;
            let mut lo = (0.0, late(0.0));
            let (mut hi, mut reach) = (lo, 0.5);
            while lo.1 > 0.0 || hi.1 < 0.0 {
                if reach > MOST_LEAN {
                    return None;
                }
                if lo.1 > 0.0 {
                    hi = lo;
                    lo = (lo.0 - reach, late(lo.0 - reach));
                } else {
                    lo = hi;
                    hi = (hi.0 + reach, late(hi.0 + reach));
                }
                reach *= 2.0;
            }
            path(direction(root(lo, hi, close, late))).0
        }
    };
    let end = *nodes.last()?;
    let even = |n: Node| Node {
        s: n.s / end.s,
        way: n.way * end.s,
        ..n
    };
    (end.at.distance(b) <= PARAMETER_TOLERANCE * scale)
        .then(|| nodes.into_iter().map(even).collect())
}

/// The interval between two events that are joined by a free path: its length, or minus the time a clock on it shows.
pub(super) fn interval<W: World + ?Sized>(world: &W, a: Vec2, b: Vec2) -> Option<f64> {
    let start = joined(world, a, b)?[0];
    let (square, size) = (world.square(a, start.way), start.way.length());
    if square.abs() <= PARAMETER_TOLERANCE * size * size {
        return Some(0.0); // light
    }
    Some(square.abs().sqrt().copysign(square))
}

/// Where two paths meet, outwards along the first from where it starts.
pub(super) fn meetings<W: World + ?Sized>(world: &W, first: &Path, second: &Path) -> Vec<Node> {
    crossings(world, first, second, &second.drawn(world, ROUGH))
}

/// The same, when the second path is drawn already.
fn crossings<W: World + ?Sized>(
    world: &W,
    first: &Path,
    second: &Path,
    others: &[(f64, Vec2)],
) -> Vec<Node> {
    let ones = first.drawn(world, ROUGH);
    let within = |path: &Path, s: f64| {
        let (lo, hi) = path.range();
        let slack = PARAMETER_TOLERANCE * (1.0 + s.abs());
        s >= lo - slack && s <= hi + slack
    };
    let mut found: Vec<Node> = Vec::new();
    for p in ones.windows(2) {
        let (a, u) = (p[0].1, p[1].1 - p[0].1);
        for q in others.windows(2) {
            let (b, v) = (q[0].1, q[1].1 - q[0].1);
            let det = cross(u, v);
            let (i, j) = (cross(b - a, v) / det, cross(b - a, u) / det);
            // The pieces are only nearly where the paths are.
            let near = |x: f64| (-0.2..=1.2).contains(&x);
            if !(near(i) && near(j)) {
                continue;
            }
            let mut s = p[0].0 + (p[1].0 - p[0].0) * i;
            let mut t = q[0].0 + (q[1].0 - q[0].0) * j;
            let mut off = f64::INFINITY;
            for _ in 0..12 {
                let (x, y) = (first.at(world, s), second.at(world, t));
                let d = y.at - x.at;
                off = d.length();
                let det = cross(x.way, y.way);
                if off == 0.0 || det == 0.0 {
                    break;
                }
                s += cross(d, y.way) / det;
                t += cross(d, x.way) / det;
            }
            let at = first.at(world, s);
            let size = PARAMETER_TOLERANCE * (1.0 + at.at.length());
            let new = found.iter().all(|n| n.at.distance(at.at) > 10.0 * size);
            if off <= size && within(first, s) && within(second, t) && new {
                found.push(at);
            }
        }
    }
    found.sort_by(|a, b| {
        let (s, t) = (a.s.abs(), b.s.abs());
        s.total_cmp(&t).then((a.s < 0.0).cmp(&(b.s < 0.0)))
    });
    found.truncate(MOST_MEETINGS);
    found
}

/// Something that is only looked at.
pub(super) struct Picture {
    pub paths: Vec<Path>,
    /// How many times as slow as it was sent the first of the signals arrives.
    pub stretch: Option<f64>,
}

/// The light of `count` signals that one clock sends every `every` of its own time, as far as another clock that it reaches, or
/// to where it is swallowed after the ones before it did.
fn signals<W: World + ?Sized>(
    world: &W,
    from: &Path,
    to: &Path,
    every: f64,
    count: usize,
) -> Option<Picture> {
    let (pace, other) = (from.pace(world)?, to.pace(world)?);
    let (start, drawn) = (from.range().0.max(0.0), to.drawn(world, ROUGH));
    let mut out = Picture {
        paths: Vec::new(),
        stretch: None,
    };
    let mut reached = None;
    for i in 0..count {
        let s = start + i as f64 * every / pace;
        if s > from.range().1 {
            break;
        }
        let sent = from.at(world, s);
        // The side from which the last one arrived comes first, and mostly it is this one again.
        let first = reached.unwrap_or(0);
        for side in [first, 1 - first] {
            let way = world.light(sent.at)[side];
            let light = Path::from(world, sent.at, way, 0.0, f64::INFINITY);
            let Some(light) = light else { continue };
            let met = crossings(world, &light, to, &drawn);
            let Some(end) = met.iter().find(|n| n.s > PARAMETER_TOLERANCE) else {
                let end = light.nodes[light.nodes.len() - 1].at;
                if reached == Some(side) && world.swallows(end) {
                    out.paths.push(light);
                }
                continue;
            };
            reached = Some(side);
            if i == 0 {
                let seen = to.at(world, to.nearest(world, world.lay(end.at)));
                // How fast light that has the same of what is kept ticks for a clock.
                let ticks = |at: Vec2, clock: Vec2, pace: f64| {
                    let way = world.light(at)[side];
                    world.product(at, way, clock) / (world.kept(at, way) * pace)
                };
                let stretch = ticks(sent.at, sent.way, pace) / ticks(end.at, seen.way, other);
                out.stretch = Some(stretch).filter(|z| z.is_finite());
            }
            let last = light.at(world, end.s);
            let mut light = light;
            light.nodes.retain(|n| n.s < last.s);
            light.nodes.push(last);
            out.paths.push(light);
            break;
        }
    }
    (!out.paths.is_empty()).then_some(out)
}

/// What only one of the spacetimes makes of an object.
pub(super) enum Made {
    Path(Path),
    Picture(Vec<Path>),
}

/// A spacetime with everything of a construction in it.
pub(super) struct Figure<W> {
    pub world: W,
    pub events: HashMap<ObjectId, Vec2>,
    pub paths: HashMap<ObjectId, Path>,
    pub pictures: HashMap<ObjectId, Picture>,
}

impl<W: World> Figure<W> {
    pub fn solve(world: W, c: &Construction) -> Self {
        let mut out = Self {
            world,
            events: HashMap::new(),
            paths: HashMap::new(),
            pictures: HashMap::new(),
        };
        let mut ordered: Vec<_> = c.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        for object in ordered {
            if let Some(e) = out.event(&object.kind) {
                out.events.insert(object.id, e);
            } else if let Some(path) = out.path(&object.kind) {
                out.paths.insert(object.id, path);
            } else if let Some(picture) = out.picture(&object.kind) {
                out.pictures.insert(object.id, picture);
            }
        }
        out
    }

    fn event(&self, kind: &ObjectKind) -> Option<Vec2> {
        let world = &self.world;
        match kind {
            ObjectKind::Point { position } => world.read(*position),
            ObjectKind::Midpoint { a, b } => {
                let (a, b) = (*self.events.get(a)?, *self.events.get(b)?);
                if a == b {
                    return Some(a);
                }
                Some(Path::between(world, a, b, 0.0, 1.0)?.at(world, 0.5).at)
            }
            ObjectKind::PointOn {
                curve, parameter, ..
            } => Some(self.paths.get(curve)?.at(world, *parameter).at),
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => {
                let met = meetings(world, self.paths.get(first)?, self.paths.get(second)?);
                met.get(usize::from(*index)).map(|n| n.at)
            }
            _ => None,
        }
    }

    fn path(&self, kind: &ObjectKind) -> Option<Path> {
        let (world, all) = (&self.world, f64::INFINITY);
        let (a, b, lo, hi) = match kind {
            ObjectKind::Segment { start, end } => (start, end, 0.0, 1.0),
            ObjectKind::Line { start, end } => (start, end, -all, all),
            ObjectKind::Ray { start, through } => (start, through, 0.0, all),
            ObjectKind::NullLine { through, index } => {
                let at = *self.events.get(through)?;
                let way = world.light(at)[usize::from(*index).min(1)];
                return Path::from(world, at, way, -all, all);
            }
            ObjectKind::Built { what, of, .. } if what.role() == Role::Curve => {
                let at = *self.events.get(of.first()?)?;
                return match world.make(*what, at)? {
                    Made::Path(path) => Some(path),
                    Made::Picture(_) => None,
                };
            }
            _ => return None,
        };
        Path::between(world, *self.events.get(a)?, *self.events.get(b)?, lo, hi)
    }

    fn picture(&self, kind: &ObjectKind) -> Option<Picture> {
        let ObjectKind::Built { what, of, numbers } = kind else {
            return None;
        };
        if let (Built::Signals, [every, count]) = (what, &numbers[..]) {
            let clock = |i: usize| self.paths.get(of.get(i)?);
            return signals(&self.world, clock(0)?, clock(1)?, *every, *count as usize);
        }
        let at = *self.events.get(of.first()?)?;
        match self.world.make(*what, at)? {
            Made::Picture(paths) => Some(Picture {
                paths,
                stretch: None,
            }),
            Made::Path(_) => None,
        }
    }

    pub fn defined(&self, id: ObjectId) -> bool {
        self.events.contains_key(&id)
            || self.paths.contains_key(&id)
            || self.pictures.contains_key(&id)
    }

    /// Where the points are drawn: a free one exactly where it was put.
    pub fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        let events = self.events.iter();
        let mut out: HashMap<_, _> = events.map(|(id, e)| (*id, self.world.lay(*e))).collect();
        for object in &c.objects {
            if let (ObjectKind::Point { position }, Some(at)) =
                (&object.kind, out.get_mut(&object.id))
            {
                *at = *position;
            }
        }
        out
    }

    /// The parameters of a point that goes along a path once: as much of it as is near the middle of the picture.
    pub fn range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let path = self.paths.get(&id)?;
        let near = |n: &&Node| self.world.lay(n.at).length() <= WINDOW;
        let seen = |mut nodes: Box<dyn Iterator<Item = &Node> + '_>| nodes.find(near).map(|n| n.s);
        let (first, last) = (
            seen(Box::new(path.nodes.iter())),
            seen(Box::new(path.nodes.iter().rev())),
        );
        Some(
            first
                .zip(last)
                .filter(|(a, b)| a < b)
                .unwrap_or(path.range()),
        )
    }

    pub fn meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let Some((a, b)) = self.paths.get(&first).zip(self.paths.get(&second)) else {
            return Vec::new();
        };
        let met = meetings(&self.world, a, b);
        met.iter().map(|n| self.world.lay(n.at)).collect()
    }

    pub fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        let tolerance = tolerance_px / pixels_per_unit.max(f64::MIN_POSITIVE);
        let run = |path: &Path| -> Vec<Vec2> {
            let places = path.drawn(&self.world, tolerance).into_iter();
            places.map(|(_, at)| at).collect()
        };
        let drawn = |id: &ObjectId| -> Option<Vec<f64>> {
            let runs: Vec<Vec<Vec2>> = match self.paths.get(id) {
                Some(path) => vec![run(path)],
                None => self.pictures.get(id)?.paths.iter().map(run).collect(),
            };
            Some(packed(&runs))
        };
        c.objects
            .iter()
            .filter_map(|o| Some((o.id, drawn(&o.id)?)))
            .collect()
    }

    /// Intervals between two events and along segments, how far off horizons are, and how signals are stretched.
    pub fn measurements(&self, c: &Construction) -> Vec<Measurement> {
        let world = &self.world;
        let at = |id: &ObjectId| self.events.get(id).copied();
        let middle = |a: Vec2, b: Vec2| {
            let whole = Path::between(world, a, b, 0.0, 1.0)?;
            Some(world.lay(whole.at(world, 0.5).at))
        };
        let mut out = Vec::new();
        for object in &c.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let first = c.get(targets[0]).map(|o| &o.kind);
            let measured = match (quantity, first) {
                (Quantity::Redshift, _) => self.pictures.get(&targets[0]).and_then(|picture| {
                    let mut anchor = Vec2::ZERO;
                    for (which, part, share) in world.beside(picture.paths.len()) {
                        let light = picture.paths.get(which)?;
                        let place = light.at(world, light.range().1 * part).at;
                        anchor = anchor + world.lay(place) * share;
                    }
                    Some((picture.stretch?, anchor))
                }),
                (Quantity::Radius, Some(ObjectKind::Built { what, of, .. })) => {
                    let e = of.first().and_then(at);
                    e.and_then(|e| {
                        let (size, far) = world.horizon(*what, e)?;
                        Some((size, (world.lay(e) + world.lay(far)) * 0.5))
                    })
                }
                _ => {
                    let ends = match first {
                        Some(ObjectKind::Segment { start, end }) => Some((start, end)),
                        _ => targets.first().zip(targets.get(1)),
                    };
                    let ends = ends.and_then(|(a, b)| at(a).zip(at(b)));
                    ends.and_then(|(a, b)| {
                        let anchor = (world.lay(a) + world.lay(b)) * 0.5;
                        if a == b {
                            return Some((0.0, anchor));
                        }
                        Some((interval(world, a, b)?, middle(a, b).unwrap_or(anchor)))
                    })
                }
            };
            let places = targets.iter().filter_map(at).map(|e| world.lay(e));
            out.push(Measurement {
                id: object.id,
                value: measured.map(|(value, _)| value),
                anchor: measured.map_or_else(
                    || places.fold(Vec2::ZERO, |sum, p| sum + p) * (1.0 / targets.len() as f64),
                    |(_, at)| at,
                ),
                dimension: None,
            });
        }
        out
    }

    /// The numbers of signals when the one that leaves at `from` is pulled along its clock to `to`.
    pub fn pulled(
        &self,
        c: &Construction,
        id: ObjectId,
        from: Vec2,
        to: Vec2,
        reach: f64,
    ) -> Option<Vec<f64>> {
        let ObjectKind::Built {
            what: Built::Signals,
            of,
            numbers,
        } = &c.get(id)?.kind
        else {
            return None;
        };
        let (world, clock) = (&self.world, self.paths.get(of.first()?)?);
        let (pace, start) = (clock.pace(world)?, clock.range().0.max(0.0));
        let [every, count] = numbers[..] else {
            return None;
        };
        let sent = |i: usize| clock.at(world, start + i as f64 * every / pace).at;
        let taken = (1..count as usize).min_by(|i, j| {
            let away = |i: &usize| world.lay(sent(*i)).distance(from);
            away(i).total_cmp(&away(j))
        })?;
        if world.lay(sent(taken)).distance(from) > reach {
            return None;
        }
        let time = (clock.nearest(world, to) - start) * pace;
        Some(vec![(time / taken as f64).max(LEAST_PAUSE), count])
    }

    /// The runs of a curve that is not in the document yet: a segment, line or ray from `a` to `b`.
    pub fn preview(&self, kind: f64, a: Vec2, b: Vec2) -> Option<Vec<f64>> {
        let (world, all) = (&self.world, f64::INFINITY);
        let (lo, hi) = match kind as u8 {
            0 => (0.0, 1.0),
            1 => (-all, all),
            2 => (0.0, all),
            _ => return None,
        };
        let path = Path::between(world, world.read(a)?, world.read(b)?, lo, hi)?;
        let run = path.drawn(world, 0.005).into_iter();
        Some(packed(&[run.map(|(_, at)| at).collect()]))
    }
}

/// The least time between two signals.
const LEAST_PAUSE: f64 = 0.05;
/// How far from the middle of the picture a point runs that goes along a path by itself.
const WINDOW: f64 = 12.0;

/// The kinds that every one of them has. `own` are those that only this one builds from an event.
pub(super) fn supports(kind: &ObjectKind, own: &[Built]) -> bool {
    match kind {
        ObjectKind::Built { what, of, numbers } => match what {
            Built::Signals => {
                matches!((&of[..], &numbers[..]), ([from, to], [every, count])
                    if from != to && *every > 0.0 && (1.0..=MOST_SIGNALS).contains(count) && count.fract() == 0.0)
            }
            _ => own.contains(what) && of.len() == 1 && numbers.is_empty(),
        },
        ObjectKind::Point { .. }
        | ObjectKind::PointOn { .. }
        | ObjectKind::Intersection { .. }
        | ObjectKind::Midpoint { .. }
        | ObjectKind::Line { .. }
        | ObjectKind::Segment { .. }
        | ObjectKind::Ray { .. }
        | ObjectKind::NullLine { .. }
        | ObjectKind::Measure { .. }
        | ObjectKind::Text { .. } => true,
        _ => false,
    }
}

/// Whether everything built only here is made of what it needs: signals of two curves, the rest of a point.
pub(super) fn check(c: &Construction) -> Result<(), GeometryError> {
    for object in &c.objects {
        let ObjectKind::Built { what, of, .. } = &object.kind else {
            continue;
        };
        for id in of {
            let part = &c.get(*id).ok_or(GeometryError::UnknownObject(*id))?.kind;
            let suits = if *what == Built::Signals {
                part.is_curve()
            } else {
                part.is_point()
            };
            if !suits {
                return Err(GeometryError::InvalidProject(
                    "signals go from one clock to another, and the rest is built from an event"
                        .into(),
                ));
            }
        }
    }
    Ok(())
}
