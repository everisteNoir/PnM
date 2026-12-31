//! How a sheet of paper folds when all its creases are folded at once.
//!
//! Every crease strives for its angle, the faces strive to stay flat, and the paper lets itself be stretched only a very
//! little: the sheet comes to rest where the strain of all of them together is least. That is the bar-and-hinge model of
//! Origami Simulator by Amanda Ghassaei, Erik Demaine and Neil Gershenfeld (MIT licence), written anew. There the strain is
//! worked off in time on a graphics card; here each place of rest is found from the one before it by the Levenberg–Marquardt
//! method, so that the same crease pattern always folds in the same way.
//!
//! The state in which all is folded flat is not simulated: each face is put there by the reflections in the creases between
//! it and the face that lies still. Creases that stop short of half a turn wait for it where they can: when all else has
//! closed, what lies beyond them turns as a whole. Where the paper does not close without them they are folded with the rest.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use crate::layers::OnSheet;
use crate::origami::Sheet;
use crate::pattern::{FoldWay, Pattern};
use crate::space::Vec3;
use crate::sparse::{Normal, Row};
use crate::{cross, dot, Construction, Vec2, PARAMETER_TOLERANCE};

/// In how many steps the sheet is folded, from flat to flat.
const STEPS: usize = 60;
/// How much more the paper resists being stretched than being folded.
const BAR: f64 = 100.0;
/// How much more a face resists being bent.
const FACE: f64 = 1.5;
/// The least damping, which only holds the sheet as a whole in its place.
const DAMPING: f64 = 1.0e-5;
/// The share of the way at which reverse folds begin.
const REVERSE: f64 = 0.6;
/// The share of the way at which all else has closed when creases that stop short of half a turn wait for it.
const CLOSED: f64 = 0.8;
/// How often a place of rest is improved at most, and how small a step, as a share of the sheet, is none.
const TURNS: usize = 12;
const REST: f64 = 1.0e-7;
/// Of the corners of a round sheet between two creases, every so many are kept.
const ROUND_EVERY: usize = 8;

/// A flat piece of a face.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Triangle {
    at: [usize; 3],
    face: usize,
}

/// Two triangles that turn about the side they share.
struct Hinge {
    /// The ends of the side, the corner on its left and the one on its right.
    at: [usize; 4],
    /// The triangles on its left and on its right.
    sides: [usize; 2],
    /// Where it strives: half a turn as a valley (1) or as a mountain (-1), less of it, or to stay flat (0).
    way: f64,
    /// The same before the reverse folds are made.
    first: f64,
    /// Where it turns to once all else has closed.
    after: f64,
    /// The root of its stiffness.
    pull: f64,
}

/// A motion of space that keeps all distances: `p -> at + x p.x + y p.y + z p.z`.
#[derive(Debug, Clone, Copy)]
struct Motion {
    at: Vec3,
    axes: [Vec3; 3],
}

impl Motion {
    const STILL: Self = Self {
        at: Vec3::new(0.0, 0.0, 0.0),
        axes: [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ],
    };

    /// The turn by `angle` about the way from `p` to `q`, anticlockwise when it comes towards the eye.
    fn about(p: Vec3, q: Vec3, angle: f64) -> Option<Self> {
        let along = q.sub(p).normalized()?;
        let (sin, cos) = angle.sin_cos();
        let axes = Self::STILL.axes.map(|v| {
            let own = along.scale(v.dot(along) * (1.0 - cos));
            own.add(v.scale(cos)).add(along.cross(v).scale(sin))
        });
        let turn = Self {
            axes,
            ..Self::STILL
        };
        Some(Self {
            at: p.sub(turn.go(p)),
            ..turn
        })
    }

    fn turned(&self, v: Vec3) -> Vec3 {
        let [x, y, z] = self.axes;
        x.scale(v.x).add(y.scale(v.y)).add(z.scale(v.z))
    }

    fn go(&self, p: Vec3) -> Vec3 {
        self.at.add(self.turned(p))
    }

    /// First `other`, then this one.
    fn after(&self, other: &Self) -> Self {
        Self {
            at: self.go(other.at),
            axes: other.axes.map(|v| self.turned(v)),
        }
    }
}

/// The strain at one place: what each bar and hinge contributes, how that changes, and how far the hinges are folded.
struct Strain {
    rows: Vec<Row>,
    left: Vec<f64>,
    turns: Vec<f64>,
}

impl Strain {
    fn cost(&self) -> f64 {
        self.left.iter().map(|r| r * r).sum()
    }
}

/// Where the corners are in one step, and how far the hinges are folded there.
#[derive(Debug, Clone)]
struct Step {
    places: Vec<Vec3>,
    turns: Vec<f64>,
}

/// A crease pattern that is folded, step by step as far as was asked for.
pub struct Simulation {
    pattern: Rc<Pattern>,
    /// The drawing the pattern came of, and whether it has every crease, for none is folded.
    of: Option<(Construction, bool)>,
    /// The face that lies still.
    base: usize,
    /// The size of the sheet; the simulation takes it as 1.
    reach: f64,
    /// The corners of the pattern that are simulated, and their places on the sheet.
    corners: Vec<Vec2>,
    triangles: Vec<Triangle>,
    of_face: Vec<Vec<usize>>,
    bars: Vec<(usize, usize, f64)>,
    hinges: Vec<Hinge>,
    normal: Normal,
    /// The steps that are known, from the flat sheet on.
    steps: Vec<Option<Step>>,
    /// Those of a pattern of the same build whose corners were a little elsewhere: this one is folded much like it.
    likely: Vec<Option<Step>>,
    /// The state folded flat, if there is one.
    flat: Option<Vec<Vec3>>,
    /// Whether there are creases that stop short of half a turn, and whether they wait until all else has closed.
    short: bool,
    waits: bool,
    /// Where the corners of each face of the pattern are on the pieces.
    rings: Vec<Vec<Spot>>,
    /// The state that was asked for last, and what is drawn on the paper in every state.
    last: Option<Rc<Laid>>,
    drawn: Rc<RefCell<Option<Rc<OnSheet>>>>,
}

/// Where the paper has come to.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// The pieces of the faces: on the sheet, in space, and the number of the face.
    pub pieces: Vec<Piece>,
    pub pattern: Rc<Pattern>,
    /// The places of the corners of each face in space.
    pub rings: Vec<Vec<Vec3>>,
    /// The faces from the lowest to the highest, seen from above.
    pub order: Vec<usize>,
    /// How far each face is raised for the layers to be told apart, and where to.
    pub raise: Vec<Vec3>,
    /// How far the face that lies still is above the table, on which the lowest place of the paper lies.
    pub lift: f64,
    /// How far all is folded, 0 to 1.
    pub share: f64,
    /// The size of the sheet.
    pub reach: f64,
    /// What is drawn on the paper, once it was asked for.
    pub(crate) drawn: Rc<RefCell<Option<Rc<OnSheet>>>>,
}

/// A place of the sheet on one of the pieces it is cut into: the number of that piece, and the weights of its corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    piece: usize,
    weights: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub on: [Vec2; 3],
    pub at: [Vec3; 3],
    pub face: usize,
}

impl Piece {
    /// The weights of the three corners that give the place `p` of the sheet.
    fn shares(&self, p: Vec2) -> [f64; 3] {
        shares(self.on, p)
    }

    /// Where the place `p` of the sheet has come to, if it is on this piece; beside it, where the piece would have taken it.
    fn lay(&self, k: [f64; 3]) -> Vec3 {
        (0..3).fold(Vec3::new(0.0, 0.0, 0.0), |sum, i| {
            sum.add(self.at[i].scale(k[i]))
        })
    }

    pub(crate) fn seen_above(&self) -> [Vec2; 3] {
        self.at.map(|p| Vec2::new(p.x, p.y))
    }
}

