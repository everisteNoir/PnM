//! Origami: the Euclidean plane with a sheet of paper on it, and the folds that leave a crease.
//!
//! A fold is told by what it brings together ([`FoldCondition`]): the crease goes through a point, a point comes onto a
//! point, a line or a circle, a line comes onto another or onto itself. Two points or two lines brought together say all
//! about a fold; of the other conditions it takes two. That gives the seven axioms of Huzita and Hatori: O1 two points on
//! the crease, O2 a point onto a point, O3 a line onto a line, O4 a point on the crease and a line onto itself, O5 a point
//! on the crease and a point onto a line, O6 two points onto two lines, O7 a point onto a line and a line onto itself.
//!
//! The crease is `n · x = d` with `n` a unit vector. A point `P` comes onto the line `m · x = c` just when
//! `d = n · P + (c - m · P) / (2 n · m)`, and onto the circle of radius `r` about `O` when
//! `d² - d n · (P + O) + (n · P)(n · O) + (|P - O|² - r²) / 4 = 0`. Two such conditions leave a polynomial in the direction
//! of `n`, for O6 a cubic. It is solved for the direction and not for the slope, so that an upright crease is found like any
//! other.
//!
//! There can be several folds that do what is asked, and one of them must stay the one chosen while the figure is dragged.
//! So they are numbered by where the first point lands along its line, and when two of the three folds of O6 come together
//! and vanish, the one that is left keeps its number.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

use crate::bend::round_up;
use crate::geometry::{
    Corners, GeometryConfig, GeometryFamily, PaperColours, PaperConfig, PaperKind,
};
use crate::meet::roots;
use crate::stack::{Layer, Stack};
use crate::{
    cross, curve_of, dot, unit, Blockers, Construction, Curve, Dash, Figure, GeometryError,
    GeometryObject, ObjectId, ObjectKind, Style, Vec2, PARAMETER_TOLERANCE,
};

/// How many corners a sheet can have.
pub const MAX_PAPER_CORNERS: usize = 8;
/// The least and the greatest size of a sheet.
pub const MIN_PAPER: f64 = 0.5;
pub const MAX_PAPER: f64 = 1000.0;
/// How many times as wide as high a sheet can be, or as high as wide.
pub const MAX_PAPER_RATIO: f64 = 20.0;
/// The corners of the drawn outline of a round sheet.
const ROUND_CORNERS: usize = 128;

/// The object IDs a sheet takes: eight corners, eight sides, a middle and a rim, whether it has them or not. So the parts of
/// another sheet come with IDs of the same order: a side is newer than its corners, and what is built on them than both.
const EDGE_SLOT: u32 = MAX_PAPER_CORNERS as u32;
const MIDDLE_SLOT: u32 = 2 * EDGE_SLOT;
const RIM_SLOT: u32 = MIDDLE_SLOT + 1;
const SLOTS: u32 = RIM_SLOT + 1;

/// One thing a fold brings about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum FoldCondition {
    /// The crease goes through the point.
    Through { point: ObjectId },
    /// The point comes onto another point, onto a line or onto a circle.
    Onto { point: ObjectId, target: ObjectId },
    /// The line comes onto another line.
    Align { line: ObjectId, target: ObjectId },
    /// The line comes onto itself: the crease is perpendicular to it.
    Itself { line: ObjectId },
}

impl FoldCondition {
    pub fn objects(&self) -> Vec<ObjectId> {
        match *self {
            Self::Through { point } => vec![point],
            Self::Onto { point, target } => vec![point, target],
            Self::Align { line, target } => vec![line, target],
            Self::Itself { line } => vec![line],
        }
    }

    pub(crate) fn objects_mut(&mut self) -> Vec<&mut ObjectId> {
        match self {
            Self::Through { point } => vec![point],
            Self::Onto { point, target } => vec![point, target],
            Self::Align { line, target } => vec![line, target],
            Self::Itself { line } => vec![line],
        }
    }
}

/// The line `normal · x = offset` a sheet is folded along; the normal has length 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    pub normal: Vec2,
    pub offset: f64,
}

impl Crease {
    fn new(normal: Vec2, offset: f64) -> Option<Self> {
        let length = normal.length();
        (length > 0.0 && length.is_finite() && offset.is_finite()).then(|| Self {
            normal: normal * (1.0 / length),
            offset: offset / length,
        })
    }

    /// The crease that brings `from` onto `to`.
    pub fn between(from: Vec2, to: Vec2) -> Option<Self> {
        Self::new(to - from, dot(to - from, (from + to) * 0.5))
    }

    /// The crease through two places.
    pub fn through(a: Vec2, b: Vec2) -> Option<Self> {
        let normal = Vec2::new(a.y - b.y, b.x - a.x);
        Self::new(normal, dot(normal, a))
    }

    /// How far `p` is from the crease, positive on the side the normal points to.
    pub fn side(&self, p: Vec2) -> f64 {
        dot(self.normal, p) - self.offset
    }

    /// The point of the crease nearest to `p`.
    pub fn foot(&self, p: Vec2) -> Vec2 {
        p - self.normal * self.side(p)
    }

    /// Where the fold brings `p`.
    pub fn image(&self, p: Vec2) -> Vec2 {
        p - self.normal * (2.0 * self.side(p))
    }

    pub fn along(&self) -> Vec2 {
        Vec2::new(-self.normal.y, self.normal.x)
    }

    /// The same crease with its normal to the other side.
    pub fn turned(&self) -> Self {
        Self {
            normal: self.normal * -1.0,
            offset: -self.offset,
        }
    }
}

/// A line through `at` along the unit vector `along`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Track {
    at: Vec2,
    along: Vec2,
}

impl Track {
    fn normal(&self) -> Vec2 {
        Vec2::new(-self.along.y, self.along.x)
    }

    /// How far `p` is from the line, positive on its left.
    fn away(&self, p: Vec2) -> f64 {
        dot(self.normal(), p - self.at)
    }
}

/// A condition with its objects where they are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Task {
    Through(Vec2),
    Place(Vec2, Vec2),
    ToLine(Vec2, Track),
    ToCircle(Vec2, Vec2, f64),
    Align(Track, Track),
    Itself(Track),
}

impl Task {
    fn places(&self) -> Vec<Vec2> {
        match *self {
            Self::Through(p) => vec![p],
            Self::Place(p, q) => vec![p, q],
            Self::ToLine(p, line) => vec![p, p + line.normal() * -line.away(p)],
            Self::ToCircle(p, centre, r) => vec![p, centre, centre + Vec2::new(r, 0.0)],
            Self::Align(a, b) => vec![a.at, b.at],
            Self::Itself(line) => vec![line.at],
        }
    }

    /// The same condition seen from `base`, `size` times smaller.
    fn scaled(&self, base: Vec2, size: f64) -> Self {
        let put = |p: Vec2| (p - base) * (1.0 / size);
        let lay = |line: Track| Track {
            // The nearest point of the line, so that one far away does not bring rounding in.
            at: put(base + line.normal() * -line.away(base)),
            along: line.along,
        };
        match *self {
            Self::Through(p) => Self::Through(put(p)),
            Self::Place(p, q) => Self::Place(put(p), put(q)),
            Self::ToLine(p, line) => Self::ToLine(put(p), lay(line)),
            Self::ToCircle(p, centre, r) => Self::ToCircle(put(p), put(centre), r / size),
            Self::Align(a, b) => Self::Align(lay(a), lay(b)),
            Self::Itself(line) => Self::Itself(lay(line)),
        }
    }

    /// Whether the crease does what the condition says. Everything is about as large as 1 here.
    fn is_met(&self, crease: &Crease) -> bool {
        let miss = match *self {
            Self::Through(p) => crease.side(p),
            Self::Place(p, q) => crease.image(p).distance(q),
            Self::ToLine(p, line) => line.away(crease.image(p)),
            Self::ToCircle(p, centre, r) => crease.image(p).distance(centre) - r,
            Self::Align(a, b) => {
                let turned = crease.image(a.at + a.along) - crease.image(a.at);
                b.away(crease.image(a.at))
                    .abs()
                    .max(cross(turned, b.along).abs())
            }
            Self::Itself(line) => cross(crease.normal, line.along),
        };
        miss.abs() <= PARAMETER_TOLERANCE
    }

    /// The offsets a crease with the unit normal `n` can have when it meets this condition alone.
    fn offsets(&self, n: Vec2) -> Vec<f64> {
        match *self {
            Self::Through(p) => vec![dot(n, p)],
            Self::ToLine(p, line) => {
                let across = 2.0 * dot(n, line.normal());
                if across == 0.0 {
                    Vec::new()
                } else {
                    vec![dot(n, p) - line.away(p) / across]
                }
            }
            Self::ToCircle(p, centre, r) => {
                let (a, b) = (dot(n, p + centre), dot(n, p) * dot(n, centre));
                let v = p - centre;
                let rest = a * a / 4.0 - b - (dot(v, v) - r * r) / 4.0;
                // Where the circle is only just reached the two folds are one.
                let root = if rest.abs() <= PARAMETER_TOLERANCE * PARAMETER_TOLERANCE {
                    0.0
                } else {
                    rest.sqrt()
                };
                if root.is_nan() {
                    Vec::new()
                } else {
                    vec![a / 2.0 - root, a / 2.0 + root]
                }
            }
            Self::Place(..) | Self::Align(..) | Self::Itself(_) => Vec::new(),
        }
    }
}

/// A polynomial in `t`, the constant first.
type Poly = Vec<f64>;

