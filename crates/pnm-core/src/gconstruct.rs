//! Constructions in a plane whose lengths are stretched from place to place (see `conformal`): by black holes at
//! rest, where a line is a ray of light and a distance the time light needs, or as on a curved surface (see
//! `surfaces`).
//!
//! A point is where it is stored, and an angle is as it is drawn. Everything else is traced: a segment is the
//! shortest ray between its ends, a circle the front of the light that left its centre, without the parts that
//! light has reached before by the other side of a hole.
//!
//! The chart of the ring is a rectangle with its sides glued. Lines and circles are kept as they run on over the sides,
//! and are brought back into the rectangle where a point of them is asked for or they are drawn.

use crate::carry::{spread, Sides};
use crate::conformal::{dot, left, turn_between, turned, Field, Join, Node, Shape};
use crate::geometry::{GeometryConfig, GeometryFamily, SurfaceKind};
use crate::measure::{lower_side, Dimension, Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};
use crate::{PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

/// The most black holes of a document.
pub const MAX_HOLES: usize = 8;
/// The largest mass of a black hole.
pub const MAX_MASS: f64 = 4.0;
/// The largest part of a full turn that may be missing round one cosmic string, and round all of them together: with a whole
/// turn missing the plane would close up far out.
pub const MAX_DEFICIT: f64 = 0.5;
pub const MAX_DEFICITS: f64 = 0.95;
/// The most points two curves are said to meet in; rays may cross again and again behind the holes.
pub(crate) const MOST_MEETINGS: usize = 8;
/// The rays of a fan of light, and the angle between the outer two.
const BEAM_RAYS: usize = 25;
const BEAM_SPREAD: f64 = PI / 3.0;
/// How far a fan of light is followed on the ring, where it goes round and round.
const BEAM_ROUND: f64 = 14.0;
/// The same for light that is caught between the axis and a neck of a potter's wheel, and would fill all of it.
const BEAM_CAUGHT: f64 = 24.0;
/// The first rays of a circle, how far two neighbours may turn from one another, and how often they are halved.
const FRONT_RAYS: usize = 48;
const FRONT_TURN: f64 = 0.2;
const FRONT_DEPTH: u32 = 12;
/// The same among strings: behind each of them the front is torn, but light by the other side has been there before.
const TORN_DEPTH: u32 = 5;
const FRONT_MOST: usize = 700;
/// Light is somewhere sooner by another way when that is shorter by this part: two lines traced to one place are not equally long
/// to the last digit where they were bent much.
const SOONER: f64 = 1.0e-6;

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// A traced line. Parameters count from its first point in units of `unit` lengths.
#[derive(Debug, Clone)]
struct Line {
    nodes: Vec<Node>,
    unit: f64,
    /// The lengths at which it begins and ends.
    min: f64,
    max: f64,
    /// For a perpendicular, the line it was dropped on.
    onto: Option<ObjectId>,
}

/// A ray of a circle: its direction at the centre and where it ends.
#[derive(Debug, Clone, Copy)]
struct Front {
    turn: f64,
    end: Node,
}

#[derive(Debug, Clone)]
struct Circle {
    center: Vec2,
    radius: f64,
    /// All the rays, the first again at the end.
    front: Vec<Front>,
    /// The parts of the front that no other ray has reached before.
    parts: Vec<Vec<Front>>,
}

#[derive(Debug, Default)]
struct Solution {
    field: Field,
    points: HashMap<ObjectId, Vec2>,
    lines: HashMap<ObjectId, Line>,
    circles: HashMap<ObjectId, Circle>,
    polygons: HashMap<ObjectId, Vec<Rc<Join>>>,
    /// `(vertex, first arm, sweep)`.
    angles: HashMap<ObjectId, (Vec2, f64, f64)>,
    beams: HashMap<ObjectId, Vec<Vec<Node>>>,
}

/// The sides of a polygon one after another, as far as each runs on over the sides of the chart: the first point of each
/// is moved to the end of the last. `None` when the outline goes round the ring and has no inside.
fn outline(sides: &[Rc<Join>]) -> Option<Vec<Vec<Node>>> {
    let start = sides[0].nodes[0].at;
    let mut end = start;
    let runs = sides
        .iter()
        .map(|side| {
            let by = end - side.nodes[0].at;
            let run: Vec<Node> = side
                .nodes
                .iter()
                .map(|n| Node {
                    at: n.at + by,
                    ..*n
                })
                .collect();
            end = run[run.len() - 1].at;
            run
        })
        .collect();
    (end.distance(start) <= near(start)).then_some(runs)
}

/// The outline of a polygon as a closed chain of points, the first only once.
fn corners(sides: &[Vec<Node>], pixels: f64, tolerance: f64) -> Vec<Vec2> {
    let mut out = Vec::new();
    for side in sides {
        let mut run = Vec::new();
        let ends = side.iter().map(|n| (n.at, n.way));
        smooth(ends, pixels, tolerance, &mut run);
        run.truncate(run.len() - 2);
        out.extend(run.chunks(2).map(|p| Vec2::new(p[0], p[1])));
    }
    out
}

type Key = [u64; 4];

/// The shortest lines found in one field, for the next frame of a drag, which asks for most of them again.
#[derive(Default)]
struct Found {
    field: Field,
    now: HashMap<Key, Option<Rc<Join>>>,
    before: HashMap<Key, Option<Rc<Join>>>,
}

/// The objects a solution was made from, and it.
type Kept = Option<(GeometryConfig, Vec<GeometryObject>, Rc<Solution>)>;

thread_local! {
    static FOUND: RefCell<Found> = RefCell::default();
    static KEPT: RefCell<Kept> = const { RefCell::new(None) };
}

/// The shortest line from `a` to `b`, from those already found if it is there.
fn join(field: &Field, a: Vec2, b: Vec2) -> Option<Rc<Join>> {
    let key = [a.x, a.y, b.x, b.y].map(f64::to_bits);
    let known = FOUND.with_borrow_mut(|found| {
        if found.field != *field {
            *found = Found {
                field: field.clone(),
                ..Found::default()
            };
        }
        let known = found
            .now
            .get(&key)
            .cloned()
            .or_else(|| found.before.remove(&key));
        if let Some(j) = &known {
            found.now.insert(key, j.clone());
        }
        known
    });
    known.unwrap_or_else(|| {
        let made = field.join(a, b).map(Rc::new);
        FOUND.with_borrow_mut(|found| found.now.insert(key, made.clone()));
        made
    })
}

/// The line both ways from a point, without end.
fn through(field: &Field, at: Vec2, way: Vec2, unit: f64) -> Line {
    extended(field, &field.trace(at, way, 0.0, true), unit)
}

/// A piece of a line carried on both ways without end.
fn extended(field: &Field, piece: &[Node], unit: f64) -> Line {
    let (first, last) = (piece[0], piece[piece.len() - 1]);
    let mut nodes: Vec<Node> = field
        .trace(first.at, first.way * -1.0, f64::INFINITY, true)
        .into_iter()
        .skip(1)
        .map(|n| Node {
            s: first.s - n.s,
            way: n.way * -1.0,
            ..n
        })
        .collect();
    nodes.reverse();
    nodes.extend_from_slice(piece);
    nodes.extend(
        field
            .trace(last.at, last.way, f64::INFINITY, true)
            .into_iter()
            .skip(1)
            .map(|n| Node {
                s: last.s + n.s,
                ..n
            }),
    );
    let (min, max) = (nodes[0].s, nodes[nodes.len() - 1].s);
    Line {
        nodes,
        unit,
        min,
        max,
        onto: None,
    }
}

impl Line {
    fn at(&self, field: &Field, s: f64) -> Node {
        field.along(&self.nodes, s)
    }

    /// The length at which the line is nearest to `near` in the drawing.
    fn nearest(&self, field: &Field, near: Vec2) -> f64 {
        let mut best = (f64::INFINITY, 0.0);
        for w in self.nodes.windows(2) {
            let d = w[1].at - w[0].at;
            let near = field.close(near, w[0].at);
            let t = (dot(near - w[0].at, d) / dot(d, d)).clamp(0.0, 1.0);
            let off = (w[0].at + d * t).distance(near);
            if off < best.0 {
                best = (off, w[0].s + (w[1].s - w[0].s) * t);
            }
        }
        let mut s = best.1;
        for _ in 0..4 {
            let n = self.at(field, s);
            s = (s + dot(field.close(near, n.at) - n.at, n.way) * field.factor(n.at))
                .clamp(self.min, self.max);
        }
        s
    }
}

impl Circle {
    fn new(field: &Field, center: Vec2, radius: f64) -> Option<Self> {
        if !field.holds(center) || radius.is_nan() || radius <= 0.0 || radius.is_infinite() {
            return None;
        }
        let ray = |turn: f64| {
            let nodes = field.trace(center, turned(Vec2::new(1.0, 0.0), turn), radius, true);
            let end = nodes[nodes.len() - 1];
            (end.s == radius && end.at.is_valid()).then_some(Front { turn, end })
        };
        let depth = if field.shape == Shape::Strings {
            TORN_DEPTH
        } else {
            FRONT_DEPTH
        };
        let mut front = vec![ray(-PI)?];
        for k in 1..=FRONT_RAYS {
            let next = ray(TAU * k as f64 / FRONT_RAYS as f64 - PI)?;
            let from = front[front.len() - 1];
            split(field, &ray, from, next, center, depth, &mut front)?;
            front.push(next);
        }
        let mut circle = Self {
            center,
            radius,
            front,
            parts: Vec::new(),
        };
        circle.parts = circle.first(field);
        Some(circle)
    }

    /// The end of the ray that starts at the angle `turn`, and how it moves with that angle.
    fn at(&self, field: &Field, turn: f64) -> (Vec2, Vec2) {
        let nodes = field.trace(
            self.center,
            turned(Vec2::new(1.0, 0.0), turn),
            self.radius,
            true,
        );
        let end = nodes[nodes.len() - 1];
        (end.at, left(end.way) * (end.spread / field.factor(end.at)))
    }

    /// Whether the end of a ray is on the circle: no other ray comes there sooner.
    fn holds(&self, field: &Field, at: Vec2) -> bool {
        join(field, self.center, at).is_some_and(|j| j.length >= self.radius * (1.0 - SOONER))
    }

    /// The front without the parts behind a hole that light by the other side has reached before.
    fn first(&self, field: &Field) -> Vec<Vec<Front>> {
        let ends: Vec<(f64, Vec2)> = self.front.iter().map(|f| (f.turn, f.end.at)).collect();
        let mut cuts: Vec<f64> = Vec::new();
        for (s, t) in crossings(field, &ends, None) {
            if let Some((s, t)) = meet(field, &|s| self.at(field, s), &|t| self.at(field, t), s, t)
            {
                if (s - t).abs() > PARAMETER_TOLERANCE {
                    cuts.extend([s, t]);
                }
            }
        }
        if cuts.is_empty() {
            return vec![self.front.clone()];
        }
        cuts.extend([-PI, PI]);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() <= PARAMETER_TOLERANCE);
        let ray = |turn: f64| {
            let nodes = field.trace(
                self.center,
                turned(Vec2::new(1.0, 0.0), turn),
                self.radius,
                true,
            );
            Front {
                turn,
                end: nodes[nodes.len() - 1],
            }
        };
        cuts.windows(2)
            .filter(|w| self.holds(field, self.at(field, (w[0] + w[1]) * 0.5).0))
            .map(|w| {
                let mut part = vec![ray(w[0])];
                part.extend(
                    self.front
                        .iter()
                        .filter(|f| {
                            f.turn > w[0] + PARAMETER_TOLERANCE
                                && f.turn < w[1] - PARAMETER_TOLERANCE
                        })
                        .copied(),
                );
                part.push(ray(w[1]));
                part
            })
            .collect()
    }

    fn length(&self, field: &Field) -> f64 {
        // By Gauss's rule of two points between neighbouring rays.
        let spread = |turn: f64| {
            let nodes = field.trace(
                self.center,
                turned(Vec2::new(1.0, 0.0), turn),
                self.radius,
                true,
            );
            nodes[nodes.len() - 1].spread
        };
        self.parts
            .iter()
            .flat_map(|part| part.windows(2))
            .map(|w| {
                let (middle, half) = ((w[0].turn + w[1].turn) * 0.5, (w[1].turn - w[0].turn) * 0.5);
                let off = half / 3.0_f64.sqrt();
                half * (spread(middle - off) + spread(middle + off))
            })
            .sum()
    }

    fn area(&self, field: &Field) -> Option<f64> {
        let mut edges: Vec<[(Vec2, Vec2); 2]> = self
            .parts
            .iter()
            .flat_map(|part| part.windows(2))
            .map(|w| {
                [
                    (w[0].end.at, left(w[0].end.way)),
                    (w[1].end.at, left(w[1].end.way)),
                ]
            })
            .collect();
        // Each part goes on where one begins: round a hole they close in two loops. On the ring a large circle meets itself from
        // the other side, and its parts do not close in the chart. The joints count as edges, for they can be level with a hole.
        for part in &self.parts {
            let end = part[part.len() - 1].end;
            let mut starts = self.parts.iter().map(|part| part[0].end);
            let next = starts.find(|start| end.at.distance(start.at) <= near(end.at))?;
            edges.push([(end.at, left(end.way)), (next.at, left(next.way))]);
        }
        field.area(&edges)
    }
}