/// The weights of the corners of a triangle that give the place `p`.
pub(crate) fn shares([a, b, c]: [Vec2; 3], p: Vec2) -> [f64; 3] {
    let whole = cross(b - a, c - a);
    let (u, v) = (cross(p - a, c - a) / whole, cross(b - a, p - a) / whole);
    [1.0 - u - v, u, v]
}

/// Cuts a ring, anticlockwise, into triangles, the best shaped first.
pub(crate) fn cut_up(ring: &[usize], places: &[Vec2], slack: f64) -> Vec<[usize; 3]> {
    let mut left = ring.to_vec();
    let mut out = Vec::new();
    let area = |ring: &[usize]| -> f64 {
        (0..ring.len())
            .map(|i| cross(places[ring[i]], places[ring[(i + 1) % ring.len()]]))
            .sum::<f64>()
            / 2.0
    };
    while left.len() > 3 {
        let n = left.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let ear = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let [a, b, c] = ear.map(|i| places[i]);
            let whole = cross(b - a, c - a);
            let long = a.distance(b).max(b.distance(c)).max(c.distance(a));
            // Flat, or with another corner in it or on its new side.
            if whole <= slack * long {
                continue;
            }
            let holds = left.iter().filter(|j| !ear.contains(j)).any(|j| {
                let least = shares([a, b, c], places[*j])
                    .into_iter()
                    .fold(f64::INFINITY, f64::min);
                least * whole >= -slack * long
            });
            let mut rest = left.clone();
            rest.remove(i);
            let good = whole / (long * long);
            if !holds && area(&rest) > slack * long && best.is_none_or(|(other, _)| good > other) {
                best = Some((good, i));
            }
        }
        let Some((_, i)) = best else {
            break;
        };
        let n = left.len();
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if let [a, b, c] = left[..] {
        out.push([a, b, c]);
    }
    out
}

/// How the sides of the triangles with the corners `a`, `b`, `c` and `b`, `a`, `d` are folded about `a`–`b`, a valley being
/// positive, and how that changes with each of the four.
fn turn([a, b, c, d]: [Vec3; 4]) -> Option<(f64, [Vec3; 4])> {
    let e = b.sub(a);
    let (left, right) = (e.cross(c.sub(a)), a.sub(b).cross(d.sub(b)));
    let (long, l, r) = (e.length(), left.dot(left), right.dot(right));
    let turn = (-left.cross(right).dot(e) / long).atan2(left.dot(right));
    let (by_c, by_d) = (left.scale(long / l), right.scale(long / r));
    let (tc, td) = (
        c.sub(a).dot(e) / (long * long),
        d.sub(a).dot(e) / (long * long),
    );
    let by_a = by_c.scale(tc - 1.0).add(by_d.scale(td - 1.0));
    let by_b = by_c.scale(-tc).add(by_d.scale(-td));
    let all = [by_a, by_b, by_c, by_d];
    (turn.is_finite() && all.iter().all(|v| v.is_valid())).then_some((turn, all))
}

impl Simulation {
    /// Gets a crease pattern ready. The face that `hold` is on lies still, or else the largest one.
    pub(crate) fn new(sheet: &Sheet, pattern: Pattern, hold: Option<Vec2>) -> Option<Self> {
        let folds = |short: bool| {
            let creases = pattern.edges.iter().filter(|e| e.way.is_some());
            creases.into_iter().any(|e| e.angle.is_some() == short)
        };
        let waiting =
            (folds(true) && folds(false)).then(|| Self::built(sheet, pattern.clone(), hold, true));
        let waiting = waiting.flatten().filter(|s| s.bent(1.0).is_some());
        waiting.or_else(|| Self::built(sheet, pattern, hold, false))
    }

    /// The same, creases that stop short of half a turn being folded with the rest or, if they are to wait, after it.
    fn built(sheet: &Sheet, pattern: Pattern, hold: Option<Vec2>, waits: bool) -> Option<Self> {
        let reach = sheet.reach();
        let slack = PARAMETER_TOLERANCE;
        // The drawn rim of a round sheet has many corners at which nothing happens.
        let mut busy = vec![sheet.round.is_none(); pattern.corners.len()];
        let mut on_rim: Vec<usize> = Vec::new();
        for edge in &pattern.edges {
            if edge.way.is_some() {
                edge.ends.into_iter().for_each(|i| busy[i] = true);
            }
        }
        let mut used = vec![false; pattern.corners.len()];
        for ring in &pattern.faces {
            // Each run of such corners keeps a few, and at least one.
            on_rim.clear();
            let n = ring.len();
            let first = ring.iter().position(|i| busy[*i]).unwrap_or(0);
            for k in 0..=n {
                let i = ring[(first + k) % n];
                if busy[i] {
                    used[i] = true;
                    let parts = on_rim.len().div_ceil(ROUND_EVERY);
                    for part in 0..parts {
                        used[on_rim[(2 * part + 1) * on_rim.len() / (2 * parts)]] = true;
                    }
                    on_rim.clear();
                } else {
                    on_rim.push(i);
                }
            }
        }
        let mut place = vec![usize::MAX; pattern.corners.len()];
        let mut corners = Vec::new();
        for (i, p) in pattern.corners.iter().enumerate().filter(|(i, _)| used[*i]) {
            place[i] = corners.len();
            corners.push(*p * (1.0 / reach));
        }
        let mut triangles = Vec::new();
        let mut of_face = Vec::new();
        for (face, ring) in pattern.faces.iter().enumerate() {
            let ring: Vec<usize> = ring
                .iter()
                .map(|i| place[*i])
                .filter(|i| *i != usize::MAX)
                .collect();
            let from = triangles.len();
            let cut = cut_up(&ring, &corners, slack);
            triangles.extend(cut.into_iter().map(|at| Triangle { at, face }));
            if triangles.len() == from {
                return None;
            }
            of_face.push((from..triangles.len()).collect());
        }
        // Every side of a triangle with the corner on its left.
        let mut sides: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for (n, t) in triangles.iter().enumerate() {
            for i in 0..3 {
                let key = (t.at[i], t.at[(i + 1) % 3]);
                sides.insert(key, (t.at[(i + 2) % 3], n));
            }
        }
        let holding = hold.and_then(|p| {
            let p = p * (1.0 / reach);
            let on = triangles.iter().find(|t| {
                let k = shares(t.at.map(|i| corners[i]), p);
                k.iter().all(|k| *k >= -PARAMETER_TOLERANCE)
            });
            on.map(|t| t.face)
        });
        let base = holding.unwrap_or_else(|| pattern.base());
        let closing = if waits {
            pattern.shut()
        } else {
            pattern.clone()
        };
        let half_turns = |way: Option<FoldWay>, angle: Option<f64>| match way {
            Some(FoldWay::Valley) => angle.unwrap_or(180.0) / 180.0,
            Some(FoldWay::Mountain) => -angle.unwrap_or(180.0) / 180.0,
            None => 0.0,
        };
        // How each crease is folded with the rest, first and in the end, and how after it.
        let ways: HashMap<(usize, usize), [f64; 3]> = (pattern.edges.iter())
            .zip(&closing.edges)
            .zip(closing.before_reverse_folds(base))
            .filter(|((e, _), _)| e.way.is_some())
            .map(|((e, closing), first)| {
                let after = e.way.filter(|_| closing.way.is_none());
                let ways = [closing.way, first, after].map(|way| half_turns(way, e.angle));
                ((place[e.ends[0]], place[e.ends[1]]), ways)
            })
            .collect();
        let (mut bars, mut hinges) = (Vec::new(), Vec::new());
        let mut keys: Vec<(usize, usize)> = sides.keys().copied().collect();
        keys.sort_unstable();
        for (a, b) in keys {
            let back = sides.get(&(b, a));
            if a > b && back.is_some() {
                continue;
            }
            let long = corners[a].distance(corners[b]);
            bars.push((a, b, long));
            let (left, on) = sides[&(a, b)];
            if let Some((right, other)) = back {
                let known = ways.get(&(a, b)).or_else(|| ways.get(&(b, a)));
                let known = known.filter(|_| triangles[on].face != triangles[*other].face);
                let [way, first, after] = known.copied().unwrap_or_default();
                let stiff = match known {
                    Some(_) if after == 0.0 => 1.0,
                    _ => FACE,
                };
                hinges.push(Hinge {
                    at: [a, b, left, *right],
                    sides: [on, *other],
                    way,
                    first,
                    after,
                    pull: stiff * long.sqrt(),
                });
            }
        }
        let joined: Vec<Vec<usize>> = (bars.iter().map(|(a, b, _)| vec![*a, *b]))
            .chain(hinges.iter().map(|h| h.at.to_vec()))
            .collect();
        let mut steps = vec![None; STEPS + 1];
        steps[0] = Some(Step {
            places: corners.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect(),
            turns: vec![0.0; hinges.len()],
        });
        let mut out = Self {
            base,
            short: pattern.edges.iter().any(|e| e.angle.is_some()),
            waits,
            pattern: Rc::new(pattern),
            of: None,
            reach,
            normal: Normal::new(corners.len(), 3, &joined),
            steps,
            likely: vec![None; STEPS + 1],
            corners,
            triangles,
            of_face,
            bars,
            hinges,
            flat: None,
            rings: Vec::new(),
            last: None,
            drawn: Rc::default(),
        };
        out.flat = out.folded_flat(&closing);
        let open = out.laid(0.0);
        out.rings = (out.pattern.faces.iter().enumerate())
            .map(|(face, ring)| {
                let corners = ring.iter().map(|i| out.pattern.corners[*i]);
                corners.filter_map(|p| open.spot(face, p)).collect()
            })
            .collect();
        out.last = None;
        Some(out)
    }