fn times(a: &[f64], b: &[f64]) -> Poly {
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// `a + k b`.
fn plus(a: &[f64], b: &[f64], k: f64) -> Poly {
    let at = |p: &[f64], i: usize| p.get(i).copied().unwrap_or(0.0);
    (0..a.len().max(b.len()))
        .map(|i| at(a, i) + k * at(b, i))
        .collect()
}

/// What a condition says of the offset `d` of a crease whose normal is `e + t f`, for `e` and `f` at right angles.
enum Offset {
    /// `d = N / D`.
    Quotient(Poly, Poly),
    /// `d² - a d + b = 0`.
    Round(Poly, Poly),
}

fn offset_of(task: &Task, e: Vec2, f: Vec2) -> Option<Offset> {
    let along = |v: Vec2| vec![dot(e, v), dot(f, v)];
    let square = [1.0, 0.0, 1.0];
    Some(match *task {
        Task::Through(p) => Offset::Quotient(along(p), vec![1.0]),
        Task::ToLine(p, line) => {
            let across = along(line.normal() * 2.0);
            let both = times(&along(p), &across);
            Offset::Quotient(plus(&both, &square, -line.away(p)), across)
        }
        Task::ToCircle(p, centre, r) => {
            let v = p - centre;
            let both = times(&along(p), &along(centre));
            let b = plus(&both, &square, (dot(v, v) - r * r) / 4.0);
            Offset::Round(along(p + centre), b)
        }
        Task::Place(..) | Task::Align(..) | Task::Itself(_) => return None,
    })
}

/// The polynomial whose roots are the directions in which both conditions can be met.
fn directions(first: &Task, second: &Task, e: Vec2, f: Vec2) -> Option<Poly> {
    let met = |n: &Poly, d: &Poly, a: &Poly, b: &Poly| {
        let mixed = times(&times(n, d), a);
        plus(
            &plus(&times(n, n), &mixed, -1.0),
            &times(&times(d, d), b),
            1.0,
        )
    };
    Some(match (offset_of(first, e, f)?, offset_of(second, e, f)?) {
        (Offset::Quotient(n1, d1), Offset::Quotient(n2, d2)) => {
            plus(&times(&n1, &d2), &times(&n2, &d1), -1.0)
        }
        (Offset::Quotient(n, d), Offset::Round(a, b))
        | (Offset::Round(a, b), Offset::Quotient(n, d)) => met(&n, &d, &a, &b),
        (Offset::Round(a1, b1), Offset::Round(a2, b2)) => {
            met(&plus(&b1, &b2, -1.0), &plus(&a1, &a2, -1.0), &a1, &b1)
        }
    })
}

/// Every crease that meets both of two conditions that each leave it one way to move.
fn both(first: &Task, second: &Task) -> Vec<Crease> {
    let mut found: Vec<Crease> = Vec::new();
    let mut add = |n: Vec2| {
        let mut here: Vec<Crease> = Vec::new();
        for d in [first, second].iter().flat_map(|task| task.offsets(n)) {
            let Some(crease) = Crease::new(n, d) else {
                continue;
            };
            let known = here
                .iter()
                .any(|c| (c.offset - crease.offset).abs() <= PARAMETER_TOLERANCE);
            if !known && first.is_met(&crease) && second.is_met(&crease) {
                here.push(crease);
            }
        }
        found.extend(here);
    };
    match (first, second) {
        (Task::Itself(_), Task::Itself(_)) => {}
        (Task::Itself(line), _) | (_, Task::Itself(line)) => add(line.along),
        _ => {
            // A direction that is a root itself would be the infinity of `t`: of several the farthest from one is taken.
            let best = (0..8)
                .filter_map(|i| {
                    let a = 0.1 + std::f64::consts::PI * f64::from(i) / 8.0;
                    let e = Vec2::new(a.cos(), a.sin());
                    let f = Vec2::new(-e.y, e.x);
                    let p = directions(first, second, e, f)?;
                    Some((p.last()?.abs(), e, f, p))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, e, f, p)) = best {
                let size = p.iter().fold(0.0, |m: f64, c| m.max(c.abs()));
                // The conditions can say the same: then nothing is left to choose from, or everything.
                if size > PARAMETER_TOLERANCE * PARAMETER_TOLERANCE {
                    for t in roots(&p) {
                        let n = e + f * t;
                        add(n * (1.0 / n.length()));
                    }
                }
            }
        }
    }
    found
}

/// Every fold that does what the conditions say, with its number. A fold that two came together in is there twice.
fn folds(tasks: &[Task]) -> Vec<(u8, Crease)> {
    let places: Vec<Vec2> = tasks.iter().flat_map(Task::places).collect();
    let Some(base) = places.first().copied() else {
        return Vec::new();
    };
    let size = places.iter().map(|p| p.distance(base)).fold(0.0, f64::max);
    let size = if size > 0.0 { size } else { 1.0 };
    let tasks: Vec<Task> = tasks.iter().map(|t| t.scaled(base, size)).collect();
    let found: Vec<(u8, Crease)> = match tasks[..] {
        [Task::Place(p, q)] => Crease::between(p, q).map(|c| (0, c)).into_iter().collect(),
        [Task::Align(a, b)] => aligned(a, b),
        [Task::Through(p), Task::Through(q)] => {
            let n = Vec2::new(p.y - q.y, q.x - p.x);
            let crease = Crease::new(n, dot(n, (p + q) * 0.5));
            crease.map(|c| (0, c)).into_iter().collect()
        }
        [first, second] => numbered(&first, &second, both(&first, &second)),
        _ => Vec::new(),
    };
    found
        .into_iter()
        .map(|(i, c)| {
            let offset = c.offset * size + dot(c.normal, base);
            (i, Crease { offset, ..c })
        })
        .collect()
}

/// The two folds that bring a line onto another halve the angles between them; of parallels there is one, in the middle.
fn aligned(a: Track, b: Track) -> Vec<(u8, Crease)> {
    let (m, w) = (a.normal(), b.normal());
    let (c, d) = (dot(m, a.at), dot(w, b.at));
    let whole = |n: Vec2| n.length() > PARAMETER_TOLERANCE;
    [(m + w, c + d), (m - w, c - d)]
        .into_iter()
        .enumerate()
        .filter(|(_, (n, _))| whole(*n))
        .filter_map(|(i, (n, d))| Some((i as u8, Crease::new(n, d)?)))
        // A line already on the other would be folded along itself.
        .filter(|(_, crease)| {
            crease.side(a.at).abs() > 0.0 || cross(crease.along(), a.along) != 0.0
        })
        .collect()
}

/// Numbers the folds, and turns each normal to the side that keeps while the figure is dragged.
fn numbered(first: &Task, second: &Task, found: Vec<Crease>) -> Vec<(u8, Crease)> {
    let line = [first, second].into_iter().find_map(|t| match *t {
        Task::ToLine(p, line) => Some((p, line)),
        _ => None,
    });
    let round = [first, second].into_iter().find_map(|t| match *t {
        Task::ToCircle(p, centre, _) => Some((p, centre)),
        _ => None,
    });
    let mut keyed: Vec<(f64, Crease)> = found
        .into_iter()
        .map(|crease| {
            let (key, keeps) = if let Some((p, line)) = line {
                let landing = crease.image(p) - line.at;
                (dot(landing, line.along), dot(crease.normal, line.normal()))
            } else if let Some((p, centre)) = round {
                let landing = crease.image(p) - centre;
                let through = [first, second].into_iter().find_map(|t| match *t {
                    Task::Through(q) => Some(q - centre),
                    _ => None,
                });
                // With a point on the crease the two landings are mirror images in the line from the centre to it.
                let key = match through {
                    Some(way) => -cross(way, landing),
                    None => landing.y.atan2(landing.x),
                };
                (key, dot(crease.normal, crease.image(p) - p))
            } else {
                (0.0, 1.0)
            };
            let crease = if keeps < 0.0 {
                Crease {
                    normal: crease.normal * -1.0,
                    offset: -crease.offset,
                }
            } else {
                crease
            };
            (key, crease)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let skipped = match (first, second) {
        (Task::ToLine(p, line), Task::ToLine(q, other)) => skipped(*p, *line, *q, *other, &keyed),
        _ => 0,
    };
    keyed
        .into_iter()
        .enumerate()
        .map(|(i, (_, crease))| (i as u8 + skipped, crease))
        .collect()
}

/// How many of the three folds of O6 come before those that are found. The landing places of the first point are the roots
/// of a cubic; those that are missing lie, as one double place, on the other side of the middle of all three.
fn skipped(p: Vec2, line: Track, q: Vec2, other: Track, found: &[(f64, Crease)]) -> u8 {
    if found.is_empty() || found.len() > 2 {
        return 0;
    }
    // The landing place at `u`, from `p`, is `start + u along`, and the crease is midway: every quantity is a polynomial in `u`.
    let start = line.at - p;
    let along = |v: Vec2| vec![dot(start, v), dot(line.along, v)];
    let square = [dot(start, start), 2.0 * dot(start, line.along), 1.0];
    let across = along(other.normal());
    let reach = plus(&square, &along(q - p), -2.0);
    let cubic = plus(&times(&across, &reach), &square, other.away(q));
    let (cube, next) = (cubic[3], cubic[2]);
    if cube.abs() <= PARAMETER_TOLERANCE {
        return 0;
    }
    let middle = -next / (3.0 * cube);
    let mean = found.iter().map(|(u, _)| u).sum::<f64>() / found.len() as f64;
    if mean > middle {
        3 - found.len() as u8
    } else {
        0
    }
}

/// The conditions with their objects where they are, on the sheet or on the paper `on`; `None` when one of them is nowhere.
fn tasks_of(
    index: &Figure,
    conditions: &[FoldCondition],
    positions: &HashMap<ObjectId, Vec2>,
    on: Option<&FoldedPaper>,
) -> Option<Vec<Task>> {
    let curve = |id: &ObjectId| curve_of(index, *id, positions, false);
    let place = |id: &ObjectId| {
        let p = *positions.get(id)?;
        on.map_or(Some(p), |on| on.stack.place(p))
    };
    let track = |id: &ObjectId| match curve(id)? {
        Curve::Straight {
            origin, direction, ..
        } => {
            let motion = match on {
                Some(on) => Some(on.layer(*id, origin)?.motion),
                None => None,
            };
            let at = |p: Vec2| motion.map_or(p, |m| m.go(p));
            Some(Track {
                at: at(origin),
                along: unit(at(origin + direction) - at(origin))?,
            })
        }
        _ => None,
    };
    conditions
        .iter()
        .map(|condition| {
            Some(match condition {
                FoldCondition::Through { point } => Task::Through(place(point)?),
                FoldCondition::Onto { point, target } => {
                    let from = place(point)?;
                    if index.get(target)?.kind.is_point() {
                        Task::Place(from, place(target)?)
                    } else {
                        match curve(target)? {
                            Curve::Straight { .. } => Task::ToLine(from, track(target)?),
                            Curve::Circle { center, radius } if on.is_none() => {
                                Task::ToCircle(from, center, radius)
                            }
                            // Folded paper has a circle in as many pieces as layers.
                            _ => return None,
                        }
                    }
                }
                FoldCondition::Align { line, target } => Task::Align(track(line)?, track(target)?),
                FoldCondition::Itself { line } => Task::Itself(track(line)?),
            })
        })
        .collect()
}

/// Paper that is folded already. The conditions of the next fold hold between the places where things have come to.
pub(crate) struct FoldedPaper<'a> {
    pub stack: &'a Stack,
    /// The layer in which each line is meant.
    pub pieces: &'a [(ObjectId, u32)],
}

impl FoldedPaper<'_> {
    /// The layer of a line that goes through `at` on the sheet.
    fn layer(&self, line: ObjectId, at: Vec2) -> Option<&Layer> {
        match self.pieces.iter().find(|(id, _)| *id == line) {
            Some((_, key)) => self.stack.layer(*key),
            None => self.stack.of(at),
        }
    }
}

/// The crease with its normal to the side of what is brought somewhere, so that it does not turn round while the figure
/// is dragged.
fn oriented(tasks: &[Task], crease: Crease) -> Crease {
    let point = tasks.iter().find_map(|task| match task {
        Task::Place(p, _) | Task::ToLine(p, _) | Task::ToCircle(p, ..) => Some(crease.side(*p)),
        _ => None,
    });
    let line = tasks.iter().find_map(|task| match task {
        Task::Align(line, _) | Task::Itself(line) => Some(dot(crease.normal, line.along)),
        _ => None,
    });
    let ends = match tasks {
        [Task::Through(p), Task::Through(q)] => Some(cross(*q - *p, crease.normal)),
        _ => None,
    };
    if point.or(line).or(ends).is_some_and(|side| side < 0.0) {
        crease.turned()
    } else {
        crease
    }
}

/// The crease of the fold `id`, or `None` when there is no such fold now. On folded paper, or when the paper stays folded, it
/// is where the paper lies then, and its normal goes to the side that [`oriented`] says.
pub(crate) fn crease_of(
    index: &Figure,
    id: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
) -> Option<Crease> {
    let ObjectKind::Fold {
        conditions,
        index: which,
        folded,
    } = &index.get(&id)?.kind
    else {
        return None;
    };
    let before = match folded {
        Some(folded) => Some(index.folded_on(&folded.on, positions)?),
        None => None,
    };
    let paper = (before.as_ref().zip(folded.as_ref())).map(|(before, folded)| FoldedPaper {
        stack: &before.stack,
        pieces: &folded.pieces,
    });
    let tasks = tasks_of(index, conditions, positions, paper.as_ref())?;
    let (_, crease) = folds(&tasks).into_iter().find(|(i, _)| i == which)?;
    Some(if folded.is_some() {
        oriented(&tasks, crease)
    } else {
        crease
    })
}

pub(crate) fn no_longer() -> GeometryError {
    GeometryError::Refused("the paper is not folded like that any more".into())
}

/// What is said of the creases and the points of a sheet beside the drawing.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PaperFacts {
    /// Which of the seven axioms made each crease, where one did.
    pub axioms: BTreeMap<ObjectId, u8>,
    /// Where the points on the sides of the sheet are.
    pub places: BTreeMap<ObjectId, SidePlace>,
}