/// Puts rays between two neighbours of a front until they are nearly side by side.
fn split(
    field: &Field,
    ray: &dyn Fn(f64) -> Option<Front>,
    a: Front,
    b: Front,
    center: Vec2,
    depth: u32,
    out: &mut Vec<Front>,
) -> Option<()> {
    let turn = cross(a.end.way, b.end.way).atan2(dot(a.end.way, b.end.way));
    // A short piece may bend as it likes: it is not seen.
    let apart = a.end.at.distance(b.end.at);
    let size = |f: &Front| f.end.spread / field.factor(f.end.at);
    // Between them the front is as long as the two spreads say; if that is far more than the gap, it has turned
    // on itself, and the angle above is short of whole turns.
    let long = (b.turn - a.turn) * 0.5 * (size(&a) + size(&b));
    let straight = turn.abs() < FRONT_TURN && long < 1.05 * apart && long > 0.95 * apart;
    let seen = long.max(apart) > 1e-3 * a.end.at.distance(center);
    if depth == 0 || straight || !seen || out.len() > FRONT_MOST {
        return Some(());
    }
    let middle = ray((a.turn + b.turn) * 0.5)?;
    split(field, ray, a, middle, center, depth - 1, out)?;
    out.push(middle);
    split(field, ray, middle, b, center, depth - 1, out)
}

/// Where two polylines cross, nearly, as a pair of their parameters; without `other`, where one crosses itself. On a chart
/// whose sides are glued they may do so in different copies of it.
fn crossings(field: &Field, one: &[(f64, Vec2)], other: Option<&[(f64, Vec2)]>) -> Vec<(f64, f64)> {
    // The curves bend between their points, so a miss by a little counts too.
    const SLACK: f64 = 0.05;
    const RUN: usize = 12;
    let two = other.unwrap_or(one);
    let boxes = |line: &[(f64, Vec2)]| -> Vec<(usize, Vec2, Vec2)> {
        (0..line.len().saturating_sub(1))
            .step_by(RUN)
            .map(|i| {
                let part = &line[i..(i + RUN + 1).min(line.len())];
                let (mut lo, mut hi) = (part[0].1, part[0].1);
                for (_, p) in part {
                    lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                    hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
                }
                let pad = (hi - lo) * SLACK;
                (i, lo - pad, hi + pad)
            })
            .collect()
    };
    let (first, second) = (boxes(one), boxes(two));
    let mut out = Vec::new();
    let glue = field.glue();
    // The copies in which two boxes overlap, as what is added to the second.
    let copies = |lo: Vec2, hi: Vec2, low: Vec2, high: Vec2| -> Vec<Vec2> {
        let Some(glue) = glue else {
            let apart = lo.x > high.x || low.x > hi.x || lo.y > high.y || low.y > hi.y;
            return if apart { Vec::new() } else { vec![Vec2::ZERO] };
        };
        let range = |from: f64, to: f64, size: f64| {
            ((from / size).ceil() as i32..=(to / size).floor() as i32)
                .map(move |k| f64::from(k) * size)
        };
        range(lo.x - high.x, hi.x - low.x, glue.width)
            .flat_map(|x| {
                range(lo.y - high.y, hi.y - low.y, glue.height).map(move |y| Vec2::new(x, y))
            })
            .collect()
    };
    let mut cross_runs = |i: usize, k: usize, by: Vec2| {
        for a in i..(i + RUN).min(one.len() - 1) {
            for b in k..(k + RUN).min(two.len() - 1) {
                // Neighbours in one line meet where they are joined.
                if other.is_none() && (b < a + 2 || (a == 0 && b + 2 == one.len())) {
                    continue;
                }
                let (p, q) = (one[a].1, two[b].1 + by);
                let (u, v) = (one[a + 1].1 - p, two[b + 1].1 + by - q);
                let det = cross(u, v);
                let (s, t) = (cross(q - p, v) / det, cross(q - p, u) / det);
                let on = |t: f64| (-SLACK..=1.0 + SLACK).contains(&t);
                if on(s) && on(t) {
                    out.push((
                        one[a].0 + (one[a + 1].0 - one[a].0) * s,
                        two[b].0 + (two[b + 1].0 - two[b].0) * t,
                    ));
                }
            }
        }
    };
    for (i, lo, hi) in &first {
        for (k, low, high) in &second {
            if other.is_none() && k < i {
                continue;
            }
            for by in copies(*lo, *hi, *low, *high) {
                cross_runs(*i, *k, by);
            }
        }
    }
    out
}

/// Where two curves meet exactly, by Newton's method from a place nearby. Each curve gives its point at a parameter
/// and how that moves with it.
fn meet(
    field: &Field,
    one: &dyn Fn(f64) -> (Vec2, Vec2),
    two: &dyn Fn(f64) -> (Vec2, Vec2),
    mut s: f64,
    mut t: f64,
) -> Option<(f64, f64)> {
    let mut last = f64::INFINITY;
    for _ in 0..16 {
        let ((p, u), (q, v)) = (one(s), two(t));
        let gap = field.close(q, p) - p;
        let off = gap.length();
        if off <= RELATIVE_TOLERANCE * p.length().max(1.0) || (off >= last && off <= near(p)) {
            return Some((s, t));
        }
        if off.is_nan() || off > last * 4.0 {
            return None;
        }
        last = off;
        let det = cross(u, v);
        s += cross(gap, v) / det;
        t += cross(gap, u) / det;
    }
    (last <= PARAMETER_TOLERANCE).then_some((s, t))
}