    pub(crate) fn pattern(&self) -> &Rc<Pattern> {
        &self.pattern
    }

    /// Remembers which drawing the pattern came of, and whether it has every crease.
    pub(crate) fn comes_of(&mut self, drawing: &Construction, all: bool) {
        self.of = Some((drawing.clone(), all));
    }

    /// Whether it is that of a drawing, with every crease or only with those that are folded.
    pub(crate) fn is_of(&self, drawing: &Construction, all: bool) -> bool {
        (self.of.as_ref()).is_some_and(|(of, every)| *every == all && of == drawing)
    }

    /// Whether all creases can be folded at once so that the paper lies flat.
    pub fn is_flat(&self) -> bool {
        self.flat.is_some()
    }

    /// Where the reflections in the creases of `pattern` take the corners when all is folded.
    fn folded_flat(&self, pattern: &Pattern) -> Option<Vec<Vec3>> {
        if pattern.edges.iter().any(|e| e.angle.is_some()) || !pattern.stiff().is_empty() {
            return None;
        }
        // Each face is moved by `p -> at + x p.x + y p.y`.
        type Motion = [Vec2; 3];
        let go = |[at, x, y]: Motion, p: Vec2| at + x * p.x + y * p.y;
        let faces = pattern.faces.len();
        let mut beside = vec![Vec::new(); faces];
        for (edge, left, right) in pattern.hinges() {
            let ends = edge.ends.map(|i| pattern.corners[i] * (1.0 / self.reach));
            let folds = edge.way.is_some();
            beside[left].push((right, ends, folds));
            beside[right].push((left, ends, folds));
        }
        let mut motions: Vec<Option<Motion>> = vec![None; faces];
        // What has been cut loose from the rest lies where it was.
        let still = Some([Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)]);
        motions[self.base] = still;
        let mut queue = vec![self.base];
        let mut at = 0;
        loop {
            if at == queue.len() {
                let Some(loose) = motions.iter().position(Option::is_none) else {
                    break;
                };
                motions[loose] = still;
                queue.push(loose);
            }
            let face = queue[at];
            at += 1;
            let motion = motions[face]?;
            for (other, [p, q], folds) in &beside[face] {
                let along = (*q - *p) * (1.0 / p.distance(*q));
                let mirror = |v: Vec2| {
                    if !folds {
                        return v;
                    }
                    let v = v - *p;
                    *p + along * (2.0 * dot(along, v)) - v
                };
                let of = |v: Vec2| go(motion, mirror(v));
                let zero = of(Vec2::ZERO);
                let new = [
                    zero,
                    of(Vec2::new(1.0, 0.0)) - zero,
                    of(Vec2::new(0.0, 1.0)) - zero,
                ];
                match motions[*other] {
                    None => {
                        motions[*other] = Some(new);
                        queue.push(*other);
                    }
                    // All the ways to a face have to bring it to the same place.
                    Some(known) => {
                        let slack = PARAMETER_TOLERANCE * faces as f64;
                        if (0..3).any(|i| known[i].distance(new[i]) > slack) {
                            return None;
                        }
                    }
                }
            }
        }
        let mut out = vec![Vec3::new(0.0, 0.0, 0.0); self.corners.len()];
        for t in &self.triangles {
            for i in t.at {
                let p = go(motions[t.face]?, self.corners[i]);
                out[i] = Vec3::new(p.x, p.y, 0.0);
            }
        }
        Some(out)
    }

    /// How each triangle is moved out of the flat state when the creases that waited are folded `part` of their way; `None` when
    /// there is no such state, or the ways round to a triangle take it to different places.
    fn bent(&self, part: f64) -> Option<Vec<Motion>> {
        let flat = self.flat.as_ref()?;
        let mut beside = vec![Vec::new(); self.triangles.len()];
        for hinge in &self.hinges {
            let [a, b] = [flat[hinge.at[0]], flat[hinge.at[1]]];
            let [left, right] = hinge.sides;
            let angle = PI * hinge.after * part;
            beside[left].push((right, Motion::about(a, b, -angle)?));
            beside[right].push((left, Motion::about(a, b, angle)?));
        }
        let mut motions: Vec<Option<Motion>> = vec![None; self.triangles.len()];
        let mut queue = vec![self.of_face[self.base][0]];
        let mut at = 0;
        let slack = PARAMETER_TOLERANCE * self.triangles.len() as f64;
        loop {
            if at == queue.len() {
                // What has been cut loose from the rest stays where it was.
                match motions.iter().position(Option::is_none) {
                    Some(loose) => queue.push(loose),
                    None => return motions.into_iter().collect(),
                }
            }
            let on = queue[at];
            at += 1;
            let motion = *motions[on].get_or_insert(Motion::STILL);
            for (other, turn) in &beside[on] {
                let new = motion.after(turn);
                match motions[*other] {
                    None => {
                        motions[*other] = Some(new);
                        queue.push(*other);
                    }
                    Some(known) => {
                        let same = |a: Vec3, b: Vec3| a.sub(b).length() <= slack;
                        let ends = self.triangles[*other].at.map(|i| flat[i]);
                        if !ends.iter().all(|p| same(known.go(*p), new.go(*p))) {
                            return None;
                        }
                    }
                }
            }
        }
    }

    /// The `levels` of the faces once what lies beyond the creases that waited has left the rest: its own layers close up, against
    /// the side of the paper it was on. With them the level of that side, about which such a face has turned; the rest have their own.
    fn closed_up(&self, levels: &[usize]) -> [Vec<usize>; 2] {
        let mut part: Vec<usize> = (0..levels.len()).collect();
        for hinge in self.hinges.iter().filter(|h| h.after == 0.0) {
            let [a, b] = hinge.sides.map(|t| part[self.triangles[t].face]);
            part.iter_mut().filter(|p| **p == b).for_each(|p| *p = a);
        }
        let (mut out, mut sides) = (levels.to_vec(), levels.to_vec());
        let most = levels.iter().copied().max().unwrap_or(0);
        for own in 0..levels.len() {
            if own == part[self.base] {
                continue;
            }
            let faces = || (0..levels.len()).filter(|f| part[*f] == own);
            let mut kinds: Vec<usize> = faces().map(|f| levels[f]).collect();
            kinds.sort_unstable();
            kinds.dedup();
            let (Some(low), Some(high)) = (kinds.first(), kinds.last()) else {
                continue;
            };
            let (first, side) = if low + high < most {
                (*low, *low)
            } else {
                (high + 1 - kinds.len(), *high)
            };
            for f in faces() {
                out[f] = first + kinds.partition_point(|level| *level < levels[f]);
                sides[f] = side;
            }
        }
        [out, sides]
    }

    /// Turns the paper so that its middle, if creases meet there, stays level with the faces round it. On the last step to the flat
    /// state, of which `open` is left, it comes to stand on its edge.
    fn level(&self, pieces: &[Piece], open: f64) -> Motion {
        let slack = PARAMETER_TOLERANCE * self.reach;
        let middle = |p: &Piece| p.on.iter().position(|on| on.length() <= slack);
        let round = || pieces.iter().filter_map(|p| Some((p, middle(p)?)));
        let Some(o) = round().next().map(|(p, i)| p.at[i]) else {
            return Motion::STILL;
        };
        let up = round().fold(Vec3::new(0.0, 0.0, 0.0), |sum, (p, _)| {
            sum.add(p.at[1].sub(p.at[0]).cross(p.at[2].sub(p.at[0])))
        });
        let up = Vec3::new(up.x, up.y, up.z * open);
        let axis = if up.y.abs() < up.x.abs() {
            Vec3::new(0.0, 1.0, 0.0)
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        let Some((up, x)) = (up.normalized()).zip(axis.cross(up).normalized()) else {
            return Motion::STILL;
        };
        let y = up.cross(x);
        // Round the upright they stay as near to where they were as they can.
        let (mut cos, mut sin) = (0.0, 0.0);
        for (p, i) in round() {
            for k in [(i + 1) % 3, (i + 2) % 3] {
                let v = p.at[k].sub(o);
                let v = Vec2::new(v.dot(x), v.dot(y));
                cos += dot(v, p.on[k]);
                sin += cross(v, p.on[k]);
            }
        }
        let long = cos.hypot(sin);
        if long <= slack * slack {
            return Motion::STILL;
        }
        let (cos, sin) = (cos / long, sin / long);
        let rows = [
            x.scale(cos).sub(y.scale(sin)),
            x.scale(sin).add(y.scale(cos)),
            up,
        ];
        let [a, b, c] = rows;
        let turn = Motion {
            at: Vec3::new(0.0, 0.0, 0.0),
            axes: [
                Vec3::new(a.x, b.x, c.x),
                Vec3::new(a.y, b.y, c.y),
                Vec3::new(a.z, b.z, c.z),
            ],
        };
        Motion {
            at: turn.turned(o).scale(-1.0),
            ..turn
        }
    }

    fn strain(&self, places: &[Vec3], before: &[f64], share: f64) -> Option<Strain> {
        let count = self.bars.len() + self.hinges.len();
        let mut out = Strain {
            rows: Vec::with_capacity(count),
            left: Vec::with_capacity(count),
            turns: Vec::with_capacity(self.hinges.len()),
        };
        let put = |row: &mut Row, i: usize, v: Vec3| {
            row.extend([(3 * i, v.x), (3 * i + 1, v.y), (3 * i + 2, v.z)]);
        };
        for (a, b, long) in &self.bars {
            let way = places[*b].sub(places[*a]);
            let now = way.length();
            let k = BAR / long.sqrt();
            let along = way.scale(k / now);
            if !along.is_valid() {
                return None;
            }
            let mut row = Vec::with_capacity(6);
            put(&mut row, *a, along.scale(-1.0));
            put(&mut row, *b, along);
            out.rows.push(row);
            out.left.push(k * (now - long));
        }
        for (hinge, before) in self.hinges.iter().zip(before) {
            let (now, by) = turn(hinge.at.map(|i| places[i]))?;
            // An angle past half a turn goes on from where it was.
            let now = now + TAU * ((before - now) / TAU).round();
            let mut row = Vec::with_capacity(12);
            for (i, v) in hinge.at.into_iter().zip(by) {
                put(&mut row, i, v.scale(hinge.pull));
            }
            out.rows.push(row);
            let last = ((share - REVERSE) / (1.0 - REVERSE)).max(0.0);
            let way = hinge.first + (hinge.way - hinge.first) * last;
            out.left.push(hinge.pull * (now - PI * share * way));
            out.turns.push(now);
        }
        Some(out)
    }

    /// The place of rest with the creases striving for `share` of half a turn, from `from` on.
    fn settle(&mut self, from: Step, share: f64) -> Step {
        let Some(mut now) = self.strain(&from.places, &from.turns, share) else {
            return from;
        };
        let mut places = from.places;
        let mut damping = DAMPING;
        for _ in 0..TURNS {
            self.normal.set(now.rows.iter());
            let mut b = vec![0.0; 3 * places.len()];
            for (row, left) in now.rows.iter().zip(&now.left) {
                for (at, value) in row {
                    b[*at] -= value * left;
                }
            }
            let next = self.normal.solve(damping, &b).and_then(|step| {
                let next: Vec<Vec3> = (places.iter().zip(step.chunks(3)))
                    .map(|(p, d)| p.add(Vec3::new(d[0], d[1], d[2])))
                    .collect();
                let there = self.strain(&next, &now.turns, share)?;
                let size = step.iter().fold(0.0, |a: f64, d| a.max(d.abs()));
                (there.cost() <= now.cost()).then_some((next, there, size))
            });
            match next {
                Some((next, there, size)) => {
                    (places, now) = (next, there);
                    damping = (damping / 10.0).max(DAMPING);
                    if size < REST {
                        break;
                    }
                }
                None => damping *= 30.0,
            }
        }
        Step {
            places: self.held(places),
            turns: now.turns,
        }
    }

    /// The same shape with the face that lies still where it was.
    fn held(&self, places: Vec<Vec3>) -> Vec<Vec3> {
        let largest = self.of_face[self.base].iter().max_by(|a, b| {
            let area = |t: usize| {
                let [a, b, c] = self.triangles[t].at.map(|i| self.corners[i]);
                cross(b - a, c - a)
            };
            area(**a).total_cmp(&area(**b))
        });
        let Some(t) = largest.map(|t| self.triangles[*t].at) else {
            return places;
        };
        let [a, b, c] = t.map(|i| places[i]);
        let flat = t.map(|i| self.corners[i]);
        let axes = |a: Vec3, b: Vec3, c: Vec3| {
            let along = b.sub(a).normalized()?;
            let up = b.sub(a).cross(c.sub(a)).normalized()?;
            Some([along, up.cross(along), up])
        };
        let to = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
        let (Some(from), Some(there)) =
            (axes(a, b, c), axes(to(flat[0]), to(flat[1]), to(flat[2])))
        else {
            return places;
        };
        places
            .into_iter()
            .map(|p| {
                let v = p.sub(a);
                (0..3).fold(to(flat[0]), |sum, i| {
                    sum.add(there[i].scale(v.dot(from[i])))
                })
            })
            .collect()
    }

    /// Makes the step `k` known. The paper is folded on from the nearest step that is, one at a time.
    fn reach_step(&mut self, k: usize) {
        while self.steps[k].is_none() {
            let (n, from) = match (&self.flat, self.likely[k].take()) {
                (Some(flat), _) if k == STEPS => {
                    self.steps[k] = Some(Step {
                        places: flat.clone(),
                        turns: self.hinges.iter().map(|h| PI * h.way).collect(),
                    });
                    return;
                }
                (_, Some(likely)) => (k, likely),
                _ => {
                    // The exact flat state is no place to begin from: there the paper could open in any way.
                    let end = STEPS - usize::from(self.flat.is_some());
                    let near = (0..=end)
                        .filter(|i| self.steps[*i].is_some())
                        .min_by_key(|i| i.abs_diff(k))
                        .unwrap_or(0);
                    let (n, before) = if near < k {
                        (near + 1, near.checked_sub(1))
                    } else {
                        (near - 1, Some(near + 1).filter(|i| *i <= end))
                    };
                    let known = |i: usize| self.steps[i].as_ref();
                    let Some(last) = known(near) else { return };
                    // On where the last two steps lead.
                    let places = match before.and_then(known) {
                        Some(before) => (last.places.iter().zip(&before.places))
                            .map(|(p, q)| p.scale(2.0).sub(*q))
                            .collect(),
                        None => last.places.clone(),
                    };
                    let turns = last.turns.clone();
                    (n, Step { places, turns })
                }
            };
            let next = self.settle(from, n as f64 / STEPS as f64);
            self.steps[n] = Some(next);
        }
    }

    /// The corners in the step `k`.
    fn step(&mut self, k: usize) -> Vec<Vec3> {
        self.reach_step(k);
        self.steps[k]
            .as_ref()
            .map_or_else(Vec::new, |step| step.places.clone())
    }

    /// Works out one more step ahead of time; whether there are any left.
    pub fn prepare(&mut self) -> bool {
        let missing = |s: &Self| s.steps.iter().position(Option::is_none);
        if let Some(k) = missing(self) {
            self.reach_step(k);
        }
        missing(self).is_some()
    }

    /// Goes on from `old` when both are built alike, as while a point of the pattern is dragged.
    pub(crate) fn after(mut self, old: Self) -> Self {
        let alike = self.corners.len() == old.corners.len()
            && self.hinges.len() == old.hinges.len()
            && (self.hinges.iter().zip(&old.hinges))
                .all(|(a, b)| a.at == b.at && a.way == b.way && a.first == b.first)
            && (self.triangles.iter().zip(&old.triangles)).all(|(a, b)| a.at == b.at);
        if alike {
            self.likely = old.steps;
        }
        self
    }

    /// The paper with its creases folded `share` of the way, 0 to 1.
    pub fn laid(&mut self, share: f64) -> Rc<Laid> {
        let share = share.clamp(0.0, 1.0);
        if let Some(last) = self.last.as_ref().filter(|last| last.share == share) {
            return last.clone();
        }
        let closing = if self.waits {
            (share / CLOSED).min(1.0)
        } else {
            share
        };
        let at = closing * STEPS as f64;
        let (low, high) = (at.floor() as usize, at.ceil() as usize);
        let (from, to) = (self.step(low), self.step(high));
        let part = at - low as f64;
        let reach = self.reach;
        let between = |low: &[Vec3], high: &[Vec3], part: f64| -> Vec<Vec3> {
            (low.iter().zip(high))
                .map(|(p, q)| p.scale(1.0 - part).add(q.scale(part)).scale(reach))
                .collect()
        };
        let places = between(&from, &to, part);
        // Bend flat, the faces lie on each other as they did on the way there.
        let leaning = if at > (STEPS - 1) as f64 {
            let last = self.step(STEPS - 1);
            between(&last, &last, 0.0)
        } else {
            places.clone()
        };
        let pieces_at = |places: &[Vec3]| -> Vec<Piece> {
            (self.triangles.iter())
                .map(|t| Piece {
                    on: t.at.map(|i| self.corners[i] * self.reach),
                    at: t.at.map(|i| places[i]),
                    face: t.face,
                })
                .collect()
        };
        let (mut pieces, mut leaning) = (pieces_at(&places), pieces_at(&leaning));
        let (mut order, levels) = stacked(&leaning, &self.of_face, self.reach);
        let up = |levels: &[usize]| crate::layers::raise(levels, closing, self.reach);
        let mut raise: Vec<Vec3> = (up(&levels).iter())
            .map(|up| Vec3::new(0.0, 0.0, *up))
            .collect();
        if self.short {
            let part = ((share - CLOSED) / (1.0 - CLOSED)).max(0.0);
            let closed = (self.waits).then(|| self.closed_up(&levels).map(|levels| up(&levels)));
            let bent = (self.waits && part > 0.0)
                .then(|| self.bent(part))
                .flatten();
            let open = if self.waits {
                (STEPS as f64 - at).min(1.0)
            } else {
                1.0
            };
            let level = self.level(if self.waits { &leaning } else { &pieces }, open);
            for (i, (piece, leaning)) in pieces.iter_mut().zip(&mut leaning).enumerate() {
                let motion = bent.as_ref().map_or(level, |bent| {
                    let own = bent[i];
                    level.after(&Motion {
                        at: own.at.scale(self.reach),
                        ..own
                    })
                });
                piece.at = piece.at.map(|p| motion.go(p));
                leaning.at = leaning.at.map(|p| motion.go(p));
                if self.of_face[piece.face][0] == i {
                    let up = |z: f64| Vec3::new(0.0, 0.0, z);
                    // Where nothing waits, the angles keep the layers apart.
                    raise[piece.face] = closed.as_ref().map_or(up(0.0), |[closed, sides]| {
                        let (open, side) = (raise[piece.face].z, sides[piece.face]);
                        let own = open + (closed[piece.face] - open) * part - side;
                        level.turned(up(side)).add(motion.turned(up(own)))
                    });
                }
            }
            order = stacked(&leaning, &self.of_face, self.reach).0;
        }
        let low = pieces.iter().flat_map(|p| p.at).map(|p| p.z);
        let lift = -low.fold(0.0, f64::min);
        for at in pieces.iter_mut().flat_map(|p| &mut p.at) {
            at.z += lift;
        }
        let mut out = Laid {
            pieces,
            pattern: self.pattern.clone(),
            rings: Vec::new(),
            order,
            raise,
            lift,
            share,
            reach: self.reach,
            drawn: self.drawn.clone(),
        };
        out.rings = (self.rings.iter())
            .map(|ring| ring.iter().map(|spot| out.at(*spot)).collect())
            .collect();
        let out = Rc::new(out);
        self.last = Some(out.clone());
        out
    }
}