/// A point on a side of the sheet: how much of the side is before it, from its first corner on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SidePlace {
    pub side: ObjectId,
    pub ratio: f64,
    /// The same as a fraction, if it is one with a denominator below a hundred.
    pub fraction: Option<[u32; 2]>,
}

/// The fraction with the least denominator, below a hundred, that a ratio between 0 and 1 is.
fn fraction(ratio: f64) -> Option<[u32; 2]> {
    (2..100).find_map(|parts| {
        let near = (ratio * f64::from(parts)).round();
        ((ratio * f64::from(parts) - near).abs() <= PARAMETER_TOLERANCE * f64::from(parts))
            .then_some([near as u32, parts])
    })
}

/// One of the folds that do what is asked.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldChoice {
    /// Its number, to keep in the document.
    pub index: u8,
    pub crease: Crease,
    /// Whether the crease goes across the paper.
    pub cuts: bool,
    /// Whether every point that is brought somewhere lands on the paper, and on a segment within its ends.
    pub lands: bool,
    /// Where the crease leaves the paper, if it goes across.
    pub ends: Option<[Vec2; 2]>,
    /// Where the points that are brought somewhere land.
    pub images: Vec<Vec2>,
}

/// A sheet of paper as it lies in the plane.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Anticlockwise; of a round sheet, close together along the rim.
    pub outline: Vec<Vec2>,
    /// The radius of a round sheet.
    pub round: Option<f64>,
}

impl Sheet {
    /// How far the farthest point of the sheet is from the middle.
    pub fn reach(&self) -> f64 {
        self.outline.iter().map(|p| p.length()).fold(0.0, f64::max)
    }

    /// The stretch of the line `origin + t direction` on the paper.
    pub(crate) fn chord(&self, origin: Vec2, direction: Vec2) -> Option<(f64, f64)> {
        let long = direction.length();
        let slack = PARAMETER_TOLERANCE * self.reach();
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        if let Some(r) = self.round {
            let middle = -dot(origin, direction) / (long * long);
            let away = (origin + direction * middle).length();
            let half = (r * r - away * away).max(0.0).sqrt() / long;
            (low, high) = (middle - half, middle + half);
        } else {
            for (a, b) in self.sides() {
                // Inside is where `at + t rate` is not below 0.
                let inward = Vec2::new(a.y - b.y, b.x - a.x) * (1.0 / a.distance(b));
                let (at, rate) = (dot(inward, origin - a), dot(inward, direction));
                if rate.abs() <= PARAMETER_TOLERANCE * long {
                    if at < -slack {
                        return None;
                    }
                } else if rate > 0.0 {
                    low = low.max(-at / rate);
                } else {
                    high = high.min(-at / rate);
                }
            }
        }
        ((high - low) * long > slack).then_some((low, high))
    }

    pub(crate) fn sides(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let n = self.outline.len();
        (0..n).map(move |i| (self.outline[i], self.outline[(i + 1) % n]))
    }

    /// Whether `p` is on the paper, or no farther from it than rounding.
    pub fn holds(&self, p: Vec2) -> bool {
        self.nearest(p).distance(p) <= PARAMETER_TOLERANCE * self.reach()
    }

    /// The point of the paper nearest to `p`.
    pub fn nearest(&self, p: Vec2) -> Vec2 {
        if let Some(r) = self.round {
            let away = p.length();
            return if away <= r { p } else { p * (r / away) };
        }
        if self.sides().all(|(a, b)| cross(b - a, p - a) >= 0.0) {
            return p;
        }
        self.sides()
            .map(|(a, b)| {
                let side = b - a;
                a + side * (dot(p - a, side) / dot(side, side)).clamp(0.0, 1.0)
            })
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            .unwrap_or(p)
    }

    /// Whether there is paper on both sides of the crease.
    pub fn is_cut_by(&self, crease: &Crease) -> bool {
        let slack = PARAMETER_TOLERANCE * self.reach();
        if let Some(r) = self.round {
            return crease.offset.abs() < r - slack;
        }
        let sides = || self.outline.iter().map(|p| crease.side(*p));
        sides().any(|d| d > slack) && sides().any(|d| d < -slack)
    }
}

impl ObjectKind {
    /// Whether this is part of the sheet itself: a corner, a side, the middle or the rim.
    pub fn is_paper(&self) -> bool {
        self.paper_slot().is_some()
    }

    fn paper_slot(&self) -> Option<u32> {
        Some(match self {
            Self::PaperCorner { index } => u32::from(*index),
            Self::PaperEdge { index } => EDGE_SLOT + u32::from(*index),
            Self::PaperMiddle => MIDDLE_SLOT,
            Self::PaperRim => RIM_SLOT,
            _ => return None,
        })
    }
}

impl PaperConfig {
    /// A sheet of this kind in its usual size.
    pub fn of(kind: PaperKind) -> Self {
        let (size, ratio) = match kind {
            PaperKind::Square | PaperKind::RightTriangle => (8.0, None),
            PaperKind::Rectangle => (10.0, Some(std::f64::consts::SQRT_2)),
            PaperKind::Triangle => (9.0, None),
            PaperKind::Pentagon => (5.0, None),
            PaperKind::Hexagon => (4.5, None),
            PaperKind::Octagon => (3.5, None),
            PaperKind::Circle => (4.5, None),
            PaperKind::Drawn => (1.0, None),
        };
        let corners = if kind == PaperKind::Drawn {
            let square = [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)];
            Corners::new(&square.map(|(x, y)| Vec2::new(x, y))).unwrap_or(Corners::NONE)
        } else {
            Corners::NONE
        };
        Self {
            kind,
            size,
            ratio,
            corners,
            colours: PaperColours::default(),
        }
    }

    /// How many corners it has; a round sheet has none.
    pub fn corner_count(&self) -> usize {
        match self.kind {
            PaperKind::Square | PaperKind::Rectangle => 4,
            PaperKind::Triangle | PaperKind::RightTriangle => 3,
            PaperKind::Pentagon => 5,
            PaperKind::Hexagon => 6,
            PaperKind::Octagon => 8,
            PaperKind::Circle => 0,
            PaperKind::Drawn => self.corners.as_slice().len(),
        }
    }

    pub fn is_valid(&self) -> bool {
        let drawn = self.kind == PaperKind::Drawn;
        let size = if drawn {
            self.size == 1.0
        } else {
            (MIN_PAPER..=MAX_PAPER).contains(&self.size)
        };
        let ratio = match self.ratio {
            Some(ratio) => {
                self.kind == PaperKind::Rectangle
                    && (1.0 / MAX_PAPER_RATIO..=MAX_PAPER_RATIO).contains(&ratio)
            }
            None => self.kind != PaperKind::Rectangle,
        };
        let corners = self.corners.as_slice();
        let shape = if drawn {
            let n = corners.len();
            let far = |p: &Vec2| p.is_valid() && p.length() <= MAX_PAPER;
            // Every corner turns left, and all of them together go round once.
            let turn = |i: usize| {
                let (a, b, c) = (corners[i], corners[(i + 1) % n], corners[(i + 2) % n]);
                (cross(b - a, c - b), dot(b - a, c - b))
            };
            (3..=MAX_PAPER_CORNERS).contains(&n)
                && corners.iter().all(far)
                && (0..n).all(|i| turn(i).0 > PARAMETER_TOLERANCE)
                && (0..n).map(|i| turn(i).0.atan2(turn(i).1)).sum::<f64>()
                    < 3.0 * std::f64::consts::PI
        } else {
            corners.is_empty()
        };
        size && ratio && shape
    }

    /// The corners anticlockwise from the lower left; none for a round sheet.
    pub fn corners(&self) -> Vec<Vec2> {
        let s = self.size;
        let rectangle = |w: f64, h: f64| {
            let (x, y) = (w / 2.0, h / 2.0);
            vec![
                Vec2::new(-x, -y),
                Vec2::new(x, -y),
                Vec2::new(x, y),
                Vec2::new(-x, y),
            ]
        };
        match self.kind {
            PaperKind::Square => rectangle(s, s),
            PaperKind::Rectangle => rectangle(s, s / self.ratio.unwrap_or(1.0)),
            PaperKind::RightTriangle => rectangle(s, s)
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i != 2)
                .map(|(_, p)| p)
                .collect(),
            PaperKind::Circle => Vec::new(),
            PaperKind::Drawn => self.corners.as_slice().to_vec(),
            PaperKind::Triangle | PaperKind::Pentagon | PaperKind::Hexagon | PaperKind::Octagon => {
                let n = self.corner_count();
                let part = std::f64::consts::TAU / n as f64;
                let r = s / (2.0 * (part / 2.0).sin());
                (0..n)
                    .map(|i| {
                        let a = -std::f64::consts::FRAC_PI_2 - part / 2.0 + part * i as f64;
                        Vec2::new(a.cos(), a.sin()) * r
                    })
                    .collect()
            }
        }
    }

    pub fn sheet(&self) -> Sheet {
        if self.kind == PaperKind::Circle {
            let part = std::f64::consts::TAU / ROUND_CORNERS as f64;
            return Sheet {
                outline: (0..ROUND_CORNERS)
                    .map(|i| part * i as f64)
                    .map(|a| Vec2::new(a.cos(), a.sin()) * self.size)
                    .collect(),
                round: Some(self.size),
            };
        }
        Sheet {
            outline: self.corners(),
            round: None,
        }
    }

    /// The parts it has as objects, each with its place among the IDs of the sheet.
    fn parts(&self) -> Vec<ObjectKind> {
        if self.kind == PaperKind::Circle {
            return vec![ObjectKind::PaperMiddle, ObjectKind::PaperRim];
        }
        let n = self.corner_count() as u8;
        (0..n)
            .map(|index| ObjectKind::PaperCorner { index })
            .chain((0..n).map(|index| ObjectKind::PaperEdge { index }))
            .collect()
    }

    /// The same sheet, larger where it must be to have every one of `points` on it. A drawn one stays as it is drawn.
    fn holding(&self, points: &[Vec2]) -> Self {
        let sheet = self.sheet();
        let need = |p: &Vec2| match sheet.round {
            Some(r) => p.length() / r,
            None => sheet
                .sides()
                .map(|(a, b)| {
                    let out = Vec2::new(b.y - a.y, a.x - b.x);
                    dot(out, *p) / dot(out, a)
                })
                .fold(0.0, f64::max),
        };
        let most = points.iter().map(need).fold(0.0, f64::max);
        if most <= 1.0 || self.kind == PaperKind::Drawn {
            return *self;
        }
        Self {
            size: round_up(self.size * most).min(MAX_PAPER),
            ..*self
        }
    }
}