/// How near two points must be to count as one.
fn near(p: Vec2) -> f64 {
    PARAMETER_TOLERANCE * p.length().max(1.0)
}

/// Draws a curve through points with the directions it has there, as fine as the picture needs.
fn smooth(
    curve: impl Iterator<Item = (Vec2, Vec2)>,
    pixels: f64,
    tolerance: f64,
    out: &mut Vec<f64>,
) {
    let mut last: Option<(Vec2, Vec2)> = None;
    for (q, v) in curve {
        if let Some((p, u)) = last {
            let d = q - p;
            let l = d.length();
            let turn = cross(u, v).atan2(dot(u, v)).abs();
            let pieces = (l * turn * 0.125 * pixels / tolerance).sqrt().ceil();
            let pieces = pieces.clamp(1.0, 40.0) as usize;
            for k in 1..pieces {
                let t = k as f64 / pieces as f64;
                let (a, b) = (t * t * (3.0 - 2.0 * t), t * (1.0 - t));
                let at = p + d * a + (u * (1.0 - t) - v * t) * (b * l);
                out.extend([at.x, at.y]);
            }
        }
        out.extend([q.x, q.y]);
        last = Some((q, v));
    }
}

impl Solution {
    fn solve(construction: &Construction) -> Self {
        let field = construction.field();
        let mut ordered: Vec<&GeometryObject> = construction.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut solved = Self {
            field,
            ..Self::default()
        };
        FOUND.with_borrow_mut(|found| {
            found.before = std::mem::take(&mut found.now);
        });
        for object in ordered {
            let point = solved.object(object);
            if let Some(p) = point.filter(|p| p.is_valid()) {
                solved.points.insert(object.id, solved.field.wrap(p));
            }
        }
        solved
    }

    fn object(&mut self, object: &GeometryObject) -> Option<Vec2> {
        let id = object.id;
        let at = |id: &ObjectId| self.points.get(id).copied();
        let field = &self.field;
        match &object.kind {
            ObjectKind::Point { position } => return Some(*position),
            ObjectKind::Line { start, end }
            | ObjectKind::Segment { start, end }
            | ObjectKind::Ray {
                start,
                through: end,
            } => {
                let j = join(field, at(start)?, at(end)?)?;
                let line = match object.kind {
                    ObjectKind::Segment { .. } => Line {
                        nodes: j.nodes.clone(),
                        unit: j.length,
                        min: 0.0,
                        max: j.length,
                        onto: None,
                    },
                    ObjectKind::Line { .. } => extended(field, &j.nodes, j.length),
                    _ => {
                        let mut line = extended(field, &j.nodes, j.length);
                        line.nodes.retain(|n| n.s >= 0.0);
                        line.min = 0.0;
                        line
                    }
                };
                self.lines.insert(id, line);
            }
            ObjectKind::Perpendicular {
                through: p,
                reference,
            } => {
                let p = at(p)?;
                let r = self.lines.get(reference)?;
                let whole = extended(field, &r.nodes, r.unit);
                let foot = whole.at(field, whole.nearest(field, p));
                let way = if foot.at.distance(field.close(p, foot.at)) <= near(p) {
                    left(foot.way)
                } else {
                    // On the ring the line comes by again and again: only its next time is looked at.
                    let reach = field.glue().map_or(f64::INFINITY, |g| g.width * 0.5);
                    let part: Vec<Node> = whole
                        .nodes
                        .iter()
                        .filter(|n| (n.s - foot.s).abs() <= reach)
                        .copied()
                        .collect();
                    field.foot(p, &part)?.1.arrival()
                };
                let line = Line {
                    onto: Some(*reference),
                    ..through(field, p, way, 1.0)
                };
                self.lines.insert(id, line);
            }
            ObjectKind::Circle { center, through } => {
                let (c, t) = (at(center)?, at(through)?);
                let circle = Circle::new(field, c, join(field, c, t)?.length)?;
                self.circles.insert(id, circle);
            }
            ObjectKind::CircleRadius { center, radius } => {
                let circle = Circle::new(field, at(center)?, *radius)?;
                self.circles.insert(id, circle);
            }
            ObjectKind::Offset {
                from,
                length,
                degrees,
            } => {
                let way = turned(Vec2::new(length.signum(), 0.0), degrees.to_radians());
                let nodes = field.trace(at(from)?, way, length.abs(), true);
                let end = nodes[nodes.len() - 1];
                // Into a hole there is no such length to go.
                return (end.s == length.abs()).then_some(end.at);
            }
            ObjectKind::CircleCompass { center, a, b } => {
                let radius = join(field, at(a)?, at(b)?)?.length;
                let circle = Circle::new(field, at(center)?, radius)?;
                self.circles.insert(id, circle);
            }
            ObjectKind::Midpoint { a, b } => {
                let j = join(field, at(a)?, at(b)?)?;
                return Some(field.along(&j.nodes, j.length * 0.5).at);
            }
            ObjectKind::Center { of } => return Some(self.circles.get(of)?.center),
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => {
                return self
                    .meetings(*first, *second)
                    .get(usize::from(*index))
                    .copied()
            }
            ObjectKind::PointOn {
                curve, parameter, ..
            } => {
                if let Some(l) = self.lines.get(curve) {
                    return Some(l.at(field, (parameter * l.unit).clamp(l.min, l.max)).at);
                }
                let c = self.circles.get(curve)?;
                let p = c.at(field, *parameter).0;
                return c.holds(field, p).then_some(p);
            }
            ObjectKind::Polygon { vertices } => {
                let corners: Vec<Vec2> = vertices.iter().map(at).collect::<Option<_>>()?;
                let n = corners.len();
                let sides = (0..n)
                    .map(|i| join(field, corners[i], corners[(i + 1) % n]))
                    .collect::<Option<Vec<_>>>()?;
                outline(&sides)?;
                self.polygons.insert(id, sides);
            }
            ObjectKind::Angle { a, vertex, b, .. } => {
                let v = at(vertex)?;
                let arm = |p: Vec2| join(field, v, p).map(|j| j.way().y.atan2(j.way().x));
                let (from, to) = (arm(at(a)?)?, arm(at(b)?)?);
                let (first, sweep) = object.kind.arc(from, to);
                self.angles.insert(id, (v, first, sweep));
            }
            ObjectKind::Beam { source, toward } => {
                let from = at(source)?;
                let middle = join(field, from, at(toward)?)?.way();
                let reach = field.glue().map_or(f64::INFINITY, |_| BEAM_ROUND);
                let rays = (0..BEAM_RAYS)
                    .map(|k| {
                        let part = k as f64 / (BEAM_RAYS - 1) as f64 - 0.5;
                        let way = turned(middle, part * BEAM_SPREAD);
                        if field.wheel.as_ref().is_some_and(|w| !w.necks.is_empty()) {
                            let ray = field.trace(from, way, BEAM_CAUGHT, true);
                            if field.caught(&ray[ray.len() - 1]) {
                                return ray;
                            }
                        }
                        field.trace(from, way, reach, true)
                    })
                    .collect();
                self.beams.insert(id, rays);
            }
            _ => {}
        }
        None
    }

    /// Every point two curves meet in, in the order of the first.
    fn meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let field = &self.field;
        let ends = |id: ObjectId| -> Option<Vec<(f64, Vec2)>> {
            if let Some(l) = self.lines.get(&id) {
                return Some(l.nodes.iter().map(|n| (n.s, n.at)).collect());
            }
            let c = self.circles.get(&id)?;
            Some(c.front.iter().map(|f| (f.turn, f.end.at)).collect())
        };
        let at = |id: ObjectId, s: f64| -> (Vec2, Vec2) {
            if let Some(l) = self.lines.get(&id) {
                let n = l.at(field, s);
                return (n.at, n.way * (1.0 / field.factor(n.at)));
            }
            self.circles
                .get(&id)
                .map_or((Vec2::ZERO, Vec2::ZERO), |c| c.at(field, s))
        };
        // Whether a parameter is still on the curve, and the point there not reached by another ray before.
        let on = |id: ObjectId, s: f64, p: Vec2| match self.lines.get(&id) {
            Some(l) => {
                let slack = PARAMETER_TOLERANCE * l.unit;
                s >= l.min - slack && s <= l.max + slack
            }
            None => self.circles.get(&id).is_some_and(|c| c.holds(field, p)),
        };
        let (Some(one), Some(two)) = (ends(first), ends(second)) else {
            return Vec::new();
        };
        let mut out: Vec<(f64, Vec2)> = Vec::new();
        for (s, t) in crossings(field, &one, Some(&two)) {
            let Some((s, t)) = meet(field, &|s| at(first, s), &|t| at(second, t), s, t) else {
                continue;
            };
            let p = field.wrap(at(first, s).0);
            let s = if self.circles.contains_key(&first) {
                (s + PI).rem_euclid(TAU) - PI
            } else {
                s
            };
            if out
                .iter()
                .all(|(_, q)| field.close(*q, p).distance(p) > near(p))
                && on(first, s, p)
                && on(second, t, p)
            {
                out.push((s, p));
            }
        }
        // Of a perpendicular and the line it was dropped on the foot comes first: its lengths count from the point.
        if self
            .lines
            .get(&first)
            .is_some_and(|l| l.onto == Some(second))
        {
            out.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        } else {
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        out.truncate(MOST_MEETINGS);
        out.into_iter().map(|(_, p)| p).collect()
    }
}

impl Construction {
    pub fn is_riemannian(&self) -> bool {
        self.geometry.family == GeometryFamily::Riemannian
    }