impl Laid {
    /// Where the place `p` of the sheet has come to, taken as a part of `face`.
    pub fn lay(&self, face: usize, p: Vec2) -> Vec3 {
        (self.spot(face, p)).map_or(Vec3::new(p.x, p.y, 0.0), |spot| self.at(spot))
    }

    /// Where the place `p` of the sheet is on the pieces of `face`, however far the paper is folded.
    pub(crate) fn spot(&self, face: usize, p: Vec2) -> Option<Spot> {
        let least = |spot: &Spot| spot.weights.into_iter().fold(f64::INFINITY, f64::min);
        (self.pieces.iter().enumerate())
            .filter(|(_, piece)| piece.face == face)
            .map(|(piece, on)| Spot {
                piece,
                weights: on.shares(p),
            })
            .max_by(|a, b| least(a).total_cmp(&least(b)))
    }

    /// Where that has come to.
    pub(crate) fn at(&self, spot: Spot) -> Vec3 {
        self.pieces[spot.piece].lay(spot.weights)
    }

    /// The faces that the place `p` of the sheet is on: more than one along a crease, none beside the paper.
    pub fn faces_at(&self, p: Vec2, slack: f64) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for piece in &self.pieces {
            let [a, b, c] = piece.on;
            let whole = cross(b - a, c - a);
            let sides = [b.distance(c), c.distance(a), a.distance(b)];
            let on = piece
                .shares(p)
                .into_iter()
                .zip(sides)
                .all(|(k, long)| k * whole >= -slack * long);
            if on && !out.contains(&piece.face) {
                out.push(piece.face);
            }
        }
        out
    }
}

