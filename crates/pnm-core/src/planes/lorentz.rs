//! Spacetimes with one dimension of space that do not change along one of their coordinates: an expanding universe, which is
//! the same everywhere, and the space about a black hole, which is always the same.
//!
//! An event is `(k, s)`, and the metric `A·dk² + 2B·dk·ds + C·ds²` depends on `s` alone. It is negative along the way of a
//! clock, 0 along light and positive between events of one moment. A free path is found by following its equation, and the one
//! between two events by turning its first direction until it arrives.

use super::shared::{cross, dot};
use super::{Built, Drawn};
use crate::measure::{Measurement, Quantity};
use crate::{Construction, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::collections::HashMap;

/// How exactly a path is followed.
const EXACT: f64 = 10.0 * RELATIVE_TOLERANCE;
/// The longest step along a path, in either coordinate, and the most of them.
const STRIDE: f64 = 0.25;
const MOST_STEPS: usize = 3000;
/// In how many stages the far end is moved to where it belongs, and how often the direction is corrected in each.
const STAGES: usize = 8;
const TRIES: usize = 40;
const MOST_MEETINGS: usize = 64;

pub(super) trait World {
    /// `A`, `B` and `C`, and how each changes with `s`.
    fn form(&self, s: f64) -> [f64; 6];

    /// Whether there is such an event, not too far out to be followed.
    fn holds(&self, e: Vec2) -> bool;

    /// Where an event is drawn.
    fn lay(&self, e: Vec2) -> Vec2;

    /// The event that is drawn at a place, if there is one.
    fn read(&self, at: Vec2) -> Option<Vec2>;

    /// The directions of light into the future: to the right and to the left.
    fn light(&self, e: Vec2) -> [Vec2; 2];

    /// The clock that goes with space there: a galaxy, or one that fell from rest far away. A second of it is as long.
    fn rest(&self, e: Vec2) -> Vec2;

    /// The square of a direction: minus that of the time a clock shows, or that of a length.
    fn square(&self, e: Vec2, v: Vec2) -> f64 {
        let [a, b, c, ..] = self.form(e.y);
        a * v.x * v.x + 2.0 * b * v.x * v.y + c * v.y * v.y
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

/// A free path, by a parameter in which it runs evenly.
#[derive(Debug, Clone)]
pub(super) struct Path {
    pub nodes: Vec<Node>,
}

/// The sum of directions, each as often as its number says.
fn mixed(parts: &[(f64, Vec2)]) -> Vec2 {
    parts.iter().fold(Vec2::ZERO, |sum, (k, v)| sum + *v * *k)
}

/// One step of Dormand and Prince, and how far it may be off.
fn step<W: World + ?Sized>(world: &W, from: Node, h: f64) -> (Node, f64) {
    const TABLE: [&[f64]; 6] = [
        &[1.0 / 5.0],
        &[3.0 / 40.0, 9.0 / 40.0],
        &[44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0],
        &[
            19372.0 / 6561.0,
            -25360.0 / 2187.0,
            64448.0 / 6561.0,
            -212.0 / 729.0,
        ],
        &[
            9017.0 / 3168.0,
            -355.0 / 33.0,
            46732.0 / 5247.0,
            49.0 / 176.0,
            -5103.0 / 18656.0,
        ],
        &[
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
    let mut ways = vec![from.way];
    let mut bends = vec![world.bends(from.at, from.way)];
    let mut reached = (from.at, from.way);
    for row in TABLE {
        let sum = |all: &[Vec2]| {
            let parts: Vec<(f64, Vec2)> = row.iter().copied().zip(all.iter().copied()).collect();
            mixed(&parts) * h
        };
        reached = (from.at + sum(&ways), from.way + sum(&bends));
        ways.push(reached.1);
        bends.push(world.bends(reached.0, reached.1));
    }
    let off = |all: &[Vec2]| {
        let parts: Vec<(f64, Vec2)> = OFF.iter().copied().zip(all.iter().copied()).collect();
        (mixed(&parts) * h).length()
    };
    let node = Node {
        s: from.s + h,
        at: reached.0,
        way: reached.1,
    };
    (node, off(&ways).max(off(&bends) / (1.0 + from.way.length())))
}

/// Follows a free path from `from` as far as the parameter `until`, which may be behind, and says whether it got there or
/// left the world before.
fn follow<W: World + ?Sized>(world: &W, from: Node, until: f64) -> (Vec<Node>, bool) {
    let mut nodes = vec![from];
    let mut here = from;
    let forward = (until - from.s).signum();
    let longest = |way: Vec2| STRIDE / way.x.abs().max(way.y.abs()).max(f64::MIN_POSITIVE);
    let mut h = longest(from.way);
    for _ in 0..MOST_STEPS {
        if here.s == until {
            return (nodes, true);
        }
        let left = (until - here.s).abs();
        h = h.min(longest(here.way));
        let now = h.min(left);
        let (next, off) = step(world, here, now * forward);
        let size = EXACT * (1.0 + here.at.length());
        let good = off <= size && next.at.is_finite() && next.way.is_finite();
        if good && world.holds(next.at) {
            here = next;
            if now == left {
                here.s = until;
            }
            nodes.push(here);
        } else if now * here.way.length() <= PARAMETER_TOLERANCE {
            break;
        }
        // The next step is as long as this one's error allows, and shorter at the border of the world.
        let scale = if !good || off > 0.0 {
            (0.9 * (size / off).powf(0.2)).clamp(0.1, 4.0)
        } else {
            4.0
        };
        h = if good && !world.holds(next.at) {
            now * 0.5
        } else if scale.is_finite() {
            now * scale
        } else {
            now * 0.1
        };
    }
    (nodes, false)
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
        let size = way.length();
        if !(world.holds(at) && size > 0.0 && size.is_finite()) {
            return None;
        }
        let seed = Node { s: 0.0, at, way };
        let mut nodes = Vec::new();
        if lo < 0.0 {
            nodes = follow(world, seed, lo).0;
            nodes.reverse();
            nodes.pop();
        }
        if hi > 0.0 {
            nodes.extend(follow(world, seed, hi).0);
        } else {
            nodes.push(seed);
        }
        (nodes.len() > 1).then_some(Self { nodes })
    }

    /// The path between two events, which has the parameter 1 at the second. `None` where no free path joins them.
    pub fn between<W: World + ?Sized>(
        world: &W,
        a: Vec2,
        b: Vec2,
        lo: f64,
        hi: f64,
    ) -> Option<Self> {
        let way = direction(world, a, b)?;
        Self::from(world, a, way, lo, hi)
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
        step(world, node, s - node.s).0
    }

    /// The places it is drawn through, near enough to what it is, with their parameters.
    pub fn drawn<W: World + ?Sized>(&self, world: &W, tolerance: f64) -> Vec<(f64, Vec2)> {
        let mut out = Vec::new();
        for pair in self.nodes.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            out.push((a.s, world.lay(a.at)));
            self.halved(
                world,
                (a.s, world.lay(a.at)),
                (b.s, world.lay(b.at)),
                tolerance,
                6,
                &mut out,
            );
        }
        let last = self.nodes[self.nodes.len() - 1];
        out.push((last.s, world.lay(last.at)));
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
        if depth == 0 || middle.1.distance((a.1 + b.1) * 0.5) <= tolerance {
            return;
        }
        self.halved(world, a, middle, tolerance, depth - 1, out);
        out.push(middle);
        self.halved(world, middle, b, tolerance, depth - 1, out);
    }

    /// The parameter of the place that is drawn nearest to `near`.
    pub fn nearest<W: World + ?Sized>(&self, world: &W, near: Vec2) -> f64 {
        let drawn = self.drawn(world, 0.02);
        let mut best = (f64::INFINITY, 0.0);
        for pair in drawn.windows(2) {
            let (a, d) = (pair[0].1, pair[1].1 - pair[0].1);
            let along = (dot(near - a, d) / dot(d, d)).clamp(0.0, 1.0);
            let along = if along.is_finite() { along } else { 0.0 };
            let away = near.distance(a + d * along);
            if away < best.0 {
                best = (away, pair[0].0 + (pair[1].0 - pair[0].0) * along);
            }
        }
        best.1
    }
}

/// The direction in which a free path leaves `a` to be at `b` when its parameter is 1.
fn direction<W: World + ?Sized>(world: &W, a: Vec2, b: Vec2) -> Option<Vec2> {
    let whole = b - a;
    let size = whole.length();
    let scale = 1.0 + a.length().max(b.length());
    if !(world.holds(a) && world.holds(b)) || size <= PARAMETER_TOLERANCE * scale {
        return None;
    }
    let arrive = |way: Vec2| {
        let (nodes, whole) = follow(world, Node { s: 0.0, at: a, way }, 1.0);
        nodes.last().filter(|_| whole).map(|n| n.at)
    };
    let mut way = whole * (1.0 / STAGES as f64);
    // How the direction changes with the end: the two columns, corrected at every try by the formula of Broyden.
    let mut turn = [Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)];
    let by = |turn: &[Vec2; 2], v: Vec2| turn[0] * v.x + turn[1] * v.y;
    for stage in 1..=STAGES {
        let goal = a + whole * (stage as f64 / STAGES as f64);
        let exact = if stage == STAGES {
            EXACT * scale
        } else {
            1.0e-3 * size
        };
        let mut off = arrive(way)? - goal;
        let mut tries = 0;
        while off.length() > exact {
            tries += 1;
            if tries > TRIES {
                return None;
            }
            let mut change = by(&turn, off) * -1.0;
            // A turn too far leaves the world: then half of it is taken.
            let mut next = arrive(way + change);
            for _ in 0..10 {
                let better = next.is_some_and(|at| (at - goal).length() < 2.0 * off.length());
                if better {
                    break;
                }
                change = change * 0.5;
                next = arrive(way + change);
            }
            let now = next? - goal;
            let moved = now - off;
            let told = by(&turn, moved);
            let under = dot(change, told);
            if under != 0.0 {
                let miss = (change - told) * (1.0 / under);
                let row = Vec2::new(dot(change, turn[0]), dot(change, turn[1]));
                turn = [turn[0] + miss * row.x, turn[1] + miss * row.y];
            }
            (way, off) = (way + change, now);
        }
        if stage < STAGES {
            way = way * ((stage + 1) as f64 / stage as f64);
        }
    }
    Some(way)
}

/// The interval between two events that are joined by a free path: its length, or minus the time a clock on it shows.
pub(super) fn interval<W: World + ?Sized>(world: &W, a: Vec2, b: Vec2) -> Option<f64> {
    let square = world.square(a, direction(world, a, b)?);
    Some(square.abs().sqrt().copysign(square))
}

/// Where two paths meet, outwards along the first from where it starts.
pub(super) fn meetings<W: World + ?Sized>(world: &W, first: &Path, second: &Path) -> Vec<Node> {
    let drawn = |path: &Path| path.drawn(world, 0.05);
    let (ones, others) = (drawn(first), drawn(second));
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

/// The light of `count` signals that a clock on one path sends every `every` of its own time, and where it reaches another path:
/// pairs of events.
pub(super) fn signals<W: World + ?Sized>(
    world: &W,
    from: &Path,
    to: &Path,
    every: f64,
    count: usize,
) -> Vec<Path> {
    let pace = (-world.square(from.nodes[0].at, from.nodes[0].way)).sqrt();
    let (lo, hi) = from.range();
    let mut out = Vec::new();
    for i in 0..count {
        let s = lo.max(0.0) + i as f64 * every / pace;
        if !(s.is_finite() && s <= hi) {
            break;
        }
        let at = from.at(world, s).at;
        let reached = world.light(at).into_iter().filter_map(|way| {
            let light = Path::from(world, at, way, 0.0, f64::INFINITY)?;
            let met = meetings(world, &light, to);
            let met = met.iter().find(|n| n.s > PARAMETER_TOLERANCE)?;
            Path::from(world, at, way, 0.0, met.s)
        });
        out.extend(reached);
    }
    out
}

/// Where everything of a construction is.
pub(super) struct Figure {
    pub events: HashMap<ObjectId, Vec2>,
    pub paths: HashMap<ObjectId, Path>,
    /// What is only looked at, and is made of several paths.
    pub pictures: HashMap<ObjectId, Vec<Path>>,
}

/// What only one of the spacetimes makes of an object.
pub(super) enum Made {
    Path(Path),
    Picture(Vec<Path>),
}

impl Figure {
    pub fn solve<W: World>(
        world: &W,
        c: &Construction,
        own: &dyn Fn(&Figure, Built, &[ObjectId], &[f64]) -> Option<Made>,
    ) -> Self {
        let mut out = Self {
            events: HashMap::new(),
            paths: HashMap::new(),
            pictures: HashMap::new(),
        };
        let mut ordered: Vec<_> = c.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        for object in ordered {
            if let Some(e) = out.event(world, &object.kind) {
                out.events.insert(object.id, e);
            } else if let Some(path) = out.path(world, &object.kind) {
                out.paths.insert(object.id, path);
            } else if let ObjectKind::Built { what, of, numbers } = &object.kind {
                match own(&out, *what, of, numbers) {
                    Some(Made::Path(path)) => {
                        out.paths.insert(object.id, path);
                    }
                    Some(Made::Picture(paths)) => {
                        out.pictures.insert(object.id, paths);
                    }
                    None => {}
                }
            }
        }
        out
    }

    fn event<W: World>(&self, world: &W, kind: &ObjectKind) -> Option<Vec2> {
        match kind {
            ObjectKind::Point { position } => world.read(*position),
            ObjectKind::Midpoint { a, b } => {
                let (a, b) = (*self.events.get(a)?, *self.events.get(b)?);
                if a == b {
                    return Some(a);
                }
                Some(Path::between(world, a, b, 0.0, 0.5)?.nodes.last()?.at)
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

    fn path<W: World>(&self, world: &W, kind: &ObjectKind) -> Option<Path> {
        let all = f64::INFINITY;
        let (a, b, lo, hi) = match kind {
            ObjectKind::Segment { start, end } => (start, end, 0.0, 1.0),
            ObjectKind::Line { start, end } => (start, end, -all, all),
            ObjectKind::Ray { start, through } => (start, through, 0.0, all),
            ObjectKind::NullLine { through, index } => {
                let at = *self.events.get(through)?;
                let way = world.light(at)[usize::from(*index).min(1)];
                return Path::from(world, at, way, -all, all);
            }
            _ => return None,
        };
        Path::between(world, *self.events.get(a)?, *self.events.get(b)?, lo, hi)
    }

    pub fn defined(&self, id: ObjectId) -> bool {
        self.events.contains_key(&id)
            || self.paths.contains_key(&id)
            || self.pictures.contains_key(&id)
    }

    pub fn curves<W: World>(&self, world: &W, c: &Construction, tolerance: f64) -> Vec<Drawn> {
        let drawn = |id: &ObjectId| -> Option<Vec<f64>> {
            let run = |path: &Path| -> Vec<Vec2> {
                let places = path.drawn(world, tolerance).into_iter();
                places.map(|(_, at)| at).collect()
            };
            let runs: Vec<Vec<Vec2>> = match self.paths.get(id) {
                Some(path) => vec![run(path)],
                None => self.pictures.get(id)?.iter().map(run).collect(),
            };
            Some(super::shared::packed(&runs))
        };
        c.objects
            .iter()
            .filter_map(|o| Some((o.id, drawn(&o.id)?)))
            .collect()
    }

    /// The interval between two events, or along a segment; `other` for what only one of the spacetimes measures.
    pub fn measurements<W: World>(
        &self,
        world: &W,
        c: &Construction,
        other: &dyn Fn(Quantity, Vec2, Vec2) -> Option<f64>,
    ) -> Vec<Measurement> {
        let mut out = Vec::new();
        for object in &c.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let ends = match (quantity, c.get(targets[0]).map(|o| &o.kind)) {
                (Quantity::Length, Some(ObjectKind::Segment { start, end })) => Some((start, end)),
                (Quantity::Length, _) => None,
                _ => targets.first().zip(targets.get(1)),
            };
            let at = |id: &ObjectId| self.events.get(id).copied();
            let ends = ends.and_then(|(a, b)| at(a).zip(at(b)));
            let value = ends.and_then(|(a, b)| match quantity {
                _ if a == b && *quantity == Quantity::Distance => Some(0.0),
                Quantity::Distance | Quantity::Length => interval(world, a, b),
                _ => other(*quantity, a, b),
            });
            let anchor = ends.map_or(Vec2::ZERO, |(a, b)| {
                let middle = Path::between(world, a, b, 0.0, 0.5);
                let middle = middle.and_then(|path| path.nodes.last().copied());
                middle.map_or((world.lay(a) + world.lay(b)) * 0.5, |n| world.lay(n.at))
            });
            out.push(Measurement {
                id: object.id,
                value,
                anchor,
                dimension: None,
            });
        }
        out
    }
}

/// The kinds that both of them have.
pub(super) fn common(kind: &ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::Point { .. }
            | ObjectKind::PointOn { .. }
            | ObjectKind::Intersection { .. }
            | ObjectKind::Midpoint { .. }
            | ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::NullLine { .. }
            | ObjectKind::Measure { .. }
            | ObjectKind::Text { .. }
    )
}

/// The runs of a curve that is not in the document yet: a segment, line or ray from `a` to `b`.
pub(super) fn preview<W: World>(world: &W, kind: f64, a: Vec2, b: Vec2) -> Option<Vec<f64>> {
    let all = f64::INFINITY;
    let (lo, hi) = match kind as u8 {
        0 => (0.0, 1.0),
        1 => (-all, all),
        2 => (0.0, all),
        _ => return None,
    };
    let path = Path::between(world, world.read(a)?, world.read(b)?, lo, hi)?;
    let run: Vec<Vec2> = path
        .drawn(world, 0.005)
        .into_iter()
        .map(|(_, at)| at)
        .collect();
    Some(super::shared::packed(&[run]))
}