impl Construction {
    /// Whether this document is a sheet of paper that is folded.
    pub fn is_origami(&self) -> bool {
        self.geometry.family == GeometryFamily::Origami
    }

    /// An origami document with nothing but a square sheet.
    pub fn new_origami() -> Self {
        let mut out = Self {
            geometry: GeometryConfig::new(GeometryFamily::Origami),
            ..Self::new()
        };
        out.add_paper_parts();
        out
    }

    fn paper(&self) -> Option<&PaperConfig> {
        self.geometry.paper.as_ref()
    }

    /// The sheet of an origami document.
    pub fn paper_sheet(&self) -> Option<Sheet> {
        self.paper().map(PaperConfig::sheet)
    }

    /// Where a corner or the middle of the sheet is.
    pub(crate) fn paper_point(&self, kind: &ObjectKind) -> Option<Vec2> {
        let paper = self.paper()?;
        match kind {
            ObjectKind::PaperCorner { index } => paper.corners().get(usize::from(*index)).copied(),
            ObjectKind::PaperMiddle => (paper.kind == PaperKind::Circle).then_some(Vec2::ZERO),
            _ => None,
        }
    }

    /// The ends of a side of the sheet.
    pub(crate) fn paper_side(&self, index: u8) -> Option<(Vec2, Vec2)> {
        let corners = self.paper()?.corners();
        let i = usize::from(index);
        let from = *corners.get(i)?;
        Some((from, corners[(i + 1) % corners.len()]))
    }

    /// The sheet with one corner moved to `at`; `None` when that is no corner that can be moved.
    pub fn paper_with_corner(&self, id: ObjectId, at: Vec2) -> Option<PaperConfig> {
        let ObjectKind::PaperCorner { index } = self.get(id)?.kind else {
            return None;
        };
        let paper = self.paper().filter(|p| p.kind == PaperKind::Drawn)?;
        let mut corners = paper.corners();
        *corners.get_mut(usize::from(index))? = at;
        Some(PaperConfig {
            corners: Corners::new(&corners)?,
            ..*paper
        })
    }

    /// The points at the ends of a segment or of a side of the sheet.
    pub(crate) fn segment_ends(&self, kind: &ObjectKind) -> Option<(ObjectId, ObjectId)> {
        match *kind {
            ObjectKind::Segment { start, end } => Some((start, end)),
            ObjectKind::PaperEdge { index } => {
                let base = self.paper_base()?;
                let next = (usize::from(index) + 1) % self.paper()?.corner_count();
                Some((
                    ObjectId(base + u32::from(index)),
                    ObjectId(base + next as u32),
                ))
            }
            _ => None,
        }
    }

    /// The middle and the radius of a round sheet.
    pub(crate) fn paper_rim(&self) -> Option<(Vec2, f64)> {
        let paper = self.paper()?;
        (paper.kind == PaperKind::Circle).then_some((Vec2::ZERO, paper.size))
    }

    /// The ID the first corner of the sheet has or would have.
    fn paper_base(&self) -> Option<u32> {
        self.objects
            .iter()
            .find_map(|o| o.id.0.checked_sub(o.kind.paper_slot()?))
    }

    /// The first letter that names nothing yet, for a new point on paper: they go on from its corners. O is the middle of a
    /// round sheet.
    pub(crate) fn next_letter(&self) -> Option<String> {
        self.is_origami().then_some(())?;
        ('A'..='Z')
            .filter(|c| *c != 'O')
            .map(String::from)
            .find(|name| !self.names(name))
    }

    fn names(&self, name: &str) -> bool {
        self.objects
            .iter()
            .any(|o| o.label.as_deref() == Some(name))
    }

    /// Adds what the sheet has and the document has not.
    fn add_paper_parts(&mut self) {
        let Some(paper) = self.geometry.paper else {
            return;
        };
        let base = self.paper_base().unwrap_or_else(|| {
            let base = self.next_id;
            self.next_id += SLOTS;
            base
        });
        let mut at = 0;
        for kind in paper.parts() {
            let id = ObjectId(base + kind.paper_slot().unwrap_or(0));
            if let Some(known) = self.objects.iter().position(|o| o.id == id) {
                at = known + 1;
                continue;
            }
            let name = match kind {
                ObjectKind::PaperCorner { index } => Some(char::from(b'A' + index).to_string()),
                ObjectKind::PaperMiddle => Some("O".to_string()),
                _ => None,
            };
            let label = name.and_then(|name| {
                if self.names(&name) {
                    self.next_letter()
                } else {
                    Some(name)
                }
            });
            // The sheet lies under what is on it.
            self.objects.insert(
                at,
                GeometryObject {
                    id,
                    kind,
                    label,
                    hidden: false,
                    layer: 0,
                    style: None,
                    folds: Vec::new(),
                },
            );
            at += 1;
        }
    }

    pub(crate) fn validate_origami(&self) -> Result<(), GeometryError> {
        let wrong = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        if !self.solids.is_empty() || !self.space.is_empty() {
            return wrong("solids are not supported in origami");
        }
        if !self.objects.iter().all(|o| self.kind_supported(&o.kind)) {
            return wrong("some of these objects are not supported in origami");
        }
        let (Some(paper), Some(base)) = (self.paper(), self.paper_base()) else {
            return wrong("the sheet of paper is missing");
        };
        let mut parts: Vec<&GeometryObject> =
            self.objects.iter().filter(|o| o.kind.is_paper()).collect();
        parts.sort_by_key(|o| o.id);
        let wanted = paper.parts();
        let fits = parts.len() == wanted.len()
            && parts.iter().zip(&wanted).all(|(o, kind)| {
                o.kind == *kind && Some(o.id.0) == kind.paper_slot().map(|slot| base + slot)
            });
        if fits {
            Ok(())
        } else {
            wrong("the corners and sides do not belong to the sheet of paper")
        }
    }

    /// The figure on the paper without the paper: its corners are points and its sides segments of the Euclidean plane.
    /// `None` when this is no origami document.
    pub(crate) fn off_paper(&self) -> Option<Self> {
        let paper = self.paper()?;
        let (corners, base) = (paper.corners(), self.paper_base()?);
        let corner = |i: usize| ObjectId(base + (i % corners.len().max(1)) as u32);
        let mut out = self.clone();
        for object in &mut out.objects {
            object.folds.clear();
            object.kind = match object.kind {
                ObjectKind::PaperCorner { index } => ObjectKind::Point {
                    position: *corners.get(usize::from(index))?,
                },
                ObjectKind::PaperMiddle => ObjectKind::Point {
                    position: Vec2::ZERO,
                },
                ObjectKind::PaperEdge { index } => ObjectKind::Segment {
                    start: corner(usize::from(index)),
                    end: corner(usize::from(index) + 1),
                },
                ObjectKind::PaperRim => ObjectKind::CircleRadius {
                    center: ObjectId(base + MIDDLE_SLOT),
                    radius: paper.size,
                },
                _ => continue,
            };
        }
        out.geometry = GeometryConfig::new(GeometryFamily::Euclidean);
        Some(out)
    }