/// Puts into `ring` where two triangles overlap. `next` is room to work in.
fn overlap(a: [Vec2; 3], b: [Vec2; 3], ring: &mut Vec<Vec2>, next: &mut Vec<Vec2>) {
    let turned = |t: [Vec2; 3]| {
        if cross(t[1] - t[0], t[2] - t[0]) < 0.0 {
            [t[0], t[2], t[1]]
        } else {
            t
        }
    };
    let b = turned(b);
    ring.clear();
    ring.extend(turned(a));
    for i in 0..3 {
        let (p, q) = (b[i], b[(i + 1) % 3]);
        let side = |v: Vec2| cross(q - p, v - p);
        next.clear();
        for (j, u) in ring.iter().enumerate() {
            let v = ring[(j + 1) % ring.len()];
            let (from, to) = (side(*u), side(v));
            if from >= 0.0 {
                next.push(*u);
            }
            if from * to < 0.0 {
                next.push(*u + (v - *u) * (from / (from - to)));
            }
        }
        std::mem::swap(ring, next);
    }
}

/// The least and the greatest coordinates, `[x, y, x, y]`.
pub(crate) fn bounds(points: impl Iterator<Item = Vec2>) -> [f64; 4] {
    let none = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    points.fold(none, |b, p| {
        [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
    })
}

/// Whether two of these are apart, or overlap by no more than `slack`.
pub(crate) fn apart(p: [f64; 4], q: [f64; 4], slack: f64) -> bool {
    p[0] >= q[2] - slack || q[0] >= p[2] - slack || p[1] >= q[3] - slack || q[1] >= p[3] - slack
}

/// The faces from the lowest to the highest, each one after those it lies over, and how many lie under each, one on the other.
fn stacked(pieces: &[Piece], of_face: &[Vec<usize>], reach: f64) -> (Vec<usize>, Vec<usize>) {
    let faces = of_face.len();
    let slack = PARAMETER_TOLERANCE * reach;
    // Each piece seen from above and how far it reaches, or `None` when it is seen from its edge.
    let seen: Vec<([Vec2; 3], Option<[f64; 4]>)> = (pieces.iter())
        .map(|piece| {
            let t = piece.seen_above();
            let thin = cross(t[1] - t[0], t[2] - t[0]).abs() <= slack * reach;
            (t, (!thin).then(|| bounds(t.into_iter())))
        })
        .collect();
    let boxes: Vec<[f64; 4]> = (of_face.iter())
        .map(|own| bounds(own.iter().flat_map(|i| seen[*i].0)))
        .collect();
    let (mut ring, mut room) = (Vec::new(), Vec::new());
    let mut under = vec![0_usize; faces];
    let mut over: Vec<Vec<usize>> = vec![Vec::new(); faces];
    for a in 0..faces {
        for b in a + 1..faces {
            if apart(boxes[a], boxes[b], slack) {
                continue;
            }
            // Which one is higher is told where they are farthest apart.
            let mut lead = 0.0_f64;
            for (i, j) in of_face[a]
                .iter()
                .flat_map(|i| of_face[b].iter().map(move |j| (*i, *j)))
            {
                let ((s, Some(p)), (t, Some(q))) = (seen[i], seen[j]) else {
                    continue;
                };
                if apart(p, q, 0.0) {
                    continue;
                }
                overlap(s, t, &mut ring, &mut room);
                if crate::norm::polygon_area(&ring) <= slack * reach {
                    continue;
                }
                let middle =
                    ring.iter().fold(Vec2::ZERO, |sum, p| sum + *p) * (1.0 / ring.len() as f64);
                let height = |t: [Vec2; 3], piece: &Piece| {
                    let k = shares(t, middle);
                    (0..3).map(|i| k[i] * piece.at[i].z).sum::<f64>()
                };
                let ahead = height(t, &pieces[j]) - height(s, &pieces[i]);
                if ahead.abs() > lead.abs() {
                    lead = ahead;
                }
            }
            if lead > 0.0 {
                over[a].push(b);
                under[b] += 1;
            } else if lead < 0.0 {
                over[b].push(a);
                under[a] += 1;
            }
        }
    }
    let height: Vec<f64> = (of_face.iter())
        .map(|own| {
            let all: Vec<f64> = own
                .iter()
                .flat_map(|i| pieces[*i].at.map(|p| p.z))
                .collect();
            all.iter().sum::<f64>() / all.len() as f64
        })
        .collect();
    let mut left: Vec<usize> = (0..faces).collect();
    let mut out = Vec::with_capacity(faces);
    let mut levels = vec![0; faces];
    while !left.is_empty() {
        // Faces that lie over each other in a ring are taken by their heights.
        let lowest = (0..left.len()).min_by(|i, j| {
            let key = |i: usize| (under[left[i]].min(1), height[left[i]], left[i]);
            let (a, b) = (key(*i), key(*j));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2))
        });
        let face = left.remove(lowest.unwrap_or(0));
        for other in &over[face] {
            under[*other] = under[*other].saturating_sub(1);
            levels[*other] = levels[*other].max(levels[face] + 1);
        }
        out.push(face);
    }
    (out, levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cut::Cuts;
    use crate::geometry::{PaperConfig, PaperKind};
    use crate::pattern::Bend;
    use crate::repeat::Crease;
    use FoldWay::{Mountain, Valley};

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn folded(kind: PaperKind, creases: &[(Vec2, Vec2, FoldWay)]) -> Simulation {
        let sheet = PaperConfig::of(kind).sheet();
        let pattern = Pattern::of(&sheet, creases);
        assert!(pattern.loose.is_empty(), "{:?}", pattern.loose);
        Simulation::new(&sheet, pattern, None).unwrap()
    }

    /// Miura's map fold with so many columns and rows on the square sheet.
    fn miura(columns: usize, rows: usize) -> Vec<(Vec2, Vec2, FoldWay)> {
        let way = |even: bool| if even { Mountain } else { Valley };
        let place = |c: usize, r: usize| {
            let lean = if c == 0 || c == columns {
                0.0
            } else {
                1.6 / columns as f64
            };
            let side = if r.is_multiple_of(2) { lean } else { -lean };
            at(
                8.0 * c as f64 / columns as f64 - 4.0 + side,
                8.0 * r as f64 / rows as f64 - 4.0,
            )
        };
        let mut out = Vec::new();
        for r in 0..rows {
            for c in 1..columns {
                out.push((place(c, r), place(c, r + 1), way(c % 2 == 0)));
            }
            for c in (0..columns).filter(|_| r > 0) {
                out.push((place(c, r), place(c + 1, r), way((r + c) % 2 == 0)));
            }
        }
        out
    }

    /// The most any side of a piece is stretched, as a share of its length.
    fn stretch(laid: &Laid) -> f64 {
        let sides = laid.pieces.iter().flat_map(|p| {
            (0..3).map(|i| {
                let j = (i + 1) % 3;
                (p.at[i].sub(p.at[j]).length() / p.on[i].distance(p.on[j]) - 1.0).abs()
            })
        });
        sides.fold(0.0, f64::max)
    }

    #[test]
    fn a_folded_angle_changes_with_its_corners_as_it_says() {
        let corners = [
            (0.1, -0.2, 0.3),
            (0.2, 1.1, -0.1),
            (-0.8, 0.4, 0.5),
            (0.9, 0.3, 0.2),
        ];
        let corners = corners.map(|(x, y, z)| Vec3::new(x, y, z));
        let (_, by) = turn(corners).unwrap();
        for i in 0..4 {
            for (axis, told) in [(0, by[i].x), (1, by[i].y), (2, by[i].z)] {
                let nudged = |d: f64| {
                    let mut c = corners;
                    let v = [0, 1, 2].map(|a| if a == axis { d } else { 0.0 });
                    c[i] = c[i].add(Vec3::new(v[0], v[1], v[2]));
                    turn(c).unwrap().0
                };
                let found = (nudged(1e-6) - nudged(-1e-6)) / 2e-6;
                assert!((found - told).abs() < 1e-7, "{i} {axis}: {found} {told}");
            }
        }
    }

    #[test]
    fn one_crease_turns_by_its_share() {
        for (way, sign) in [(Valley, 1.0), (Mountain, -1.0)] {
            let mut s = folded(PaperKind::Square, &[(at(1.0, -4.0), at(1.0, 4.0), way)]);
            assert!(s.is_flat());
            for share in [0.0, 0.11, 0.5, 0.9, 1.0] {
                let laid = s.laid(share);
                assert!(stretch(&laid) < 2e-3, "{share}");
                // The larger part, on the left, lies still.
                let still = laid.faces_at(at(-2.0, 0.0), 1e-9)[0];
                let turned = laid.faces_at(at(3.0, 0.0), 1e-9)[0];
                assert!(
                    laid.lay(still, at(-2.0, 1.0))
                        .sub(Vec3::new(-2.0, 1.0, laid.lift))
                        .length()
                        < 1e-9
                );
                let end = laid.lay(turned, at(4.0, 2.0));
                let (sin, cos) = (PI * share).sin_cos();
                let there = Vec3::new(1.0 + 3.0 * cos, 2.0, 3.0 * sin * sign + laid.lift);
                assert!(end.sub(there).length() < 5e-3, "{share} {end:?} {there:?}");
                if share == 1.0 {
                    let top = if way == Valley { turned } else { still };
                    assert_eq!(laid.order[1], top);
                }
            }
        }
    }

    #[test]
    fn a_map_fold_closes_without_stretching_the_paper() {
        for (columns, rows) in [(2, 2), (4, 4), (5, 3)] {
            let mut s = folded(PaperKind::Square, &miura(columns, rows));
            assert!(s.is_flat(), "{columns} {rows}");
            let mut before = s.laid(0.0);
            for step in 1..=STEPS {
                let laid = s.laid(step as f64 / STEPS as f64);
                assert!(
                    stretch(&laid) < 3e-3,
                    "{columns}×{rows} at {step}: {}",
                    stretch(&laid)
                );
                // It comes to be flat, and is not thrown there.
                let far = (laid.pieces.iter().zip(&before.pieces))
                    .flat_map(|(p, q)| (0..3).map(|i| p.at[i].sub(q.at[i]).length()))
                    .fold(0.0, f64::max);
                assert!(far < 0.9, "{columns}×{rows} at {step}: {far}");
                before = laid;
            }
            // Every face is next to its neighbours, and all of them are there.
            let mut order = before.order.clone();
            order.sort_unstable();
            assert_eq!(order, (0..columns * rows).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_corner_that_cannot_lie_flat_is_told_and_still_folds() {
        let rays = [
            (0.0, Valley),
            (70.0, Mountain),
            (180.0, Mountain),
            (280.0, Mountain),
        ];
        let creases: Vec<_> = (rays.iter())
            .map(|(angle, way)| {
                let sheet = PaperConfig::of(PaperKind::Circle).sheet();
                let (sin, cos) = f64::to_radians(*angle).sin_cos();
                let (_, far) = sheet.chord(Vec2::ZERO, at(cos, sin)).unwrap();
                (Vec2::ZERO, at(cos, sin) * far, *way)
            })
            .collect();
        let mut s = folded(PaperKind::Circle, &creases);
        assert!(!s.is_flat());
        for step in 0..=STEPS {
            let laid = s.laid(step as f64 / STEPS as f64);
            assert!(laid.rings.iter().flatten().all(|p| p.is_valid()));
            assert!(stretch(&laid) < 0.05, "{step}: {}", stretch(&laid));
        }
    }

    #[test]
    fn dragged_along_it_folds_as_it_does_from_flat() {
        // The simulation rests when it hardly moves: well under a hundredth of a pixel on the screen.
        const SEEN: f64 = 5.0e-4;
        let pattern = |push: f64| {
            let c = at(0.3 + push, -0.2);
            [
                (at(4.0, -0.2), FoldWay::Mountain),
                (at(1.3 + push, 4.0), FoldWay::Valley),
            ]
            .into_iter()
            .chain([
                (at(-4.0, -0.2), FoldWay::Valley),
                (at(-0.7 + push, -4.0), FoldWay::Valley),
            ])
            .map(|(p, way)| (c, p, way))
            .collect::<Vec<_>>()
        };
        let (mut from, share) = (folded(PaperKind::Square, &pattern(0.0)), 0.6);
        from.laid(share);
        for i in 1..=5 {
            let new = pattern(0.1 * f64::from(i));
            let mut alone = folded(PaperKind::Square, &new);
            let mut on = folded(PaperKind::Square, &new).after(from);
            let far = (alone.laid(share).rings.iter().flatten())
                .zip(on.laid(share).rings.iter().flatten())
                .map(|(p, q)| p.sub(*q).length())
                .fold(0.0, f64::max);
            assert!(far < SEEN, "{far}");
            from = on;
        }
        // From there it folds and opens as it would have.
        let mut alone = folded(PaperKind::Square, &pattern(0.5));
        while alone.prepare() {}
        for share in [0.7, 0.4, 0.95] {
            let far = (alone.laid(share).rings.iter().flatten())
                .zip(from.laid(share).rings.iter().flatten())
                .map(|(p, q)| p.sub(*q).length())
                .fold(0.0, f64::max);
            assert!(far < SEEN, "{share}: {far}");
        }
    }

    #[test]
    fn a_crease_stops_at_its_angle() {
        let sheet = PaperConfig::of(PaperKind::Square).sheet();
        let short = |way, angle| Bend {
            way,
            angle: Some(angle),
        };
        let made = |creases: &[Crease]| {
            let pattern = Pattern::cut(&sheet, creases, &Cuts::default());
            Simulation::new(&sheet, pattern, None).unwrap()
        };
        let up = (at(1.0, -4.0), at(1.0, 4.0));
        let mut alone = made(&[(up.0, up.1, short(Mountain, 70.0))]);
        assert!(!alone.waits && !alone.is_flat());
        for share in [0.0, 0.5, 1.0] {
            let laid = alone.laid(share);
            let end = laid.lay(laid.faces_at(at(3.0, 0.0), 1e-9)[0], at(4.0, 2.0));
            let (sin, cos) = f64::to_radians(70.0 * share).sin_cos();
            let there = Vec3::new(1.0 + 3.0 * cos, 2.0, laid.lift - 3.0 * sin);
            assert!(end.sub(there).length() < 5e-3, "{share} {end:?} {there:?}");
            assert!(end.z.abs() < 5e-3);
        }
        // Bend in half first, and then both layers a quarter of the way up.
        let mut both = made(&[
            (at(-4.0, 0.0), at(4.0, 0.0), Valley.into()),
            (at(1.0, -4.0), at(1.0, 0.0), short(Valley, 90.0)),
            (at(1.0, 0.0), at(1.0, 4.0), short(Mountain, 90.0)),
        ]);
        assert!(both.waits && both.is_flat());
        let shut = both.laid(CLOSED);
        assert!(shut.rings.iter().flatten().all(|p| p.z.abs() < 1e-9));
        let done = both.laid(1.0);
        assert!(stretch(&done) < 1e-9);
        let [one, two] = [at(4.0, 4.0), at(4.0, -4.0)].map(|corner| {
            let face = done.faces_at(corner, 1e-9)[0];
            let end = done.lay(face, corner);
            assert!((end.x - 1.0).abs() < 1e-9, "{end:?}");
            done.raise[face]
        });
        // The two layers are held apart along the way they face now.
        let apart = one.sub(two);
        assert!(apart.x.abs() > 1e-3, "{apart:?}");
        assert!(apart.y.abs().max(apart.z.abs()) < 1e-9, "{apart:?}");
        // The other way it cannot be: the layers would have to part.
        let mut torn = made(&[
            (at(-4.0, 0.0), at(4.0, 0.0), Valley.into()),
            (at(1.0, -4.0), at(1.0, 0.0), short(Valley, 90.0)),
            (at(1.0, 0.0), at(1.0, 4.0), short(Valley, 90.0)),
        ]);
        assert!(!torn.waits);
        assert!(torn.laid(1.0).rings.iter().flatten().all(|p| p.is_valid()));
    }

    #[test]
    fn pleats_that_stop_short_stand_like_an_umbrella() {
        let sheet = PaperConfig::of(PaperKind::Square).sheet();
        let creases: Vec<Crease> = (0..8)
            .map(|i| {
                let (sin, cos) = (f64::from(i) * PI / 4.0).sin_cos();
                let (_, far) = sheet.chord(Vec2::ZERO, at(cos, sin)).unwrap();
                let (way, angle) = if i % 2 == 0 {
                    (Valley, 90.0)
                } else {
                    (Mountain, 172.0)
                };
                let folded = Bend {
                    way,
                    angle: Some(angle),
                };
                (Vec2::ZERO, at(cos, sin) * far, folded)
            })
            .collect();
        let pattern = Pattern::cut(&sheet, &creases, &Cuts::default());
        let mut s = Simulation::new(&sheet, pattern, None).unwrap();
        for step in 0..=STEPS {
            let laid = s.laid(step as f64 / STEPS as f64);
            assert!(stretch(&laid) < 0.01, "{step}: {}", stretch(&laid));
            // The middle is the top of it, and the four corners are all as high as each other.
            let top = laid.lay(0, Vec2::ZERO);
            assert!(top.x.hypot(top.y) < 1e-9 && (top.z - laid.lift).abs() < 1e-9);
            let feet = [(4.0, 4.0), (-4.0, 4.0), (-4.0, -4.0), (4.0, -4.0)].map(|(x, y)| {
                let p = at(x, y);
                laid.lay(laid.faces_at(p, 1e-9)[0], p)
            });
            let level = |p: &Vec3| (p.z - feet[0].z).abs() < 1e-6;
            assert!(feet.iter().all(level), "{step}: {feet:?}");
            assert!(step == 0 || feet[0].z < top.z, "{step}: {feet:?}");
            assert!(laid.raise.iter().all(|up| up.length() == 0.0));
        }
    }

    /// The creases of the crane among the examples, on the usual square.
    fn crane() -> Vec<Crease> {
        let file = include_str!("../../../apps/web/src/lib/crane.fold");
        let file: serde_json::Value = serde_json::from_str(file).unwrap();
        let place = |i: &serde_json::Value| {
            let p = &file["vertices_coords"][i.as_u64().unwrap() as usize];
            at(p[0].as_f64().unwrap(), p[1].as_f64().unwrap())
        };
        let edges = file["edges_vertices"].as_array().unwrap().iter();
        edges
            .zip(file["edges_assignment"].as_array().unwrap())
            .zip(file["edges_foldAngle"].as_array().unwrap())
            .filter_map(|((ends, way), angle)| {
                let way = match way.as_str() {
                    Some("M") => Mountain,
                    Some("V") => Valley,
                    _ => return None,
                };
                let angle = angle.as_f64().map(f64::abs).filter(|a| *a < 180.0);
                let folded = Bend { way, angle };
                Some((place(&ends[0]), place(&ends[1]), folded))
            })
            .collect()
    }

    #[test]
    fn a_crane_turns_its_neck_and_tail_up_after_its_body_has_closed() {
        let sheet = PaperConfig::of(PaperKind::Square).sheet();
        let pattern = Pattern::cut(&sheet, &crane(), &Cuts::default());
        assert!(pattern.loose.is_empty() && pattern.stiff().is_empty());
        let mut s = Simulation::new(&sheet, pattern, None).unwrap();
        assert!(s.is_flat() && s.waits);
        let waiting = s.hinges.iter().filter(|h| h.way != 0.0 && h.first == 0.0);
        // Eight layers in the neck, the head and the tail.
        assert_eq!(waiting.count(), 24);
        let turned = s.hinges.iter().filter(|h| h.way * h.first < 0.0);
        assert_eq!(turned.count(), 2);
        // Just before it is shut every crease is nearly where it is going.
        s.reach_step(STEPS - 1);
        let last = s.steps[STEPS - 1].clone().unwrap();
        for (hinge, now) in s.hinges.iter().zip(&last.turns) {
            assert!((now - PI * hinge.way).abs() < 0.3, "{now}, {}", hinge.way);
        }
        // Then it stands with its wings spread, the neck and the tail before and behind them.
        let done = s.laid(1.0);
        assert!(stretch(&done) < 1e-9, "{}", stretch(&done));
        let [head, wing, tail, other] =
            [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)].map(|(x, y)| {
                let p = at(x, y);
                done.lay(done.faces_at(p, 1e-9)[0], p)
            });
        assert!((wing.z - other.z).abs() < 1e-6, "{wing:?} {other:?}");
        assert!(wing.sub(other).length() > 4.5, "{wing:?} {other:?}");
        assert!(head.sub(tail).length() > 4.0, "{head:?} {tail:?}");
        assert!(wing.sub(other).dot(head.sub(tail)).abs() < 1.0);
        // The layers of a wing lie on each other, although parts of the neck and the tail were between them, and both wings are as
        // high as each other also with their layers told apart.
        let ups = [at(4.0, -4.0), at(-4.0, 4.0)].map(|corner| -> Vec<Vec3> {
            (done.pieces.iter())
                .filter(|p| p.on.iter().all(|on| on.distance(corner) < 2.6))
                .map(|p| done.raise[p.face])
                .collect()
        });
        assert_eq!(ups.each_ref().map(Vec::len), [3, 3]);
        for (a, b) in ups.iter().flat_map(|own| own.iter().zip(&own[1..])) {
            assert!(a.sub(*b).length() < 0.01 * done.reach, "{ups:?}");
        }
        let heights = ups.each_ref().map(|own| own[0].z);
        assert!(
            (heights[0] - heights[1]).abs() < 0.01 * done.reach,
            "{ups:?}"
        );
        // A map fold has nothing of the kind, and one fold turned over by itself needs no waiting.
        let corner = vec![
            (at(-4.0, -4.0), at(0.0, 0.0), Valley),
            (at(0.0, 0.0), at(4.0, 4.0), Mountain),
            (at(0.0, 0.0), at(4.0, -2.0), Valley),
            (at(0.0, 0.0), at(-2.0, 4.0), Valley),
        ];
        for creases in [miura(8, 8), corner] {
            let sheet = PaperConfig::of(PaperKind::Square).sheet();
            let pattern = Pattern::of(&sheet, &creases);
            let first = pattern.before_reverse_folds(pattern.base());
            assert!(first.iter().zip(&pattern.edges).all(|(f, e)| *f == e.way));
        }
    }

    #[test]
    #[ignore = "prints how long a step takes"]
    fn pace() {
        for n in [4, 8, 16] {
            let start = std::time::Instant::now();
            let mut s = folded(PaperKind::Square, &miura(n, n));
            let ready = start.elapsed();
            let mut worst = 0.0_f64;
            for step in 1..=STEPS {
                worst = worst.max(stretch(&s.laid(step as f64 / STEPS as f64)));
            }
            println!(
                "{n}: ready {ready:?}, {:?} a step, stretched {worst:.1e}",
                start.elapsed() / STEPS as u32
            );
            let start = std::time::Instant::now();
            for i in 0..100 {
                s.laid(f64::from(i) / 100.0);
            }
            println!("{n}: laid again {:?}", start.elapsed() / 100);
        }
    }
}