    /// An empty plane for black holes; without one it is flat.
    pub fn new_riemannian() -> Self {
        let mut c = Self::new();
        c.geometry = GeometryConfig::new(GeometryFamily::Riemannian);
        c
    }

    /// A black hole of the given mass at a free point, or a cosmic string where those stand.
    pub fn add_hole(&mut self, center: ObjectId, mass: f64) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(ObjectKind::Hole { center, mass })?;
        let checked = self.check_holes();
        if checked.is_err() {
            self.objects.pop();
            self.next_id -= 1;
        }
        checked.map(|()| id)
    }

    /// A fan of light from `source`, its middle ray to `toward`.
    pub fn add_beam(
        &mut self,
        source: ObjectId,
        toward: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        if !self.is_riemannian() {
            return Err(GeometryError::InvalidProject(
                "a fan of light needs a plane with black holes".into(),
            ));
        }
        self.add_two_point_object(source, toward, ObjectKind::Beam { source, toward })
    }

    /// Gives holes another mass. Strings get no more than there is room for beside the others.
    pub fn set_masses(&mut self, holes: &[ObjectId], mass: f64) -> Result<(), GeometryError> {
        let mut mass = mass;
        if self.geometry.strings && !holes.is_empty() {
            let others = self.objects.iter().filter(|o| !holes.contains(&o.id));
            let taken: f64 = others
                .filter_map(|o| match o.kind {
                    ObjectKind::Hole { mass, .. } => Some(mass),
                    _ => None,
                })
                .sum();
            mass = mass.min((MAX_DEFICITS - taken).max(0.0) / holes.len() as f64);
        }
        for object in &mut self.objects {
            if holes.contains(&object.id) {
                match &mut object.kind {
                    ObjectKind::Hole { mass: m, .. } => *m = mass,
                    _ => return Err(GeometryError::UnknownObject(object.id)),
                }
            }
        }
        self.check_holes()
    }

    /// What the lengths are stretched by: the surface, or the holes as the document has them. Their centres are free
    /// points, so they do not depend on the metric.
    pub(crate) fn field(&self) -> Field {
        if let Some(surface) = self.geometry.surface {
            let neck = surface.kind == SurfaceKind::Wormhole && surface.size > 0.0;
            return Field {
                shape: surface.shape(),
                holes: Vec::from_iter(neck.then_some((Vec2::ZERO, surface.size))),
                wheel: surface.wheel(),
            };
        }
        Field {
            wheel: None,
            shape: if self.geometry.strings {
                Shape::Strings
            } else {
                Shape::Holes
            },
            holes: self
                .objects
                .iter()
                .filter_map(|o| match &o.kind {
                    ObjectKind::Hole { center, mass } if *mass > 0.0 => {
                        match self.get(*center)?.kind {
                            ObjectKind::Point { position } => Some((position, *mass)),
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .collect(),
        }
    }

    fn check_holes(&self) -> Result<(), GeometryError> {
        let refuse = |text: &str| Err(GeometryError::InvalidProject(text.into()));
        let (mut centers, mut missing) = (Vec::new(), 0.0);
        let most = if self.geometry.strings {
            MAX_DEFICIT
        } else {
            MAX_MASS
        };
        for object in &self.objects {
            let ObjectKind::Hole { center, mass } = &object.kind else {
                continue;
            };
            if !self.is_riemannian() {
                return refuse("a black hole needs a plane whose metric it can bend");
            }
            if self.geometry.surface.is_some() {
                return refuse("black holes stand in the flat plane, not on a curved surface");
            }
            if !(0.0..=most).contains(mass) {
                return refuse("this is not a mass a black hole or a cosmic string can have here");
            }
            missing += mass;
            let free = self
                .get(*center)
                .is_some_and(|o| matches!(o.kind, ObjectKind::Point { .. }));
            if !free {
                return refuse("a black hole stands at a free point");
            }
            if centers.contains(center) {
                return refuse("there is a black hole at this point already");
            }
            centers.push(*center);
        }
        if centers.len() > MAX_HOLES {
            return refuse("a plane can have at most 8 black holes or cosmic strings");
        }
        if self.geometry.strings && missing > MAX_DEFICITS * (1.0 + PARAMETER_TOLERANCE) {
            return refuse("too much of a turn is missing round these cosmic strings together");
        }
        Ok(())
    }

    pub(crate) fn riemann_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Hole { .. }
                | ObjectKind::Beam { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Offset { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        )
    }

    pub(crate) fn validate_riemannian(&self) -> Result<(), GeometryError> {
        if !self.solids.is_empty() || !self.constraints.is_empty() {
            return Err(GeometryError::InvalidProject(
                "solids and constraints are not supported among black holes".into(),
            ));
        }
        if !self
            .objects
            .iter()
            .all(|o| Self::riemann_kind_supported(&o.kind))
        {
            return Err(GeometryError::InvalidProject(
                "some of these objects are not supported among black holes".into(),
            ));
        }
        self.check_holes()
    }

    /// The solution of this document, made once for all that is asked about it.
    fn riemann_solution(&self) -> Rc<Solution> {
        let kept = KEPT.with_borrow(|kept| match kept {
            Some((geometry, objects, solution))
                if *geometry == self.geometry && *objects == self.objects =>
            {
                Some(solution.clone())
            }
            _ => None,
        });
        kept.unwrap_or_else(|| {
            let solution = Rc::new(Solution::solve(self));
            KEPT.set(Some((
                self.geometry,
                self.objects.clone(),
                solution.clone(),
            )));
            solution
        })
    }

    pub(crate) fn riemann_positions(&self) -> HashMap<ObjectId, Vec2> {
        self.riemann_solution().points.clone()
    }

    pub(crate) fn riemann_distance(&self, a: Vec2, b: Vec2) -> Option<f64> {
        if a == b {
            return Some(0.0);
        }
        join(&self.field(), a, b).map(|j| j.length)
    }

    /// The angle in which the shortest line from one point to another sets out.
    pub(crate) fn riemann_heading(&self, from: Vec2, to: Vec2) -> Option<f64> {
        let way = join(&self.field(), from, to)?.way();
        Some(way.y.atan2(way.x))
    }

    pub(crate) fn riemann_curve_defined(&self, id: ObjectId) -> bool {
        let solved = self.riemann_solution();
        solved.lines.contains_key(&id) || solved.circles.contains_key(&id)
    }

    pub(crate) fn riemann_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let solved = self.riemann_solution();
        match &object.kind {
            kind if !Self::riemann_kind_supported(kind) => false,
            kind if kind.is_straight() => solved.lines.contains_key(&id),
            kind if kind.is_circle() => solved.circles.contains_key(&id),
            kind if kind.is_point() => solved.points.contains_key(&id),
            ObjectKind::Polygon { .. } => solved.polygons.contains_key(&id),
            ObjectKind::Angle { .. } => solved.angles.contains_key(&id),
            ObjectKind::Beam { .. } => solved.beams.contains_key(&id),
            _ => true,
        }
    }

    pub(crate) fn riemann_meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        self.riemann_solution().meetings(first, second)
    }

    pub(crate) fn riemann_curves_meet(&self, first: ObjectId, second: ObjectId, index: u8) -> bool {
        usize::from(index) < self.riemann_solution().meetings(first, second).len()
    }

    /// The parameter of the point of `curve` nearest to `near` in the drawing.
    pub(crate) fn riemann_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let solved = self.riemann_solution();
        if let Some(l) = solved.lines.get(&curve) {
            return Some(l.nearest(&solved.field, near) / l.unit);
        }
        let c = solved.circles.get(&curve)?;
        let mut best = (f64::INFINITY, 0.0);
        for w in c.parts.iter().flat_map(|p| p.windows(2)) {
            let d = w[1].end.at - w[0].end.at;
            let near = solved.field.close(near, w[0].end.at);
            let t = (dot(near - w[0].end.at, d) / dot(d, d)).clamp(0.0, 1.0);
            let off = (w[0].end.at + d * t).distance(near);
            if off < best.0 {
                best = (off, w[0].turn + (w[1].turn - w[0].turn) * t);
            }
        }
        Some(best.1)
    }

    pub(crate) fn riemann_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let solved = self.riemann_solution();
        if let Some(l) = solved.lines.get(&id) {
            return Some(((l.min / l.unit).max(-10.0), (l.max / l.unit).min(10.0)));
        }
        solved.circles.contains_key(&id).then_some((-PI, PI))
    }

    /// Every line, circle, polygon, fan and ring of a hole as a polyline `(id, [x0, y0, ...])`, with NaN between its pieces.
    pub fn riemann_curves(
        &self,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        let solved = self.riemann_solution();
        let glue = solved.field.glue();
        let way = |n: &Node| (n.at, n.way);
        let mut rings: HashMap<ObjectId, Vec<f64>> = self
            .riemann_holes()
            .into_iter()
            .filter(|(_, hole)| hole.len() > 3)
            .map(|(id, hole)| (id, [&hole[3..], &hole[3..5]].concat()))
            .collect();
        self.objects
            .iter()
            .filter_map(|object| {
                if let Some(ring) = rings.remove(&object.id) {
                    return Some((object.id, ring));
                }
                let mut out = Vec::new();
                let mut piece = |curve: &mut dyn Iterator<Item = (Vec2, Vec2)>| {
                    if !out.is_empty() {
                        out.extend([f64::NAN, f64::NAN]);
                    }
                    smooth(curve, pixels_per_unit, tolerance_px, &mut out);
                };
                if let Some(l) = solved.lines.get(&object.id) {
                    piece(&mut l.nodes.iter().map(way));
                } else if let Some(c) = solved.circles.get(&object.id) {
                    for part in &c.parts {
                        piece(&mut part.iter().map(|f| (f.end.at, left(f.end.way))));
                    }
                } else if let Some(rays) = solved.beams.get(&object.id) {
                    for ray in rays {
                        piece(&mut ray.iter().map(way));
                    }
                } else {
                    for (i, side) in solved.polygons.get(&object.id)?.iter().enumerate() {
                        let mut run = Vec::new();
                        smooth(
                            side.nodes.iter().map(way),
                            pixels_per_unit,
                            tolerance_px,
                            &mut run,
                        );
                        // A side begins where the last one ended.
                        out.extend_from_slice(if i == 0 { &run } else { &run[2..] });
                    }
                }
                if let Some(glue) = glue {
                    let sides = solved.polygons.get(&object.id);
                    out = match sides.and_then(|sides| outline(sides)) {
                        Some(sides) => glue.region(&corners(&sides, pixels_per_unit, tolerance_px)),
                        None => glue.brought_back(&out),
                    };
                    // A line that goes round for ever has no end to show where it is no longer followed.
                    let loose = match object.kind {
                        ObjectKind::Line { .. } | ObjectKind::Perpendicular { .. } => [true; 2],
                        ObjectKind::Ray { .. } => [false, true],
                        _ => [false; 2],
                    };
                    if loose[1] {
                        out = fading_ends(&out, loose, glue.width * 0.5);
                    }
                }
                Some((object.id, out))
            })
            .collect()
    }

    /// Where each hole is and the line round which light circles it for ever: `[x, y, mass, x0, y0, ...]`.
    pub fn riemann_holes(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let field = self.field();
        let mut place = 0;
        self.objects
            .iter()
            .filter_map(|object| {
                let ObjectKind::Hole { mass, .. } = object.kind else {
                    return None;
                };
                if mass <= 0.0 {
                    return None;
                }
                let at = field.holes.get(place)?.0;
                let ring = field.ring(place);
                place += 1;
                let mut out = vec![at.x, at.y, mass];
                out.extend(ring.into_iter().flatten().flat_map(|p| [p.x, p.y]));
                Some((object.id, out))
            })
            .collect()
    }

    /// How far each segment, line and ray goes round each hole between its two points, in radians, and on the ring how
    /// far round that and round its tube. When a point moves these change gradually, but by a whole turn when the
    /// shortest way goes over to the other side.
    pub fn riemann_sides(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let solved = self.riemann_solution();
        if let Some(glue) = solved.field.glue() {
            let gone = |nodes: &[Node]| {
                let by = nodes[nodes.len() - 1].at - nodes[0].at;
                [TAU * by.x / glue.width, TAU * by.y / glue.height]
            };
            return self
                .objects
                .iter()
                .filter_map(|object| {
                    if let Some(sides) = solved.polygons.get(&object.id) {
                        let all = sides.iter().flat_map(|j| gone(&j.nodes)).collect();
                        return Some((object.id, all));
                    }
                    let l = solved.lines.get(&object.id)?;
                    let first = l.nodes.partition_point(|n| n.s < 0.0);
                    let last = l.nodes.partition_point(|n| n.s <= l.unit);
                    Some((object.id, gone(&l.nodes[first..last]).to_vec()))
                })
                .collect();
        }
        let round = |nodes: &[Node], h: Vec2| -> f64 {
            nodes
                .windows(2)
                .map(|w| {
                    let (p, q) = (w[0].at - h, w[1].at - h);
                    cross(p, q).atan2(dot(p, q))
                })
                .sum()
        };
        let holes = &solved.field.holes;
        self.objects
            .iter()
            .filter_map(|object| {
                if let Some(sides) = solved.polygons.get(&object.id) {
                    let all = sides
                        .iter()
                        .flat_map(|j| holes.iter().map(|(h, _)| round(&j.nodes, *h)));
                    return Some((object.id, all.collect()));
                }
                let l = solved.lines.get(&object.id)?;
                let first = l.nodes.partition_point(|n| n.s < 0.0);
                let last = l.nodes.partition_point(|n| n.s <= l.unit);
                let part = &l.nodes[first..last];
                Some((
                    object.id,
                    holes.iter().map(|(h, _)| round(part, *h)).collect(),
                ))
            })
            .collect()
    }

    /// Rays of light that were side by side far away, some from the left and some from below, as far as they are in
    /// view: the grid of the plane. Among cosmic strings it is light that comes from the left and from below, still side by
    /// side. Each is a polyline with a NaN point
    /// before each line, whose second number is 1 for every other one: those fade as they come close together.
    /// A surface has the net it has in space instead.
    pub fn riemann_grid(&self, min: Vec2, max: Vec2, step: f64, pixels_per_unit: f64) -> Vec<f64> {
        let field = self.field();
        let mut out = Vec::new();
        if !(step > 0.0 && min.is_valid() && max.is_valid()) {
            return out;
        }
        if let Some(surface) = self.geometry.surface {
            for line in surface.net(Some((min, max, step))) {
                out.extend([f64::NAN, 0.0]);
                out.extend(line.iter().flat_map(|p| [p.x, p.y]));
            }
            return out;
        }
        let mass: f64 = field.holes.iter().map(|h| h.1).sum();
        let centre = field
            .holes
            .iter()
            .fold(Vec2::ZERO, |c, (h, m)| c + *h * (m / mass));
        for upright in [false, true] {
            let turn = |p: Vec2| if upright { Vec2::new(p.y, p.x) } else { p };
            let (lo, hi, mut at) = (turn(min), turn(max), turn(centre));
            let ahead = turn(Vec2::new(1.0, 0.0));
            // Light bends towards the holes, so rays from outside the view come into it.
            let mut more = (4.0 * mass).min(hi.y - lo.y);
            if self.geometry.strings {
                let places = field.holes.iter().map(|(h, _)| turn(*h).x);
                at.x = places.fold(0.0, f64::min) - 1.0;
                more = (PI * mass * (hi.x - at.x).max(0.0)).min(1.5 * (hi.y - lo.y));
            }
            let first = ((lo.y - more) / step).ceil() as i64;
            let last = ((hi.y + more) / step).floor() as i64;
            if last - first > 400 {
                return out;
            }
            for k in first..=last {
                let y = k as f64 * step;
                let mut nodes: Vec<Node> = Vec::new();
                for way in [-1.0, 1.0] {
                    let from = turn(Vec2::new(at.x, y));
                    if !field.holds(from) {
                        continue;
                    }
                    let along = if self.geometry.strings {
                        field.wave(from, ahead)
                    } else {
                        ahead
                    };
                    // Among strings a ray goes on bending in the drawing, so it is followed only until it has left the
                    // view: far from them all, a step is longer there than it measures.
                    let far = if self.geometry.strings {
                        2.0 * (min.distance(max) + from.distance((min + max) * 0.5))
                    } else {
                        f64::INFINITY
                    };
                    let side = field.trace(from, along * way, far, true);
                    if way < 0.0 {
                        nodes.extend(side.iter().rev().map(|n| Node {
                            way: n.way * -1.0,
                            ..*n
                        }));
                    } else {
                        nodes.extend(side.iter().skip(1));
                    }
                }
                out.extend([f64::NAN, f64::from(u8::from(k % 2 != 0))]);
                smooth(
                    nodes.iter().map(|n| (n.at, n.way)),
                    pixels_per_unit,
                    0.5,
                    &mut out,
                );
            }
        }
        out
    }

    pub(crate) fn riemann_factor(&self, at: Vec2) -> f64 {
        self.field().factor(at)
    }

    /// The outline of a polygon in the plane, or none where it has a hole in it.
    pub(crate) fn riemann_outline(&self, polygon: ObjectId, pixels_per_unit: f64) -> Vec<Vec2> {
        let solved = self.riemann_solution();
        let Some(sides) = solved.polygons.get(&polygon).and_then(|s| outline(s)) else {
            return Vec::new();
        };
        let edges: Vec<[(Vec2, Vec2); 2]> = sides
            .iter()
            .flat_map(|side| side.windows(2))
            .map(|w| [(w[0].at, w[0].way), (w[1].at, w[1].way)])
            .collect();
        if solved.field.area(&edges).is_none() {
            return Vec::new();
        }
        corners(&sides, pixels_per_unit, 1.0)
    }

    /// The Gaussian curvature at places of the plane, from -1 to 1: as a part of the strongest there is on the surface, or
    /// of what a single hole has on its ring.
    pub fn riemann_tints(&self, places: &[Vec2]) -> Vec<f64> {
        let field = self.field();
        let most = field.strongest();
        places
            .iter()
            .map(|p| {
                let k = field.curvature(*p) / most;
                if k.is_finite() {
                    k.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// The curvature over a view, row by row from its lower left corner, for a picture of it in colours.
    pub fn riemann_tint(&self, min: Vec2, max: Vec2, columns: usize, rows: usize) -> Vec<f64> {
        let at = |i: usize, n: usize| (i as f64 + 0.5) / n as f64;
        let places: Vec<Vec2> = (0..rows)
            .flat_map(|j| (0..columns).map(move |i| (i, j)))
            .map(|(i, j)| {
                Vec2::new(
                    min.x + (max.x - min.x) * at(i, columns),
                    min.y + (max.y - min.y) * at(j, rows),
                )
            })
            .collect();
        self.riemann_tints(&places)
    }

    /// How long the way round a polygon is.
    pub(crate) fn riemann_round(&self, polygon: ObjectId) -> Option<f64> {
        let solved = self.riemann_solution();
        Some(
            solved
                .polygons
                .get(&polygon)?
                .iter()
                .map(|j| j.length)
                .sum(),
        )
    }

    /// The sides of a polygon for an arrow to be carried along, with by how much they turn in the drawing, and whether they
    /// go round clockwise.
    pub(crate) fn riemann_ways(&self, polygon: ObjectId) -> Option<(Sides, (f64, bool))> {
        let solved = self.riemann_solution();
        let (field, sides) = (&solved.field, solved.polygons.get(&polygon)?);
        let runs = outline(sides)?;
        let turn = runs
            .iter()
            .flat_map(|run| run.windows(2))
            .map(|w| turn_between(w[0].way, w[1].way))
            .sum();
        let round: f64 = runs
            .iter()
            .flat_map(|run| run.windows(2))
            .map(|w| w[0].at.x * w[1].at.y - w[0].at.y * w[1].at.x)
            .sum();
        let lengths: Vec<f64> = sides.iter().map(|j| j.length).collect();
        let ways = spread(&lengths, |side, s| {
            let node = field.along(&sides[side].nodes, s);
            (field.wrap(node.at), node.way)
        });
        Some((ways, (turn, round < 0.0)))
    }

    pub(crate) fn riemann_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let solved = self.riemann_solution();
        self.objects
            .iter()
            .filter_map(|o| {
                let (vertex, from, sweep) = *solved.angles.get(&o.id)?;
                Some((o.id, vertex, from, sweep, sweep))
            })
            .collect()
    }

    /// A new hole at a free point, or at `at`, which is as yet without a mass: that is given next, so that the plane
    /// is seen to bend.
    pub(crate) fn with_new_hole(
        &self,
        center: Option<ObjectId>,
        at: Vec2,
    ) -> Result<(Self, ObjectId), GeometryError> {
        let mut out = self.clone();
        let center = match center {
            Some(center) => center,
            None => out.add_point(at)?,
        };
        let id = out.add_hole(center, 0.0)?;
        Ok((out, id))
    }

    /// The segment, ray or line from `a` through `b`, or the circle about `a` through `b`, before it is made.
    pub fn riemann_preview(&self, a: Vec2, b: Vec2, kind: &str, pixels_per_unit: f64) -> Vec<f64> {
        let field = self.field();
        let mut out = Vec::new();
        let Some(j) = join(&field, a, b) else {
            return out;
        };
        if kind != "circle" {
            let whole = (kind != "segment").then(|| extended(&field, &j.nodes, j.length));
            let nodes = whole.as_ref().map_or(&j.nodes, |l| &l.nodes);
            let from = if kind == "ray" {
                0.0
            } else {
                f64::NEG_INFINITY
            };
            smooth(
                nodes.iter().filter(|n| n.s >= from).map(|n| (n.at, n.way)),
                pixels_per_unit,
                0.25,
                &mut out,
            );
            return match field.glue() {
                Some(glue) => glue.brought_back(&out),
                None => out,
            };
        }
        for part in Circle::new(&field, a, j.length)
            .into_iter()
            .flat_map(|c| c.parts)
        {
            if !out.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            let ends = part.iter().map(|f| (f.end.at, left(f.end.way)));
            smooth(ends, pixels_per_unit, 0.25, &mut out);
        }
        match field.glue() {
            Some(glue) => glue.brought_back(&out),
            None => out,
        }
    }

    pub(crate) fn riemann_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let solved = self.riemann_solution();
        let field = &solved.field;
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        self.objects
            .iter()
            .filter_map(|object| {
                let ObjectKind::Measure { quantity, targets } = &object.kind else {
                    return None;
                };
                let target = targets[0];
                let between = |a: &ObjectId, b: &ObjectId| {
                    join(field, *solved.points.get(a)?, *solved.points.get(b)?)
                };
                let circle = solved.circles.get(&target);
                let sides = solved.polygons.get(&target);
                let line = match (quantity, self.get(target).map(|o| &o.kind)) {
                    (Quantity::Distance, _) => targets.get(1).and_then(|b| between(&target, b)),
                    (Quantity::Length, Some(ObjectKind::Segment { start, end })) => {
                        between(start, end)
                    }
                    _ => None,
                };
                let dimension = line
                    .as_ref()
                    .and_then(|j| beside(field, j, offset, pixels_per_unit))
                    .map(|d| match field.glue() {
                        Some(glue) => glue.dimension(&d),
                        None => d,
                    });
                let value = match quantity {
                    Quantity::Distance => line.map(|j| j.length),
                    Quantity::Length => line
                        .map(|j| j.length)
                        .or_else(|| circle.map(|c| c.length(field))),
                    Quantity::Radius => circle.map(|c| c.radius),
                    Quantity::Perimeter => sides.map(|s| s.iter().map(|j| j.length).sum()),
                    Quantity::Area => match (circle, sides) {
                        (Some(c), _) => c.area(field),
                        (_, Some(sides)) => {
                            let sides = outline(sides)?;
                            let edges: Vec<[(Vec2, Vec2); 2]> = sides
                                .iter()
                                .flat_map(|side| side.windows(2))
                                .map(|w| [(w[0].at, w[0].way), (w[1].at, w[1].way)])
                                .collect();
                            field.area(&edges)
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let middle = |sides: &Vec<Rc<Join>>| {
                    let runs = outline(sides).unwrap_or_default();
                    let sum = runs.iter().fold(Vec2::ZERO, |s, run| s + run[0].at);
                    field.wrap(sum * (1.0 / sides.len() as f64))
                };
                let anchor = dimension
                    .as_ref()
                    .map(|d| d.middle)
                    .or(circle.map(|c| c.center))
                    .or(sides.map(middle));
                Some(Measurement {
                    id: object.id,
                    value,
                    anchor: anchor.unwrap_or(Vec2::ZERO),
                    dimension,
                })
            })
            .collect()
    }
}

/// A dimension line beside a segment, as far from it in the drawing everywhere.
fn beside(field: &Field, j: &Join, offset: f64, pixels: f64) -> Option<Dimension> {
    let middle = field.along(&j.nodes, j.length * 0.5);
    let normal = left(middle.way);
    let side = if lower_side(Vec2::ZERO, normal) {
        offset
    } else {
        -offset
    };
    let off = |n: &Node, by: f64| n.at + left(n.way) * (side * by);
    let mut flat = Vec::new();
    smooth(
        j.nodes.iter().map(|n| (off(n, 1.0), n.way)),
        pixels,
        0.25,
        &mut flat,
    );
    let foot = |n: &Node| vec![n.at, off(n, 1.15)];
    Some(Dimension {
        line: flat.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect(),
        feet: [foot(&j.nodes[0]), foot(j.nodes.last()?)],
        middle: off(&middle, 1.0),
    })
}

/// How many steps an endless line fades in.
const FADE_STEPS: f64 = 10.0;

/// A curve whose loose ends fade out over the length `over`: before each stretch of another strength stands a NaN whose
/// second number is that strength, from 0 to 1, with a minus sign.
fn fading_ends(curve: &[f64], loose: [bool; 2], over: f64) -> Vec<f64> {
    let points: Vec<Vec2> = curve.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
    let step = |a: Vec2, b: Vec2| {
        if a.x.is_nan() || b.x.is_nan() {
            0.0
        } else {
            a.distance(b)
        }
    };
    let total: f64 = points.windows(2).map(|w| step(w[0], w[1])).sum();
    let mut out: Vec<f64> = curve[..2].to_vec();
    let (mut gone, mut strength) = (0.0, 1.0);
    for w in points.windows(2) {
        let length = step(w[0], w[1]);
        if length == 0.0 {
            out.extend([w[1].x, w[1].y]);
            continue;
        }
        let fading = |at: f64| (loose[0] && at < over) || (loose[1] && total - at < over);
        let n = if fading(gone) || fading(gone + length) {
            (length / over * FADE_STEPS).ceil()
        } else {
            1.0
        };
        for k in 0..n as usize {
            let at = gone + length * (k as f64 + 0.5) / n;
            let near = |loose: bool, end: f64| if loose { end / over } else { 1.0 };
            let part = near(loose[0], at).min(near(loose[1], total - at)).min(1.0);
            let level = (part * FADE_STEPS).ceil() / FADE_STEPS;
            let place = |k: usize| w[0] + (w[1] - w[0]) * (k as f64 / n);
            if level != strength {
                strength = level;
                let from = place(k);
                out.extend([f64::NAN, -level, from.x, from.y]);
            }
            let to = place(k + 1);
            out.extend([to.x, to.y]);
        }
        gone += length;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn with_holes(holes: &[(f64, f64, f64)]) -> (Construction, Vec<ObjectId>) {
        let mut c = Construction::new_riemannian();
        let ids = holes
            .iter()
            .map(|(x, y, m)| {
                let at = point(&mut c, *x, *y);
                c.add_hole(at, *m).unwrap()
            })
            .collect();
        (c, ids)
    }

    fn value(c: &Construction, id: ObjectId) -> Option<f64> {
        c.measurements(50.0).into_iter().find(|m| m.id == id)?.value
    }

    #[test]
    fn without_a_hole_everything_is_as_euclid_has_it() {
        let mut flat = Construction::new();
        let (mut c, _) = with_holes(&[]);
        let mut both = |make: &dyn Fn(&mut Construction) -> ObjectId| {
            let (a, b) = (make(&mut flat), make(&mut c));
            assert_eq!(a, b);
            a
        };
        let a = both(&|c| point(c, 0.0, 0.0));
        let b = both(&|c| point(c, 4.0, 1.0));
        let p = both(&|c| point(c, 1.0, 3.0));
        let ab = both(&|c| c.add_segment(a, b).unwrap());
        let circle = both(&|c| c.add_circle(a, p).unwrap());
        let polygon = both(&|c| c.add_polygon(&[a, b, p]).unwrap());
        let foot = both(&|c| c.add_perpendicular(p, ab).unwrap());
        both(&|c| c.add_midpoint(a, p).unwrap());
        both(&|c| c.add_intersection(foot, ab, 0).unwrap());
        let whole = both(&|c| c.add_line(a, b).unwrap());
        both(&|c| c.add_intersection(whole, circle, 1).unwrap());
        let measures = [
            both(&|c| c.add_measure(Quantity::Length, vec![ab]).unwrap()),
            both(&|c| c.add_measure(Quantity::Length, vec![circle]).unwrap()),
            both(&|c| c.add_measure(Quantity::Area, vec![circle]).unwrap()),
            both(&|c| c.add_measure(Quantity::Area, vec![polygon]).unwrap()),
            both(&|c| c.add_measure(Quantity::Perimeter, vec![polygon]).unwrap()),
        ];
        for (id, at) in flat.positions() {
            assert!(c.positions()[&id].distance(at) < 1e-6, "{id:?}");
        }
        for id in measures {
            let (want, got) = (value(&flat, id).unwrap(), value(&c, id).unwrap());
            assert!((got / want - 1.0).abs() < 1e-5, "{id:?} {want} {got}");
        }
    }

    #[test]
    fn a_circle_round_a_hole_leaves_out_what_light_reached_before() {
        let (mut c, _) = with_holes(&[(0.0, 0.0, 0.5)]);
        let a = point(&mut c, -2.0, 0.0);
        let b = point(&mut c, 3.0, 3.0);
        let circle = c.add_circle(a, b).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        let r = value(&c, radius).unwrap();
        let far = c.riemann_distance(Vec2::new(-2.0, 0.0), Vec2::new(3.0, 3.0));
        assert!((r - far.unwrap()).abs() < 1e-9);
        let curves = c.riemann_curves(50.0, 0.25);
        let run = &curves.iter().find(|(id, _)| *id == circle).unwrap().1;
        // The part round the hole is apart from the rest, and all of it is at the same distance.
        assert!(run.iter().any(|x| x.is_nan()));
        for p in run.chunks(2).step_by(7).filter(|p| p[0].is_finite()) {
            let d = c
                .riemann_distance(Vec2::new(-2.0, 0.0), Vec2::new(p[0], p[1]))
                .unwrap();
            assert!((d / r - 1.0).abs() < 2e-3, "{p:?} {d} {r}");
        }
        // It grows by its length, as much on the far side of the hole as on this one.
        let wider = point(&mut c, 3.0, 4.0);
        let wider = c.add_circle(a, wider).unwrap();
        let [(r1, l1, a1), (r2, l2, a2)] = [circle, wider]
            .map(|circle| {
                [Quantity::Radius, Quantity::Length, Quantity::Area].map(|what| {
                    let id = c.add_measure(what, vec![circle]).unwrap();
                    value(&c, id).unwrap()
                })
            })
            .map(|[r, l, a]| (r, l, a));
        let grown = (a2 - a1) / (r2 - r1);
        assert!(
            (grown / ((l1 + l2) * 0.5) - 1.0).abs() < 1e-2,
            "{grown} {l1} {l2}"
        );
    }

    #[test]
    fn a_circle_beside_a_neck_or_on_a_wheel_has_points_all_round() {
        for (kind, outline, middle, radius) in [
            (SurfaceKind::Wormhole, None, Vec2::new(2.1, 1.1), 1.3),
            (SurfaceKind::Wheel, Some("vase"), Vec2::new(1.2, 0.8), 1.5),
        ] {
            let config = crate::geometry::SurfaceConfig {
                kind,
                size: 1.0,
                outline: outline.and_then(crate::wheel::outline).unwrap_or_default(),
            };
            let mut c = Construction::new();
            crate::History::default()
                .enter_surface(&mut c, Some(config), false, true)
                .unwrap();
            let center = c.add_point(middle).unwrap();
            let rim = c.add_point(middle + Vec2::new(radius, 0.0)).unwrap();
            let circle = c.add_circle(center, rim).unwrap();
            for i in 0..24 {
                let way = turned(Vec2::new(radius, 0.0), TAU * f64::from(i) / 24.0);
                let on = c.add_point_on(circle, middle + way);
                assert!(on.is_ok(), "{kind:?} {i}");
            }
        }
    }

    #[test]
    fn a_perpendicular_a_midpoint_and_a_point_on_a_curve_are_where_they_should_be() {
        let (mut c, _) = with_holes(&[(0.0, 0.0, 0.8), (3.0, 1.0, 0.3)]);
        let a = point(&mut c, -4.0, 1.0);
        let b = point(&mut c, 4.0, 2.0);
        let p = point(&mut c, 1.0, 4.0);
        let ab = c.add_line(a, b).unwrap();
        let h = c.add_perpendicular(p, ab).unwrap();
        let foot = c.add_intersection(ab, h, 0).unwrap();
        let m = c.add_midpoint(a, b).unwrap();
        let on = c.add_point_on(ab, Vec2::new(-1.0, 2.0)).unwrap();
        let q = c.positions();
        let d = |x: ObjectId, y: ObjectId| c.riemann_distance(q[&x], q[&y]).unwrap();
        assert!((d(a, m) - d(m, b)).abs() < 1e-8);
        assert!((d(a, m) + d(m, b) - d(a, b)).abs() < 1e-8);
        assert!((d(a, on) + d(on, b) - d(a, b)).abs() < 1e-7);
        assert!(d(p, foot) < d(p, on) && d(p, foot) < d(p, m));
        let angle = {
            let id = c.add_angle(a, foot, p).unwrap();
            let all = c.riemann_angles();
            all.iter().find(|x| x.0 == id).unwrap().3
        };
        let right = (angle - PI / 2.0).abs().min((angle - 1.5 * PI).abs());
        assert!(right < 1e-6, "{angle}");
    }

    #[test]
    fn lengths_and_radii_that_are_given_are_kept_and_the_foot_comes_first() {
        let (mut c, _) = with_holes(&[(0.0, 0.0, 0.8), (3.0, 1.0, 0.3)]);
        let a = point(&mut c, -4.0, 1.0);
        let end = c.add_offset(a, 5.0, 60.0).unwrap();
        let circle = c.add_circle_radius(a, 5.0).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        assert_eq!(value(&c, radius), Some(5.0));
        let far = |c: &Construction, x: ObjectId| {
            let p = c.positions();
            c.riemann_distance(p[&a], p[&x]).unwrap()
        };
        assert!((far(&c, end) - 5.0).abs() < 1e-7);
        c.move_point(end, Vec2::new(-1.0, 3.0)).unwrap();
        assert!((far(&c, end) - 5.0).abs() < 1e-7);
        // It stands on the way to where it was dragged.
        let (p, to) = (c.positions(), Vec2::new(-1.0, 3.0));
        let d = |x: Vec2, y: Vec2| c.riemann_distance(x, y).unwrap();
        assert!((d(p[&a], p[&end]) + d(p[&end], to) - d(p[&a], to)).abs() < 1e-6);

        // A line that meets its perpendicular again behind the holes still gives the foot first.
        let b = point(&mut c, 4.0, 2.0);
        let line = c.add_line(a, b).unwrap();
        for (x, y) in [(1.0, 4.0), (-3.0, -2.0), (0.5, -1.5), (5.0, 0.0)] {
            let q = point(&mut c, x, y);
            let drop = c.add_perpendicular(q, line).unwrap();
            let foot = c.add_intersection(drop, line, 0).unwrap();
            let p = c.positions();
            let near = c.riemann_distance(p[&q], p[&foot]).unwrap();
            for t in -20..=20 {
                let on = c
                    .add_point_on(line, Vec2::new(f64::from(t) * 0.3, 1.5))
                    .unwrap();
                let on = c.positions()[&on];
                assert!(near <= c.riemann_distance(p[&q], on).unwrap() + 1e-7);
            }
        }
    }

    #[test]
    fn curves_meet_as_often_as_they_cross() {
        let (mut c, _) = with_holes(&[(0.0, 0.0, 1.0)]);
        let a = point(&mut c, -6.0, 1.0);
        let b = point(&mut c, -5.0, 1.0);
        let p = point(&mut c, -6.0, -1.0);
        let q = point(&mut c, -5.0, -1.0);
        let (top, bottom) = (c.add_line(a, b).unwrap(), c.add_line(p, q).unwrap());
        // Two rays that were side by side meet behind the hole, on its axis.
        let behind = c
            .add_intersection_near(top, bottom, Vec2::new(5.0, 0.0))
            .unwrap();
        let at = c.positions()[&behind];
        assert!(at.y.abs() < 1e-6, "{at:?}");
        let circle = c.add_circle(a, b).unwrap();
        let n = c.riemann_meetings(top, circle).len();
        assert_eq!(n, 2);
        assert_eq!(
            c.add_intersection(top, circle, 7),
            Err(GeometryError::NoIntersection)
        );
    }

    #[test]
    fn the_shortest_way_changes_sides_by_a_whole_turn() {
        let (mut c, _) = with_holes(&[(0.0, 0.0, 0.6)]);
        let a = point(&mut c, -3.0, 0.0);
        let b = point(&mut c, 3.0, 0.4);
        let s = c.add_segment(a, b).unwrap();
        let round = |c: &Construction| c.riemann_sides()[0].1[0];
        let above = round(&c);
        c.move_point(b, Vec2::new(3.0, -0.4)).unwrap();
        let below = round(&c);
        assert!(((above - below).abs() - TAU).abs() < 0.3, "{above} {below}");
        assert_eq!(c.riemann_sides()[0].0, s);
    }

    #[test]
    fn holes_are_checked_when_made_and_when_read() {
        let (mut c, ids) = with_holes(&[(0.0, 0.0, 1.0)]);
        let ObjectKind::Hole { center, .. } = c.get(ids[0]).unwrap().kind else {
            panic!()
        };
        assert!(c.add_hole(center, 1.0).is_err());
        let a = point(&mut c, 1.0, 1.0);
        let b = point(&mut c, 2.0, 1.0);
        let m = c.add_midpoint(a, b).unwrap();
        assert!(c.add_hole(m, 1.0).is_err());
        for mass in [-1.0, f64::NAN, f64::INFINITY, MAX_MASS * 1.01] {
            assert!(c.clone().add_hole(a, mass).is_err());
        }
        let text = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&text).unwrap(), c);
        assert!(Construction::from_json(&text.replace("\"mass\": 1.0", "\"mass\": 99.0")).is_err());
        for i in 0..MAX_HOLES - 1 {
            let at = point(&mut c, i as f64, 5.0);
            c.add_hole(at, 0.1).unwrap();
        }
        assert!(c.add_hole(a, 0.1).is_err());
        assert!(Construction::new().add_hole(ObjectId(1), 1.0).is_err());
    }

    #[test]
    fn a_drag_of_the_mass_is_one_step_and_reaches_the_flat_plane() {
        let (mut c, ids) = with_holes(&[(0.0, 0.5, 1.0)]);
        let a = point(&mut c, -2.0, 0.0);
        let b = point(&mut c, 2.0, 0.0);
        let length = {
            let s = c.add_segment(a, b).unwrap();
            c.add_measure(Quantity::Length, vec![s]).unwrap()
        };
        let before = c.clone();
        let mut history = crate::History::default();
        for mass in [0.7, 0.3, 0.0] {
            history.set_masses(&mut c, &ids, mass).unwrap();
        }
        assert!((value(&c, length).unwrap() - 4.0).abs() < 1e-9);
        assert!(history.undo(&mut c));
        assert_eq!(c, before);
    }

    #[test]
    fn coming_among_the_holes_is_one_step_and_leaving_keeps_the_figure() {
        use crate::geometry::GeometryFamily::{Euclidean, Riemannian};
        let mut c = Construction::new();
        let a = point(&mut c, -2.0, 0.0);
        let b = point(&mut c, 2.0, 0.0);
        c.add_segment(a, b).unwrap();
        let flat = c.clone();
        let mut history = crate::History::default();
        history.switch_plane(&mut c, Riemannian, false).unwrap();
        let hole = history
            .place_hole(&mut c, None, Vec2::new(0.0, 0.3))
            .unwrap();
        for mass in [0.2, 0.6] {
            history.set_masses(&mut c, &[hole], mass).unwrap();
        }
        let bent = c.clone();
        assert_eq!(c.riemann_holes().len(), 1);
        assert!(history.undo(&mut c));
        assert_eq!(c, flat);
        assert!(history.redo(&mut c));
        assert_eq!(c, bent);
        // A second one is a step of its own.
        let other = history
            .place_hole(&mut c, None, Vec2::new(1.0, 2.0))
            .unwrap();
        history.set_masses(&mut c, &[other], 0.4).unwrap();
        assert!(history.undo(&mut c));
        assert_eq!(c, bent);
        let report = history.switch_plane(&mut c, Euclidean, false).unwrap();
        assert!(report.blockers.is_empty());
        assert_eq!(c.objects().len(), 4);
        // A fan of light has no meaning on the flat plane: it is named, and goes only when that is asked for.
        assert!(history.undo(&mut c));
        let fan = c.add_beam(a, b).unwrap();
        let report = history.switch_plane(&mut c, Euclidean, false).unwrap();
        assert_eq!(report.blockers.objects, vec![fan]);
        assert_eq!(c.geometry.family, Riemannian);
        let report = history.switch_plane(&mut c, Euclidean, true).unwrap();
        assert!(report.blockers.is_empty());
        assert_eq!(c.objects().len(), 4);
    }

    #[test]
    fn a_cosmic_string_is_a_step_of_its_own_and_leaves_with_its_plane() {
        use crate::geometry::GeometryFamily::Riemannian;
        let mut c = Construction::new();
        let a = point(&mut c, -2.0, 0.0);
        let b = point(&mut c, 2.0, 0.0);
        c.add_segment(a, b).unwrap();
        let mut history = crate::History::default();
        history.switch_plane(&mut c, Riemannian, false).unwrap();
        let hole = history
            .place_hole(&mut c, None, Vec2::new(0.0, 1.0))
            .unwrap();
        history.set_masses(&mut c, &[hole], 0.5).unwrap();
        // The two kinds do not stand in one plane.
        history.enter_surface(&mut c, None, true, false).unwrap();
        assert!(c.geometry.strings);
        assert!(!c
            .objects()
            .iter()
            .any(|o| matches!(o.kind, ObjectKind::Hole { .. })));
        let bare = c.clone();
        let strings: Vec<ObjectId> = [(0.0, 0.5), (3.0, 2.0), (-3.0, 2.0)]
            .iter()
            .map(|(x, y)| {
                let id = history.place_hole(&mut c, None, Vec2::new(*x, *y)).unwrap();
                history.set_masses(&mut c, &[id], 0.45).unwrap();
                id
            })
            .collect();
        // The last gets what the others leave, and nobody more than there is.
        let part =
            |c: &Construction, id| match c.objects().iter().find(|o| o.id == id).unwrap().kind {
                ObjectKind::Hole { mass, .. } => mass,
                _ => panic!(),
            };
        assert!((part(&c, strings[2]) - 0.05).abs() < 1e-12);
        history.set_masses(&mut c, &strings, 0.5).unwrap();
        assert!((part(&c, strings[0]) - MAX_DEFICITS / 3.0).abs() < 1e-12);
        c.validate().unwrap();
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.geometry, c.geometry);
        assert_eq!(again.objects, c.objects);
        // No ring of light goes round a string.
        assert!(c
            .riemann_curves(50.0, 0.25)
            .iter()
            .all(|(id, _)| !strings.contains(id)));
        while c != bare {
            assert!(history.undo(&mut c));
        }
        let kept = c.objects().len();
        history.enter_surface(&mut c, None, false, false).unwrap();
        assert!(!c.geometry.strings);
        assert_eq!(c.objects().len(), kept);
        // Neither is there a surface with strings.
        c.geometry.surface = Some(crate::geometry::SurfaceConfig {
            kind: SurfaceKind::Saddle,
            size: 0.5,
            outline: Default::default(),
        });
        c.geometry.strings = true;
        assert!(c.geometry.validate().is_err());
    }

    #[test]
    fn behind_a_string_a_thing_is_seen_twice_and_side_by_side_light_meets() {
        let mut c = Construction::new_riemannian();
        c.geometry.strings = true;
        let tip = point(&mut c, 0.0, 0.0);
        c.add_hole(tip, 0.1).unwrap();
        let field = c.field();
        let ahead = Vec2::new(1.0, 0.0);
        // Side by side before the string, one on either side of it: they cross behind it at the angle that is missing.
        let ends: Vec<_> = [-0.5, 0.5]
            .iter()
            .map(|y| {
                let from = Vec2::new(-6.0, *y);
                let nodes = field.trace(from, field.wave(from, ahead), 14.0, true);
                nodes[nodes.len() - 1]
            })
            .collect();
        assert!(ends[0].at.y > 0.0 && ends[1].at.y < 0.0, "{ends:?}");
    }

    #[test]
    fn a_third_meeting_can_be_saved_and_read_again() {
        // Light that goes round a hole and its mirror image meet again and again.
        let (mut c, _) = with_holes(&[(0.0, 0.0, 1.0)]);
        let third = (0..60).find_map(|k| {
            let [one, other] = [-1.0, 1.0].map(|side| {
                let from = point(&mut c, 6.0 * side, -5.0);
                let to = point(&mut c, 5.0 * side, -5.0 + 0.01 * f64::from(k));
                c.add_line(from, to).unwrap()
            });
            c.add_intersection(one, other, 2).ok()
        });
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert!(again.objects().iter().any(|o| Some(o.id) == third));
    }

    #[test]
    fn the_grid_and_the_rings_are_drawn() {
        let (c, _) = with_holes(&[(0.0, 0.0, 1.0), (4.0, 0.0, 0.5)]);
        let grid = c.riemann_grid(Vec2::new(-6.0, -4.0), Vec2::new(6.0, 4.0), 1.0, 60.0);
        assert!(grid.len() > 1000 && grid.len() < 60_000, "{}", grid.len());
        for (_, ring) in c.riemann_holes() {
            assert_eq!(ring.len(), 3 + 72 * 2);
        }
        let svg = c.to_svg().unwrap();
        assert_eq!(svg.matches("<polygon").count(), 2);
    }
}