    fn free_points(&self) -> impl Iterator<Item = (ObjectId, Vec2)> + '_ {
        self.objects.iter().filter_map(|o| match o.kind {
            ObjectKind::Point { position } => Some((o.id, position)),
            _ => None,
        })
    }

    /// The same construction on a sheet of paper that is large enough for every point, or on another sheet, where a point
    /// beside the new one goes to its nearest place. Refused when something has no meaning there or was built on a corner or
    /// side the sheet does not have; with `remove`, that is deleted instead, with what is built on it.
    pub(crate) fn on_paper(
        &self,
        paper: PaperConfig,
        remove: bool,
    ) -> Result<Result<Self, Blockers>, GeometryError> {
        if !paper.is_valid() {
            return Err(GeometryError::InvalidProject(
                "there is no sheet of this shape and size".into(),
            ));
        }
        let mut out = if self.is_origami() {
            self.clone()
        } else {
            match self.switched(GeometryFamily::Euclidean, remove)? {
                Ok(flat) => flat,
                Err(blockers) => return Ok(Err(blockers)),
            }
        };
        let mut blockers = if self.is_origami() {
            Blockers::default()
        } else {
            out.unsupported_in(GeometryFamily::Origami)
        };
        let paper = if self.is_origami() {
            let sheet = paper.sheet();
            for object in &mut out.objects {
                if let ObjectKind::Point { position } = &mut object.kind {
                    *position = sheet.nearest(*position);
                }
            }
            paper
        } else {
            let points: Vec<(ObjectId, Vec2)> = out.free_points().collect();
            let paper = paper.holding(&points.iter().map(|(_, p)| *p).collect::<Vec<_>>());
            let sheet = paper.sheet();
            let outside = points.iter().filter(|(_, p)| !sheet.holds(*p));
            blockers.objects.extend(outside.map(|(id, _)| *id));
            paper
        };
        let parts = paper.parts();
        let gone: Vec<ObjectId> = (out.objects.iter())
            .filter(|o| o.kind.is_paper() && !parts.contains(&o.kind))
            .map(|o| o.id)
            .collect();
        let graph = out.dependency_graph();
        let built = gone.iter().flat_map(|id| graph.descendants(*id));
        blockers.objects.extend(built);
        blockers.objects.sort_unstable();
        blockers.objects.dedup();
        if !blockers.is_empty() {
            if !remove {
                return Ok(Err(blockers));
            }
            out.drop_blockers(&blockers, GeometryFamily::Origami)?;
        }
        out.objects.retain(|o| !gone.contains(&o.id));
        out.geometry = GeometryConfig {
            paper: Some(paper),
            ..GeometryConfig::new(GeometryFamily::Origami)
        };
        out.add_paper_parts();
        out.validate()?;
        Ok(Ok(out))
    }

    /// The sheet in another size, proportion or colour. What is on it stays in the same part of it.
    pub(crate) fn with_paper(&self, paper: PaperConfig) -> Result<Self, GeometryError> {
        let was = (self.geometry.paper)
            .filter(|p| p.kind == paper.kind && p.corner_count() == paper.corner_count());
        let Some(was) = was.filter(|_| paper.is_valid()) else {
            return Err(GeometryError::InvalidProject(
                "a sheet can only change its size and proportion here".into(),
            ));
        };
        let mut out = self.clone();
        out.geometry.paper = Some(paper);
        let wide = paper.size / was.size;
        let high = wide * was.ratio.unwrap_or(1.0) / paper.ratio.unwrap_or(1.0);
        let sheet = paper.sheet();
        for object in &mut out.objects {
            match &mut object.kind {
                ObjectKind::Point { position } => {
                    *position = sheet.nearest(Vec2::new(position.x * wide, position.y * high));
                }
                ObjectKind::Text {
                    position,
                    anchor: None,
                    ..
                } => *position = Vec2::new(position.x * wide, position.y * high),
                ObjectKind::CircleRadius { radius: length, .. }
                | ObjectKind::Offset { length, .. } => *length *= wide,
                _ => {}
            }
        }
        out.validate()?;
        Ok(out)
    }

    /// Whether these conditions make a fold: one that says all, or two that each leave one way to move.
    pub(crate) fn check_fold(&self, conditions: &[FoldCondition]) -> Result<(), GeometryError> {
        let point = |id: ObjectId| match self.get(id) {
            Some(o) if o.kind.is_point() => Ok(()),
            Some(_) => Err(GeometryError::ExpectedPoint(id)),
            None => Err(GeometryError::UnknownObject(id)),
        };
        // An equation may be that of a line; whether it is one is seen when it is worked out.
        let line = |id: ObjectId| match self.get(id) {
            Some(o) if o.kind.is_straight() || matches!(o.kind, ObjectKind::Implicit { .. }) => {
                Ok(())
            }
            Some(_) => Err(GeometryError::ExpectedStraight(id)),
            None => Err(GeometryError::UnknownObject(id)),
        };
        let wrong = || Err(GeometryError::DegenerateDefinition);
        let mut whole = 0;
        for condition in conditions {
            match *condition {
                FoldCondition::Through { point: id } => point(id)?,
                FoldCondition::Onto {
                    point: from,
                    target,
                } => {
                    point(from)?;
                    if point(target).is_ok() {
                        whole += 1;
                    } else if !self.get(target).is_some_and(|o| o.kind.is_circle()) {
                        line(target)?;
                    }
                    if from == target {
                        return wrong();
                    }
                }
                FoldCondition::Align { line: from, target } => {
                    line(from)?;
                    line(target)?;
                    whole += 1;
                    if from == target {
                        return wrong();
                    }
                }
                FoldCondition::Itself { line: id } => line(id)?,
            }
        }
        match (conditions, whole) {
            ([_], 1) => Ok(()),
            ([FoldCondition::Itself { .. }, FoldCondition::Itself { .. }], _) => wrong(),
            ([a, b], 0) if a != b => Ok(()),
            _ => wrong(),
        }
    }

    /// Which of the seven axioms the conditions are; none when a circle is among them.
    pub fn fold_axiom(&self, conditions: &[FoldCondition]) -> Option<u8> {
        use FoldCondition::{Align, Itself, Onto, Through};
        let round = |c: &FoldCondition| matches!(c, Onto { target, .. } if self.get(*target).is_some_and(|o| o.kind.is_circle()));
        if conditions.iter().any(round) {
            return None;
        }
        match conditions {
            [Through { .. }, Through { .. }] => Some(1),
            [Onto { .. }] => Some(2),
            [Align { .. }] => Some(3),
            [Through { .. }, Itself { .. }] | [Itself { .. }, Through { .. }] => Some(4),
            [Through { .. }, Onto { .. }] | [Onto { .. }, Through { .. }] => Some(5),
            [Onto { .. }, Onto { .. }] => Some(6),
            [Onto { .. }, Itself { .. }] | [Itself { .. }, Onto { .. }] => Some(7),
            _ => None,
        }
    }

    /// What a drawing says of its creases and of the points on the sides of its sheet.
    pub fn paper_facts(&self) -> PaperFacts {
        let mut out = PaperFacts::default();
        for object in &self.objects {
            if let ObjectKind::Fold { conditions, .. } = &object.kind {
                if let Some(axiom) = self.fold_axiom(conditions) {
                    out.axioms.insert(object.id, axiom);
                }
            }
        }
        let (Some(paper), Some(sheet)) = (self.paper(), self.paper_sheet()) else {
            return out;
        };
        let (corners, slack) = (paper.corners(), PARAMETER_TOLERANCE * sheet.reach());
        for (id, p) in self.positions() {
            let part = |o: &crate::GeometryObject| o.kind.is_paper();
            if self.get(id).is_none_or(part) {
                continue;
            }
            for side in &self.objects {
                let ObjectKind::PaperEdge { index } = side.kind else {
                    continue;
                };
                let i = usize::from(index);
                let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                let long = a.distance(b);
                let along = (b - a) * (1.0 / long);
                let (at, off) = (dot(along, p - a), cross(along, p - a));
                // At a corner it is on no side more than on the other.
                if off.abs() <= slack && at > slack && at < long - slack {
                    let (side, ratio) = (side.id, at / long);
                    let fraction = fraction(ratio);
                    let place = SidePlace {
                        side,
                        ratio,
                        fraction,
                    };
                    out.places.insert(id, place);
                    break;
                }
            }
        }
        out
    }

    /// Every fold that does what the conditions say, each once.
    pub fn fold_choices(
        &self,
        conditions: &[FoldCondition],
    ) -> Result<Vec<FoldChoice>, GeometryError> {
        self.fold_choices_on(conditions, &[], &[])
    }

    /// The same on paper that the folds `on` have been kept in, with the layer in which each line is meant.
    pub fn fold_choices_on(
        &self,
        conditions: &[FoldCondition],
        on: &[ObjectId],
        pieces: &[(ObjectId, u32)],
    ) -> Result<Vec<FoldChoice>, GeometryError> {
        self.check_fold(conditions)?;
        let positions = self.positions();
        let index = Figure::of(self);
        let sheet = self.paper_sheet();
        let before = (!on.is_empty())
            .then(|| index.folded_on(on, &positions).ok_or_else(no_longer))
            .transpose()?;
        let paper = before.as_ref().map(|before| FoldedPaper {
            stack: &before.stack,
            pieces,
        });
        let place = |id: &ObjectId| {
            let p = *positions.get(id)?;
            (paper.as_ref()).map_or(Some(p), |paper| paper.stack.place(p))
        };
        let mut out: Vec<FoldChoice> = Vec::new();
        let tasks = tasks_of(&index, conditions, &positions, paper.as_ref()).unwrap_or_default();
        for (i, crease) in folds(&tasks) {
            let crease = oriented(&tasks, crease);
            let same = |c: &FoldChoice| {
                let size = sheet.as_ref().map_or(1.0, Sheet::reach);
                // A crease two folds have come together in is known only half as precisely as others.
                let close = PARAMETER_TOLERANCE.sqrt();
                cross(c.crease.normal, crease.normal).abs() <= close
                    && c.crease.side(crease.foot(Vec2::ZERO)).abs() <= close * size
            };
            if out.iter().any(same) {
                continue;
            }
            let lands = conditions.iter().all(|condition| {
                let FoldCondition::Onto { point, target } = condition else {
                    return true;
                };
                let Some(at) = place(point).map(|p| crease.image(p)) else {
                    return false;
                };
                let within = match curve_of(&index, *target, &positions, false) {
                    Some(Curve::Straight {
                        origin,
                        direction,
                        min,
                        max,
                    }) => {
                        // Where it is on the sheet, and whether that is in the layer that was meant.
                        let layer = paper.as_ref().and_then(|p| p.layer(*target, origin));
                        let on = layer.map_or(at, |l| l.motion.back(at));
                        let t = dot(on - origin, direction) / dot(direction, direction);
                        crate::in_range(t, min, max)
                            && (paper.as_ref().zip(layer)).is_none_or(|(p, l)| p.stack.holds(l, on))
                    }
                    _ => true,
                };
                within
                    && match (&paper, &sheet) {
                        (Some(paper), _) => paper.stack.at(at).next().is_some(),
                        (None, sheet) => sheet.as_ref().is_none_or(|s| s.holds(at)),
                    }
            });
            let chord = match (&paper, &sheet) {
                (Some(paper), _) => paper.stack.chord(&crease),
                (None, Some(sheet)) if sheet.is_cut_by(&crease) => {
                    sheet.chord(crease.foot(Vec2::ZERO), crease.along())
                }
                _ => None,
            };
            let cuts = chord.is_some() || sheet.is_none();
            let (foot, along) = (crease.foot(Vec2::ZERO), crease.along());
            out.push(FoldChoice {
                index: i,
                crease,
                cuts,
                lands,
                ends: chord.map(|(low, high)| [foot + along * low, foot + along * high]),
                images: conditions
                    .iter()
                    .filter_map(|c| match c {
                        FoldCondition::Onto { point, .. } => place(point),
                        _ => None,
                    })
                    .map(|p| crease.image(p))
                    .collect(),
            });
        }
        Ok(out)
    }

    /// The crease that takes the place `grabbed` as near to `to` as the condition given before allows, if there was one:
    /// the paper under a hand that pulls it. `None` while it is not pulled anywhere.
    pub fn fold_toward(
        &self,
        before: Option<&FoldCondition>,
        grabbed: Vec2,
        to: Vec2,
        on: &[ObjectId],
        pieces: &[(ObjectId, u32)],
    ) -> Option<Crease> {
        const LOOKS: usize = 180;
        let Some(before) = before else {
            return Crease::between(grabbed, to);
        };
        let (index, positions) = (Figure::of(self), self.positions());
        let folded = match on {
            [] => None,
            on => Some(index.folded_on(on, &positions)?),
        };
        let paper = folded.as_ref().map(|folded| FoldedPaper {
            stack: &folded.stack,
            pieces,
        });
        let before = std::slice::from_ref(before);
        let tasks = tasks_of(&index, before, &positions, paper.as_ref())?;
        let task = tasks.first()?;
        if let Task::Itself(line) = task {
            let pull = line.along * dot(line.along, to - grabbed);
            return Crease::between(grabbed, grabbed + pull);
        }
        // Every direction in turn, then the best one more closely.
        let near = |turn: f64, which: usize| {
            let normal = Vec2::new(turn.cos(), turn.sin());
            let offset = *task.offsets(normal).get(which)?;
            let crease = Crease { normal, offset };
            Some((crease.image(grabbed).distance(to), crease))
        };
        let step = std::f64::consts::PI / LOOKS as f64;
        let looks = (0..LOOKS).flat_map(|i| [(i as f64 * step, 0), (i as f64 * step, 1)]);
        let (_, mut turn, which) = looks
            .filter_map(|(turn, which)| near(turn, which).map(|(away, _)| (away, turn, which)))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let mut width = step;
        while width > PARAMETER_TOLERANCE {
            width /= 2.0;
            let best = [turn - width, turn, turn + width]
                .into_iter()
                .filter_map(|t| near(t, which).map(|(away, _)| (away, t)))
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
            turn = best.1;
        }
        near(turn, which).map(|(_, crease)| crease)
    }

    /// Adds the crease of a fold.
    pub fn add_fold(
        &mut self,
        conditions: Vec<FoldCondition>,
        index: u8,
    ) -> Result<ObjectId, GeometryError> {
        self.require_plane()?;
        let choices = self.fold_choices(&conditions)?;
        let choice = choices
            .iter()
            .find(|c| c.index == index)
            .ok_or_else(|| GeometryError::Refused("there is no such fold".into()))?;
        if !choice.cuts {
            return Err(GeometryError::Refused(
                "this crease does not go across the paper".into(),
            ));
        }
        let folded = None;
        let id = self.push_object(ObjectKind::Fold {
            conditions,
            index,
            folded,
        })?;
        self.set_style(id, Some(Self::crease_style()))?;
        Ok(id)
    }

    /// A crease on paper that was opened again: thin and dashed.
    pub(crate) fn crease_style() -> Style {
        Style {
            dash: Dash::Dashed,
            width: Some(1.4),
            ..Style::default()
        }
    }

    /// The crease of a fold that is there.
    pub fn crease(&self, id: ObjectId) -> Option<Crease> {
        Figure::of(self).crease(id, &self.positions())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;

    /// The same numbers every time.
    struct Dice(u64);
    impl Dice {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        fn within(&mut self, reach: f64) -> f64 {
            (2.0 * self.next() - 1.0) * reach
        }
        fn place(&mut self) -> Vec2 {
            Vec2::new(self.within(4.0), self.within(4.0))
        }
        fn track(&mut self) -> Track {
            let a = self.within(std::f64::consts::PI);
            Track {
                at: self.place(),
                along: Vec2::new(a.cos(), a.sin()),
            }
        }
    }

    fn line(a: (f64, f64), b: (f64, f64)) -> Track {
        let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
        Track {
            at: a,
            along: (b - a) * (1.0 / a.distance(b)),
        }
    }

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// Whether the crease does what is asked, in the coordinates of the document.
    fn does(tasks: &[Task], crease: &Crease) -> bool {
        tasks.iter().all(|t| {
            let miss = match *t {
                Task::Through(p) => crease.side(p),
                Task::Place(p, q) => crease.image(p).distance(q),
                Task::ToLine(p, l) => l.away(crease.image(p)),
                Task::ToCircle(p, o, r) => crease.image(p).distance(o) - r,
                Task::Align(a, b) => {
                    let ends = [a.at, a.at + a.along * 5.0];
                    let far = ends.map(|p| b.away(crease.image(p)).abs());
                    far[0].max(far[1])
                }
                Task::Itself(l) => l.away(crease.image(l.at)),
            };
            miss.abs() < 1e-7
        })
    }

    /// How many creases there are, by looking at every direction: the difference of the two offsets changes its sign.
    fn counted(a: &Task, b: &Task) -> usize {
        const LOOKS: usize = 40_000;
        let gap = |i: usize| {
            let turn = std::f64::consts::PI * (i as f64 + 0.137) / LOOKS as f64;
            let n = at(turn.cos(), turn.sin());
            let weight = |t: &Task| match t {
                Task::ToLine(_, l) => dot(n, l.normal()),
                _ => 1.0,
            };
            // Without the poles: a difference of two offsets times what they are divided by.
            (a.offsets(n)[0] - b.offsets(n)[0]) * weight(a) * weight(b)
        };
        let odd = matches!((a, b), (Task::ToLine(..), Task::ToLine(..)));
        let mut last = gap(0);
        let first = last;
        let mut count = 0;
        for i in 1..LOOKS {
            let now = gap(i);
            count += usize::from(now * last < 0.0);
            last = now;
        }
        // A half turn takes the cubic to its negative, and a quadratic to itself.
        count + usize::from((last * first < 0.0) != odd)
    }

    #[test]
    fn every_fold_does_what_is_asked_and_none_is_missed() {
        let mut dice = Dice(7);
        for round in 0..3000 {
            let (p, q) = (dice.place(), dice.place());
            let (l, m) = (dice.track(), dice.track());
            let through = Task::Through(q);
            let (first, second) = (Task::ToLine(p, l), Task::ToLine(q, m));
            let cases: [(&[Task], &[usize]); 8] = [
                (&[Task::Through(p), through], &[1]),
                (&[Task::Place(p, q)], &[1]),
                (&[Task::Align(l, m)], &[2]),
                (&[Task::Through(p), Task::Itself(l)], &[1]),
                (&[through, first], &[0, 2]),
                (&[first, second], &[1, 3]),
                (&[first, Task::Itself(m)], &[1]),
                (&[through, Task::ToCircle(p, at(0.0, 0.0), 2.0)], &[0, 2]),
            ];
            for (tasks, counts) in cases {
                let found = folds(tasks);
                assert!(counts.contains(&found.len()), "{tasks:?} gives {found:?}");
                for (_, crease) in &found {
                    assert!((crease.normal.length() - 1.0).abs() < 1e-12);
                    assert!(does(tasks, crease), "{tasks:?} is missed by {crease:?}");
                }
            }
            if round < 60 {
                assert_eq!(folds(&[through, first]).len(), counted(&through, &first));
                assert_eq!(folds(&[first, second]).len(), counted(&first, &second));
            }
        }
    }

    #[test]
    fn a_circle_can_be_the_target_twice_and_with_a_line() {
        let mut dice = Dice(11);
        let mut most = 0;
        for _ in 0..500 {
            let round = Task::ToCircle(dice.place(), dice.place(), 1.0 + dice.next());
            for other in [
                Task::ToLine(dice.place(), dice.track()),
                Task::ToCircle(dice.place(), dice.place(), 1.0 + dice.next()),
            ] {
                let found = folds(&[round, other]);
                assert!(
                    found.len() <= 4 && found.len().is_multiple_of(2),
                    "{found:?}"
                );
                assert!(found.iter().all(|(_, c)| does(&[round, other], c)));
                most = most.max(found.len());
            }
        }
        assert_eq!(most, 4);
    }

    /// The slopes of the creases of Beloch's square for `t³ + a t² + b t + c`.
    fn beloch(a: f64, b: f64, c: f64) -> Vec<f64> {
        let first = Task::ToLine(at(0.0, 1.0), line((0.0, -1.0), (1.0, -1.0)));
        let second = Task::ToLine(at(c - a, b), line((-a - c, 0.0), (-a - c, 1.0)));
        let mut slopes: Vec<f64> = folds(&[first, second])
            .iter()
            .map(|(_, f)| f.along().y / f.along().x)
            .collect();
        slopes.sort_by(f64::total_cmp);
        slopes
    }

    #[test]
    fn beloch_folds_solve_the_cubic() {
        let near = |found: Vec<f64>, wanted: &[f64]| {
            assert_eq!(found.len(), wanted.len(), "{found:?}");
            for (f, w) in found.iter().zip(wanted) {
                assert!((f - w).abs() < 1e-9, "{found:?} for {wanted:?}");
            }
        };
        near(beloch(-6.0, 11.0, -6.0), &[1.0, 2.0, 3.0]);
        near(beloch(0.0, 0.0, -2.0), &[2f64.cbrt()]);
        // The second point is on its line already.
        near(beloch(1.0, -2.0, 0.0), &[-2.0, 0.0, 1.0]);
        let heptagon = [3.0, 2.0, 1.0].map(|k| 2.0 * (std::f64::consts::TAU * k / 7.0).cos());
        near(beloch(1.0, -2.0, -1.0), &heptagon);
    }

    #[test]
    fn upright_and_level_creases_and_touching_ones_are_found() {
        // The point straight below the crease point, at the distance of the line: one fold, found twice.
        let (p, below) = (at(0.0, 0.0), line((0.0, -2.0), (1.0, -2.0)));
        let touching = folds(&[Task::Through(at(0.0, -1.0)), Task::ToLine(p, below)]);
        assert_eq!(touching.len(), 2);
        for (_, crease) in &touching {
            assert!(crease.along().y.abs() < 1e-6 && (crease.side(at(5.0, -1.0))).abs() < 1e-5);
        }
        assert!(folds(&[Task::Through(at(0.0, -0.9)), Task::ToLine(p, below)]).is_empty());
        // Onto an upright line by an upright crease.
        let wall = line((3.0, 0.0), (3.0, 1.0));
        let upright = folds(&[
            Task::ToLine(p, wall),
            Task::Itself(line((0.0, 7.0), (1.0, 7.0))),
        ]);
        assert_eq!(upright.len(), 1);
        assert!((upright[0].1.side(at(1.5, 9.0))).abs() < 1e-12);
        // A line to which the crease is parallel is never reached.
        assert!(folds(&[Task::ToLine(p, wall), Task::Itself(wall)]).is_empty());
        // The same twice says nothing new, and the same point on the crease twice says too little.
        let same = Task::ToLine(p, below);
        assert!(folds(&[same, same]).is_empty());
        assert!(folds(&[Task::Through(p), Task::Through(p)]).is_empty());
        assert!(folds(&[Task::Place(p, p)]).is_empty());
    }

    #[test]
    fn parallels_have_one_fold_in_the_middle_and_two_parallel_targets_none_or_two() {
        let (a, b) = (line((0.0, 0.0), (1.0, 0.0)), line((3.0, 2.0), (1.0, 2.0)));
        let found = folds(&[Task::Align(a, b)]);
        assert_eq!(found.len(), 1);
        assert!(found[0].1.side(at(9.0, 1.0)).abs() < 1e-12);
        assert!(folds(&[Task::Align(a, a)]).is_empty());
        let mut dice = Dice(3);
        for _ in 0..500 {
            let tasks = [Task::ToLine(dice.place(), a), Task::ToLine(dice.place(), b)];
            let found = folds(&tasks);
            assert!(found.len() == 2 || found.is_empty(), "{found:?}");
            assert!(found.iter().all(|(_, c)| does(&tasks, c)));
        }
    }

    #[test]
    fn a_chosen_fold_moves_without_a_jump_while_others_come_and_go() {
        let mut dice = Dice(5);
        let mut changes = 0;
        for _ in 0..60 {
            let (from, to, q) = (dice.place(), dice.place(), dice.place());
            let (l, m) = (dice.track(), dice.track());
            let mut last: Vec<(u8, Crease)> = Vec::new();
            for step in 0..=4000 {
                let p = from + (to - from) * (f64::from(step) / 4000.0);
                // Where a point crosses its own line two landings are one, and the numbers there mean nothing.
                if l.away(p).abs() < 0.05 || m.away(q).abs() < 0.05 {
                    last.clear();
                    continue;
                }
                let now = folds(&[Task::ToLine(p, l), Task::ToLine(q, m)]);
                changes += usize::from(!last.is_empty() && now.len() != last.len());
                for (i, crease) in &now {
                    let Some((_, before)) = last.iter().find(|(j, _)| i == j) else {
                        continue;
                    };
                    let turned = cross(before.normal, crease.normal).abs();
                    // Nearly over the line at infinity a crease may turn fast.
                    let steep = dot(crease.normal, l.normal()).abs() < 0.05;
                    assert!(steep || turned < 0.2, "{before:?} to {crease:?}");
                    assert!(steep || dot(before.normal, crease.normal) > 0.0);
                }
                last = now;
            }
        }
        assert!(changes > 5, "{changes}");
    }

    fn corner(c: &Construction, name: &str) -> ObjectId {
        (c.objects.iter())
            .find(|o| o.label.as_deref() == Some(name))
            .unwrap()
            .id
    }

    fn side(c: &Construction, i: u8) -> ObjectId {
        (c.objects.iter())
            .find(|o| o.kind == ObjectKind::PaperEdge { index: i })
            .unwrap()
            .id
    }

    use FoldCondition::{Align, Itself, Onto, Through};

    #[test]
    fn a_new_sheet_is_a_square_with_its_corners_and_sides() {
        let c = Construction::new_origami();
        c.validate().unwrap();
        assert_eq!(c.objects.len(), 8);
        let positions = c.positions();
        assert_eq!(positions[&corner(&c, "A")], at(-4.0, -4.0));
        assert_eq!(positions[&corner(&c, "C")], at(4.0, 4.0));
        assert_eq!(c.straight_geometries().len(), 4);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
    }

    #[test]
    fn haga_folds_a_third_of_the_side() {
        let mut c = Construction::new_origami();
        let (corner_c, top) = (corner(&c, "C"), side(&c, 2));
        // The middle of the top side, and the corner under it brought there.
        let middle = c.add_midpoint(corner(&c, "D"), corner_c).unwrap();
        let b = corner(&c, "B");
        let fold = c
            .add_fold(
                vec![Onto {
                    point: b,
                    target: middle,
                }],
                0,
            )
            .unwrap();
        let right = side(&c, 1);
        let on_right = c.add_intersection(fold, right, 0).unwrap();
        let up = c.positions()[&on_right];
        assert!((up.y - 1.0).abs() < 1e-12, "BC is cut at 5/8: {up:?}");
        // The image of the bottom side meets the left one a third from the top.
        let a = corner(&c, "A");
        let image = c.add_reflection(a, fold).unwrap();
        let bottom = c.add_line(middle, image).unwrap();
        let left = side(&c, 3);
        let third = c.add_intersection(bottom, left, 0).unwrap();
        let y = c.positions()[&third].y;
        assert!((y - (4.0 - 16.0 / 3.0)).abs() < 1e-12, "{y}");
        assert_eq!(
            c.fold_axiom(&[Onto {
                point: a,
                target: top
            }]),
            Some(2)
        );
    }

    #[test]
    fn abe_folds_a_third_of_an_angle() {
        for degrees in [20.0f64, 60.0, 85.0] {
            let mut c = Construction::new_origami();
            let a = corner(&c, "A");
            let turn = degrees.to_radians();
            let ray = c
                .add_point(at(-4.0 + 5.0 * turn.cos(), -4.0 + 5.0 * turn.sin()))
                .unwrap();
            let arm = c.add_ray(a, ray).unwrap();
            // Two creases parallel to the bottom, the second as high above the first as that above the bottom.
            let q = c.add_point(at(-4.0, -3.0)).unwrap();
            let (left, bottom) = (side(&c, 3), side(&c, 0));
            let upper = c
                .add_fold(vec![Through { point: q }, Itself { line: left }], 0)
                .unwrap();
            let lower = c
                .add_fold(
                    vec![Align {
                        line: bottom,
                        target: upper,
                    }],
                    0,
                )
                .unwrap();
            let conditions = vec![
                Onto {
                    point: a,
                    target: lower,
                },
                Onto {
                    point: q,
                    target: arm,
                },
            ];
            assert_eq!(c.fold_axiom(&conditions), Some(6));
            let choices = c.fold_choices(&conditions).unwrap();
            assert_eq!(choices.len(), 3);
            let thirds: Vec<f64> = choices
                .iter()
                .filter(|f| f.lands && f.cuts)
                .map(|f| {
                    let to = f.crease.image(at(-4.0, -4.0)) - at(-4.0, -4.0);
                    to.y.atan2(to.x).to_degrees()
                })
                .collect();
            assert!(
                thirds.iter().any(|t| (t - degrees / 3.0).abs() < 1e-9),
                "{degrees}: {thirds:?}"
            );
        }
    }

    #[test]
    fn messer_folds_the_cube_root_of_two() {
        let mut c = Construction::new_origami();
        // The sheet in three equal strips, the lines at a third and two thirds of the height.
        let third = |c: &mut Construction, y: f64| {
            let left = c.add_point(at(-4.0, y)).unwrap();
            let right = c.add_point(at(4.0, y)).unwrap();
            let line = c
                .add_fold(vec![Through { point: left }, Through { point: right }], 0)
                .unwrap();
            (right, line)
        };
        let (low, _) = third(&mut c, -4.0 + 8.0 / 3.0);
        let (_, high) = third(&mut c, -4.0 + 16.0 / 3.0);
        let (b, left) = (corner(&c, "B"), side(&c, 3));
        let choices = c
            .fold_choices(&[
                Onto {
                    point: b,
                    target: left,
                },
                Onto {
                    point: low,
                    target: high,
                },
            ])
            .unwrap();
        let good: Vec<_> = choices.iter().filter(|f| f.cuts && f.lands).collect();
        assert_eq!(good.len(), 1, "{choices:?}");
        let y = good[0].crease.image(at(4.0, -4.0)).y;
        let (above, below) = (4.0 - y, y + 4.0);
        assert!(
            (above / below - 2f64.cbrt()).abs() < 1e-9,
            "{above} {below}"
        );
    }

    #[test]
    fn the_paper_follows_the_hand_as_far_as_the_first_condition_lets_it() {
        let mut c = Construction::new_origami();
        let b = corner(&c, "B");
        let (left, bottom) = (side(&c, 3), side(&c, 0));
        let p = c.add_point(at(1.0, 0.0)).unwrap();
        let from = at(3.0, 1.0);
        let pulled = |before: Option<FoldCondition>, to| {
            let crease = c.fold_toward(before.as_ref(), from, to, &[], &[]).unwrap();
            (crease, crease.image(from))
        };
        assert!(pulled(None, at(-2.0, 0.5)).1.distance(at(-2.0, 0.5)) < 1e-12);
        assert!(c.fold_toward(None, from, from, &[], &[]).is_none());
        // About a point of the crease the place goes round.
        let (crease, there) = pulled(Some(Through { point: p }), at(1.0, 9.0));
        assert!(crease.side(at(1.0, 0.0)).abs() < 1e-9);
        assert!(there.distance(at(1.0, 5f64.sqrt())) < 1e-6, "{there:?}");
        // Along a line that is folded onto itself it goes beside that line.
        let there = pulled(Some(Itself { line: bottom }), at(0.0, 3.0)).1;
        assert!(there.distance(at(0.0, 1.0)) < 1e-12);
        // With a point that must come to a line it goes where that is still so, here all the way.
        let onto = Onto {
            point: b,
            target: left,
        };
        let (crease, there) = pulled(Some(onto), at(-1.0, 1.0));
        assert!((crease.image(at(4.0, -4.0)).x + 4.0).abs() < 1e-9);
        assert!(there.distance(at(-1.0, 1.0)) < 2.5);
    }

    #[test]
    fn a_crease_ends_with_the_paper_and_must_cross_it() {
        let mut c = Construction::new_origami();
        let (a, b, d) = (corner(&c, "A"), corner(&c, "B"), corner(&c, "D"));
        let c_ = corner(&c, "C");
        let fold = c
            .add_fold(vec![Through { point: a }, Through { point: c_ }], 0)
            .unwrap();
        let drawn = c.straight_geometries()[&fold];
        let ends = [drawn.min, drawn.max].map(|t| drawn.origin + drawn.direction * t);
        for p in ends {
            assert!((p.x.abs() - 4.0).abs() < 1e-9 && (p.x - p.y).abs() < 1e-9);
        }
        // Along a side nothing is folded.
        let along = c.add_fold(vec![Through { point: a }, Through { point: b }], 0);
        assert!(matches!(along, Err(GeometryError::Refused(_))));
        assert!(c.add_fold(vec![Through { point: a }], 0).is_err());
        assert!(c
            .add_fold(vec![Through { point: a }, Through { point: a }], 0)
            .is_err());
        let place = Onto {
            point: b,
            target: d,
        };
        assert!(c.add_fold(vec![place, Through { point: a }], 0).is_err());
        assert!(c.add_fold(vec![place], 1).is_err());
        assert!(c.add_fold(vec![place], 0).is_ok());
        c.validate().unwrap();
    }

    #[test]
    fn a_fold_is_used_like_any_line() {
        let mut c = Construction::new_origami();
        let (a, b, d) = (corner(&c, "A"), corner(&c, "B"), corner(&c, "D"));
        let place = |point, target| vec![Onto { point, target }];
        let upright = c.add_fold(place(a, b), 0).unwrap();
        let level = c.add_fold(place(a, d), 0).unwrap();
        let middle = c.add_intersection(upright, level, 0).unwrap();
        assert!(c.positions()[&middle].length() < 1e-12);
        let across = c.add_perpendicular(b, upright).unwrap();
        assert!(c.straight_geometries()[&across].direction.y.abs() < 1e-12);
        let on = c.add_point_on(upright, at(1.0, 2.0)).unwrap();
        assert!(c.positions()[&on].distance(at(0.0, 2.0)) < 1e-12);
        // Each fold is made with the creases of the two before it.
        let mut last = [upright, level];
        for _ in 0..200 {
            let choices = c.fold_choices(&[Align {
                line: last[0],
                target: last[1],
            }]);
            let index = choices.unwrap().iter().find(|f| f.cuts).unwrap().index;
            let next = c
                .add_fold(
                    vec![Align {
                        line: last[0],
                        target: last[1],
                    }],
                    index,
                )
                .unwrap();
            last = [last[1], next];
        }
        assert!(c.crease(last[1]).is_some());
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
    }

    #[test]
    fn a_side_of_the_paper_has_a_length() {
        let mut c = Construction::new_origami();
        let last = side(&c, 3);
        c.add_measure(crate::measure::Quantity::Length, vec![last])
            .unwrap();
        assert_eq!(c.measurements(1.0)[0].value, Some(8.0));
        let ends = c.segment_ends(&c.get(last).unwrap().kind);
        assert_eq!(ends, Some((corner(&c, "D"), corner(&c, "A"))));
    }

    #[test]
    fn the_paper_is_not_deleted_and_points_stay_on_it() {
        let mut c = Construction::new_origami();
        let a = corner(&c, "A");
        assert!(matches!(c.remove_object(a), Err(GeometryError::Refused(_))));
        let p = c.add_point(at(9.0, 1.0)).unwrap();
        assert_eq!(c.positions()[&p], at(4.0, 1.0));
        c.move_point(p, at(-5.0, -7.0)).unwrap();
        assert_eq!(c.positions()[&p], at(-4.0, -4.0));
        assert!(c.move_point(a, at(0.0, 0.0)).is_err());
    }

    #[test]
    fn points_are_named_after_the_corners() {
        let mut c = Construction::new_origami();
        let name = |c: &Construction, id| c.get(id).unwrap().label.clone().unwrap();
        let e = c.add_point(at(1.0, 1.0)).unwrap();
        let f = c.add_midpoint(e, corner(&c, "A")).unwrap();
        assert_eq!((name(&c, e), name(&c, f)), ("E".into(), "F".into()));
        let on = [(side(&c, 0), side(&c, 1)), (side(&c, 2), side(&c, 3))];
        let met = on.map(|(a, b)| c.add_intersection(a, b, 0).unwrap());
        assert_eq!(met.map(|id| name(&c, id)), ["G", "H"]);
        for id in met {
            c.remove_object(id).unwrap();
        }
        // A letter that is free again is used again, and O is the middle of a round sheet.
        c.set_label(e, Some("N".into())).unwrap();
        for wanted in ["E", "G", "H", "I", "J", "K", "L", "M", "P"] {
            let id = c.add_point(at(0.0, 0.0)).unwrap();
            assert_eq!(name(&c, id), wanted);
        }
        let mut plane = Construction::new();
        let p = plane.add_point(at(0.0, 0.0)).unwrap();
        assert_eq!(plane.get(p).unwrap().label, None);
    }

    #[test]
    fn a_copied_fold_is_folded_from_the_same_paper() {
        let mut c = Construction::new_origami();
        let (a, b) = (corner(&c, "A"), corner(&c, "B"));
        let e = c.add_point(at(-1.0, 2.0)).unwrap();
        let fold = (c.add_fold(vec![Through { point: b }, Through { point: e }], 0)).unwrap();
        let made = c.duplicate(&[a, fold], at(0.5, 0.0)).unwrap();
        assert_eq!((made.objects.len(), made.copies.len()), (2, 1));
        c.validate().unwrap();
        assert_eq!(c.objects.iter().filter(|o| o.kind.is_paper()).count(), 8);
        let ObjectKind::Fold { conditions, .. } = &c.get(made.copies[0]).unwrap().kind else {
            panic!("the copy is no fold")
        };
        assert_eq!(conditions[0], Through { point: b });
        assert_ne!(conditions[1], Through { point: e });
    }

    #[test]
    fn only_the_corners_of_a_sheet_of_ones_own_are_moved() {
        let mut c = Construction::new_origami();
        let a = corner(&c, "A");
        assert!(c.paper_with_corner(a, at(-5.0, -5.0)).is_none());
        c.geometry.paper = Some(PaperConfig::of(PaperKind::Drawn));
        let moved = c.paper_with_corner(a, at(-5.0, -4.5)).unwrap();
        assert!(moved.is_valid());
        assert_eq!(moved.corners()[0], at(-5.0, -4.5));
        assert_eq!(moved.corners()[1..], c.paper().unwrap().corners()[1..]);
        // A corner pushed in through the opposite side leaves no sheet.
        let turned = c.paper_with_corner(a, at(20.0, 20.0));
        assert!(turned.is_none_or(|p| !p.is_valid()));
        assert!(c.paper_with_corner(side(&c, 0), Vec2::ZERO).is_none());
    }

    #[test]
    fn another_sheet_keeps_the_figure_and_asks_before_it_loses_something() {
        let mut history = History::default();
        let mut c = Construction::new();
        let far = c.add_point(at(7.0, 1.0)).unwrap();
        let near = c.add_point(at(1.0, 1.0)).unwrap();
        c.add_segment(far, near).unwrap();
        let flat = c.clone();
        let square = PaperConfig::of(PaperKind::Square);
        let report = history.enter_paper(&mut c, square, false).unwrap();
        assert!(report.blockers.is_empty());
        // Large enough for the farthest point.
        assert_eq!(c.geometry.paper.unwrap().size, 15.0);
        assert_eq!(c.positions()[&far], at(7.0, 1.0));
        let d = corner(&c, "D");
        let fold = c
            .add_fold(vec![Through { point: near }, Through { point: d }], 0)
            .unwrap();
        // A triangle has no corner D.
        let triangle = PaperConfig::of(PaperKind::Triangle);
        let report = history.enter_paper(&mut c, triangle, false).unwrap();
        assert_eq!(report.blockers.objects, vec![fold]);
        history.enter_paper(&mut c, triangle, true).unwrap();
        assert!(c.get(fold).is_none() && c.get(d).is_none());
        // The new sheet has its own size, and the point that would be beside it goes to its side.
        assert_eq!(c.geometry.paper.unwrap(), triangle);
        assert!(triangle.sheet().holds(c.positions()[&far]) && c.positions()[&far] != at(7.0, 1.0));
        assert_eq!(c.positions()[&near], at(1.0, 1.0));
        let round = PaperConfig::of(PaperKind::Circle);
        history.enter_paper(&mut c, round, true).unwrap();
        let hexagon = PaperConfig::of(PaperKind::Hexagon);
        history.enter_paper(&mut c, hexagon, true).unwrap();
        assert_eq!(c.objects.iter().filter(|o| o.kind.is_paper()).count(), 12);
        while history.undo(&mut c) {}
        assert_eq!(c, flat);
    }

    #[test]
    fn without_the_paper_the_figure_is_one_of_the_plane() {
        for kind in [PaperKind::Square, PaperKind::Octagon, PaperKind::Circle] {
            let mut history = History::default();
            let mut c = Construction::new_origami();
            history
                .enter_paper(&mut c, PaperConfig::of(kind), true)
                .unwrap();
            let p = c.add_point(at(1.0, 0.5)).unwrap();
            let q = c.add_point(at(-1.0, 0.25)).unwrap();
            let fold = c
                .add_fold(
                    vec![Onto {
                        point: p,
                        target: q,
                    }],
                    0,
                )
                .unwrap();
            let (before, crease) = (c.positions(), c.crease(fold));
            let report = history
                .switch_plane(&mut c, GeometryFamily::Euclidean, false)
                .unwrap();
            assert!(report.blockers.is_empty());
            c.validate().unwrap();
            assert_eq!(c.geometry.family, GeometryFamily::Euclidean);
            assert_eq!(c.positions(), before);
            assert_eq!(c.crease(fold), crease);
            assert!(!c.objects.iter().any(|o| o.kind.is_paper()));
        }
    }

    #[test]
    fn a_resized_sheet_takes_its_figure_along() {
        let mut history = History::default();
        let mut c = Construction::new_origami();
        let p = c.add_point(at(2.0, -1.0)).unwrap();
        let started = c.clone();
        for size in [6.0, 3.0, 16.0] {
            let paper = PaperConfig {
                size,
                ..PaperConfig::of(PaperKind::Square)
            };
            history.set_paper(&mut c, paper).unwrap();
            assert!(c.positions()[&p].distance(at(2.0, -1.0) * (size / 8.0)) < 1e-12);
        }
        assert!(history.undo(&mut c));
        assert_eq!(c, started);
        assert!(history
            .set_paper(&mut c, PaperConfig::of(PaperKind::Triangle))
            .is_err());
        // The corners of a drawn sheet move, and a point the paper is pulled away from comes along.
        let drawn = PaperConfig::of(PaperKind::Drawn);
        history.enter_paper(&mut c, drawn, false).unwrap();
        let pulled = |x: f64| PaperConfig {
            corners: Corners::new(&[at(-4.0, -4.0), at(x, -4.0), at(4.0, 4.0), at(-4.0, 4.0)])
                .unwrap(),
            ..drawn
        };
        history.set_paper(&mut c, pulled(-2.0)).unwrap();
        assert!(c.positions()[&p].x < 1.9);
        history.set_paper(&mut c, pulled(3.5)).unwrap();
        assert_eq!(c.positions()[&p], at(2.0, -1.0));
        assert!(history.set_paper(&mut c, pulled(-8.0)).is_err());
    }

    #[test]
    fn every_kind_of_sheet_is_valid_and_lies_about_the_middle() {
        for kind in [
            PaperKind::Square,
            PaperKind::Rectangle,
            PaperKind::Triangle,
            PaperKind::RightTriangle,
            PaperKind::Pentagon,
            PaperKind::Hexagon,
            PaperKind::Octagon,
            PaperKind::Circle,
            PaperKind::Drawn,
        ] {
            let paper = PaperConfig::of(kind);
            assert!(paper.is_valid(), "{kind:?}");
            let sheet = paper.sheet();
            assert!(sheet.holds(Vec2::ZERO), "{kind:?}");
            assert!((4.0..7.0).contains(&sheet.reach()), "{kind:?}");
            let mut dice = Dice(9);
            for _ in 0..300 {
                let p = dice.place() * 2.0;
                let q = sheet.nearest(p);
                assert!(sheet.holds(q));
                assert_eq!(sheet.holds(p), p.distance(q) < 1e-6, "{kind:?} {p:?}");
                let way = dice.place();
                if let Some((low, high)) = sheet.chord(p, way) {
                    assert!(sheet.holds(p + way * low) && sheet.holds(p + way * high));
                    assert!(!sheet.holds(p + way * (high + 0.1)));
                }
            }
        }
        let bad = |change: fn(&mut PaperConfig)| {
            let mut paper = PaperConfig::of(PaperKind::Square);
            change(&mut paper);
            assert!(!paper.is_valid());
        };
        bad(|p| p.size = 0.0);
        bad(|p| p.size = f64::NAN);
        bad(|p| p.ratio = Some(2.0));
        bad(|p| p.kind = PaperKind::Rectangle);
        bad(|p| p.kind = PaperKind::Drawn);
    }

    #[test]
    fn exported_creases_are_dashed_and_sides_are_not() {
        let mut c = Construction::new_origami();
        let (a, b) = (corner(&c, "A"), corner(&c, "B"));
        let svg = |c: &Construction| crate::export::to_svg(c, &Default::default()).unwrap();
        assert_eq!(svg(&c).matches("stroke-dasharray").count(), 0);
        c.add_fold(
            vec![Onto {
                point: a,
                target: b,
            }],
            0,
        )
        .unwrap();
        assert_eq!(svg(&c).matches("stroke-dasharray").count(), 1);
    }

    #[test]
    fn a_file_with_a_broken_sheet_is_refused() {
        let c = Construction::new_origami();
        let json = c.to_json().unwrap();
        let refused = |from: &str, to: &str| {
            let changed = json.replacen(from, to, 1);
            assert_ne!(changed, json, "{from}");
            assert!(Construction::from_json(&changed).is_err(), "{from}");
        };
        refused("\"kind\": \"square\"", "\"kind\": \"triangle\"");
        refused("\"index\": 3", "\"index\": 5");
        refused("\"family\": \"origami\"", "\"family\": \"euclidean\"");
        refused("\"size\": 8.0", "\"size\": -8.0");
    }

    #[test]
    fn creases_have_their_axiom_and_points_on_a_side_their_ratio() {
        let mut c = Construction::new_origami();
        let (a, b) = (corner(&c, "A"), corner(&c, "B"));
        let ab = side(&c, 0);
        let [from, to] = [a, b].map(|id| c.point_position(id).unwrap());
        let at = |t: f64| from + (to - from) * t;
        let third = c.add_point(at(1.0 / 3.0)).unwrap();
        let odd = c.add_point(at(0.4137)).unwrap();
        let inside = c.add_point(Vec2::new(0.3, 0.2)).unwrap();
        let on_corner = c.add_point(from).unwrap();
        let crease = c
            .add_fold(
                vec![Onto {
                    point: a,
                    target: third,
                }],
                0,
            )
            .unwrap();
        let facts = c.paper_facts();
        assert_eq!(facts.axioms, BTreeMap::from([(crease, 2)]));
        let place = facts.places[&third];
        assert_eq!((place.side, place.fraction), (ab, Some([1, 3])));
        let place = facts.places[&odd];
        assert!((place.ratio - 0.4137).abs() < 1e-12);
        assert_eq!(place.fraction, None);
        // Neither a point inside, nor one at a corner, nor the corners themselves.
        assert_eq!(facts.places.len(), 2, "{facts:?}");
        assert!(!facts.places.contains_key(&inside) && !facts.places.contains_key(&on_corner));
        assert_eq!(Construction::new().paper_facts(), PaperFacts::default());
        assert_eq!(fraction(0.375), Some([3, 8]));
        assert_eq!(fraction(std::f64::consts::FRAC_1_SQRT_2), None);
    }
}
