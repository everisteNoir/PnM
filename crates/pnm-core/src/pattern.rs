//! The crease pattern of a sheet of paper: which parts of its creases are folded and which way, the faces they cut the sheet
//! into, and what has to hold at a corner of it for the paper to lie flat.
//!
//! A crease, and any straight line that is drawn on the paper, is folded in parts. A part goes from one line that crosses it
//! to another, and it is kept by the numbers of those two lines, so that it stays the same part while the figure is dragged.
//!
//! What holds round a corner inside the paper where creases meet is Kawasaki's theorem, that every other angle makes half a
//! turn, and Maekawa's, that mountains and valleys differ by two. Whether a given choice of mountains and valleys folds flat
//! is found as Hull and Bern and Hayes do it: the smallest angles are folded away until all that are left are equal.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use crate::cut::Cuts;
use crate::origami::Sheet;
use crate::repeat::Crease;
use crate::simulate::{Laid, Simulation};
use crate::{
    cross, dot, Construction, GeometryError, ObjectId, ObjectKind, StraightGeometry, Vec2,
    PARAMETER_TOLERANCE,
};

/// How many stretches of folded crease a sheet can have.
pub const MAX_FOLDED: usize = 4000;
/// How many parts of one line can be folded on their own.
pub const MAX_PARTS: usize = 256;
/// How many creases of a corner are taken into account by the crease that completes it.
pub const MAX_CORNER: usize = 64;

/// The most creases of a corner whose marks are tried.
const MAX_MARKED: usize = 14;

/// How a crease is folded, seen from the front of the paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoldWay {
    /// Away from the eye, so that the crease stands up as a ridge.
    Mountain,
    /// Towards the eye.
    Valley,
}

impl FoldWay {
    pub fn other(self) -> Self {
        match self {
            Self::Mountain => Self::Valley,
            Self::Valley => Self::Mountain,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mountain => "mountain",
            Self::Valley => "valley",
        }
    }

    /// Dashes for a valley, dashes and dots for a mountain, as paper folders draw them.
    pub fn dash(self) -> crate::Dash {
        match self {
            Self::Mountain => crate::Dash::DashDot,
            Self::Valley => crate::Dash::Dashed,
        }
    }

    /// How a part that is folded is drawn on white paper, on a line with the style `own`.
    pub(crate) fn style(self, own: Option<&crate::Style>) -> crate::Style {
        let ink = match self {
            Self::Mountain => "#b3402e",
            Self::Valley => "#2a66b0",
        };
        let own = own.cloned().unwrap_or_default();
        crate::Style {
            color: own.color.clone().or_else(|| Some(ink.into())),
            dash: self.dash(),
            width: None,
            arrow: false,
            ..own
        }
    }
}

/// How a crease is folded and how far, in degrees; without an angle by half a turn, until the paper lies on itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bend {
    pub way: FoldWay,
    pub angle: Option<f64>,
}

impl From<FoldWay> for Bend {
    fn from(way: FoldWay) -> Self {
        Self { way, angle: None }
    }
}

/// A part of a line that is folded, from where the line `from` crosses it to where `to` does. Without one of them, or when it
/// crosses no more, the part goes on to the end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldedPart {
    pub way: FoldWay,
    /// How far it is folded when all is, in degrees; without it by half a turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<ObjectId>,
}

impl FoldedPart {
    /// All of a line.
    pub(crate) fn whole(way: FoldWay) -> Self {
        Self {
            way,
            angle: None,
            from: None,
            to: None,
        }
    }
}

/// A line of the figure as far as it is on the paper.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stretch {
    id: ObjectId,
    from: Vec2,
    along: Vec2,
    length: f64,
}

impl Stretch {
    fn between(a: Vec2, b: Vec2, slack: f64) -> Option<Self> {
        let length = a.distance(b);
        (length > slack).then(|| Self {
            id: ObjectId(0),
            from: a,
            along: (b - a) * (1.0 / length),
            length,
        })
    }

    fn at(&self, t: f64) -> Vec2 {
        self.from + self.along * t
    }

    /// How far along this one the other meets it.
    fn met(&self, other: &Self, slack: f64) -> Option<f64> {
        let across = cross(self.along, other.along);
        if across.abs() <= PARAMETER_TOLERANCE {
            return None;
        }
        let v = other.from - self.from;
        let (t, u) = (
            cross(v, other.along) / across,
            cross(v, self.along) / across,
        );
        let on = |t: f64, length: f64| (-slack..=length + slack).contains(&t);
        (on(t, self.length) && on(u, other.length)).then_some(t)
    }

    /// How far along `p` is, if it is on it.
    fn holds(&self, p: Vec2, slack: f64) -> Option<f64> {
        let v = p - self.from;
        let t = dot(v, self.along);
        (cross(self.along, v).abs() <= slack && (-slack..=self.length + slack).contains(&t))
            .then_some(t)
    }
}

/// A part of a line on the paper between two others that cross it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreasePart {
    pub ends: [Vec2; 2],
    pub way: Option<FoldWay>,
    /// Where it stops short of half a turn, in degrees.
    pub angle: Option<f64>,
    span: (f64, f64),
    bounds: (Option<ObjectId>, Option<ObjectId>),
}

/// A place where two faces meet, or a face and the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatternEdge {
    pub ends: [usize; 2],
    /// `None` on the border of the paper.
    pub way: Option<FoldWay>,
    /// Where it stops short of half a turn, in degrees.
    pub angle: Option<f64>,
    /// The faces on the left and on the right of the way from the first end to the second.
    pub faces: [Option<usize>; 2],
}

/// The sheet cut along the creases that are folded.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pattern {
    pub corners: Vec<Vec2>,
    pub edges: Vec<PatternEdge>,
    /// The corners of each face, anticlockwise.
    pub faces: Vec<Vec<usize>>,
    /// Where a crease ends on the paper, with nothing to go on with: it cannot be folded, and is left out.
    pub loose: Vec<Vec2>,
}

/// Places that are the same up to rounding.
struct Places {
    list: Vec<Vec2>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    slack: f64,
}

impl Places {
    fn new(slack: f64) -> Self {
        Self {
            list: Vec::new(),
            cells: HashMap::new(),
            slack,
        }
    }

    fn of(&mut self, p: Vec2) -> usize {
        let size = 4.0 * self.slack;
        let cell = ((p.x / size).floor() as i64, (p.y / size).floor() as i64);
        for x in cell.0 - 1..=cell.0 + 1 {
            for y in cell.1 - 1..=cell.1 + 1 {
                let near = self.cells.get(&(x, y)).into_iter().flatten();
                for i in near {
                    if self.list[*i].distance(p) <= 2.0 * self.slack {
                        return *i;
                    }
                }
            }
        }
        self.list.push(p);
        self.cells
            .entry(cell)
            .or_default()
            .push(self.list.len() - 1);
        self.list.len() - 1
    }
}

impl Pattern {
    /// Cuts a sheet along `creases`.
    #[cfg(test)]
    pub(crate) fn of(sheet: &Sheet, creases: &[(Vec2, Vec2, FoldWay)]) -> Self {
        let creases: Vec<Crease> = (creases.iter())
            .map(|(a, b, way)| (*a, *b, (*way).into()))
            .collect();
        Self::cut(sheet, &creases, &Cuts::default())
    }

    /// The same of a sheet that has been cut: without the parts that are gone. A crease it was folded along then, and is not
    /// now, is an edge between two faces that lie in one plane.
    pub(crate) fn cut(sheet: &Sheet, creases: &[Crease], cuts: &Cuts) -> Self {
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let mut places = Places::new(slack);
        let mut edges: HashMap<(usize, usize), Option<Bend>> = HashMap::new();
        let flat = (cuts.edges.iter().map(|(_, ends)| ends)).chain(&cuts.creases);
        // What is folded comes last, and stays where both are in one place.
        let all = (flat.map(|[a, b]| (*a, *b, None)))
            .chain(creases.iter().map(|(a, b, way)| (*a, *b, Some(*way))));
        let (lines, ways): (Vec<Stretch>, Vec<Option<Bend>>) = all
            .filter_map(|(a, b, way)| Some((Stretch::between(a, b, slack)?, way)))
            .unzip();
        let border = border_of(sheet, &lines, slack);
        let rim: Vec<usize> = border.iter().map(|p| places.of(*p)).collect();
        for (line, way) in lines.iter().zip(ways) {
            let mut stops = vec![0.0, line.length];
            stops.extend(lines.iter().filter_map(|other| line.met(other, slack)));
            if !cuts.edges.is_empty() {
                // Lines may lie on each other in part.
                let ends = lines.iter().flat_map(|o| [o.from, o.at(o.length)]);
                stops.extend(ends.filter_map(|p| line.holds(p, slack)));
            }
            stops.sort_by(f64::total_cmp);
            let on: Vec<usize> = stops.iter().map(|t| places.of(line.at(*t))).collect();
            for pair in on.windows(2).filter(|pair| pair[0] != pair[1]) {
                edges.insert((pair[0].min(pair[1]), pair[0].max(pair[1])), way);
            }
        }
        // A crease along the border folds nothing.
        for i in 0..rim.len() {
            let (a, b) = (rim[i], rim[(i + 1) % rim.len()]);
            if a != b {
                edges.insert((a.min(b), a.max(b)), None);
            }
        }
        let mut loose = Vec::new();
        prune(&mut edges, &places.list, &rim, &mut loose);
        Self::faced(places.list, edges, loose).without(&cuts.gone, slack)
    }

    /// Takes away the faces that are in one of the parts that are `gone`.
    fn without(mut self, gone: &[Vec<Vec2>], slack: f64) -> Self {
        if gone.is_empty() {
            return self;
        }
        let in_one = |p: Vec2| {
            gone.iter().any(|ring| {
                let sides = ring.iter().zip(ring.iter().cycle().skip(1));
                (sides.into_iter()).all(|(a, b)| cross(*b - *a, p - *a) >= -slack * a.distance(*b))
            })
        };
        let mut names = vec![None; self.faces.len()];
        let mut faces = Vec::new();
        for (i, ring) in self.faces.iter().enumerate() {
            if !in_one(self.inner(ring)) {
                names[i] = Some(faces.len());
                faces.push(ring.clone());
            }
        }
        self.faces = faces;
        self.edges.retain_mut(|edge| {
            let before = edge.faces;
            edge.faces = before.map(|face| face.and_then(|f| names[f]));
            if edge.faces.contains(&None) {
                (edge.way, edge.angle) = (None, None);
            }
            edge.faces != [None; 2]
        });
        self.loose.retain(|p| !in_one(*p));
        self
    }

    /// A place well inside a face.
    pub(crate) fn inner(&self, ring: &[usize]) -> Vec2 {
        let at = |i: usize| self.corners[i];
        let size = |t: &[usize; 3]| cross(at(t[1]) - at(t[0]), at(t[2]) - at(t[0]));
        let whole = if ring.len() == 3 {
            vec![[ring[0], ring[1], ring[2]]]
        } else {
            crate::simulate::cut_up(ring, &self.corners, PARAMETER_TOLERANCE)
        };
        let most = whole.iter().max_by(|a, b| size(a).total_cmp(&size(b)));
        most.map_or(at(ring[0]), |t| {
            t.iter().fold(Vec2::ZERO, |sum, i| sum + at(*i)) * (1.0 / 3.0)
        })
    }

    fn faced(
        corners: Vec<Vec2>,
        edges: HashMap<(usize, usize), Option<Bend>>,
        loose: Vec<Vec2>,
    ) -> Self {
        let mut list: Vec<((usize, usize), Option<Bend>)> = edges.into_iter().collect();
        list.sort_by_key(|(ends, _)| *ends);
        // Every edge is gone along both ways: `2e` from its first end to its second, `2e + 1` back.
        let mut leaving: Vec<Vec<(f64, usize)>> = vec![Vec::new(); corners.len()];
        for (e, ((a, b), _)) in list.iter().enumerate() {
            let way = corners[*b] - corners[*a];
            leaving[*a].push((way.y.atan2(way.x), 2 * e));
            leaving[*b].push(((-way.y).atan2(-way.x), 2 * e + 1));
        }
        for fan in &mut leaving {
            fan.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let head = |h: usize| {
            let (a, b) = list[h / 2].0;
            if h.is_multiple_of(2) {
                b
            } else {
                a
            }
        };
        // At a corner the face on the left goes on with the first way to the right of the one back.
        let next = |h: usize| {
            let fan = &leaving[head(h)];
            let back = fan.iter().position(|(_, way)| *way == h ^ 1).unwrap_or(0);
            fan[(back + fan.len() - 1) % fan.len()].1
        };
        let mut of = vec![None; 2 * list.len()];
        let mut seen = vec![false; 2 * list.len()];
        let mut faces: Vec<Vec<usize>> = Vec::new();
        for start in 0..seen.len() {
            if seen[start] {
                continue;
            }
            let (mut ways, mut h) = (Vec::new(), start);
            while !seen[h] {
                seen[h] = true;
                ways.push(h);
                h = next(h);
            }
            let ring: Vec<usize> = ways.iter().map(|h| head(h ^ 1)).collect();
            let area: f64 = (0..ring.len())
                .map(|i| cross(corners[ring[i]], corners[ring[(i + 1) % ring.len()]]))
                .sum();
            // Round the outside of everything the way goes clockwise.
            if area > 0.0 {
                for h in ways {
                    of[h] = Some(faces.len());
                }
                faces.push(ring);
            }
        }
        let edges = (list.into_iter().enumerate())
            .map(|(e, ((a, b), folded))| PatternEdge {
                ends: [a, b],
                way: folded.map(|f| f.way),
                angle: folded.and_then(|f| f.angle),
                faces: [of[2 * e], of[2 * e + 1]],
            })
            .collect();
        Self {
            corners,
            edges,
            faces,
            loose,
        }
    }

    /// The folded edges with a face on both sides: the edge and its two faces.
    pub(crate) fn hinges(&self) -> impl Iterator<Item = (&PatternEdge, usize, usize)> + '_ {
        self.edges.iter().filter_map(|e| match e.faces {
            [Some(left), Some(right)] if left != right => Some((e, left, right)),
            _ => None,
        })
    }

    /// For each face the faces beside it and the edge between them.
    fn beside(&self) -> Vec<Vec<(usize, &PatternEdge)>> {
        let mut out = vec![Vec::new(); self.faces.len()];
        for (edge, left, right) in self.hinges() {
            out[left].push((right, edge));
            out[right].push((left, edge));
        }
        out
    }

    /// The faces in two colours, so that no two along a crease have the same, beginning with `false` at `base`; and the
    /// corners where that cannot be: an odd number of creases meets there.
    pub fn colours(&self, base: usize) -> (Vec<bool>, Vec<usize>) {
        let beside = self.beside();
        let mut colours = vec![None; self.faces.len()];
        let mut queue = VecDeque::new();
        if base < self.faces.len() {
            colours[base] = Some(false);
            queue.push_back(base);
        }
        while let Some(face) = queue.pop_front() {
            for (other, edge) in &beside[face] {
                if colours[*other].is_none() {
                    colours[*other] = colours[face].map(|c: bool| c != edge.way.is_some());
                    queue.push_back(*other);
                }
            }
        }
        let odd = (self.fans().into_iter().enumerate())
            .filter(|(_, fan)| fan.as_ref().is_some_and(|fan| fan.len() % 2 == 1))
            .map(|(i, _)| i)
            .collect();
        let colours = colours.into_iter().map(|c| c.unwrap_or(false)).collect();
        (colours, odd)
    }

    /// The creases that leave each corner inside the paper, anticlockwise; `None` on the border.
    fn fans(&self) -> Vec<Option<Vec<(f64, FoldWay)>>> {
        let mut out: Vec<Option<Vec<(f64, FoldWay)>>> = vec![Some(Vec::new()); self.corners.len()];
        for edge in &self.edges {
            let [a, b] = edge.ends;
            let way = self.corners[b] - self.corners[a];
            for (at, way) in [(a, way), (b, way * -1.0)] {
                match (&mut out[at], edge.way) {
                    (Some(fan), Some(fold)) => fan.push((way.y.atan2(way.x), fold)),
                    // An edge inside the paper that is not folded.
                    (_, None) if !edge.faces.contains(&None) => {}
                    (slot, _) => *slot = None,
                }
            }
        }
        for fan in out.iter_mut().flatten() {
            fan.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        // A corner that nothing leaves was cut off with a loose end.
        out.into_iter()
            .map(|fan| fan.filter(|f| !f.is_empty()))
            .collect()
    }

    /// The same with the creases that stop short of half a turn left as they were.
    pub(crate) fn shut(&self) -> Self {
        let mut out = self.clone();
        for edge in out.edges.iter_mut().filter(|e| e.angle.is_some()) {
            (edge.way, edge.angle) = (None, None);
        }
        out
    }

    /// The corners inside the paper round which it does not lie flat when all is folded. Where a crease stops short of half a
    /// turn it is not meant to.
    pub fn stiff(&self) -> Vec<usize> {
        let short = self.edges.iter().filter(|e| e.angle.is_some());
        let short: Vec<usize> = short.flat_map(|e| e.ends).collect();
        let fans = self.fans().into_iter().enumerate();
        fans.filter(|(i, fan)| {
            !short.contains(i)
                && fan.as_ref().is_some_and(|fan| {
                    let rays = fan.iter().map(|(at, way)| (*at, Some(*way))).collect();
                    !Fan { rays, inside: true }.verdict().is_flat()
                })
        })
        .map(|(i, _)| i)
        .collect()
    }

    /// How each edge is folded before the reverse folds are made, which can only come when the rest has closed: such a fold
    /// takes a tip of several layers and turns it inside out. Its creases run zigzag over the sheet, from rim to rim, and
    /// at each bend a crease goes straight through; some of those have another way beyond it and some do not. Until then
    /// the creases of the zigzag are not folded, and those that go through it are folded beyond it as they are before it,
    /// seen from the face `base`.
    pub(crate) fn before_reverse_folds(&self, base: usize) -> Vec<Option<FoldWay>> {
        let mut first: Vec<Option<FoldWay>> = self.edges.iter().map(|e| e.way).collect();
        let mut round = vec![Vec::new(); self.corners.len()];
        let mut rim = vec![false; self.corners.len()];
        for (i, edge) in self.edges.iter().enumerate() {
            for end in edge.ends {
                rim[end] |= edge.faces.contains(&None);
                if edge.way.is_some() {
                    round[end].push(i);
                }
            }
        }
        // The two edges that go straight on through a corner with four, and the two that bend there.
        let through = |corner: usize| -> Option<[[usize; 2]; 2]> {
            let edges: [usize; 4] = round[corner].as_slice().try_into().ok()?;
            let along = edges.map(|i| {
                let [a, b] = self.edges[i].ends;
                let way = self.corners[if a == corner { b } else { a }] - self.corners[corner];
                way * (1.0 / way.length())
            });
            let straight = |i: usize, j: usize| {
                cross(along[i], along[j]).abs() <= PARAMETER_TOLERANCE * TAU
                    && dot(along[i], along[j]) < 0.0
            };
            let pairs = [[0, 1, 2, 3], [0, 2, 1, 3], [0, 3, 1, 2]]
                .into_iter()
                .flat_map(|[a, b, c, d]| [[a, b, c, d], [c, d, a, b]]);
            let mut found = pairs.filter(|[a, b, ..]| straight(*a, *b));
            let [a, b, c, d] = found.next()?;
            let bends = found.next().is_none() && !rim[corner];
            bends.then(|| [[edges[a], edges[b]], [edges[c], edges[d]]])
        };
        let turns = |[a, b]: [usize; 2]| self.edges[a].way != self.edges[b].way;
        let mut waits = vec![false; self.edges.len()];
        let mut crossed: Vec<[usize; 2]> = Vec::new();
        for start in 0..self.edges.len() {
            let ends = self.edges[start].ends;
            let from = usize::from(rim[ends[1]]);
            if waits[start] || self.edges[start].way.is_none() || !rim[ends[from]] {
                continue;
            }
            // From the rim along the zigzag.
            let (mut edge, mut corner) = (start, ends[1 - from]);
            let (mut run, mut over) = (vec![start], Vec::new());
            while let Some([straight, [a, b]]) = through(corner).filter(|t| t[1].contains(&edge)) {
                edge = if a == edge { b } else { a };
                over.push(straight);
                run.push(edge);
                let [a, b] = self.edges[edge].ends;
                corner = if a == corner { b } else { a };
                if run.len() > self.edges.len() {
                    break;
                }
            }
            let some = over.iter().any(|s| turns(*s)) && !over.iter().all(|s| turns(*s));
            if rim[corner] && some {
                run.iter().for_each(|i| waits[*i] = true);
                crossed.append(&mut over);
            }
        }
        if crossed.is_empty() {
            return first;
        }
        // How many zigzags are between each face and the one that lies still.
        let mut far = vec![usize::MAX; self.faces.len()];
        let mut level = vec![base];
        for depth in 0.. {
            let mut next = Vec::new();
            while let Some(face) = level.pop() {
                if far[face] != usize::MAX {
                    continue;
                }
                far[face] = depth;
                for (i, edge) in self.edges.iter().enumerate() {
                    if let [Some(a), Some(b)] = edge.faces {
                        if a == face || b == face {
                            let list = if waits[i] { &mut next } else { &mut level };
                            list.push(a + b - face);
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        let depth = |i: usize| {
            let faces = self.edges[i].faces.into_iter().flatten();
            faces.map(|f| far[f]).min().unwrap_or(0)
        };
        crossed
            .iter_mut()
            .for_each(|s| s.sort_by_key(|i| depth(*i)));
        crossed.sort_by_key(|s| depth(s[0]));
        for [near, beyond] in crossed {
            first[beyond] = first[near];
        }
        for (first, _) in first.iter_mut().zip(waits).filter(|(_, waits)| *waits) {
            *first = None;
        }
        first
    }

    /// The face the others are folded about: the one whose middle is nearest to that of the sheet.
    pub fn base(&self) -> usize {
        // Twice the area of each face, and that times its middle.
        let faces: Vec<(f64, Vec2)> = (self.faces.iter())
            .map(|ring| {
                let at = |i: usize| self.corners[ring[i % ring.len()]];
                let zero = at(0);
                (1..ring.len()).fold((0.0, Vec2::ZERO), |(area, sum), i| {
                    let part = cross(at(i) - zero, at(i + 1) - zero);
                    let middle = (zero + at(i) + at(i + 1)) * (1.0 / 3.0);
                    (area + part, sum + middle * part)
                })
            })
            .collect();
        let whole = faces
            .iter()
            .fold((0.0, Vec2::ZERO), |(area, sum), f| (area + f.0, sum + f.1));
        let centre = whole.1 * (1.0 / whole.0);
        let mut best = (0, f64::INFINITY);
        for (i, (area, sum)) in faces.iter().enumerate() {
            let far = (*sum * (1.0 / area)).distance(centre);
            // Of two as near the first stays, whatever the rounding.
            if far < best.1 * (1.0 - PARAMETER_TOLERANCE) {
                best = (i, far);
            }
        }
        best.0
    }
}

/// The outline of the sheet with a corner wherever a crease ends on it.
fn border_of(sheet: &Sheet, lines: &[Stretch], slack: f64) -> Vec<Vec2> {
    let ends = lines
        .iter()
        .flat_map(|line| [line.from, line.at(line.length)]);
    if let Some(r) = sheet.round {
        let angle = |p: &Vec2| p.y.atan2(p.x).rem_euclid(TAU);
        let mut all: Vec<Vec2> = ends.filter(|p| (p.length() - r).abs() <= slack).collect();
        // The corners of the drawn rim give way to an end that is close by.
        let gap = PI / sheet.outline.len() as f64 / 2.0;
        let kept = sheet.outline.iter().filter(|p| {
            let away = |q: &Vec2| ((angle(p) - angle(q) + PI).rem_euclid(TAU) - PI).abs();
            all.iter().all(|q| away(q) > gap)
        });
        let kept: Vec<Vec2> = kept.copied().collect();
        all.extend(kept);
        all.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        return all;
    }
    let ends: Vec<Vec2> = ends.collect();
    let mut out = Vec::new();
    for (a, b) in sheet.sides() {
        let side = Stretch {
            id: ObjectId(0),
            from: a,
            along: (b - a) * (1.0 / a.distance(b)),
            length: a.distance(b),
        };
        let mut on: Vec<f64> = ends.iter().filter_map(|p| side.holds(*p, slack)).collect();
        on.retain(|t| *t > slack && *t < side.length - slack);
        on.sort_by(f64::total_cmp);
        out.push(a);
        out.extend(on.into_iter().map(|t| side.at(t)));
    }
    out
}

/// Takes away what cannot be folded: creases that end on the paper, and those that touch neither the border nor another that
/// does.
fn prune(
    edges: &mut HashMap<(usize, usize), Option<Bend>>,
    places: &[Vec2],
    rim: &[usize],
    loose: &mut Vec<Vec2>,
) {
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); places.len()];
    let mut all: Vec<(usize, usize)> = edges.keys().copied().collect();
    all.sort_unstable();
    for (a, b) in &all {
        near[*a].push(*b);
        near[*b].push(*a);
    }
    let mut border = vec![false; places.len()];
    for i in rim {
        border[*i] = true;
    }
    let alone = |near: &[Vec<usize>], i: usize| near[i].len() == 1 && !border[i];
    let mut queue: Vec<usize> = (0..places.len()).filter(|i| alone(&near, *i)).collect();
    loose.extend(queue.iter().map(|i| places[*i]));
    while let Some(i) = queue.pop() {
        let Some(other) = near[i].pop() else {
            continue;
        };
        near[other].retain(|j| *j != i);
        edges.remove(&(i.min(other), i.max(other)));
        if alone(&near, other) {
            queue.push(other);
        }
    }
    let mut reached = border.clone();
    let mut queue: Vec<usize> = rim.to_vec();
    while let Some(i) = queue.pop() {
        for j in &near[i] {
            if !reached[*j] {
                reached[*j] = true;
                queue.push(*j);
            }
        }
    }
    let island = (0..places.len()).filter(|i| !reached[*i] && !near[*i].is_empty());
    loose.extend(island.take(1).map(|i| places[i]));
    edges.retain(|(a, _), _| reached[*a]);
}

/// The creases round a point, anticlockwise: the direction of each and how it is folded.
#[derive(Debug, Clone, PartialEq)]
pub struct Fan {
    pub rays: Vec<(f64, Option<FoldWay>)>,
    /// Whether there is paper all round.
    pub inside: bool,
}

/// What keeps the paper round a corner from lying flat, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Flat,
    /// The angles allow it, and nothing is said of mountains and valleys.
    Possible,
    /// On the border of the paper there is nothing to hold.
    Border,
    /// No two creases meet here.
    Nothing,
    /// An odd number of creases.
    Odd,
    /// Every other angle does not make half a turn (Kawasaki).
    Angles,
    /// Mountains and valleys do not differ by two (Maekawa).
    Count,
    /// They do, but the paper beside a small angle would have to go through itself.
    Order,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Possible => "possible",
            Self::Border => "border",
            Self::Nothing => "nothing",
            Self::Odd => "odd",
            Self::Angles => "angles",
            Self::Count => "count",
            Self::Order => "order",
        }
    }

    pub fn is_flat(self) -> bool {
        matches!(self, Self::Flat | Self::Possible | Self::Border)
    }
}

impl Fan {
    /// The angle from each crease to the next.
    pub fn angles(&self) -> Vec<f64> {
        let n = self.rays.len();
        (0..n)
            .map(|i| (self.rays[(i + 1) % n].0 - self.rays[i].0).rem_euclid(TAU))
            .map(|a| if n == 1 { TAU } else { a })
            .collect()
    }

    /// Half the widest angle and the direction in its middle, where there is the most room for words.
    pub(crate) fn roomiest(&self) -> Option<(f64, f64)> {
        (self.rays.iter().zip(self.angles()))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|((from, _), open)| (open / 2.0, from + open / 2.0))
    }

    /// The sums of every other angle.
    pub fn sums(&self) -> [f64; 2] {
        let mut out = [0.0; 2];
        for (i, angle) in self.angles().into_iter().enumerate() {
            out[i % 2] += angle;
        }
        out
    }

    /// How many mountains and how many valleys there are.
    pub fn count(&self) -> [usize; 2] {
        let of = |way| self.rays.iter().filter(|r| r.1 == Some(way)).count();
        [of(FoldWay::Mountain), of(FoldWay::Valley)]
    }

    pub fn verdict(&self) -> Verdict {
        let ways: Vec<FoldWay> = self.rays.iter().filter_map(|r| r.1).collect();
        if self.rays.is_empty() {
            return Verdict::Nothing;
        }
        if !self.inside {
            return Verdict::Border;
        }
        if self.rays.len() % 2 == 1 {
            return Verdict::Odd;
        }
        let [even, odd] = self.sums();
        if (even - odd).abs() > PARAMETER_TOLERANCE * TAU {
            return Verdict::Angles;
        }
        if ways.len() < self.rays.len() {
            return Verdict::Possible;
        }
        let [mountains, valleys] = self.count();
        if mountains.abs_diff(valleys) != 2 {
            Verdict::Count
        } else if folds_flat(self.angles(), ways) {
            Verdict::Flat
        } else {
            Verdict::Order
        }
    }

    /// Where one more crease makes every other angle half a turn: in which gap, counted from the first crease, and its
    /// direction. For an even number of creases there is none.
    fn completions(&self) -> Vec<(usize, f64)> {
        let n = self.rays.len();
        if n.is_multiple_of(2) {
            return Vec::new();
        }
        let angles = self.angles();
        (0..n)
            .filter_map(|gap| {
                // Counted on from the new crease, the angles alternate all the way round to it.
                let rest: f64 = (1..n).step_by(2).map(|i| angles[(gap + i) % n]).sum();
                let first = PI - rest;
                let inside = first > PARAMETER_TOLERANCE * TAU
                    && angles[gap] - first > PARAMETER_TOLERANCE * TAU;
                inside.then(|| (gap, self.rays[gap].0 + first))
            })
            .collect()
    }
}

/// Whether the paper round a corner folds flat with these angles, whose alternate sums are equal, and these creases: crease
/// `i` comes before angle `i`.
fn folds_flat(mut angles: Vec<f64>, mut ways: Vec<FoldWay>) -> bool {
    let same = |a: f64, b: f64| (a - b).abs() <= PARAMETER_TOLERANCE * TAU;
    let surplus = |ways: &mut dyn Iterator<Item = FoldWay>| {
        ways.map(|w| if w == FoldWay::Mountain { 1 } else { -1 })
            .sum::<i64>()
    };
    loop {
        let n = angles.len();
        let least = angles.iter().copied().fold(f64::INFINITY, f64::min);
        // The first of a run of smallest angles is one after a larger one.
        let first =
            (0..n).find(|i| same(angles[*i], least) && !same(angles[(i + n - 1) % n], least));
        let Some(first) = first else {
            return surplus(&mut ways.iter().copied()).abs() == 2;
        };
        let run = (0..n)
            .take_while(|k| same(angles[(first + k) % n], least))
            .count();
        let lean = surplus(&mut (0..=run).map(|k| ways[(first + k) % n]));
        // An odd run folds away with all its creases; of an even one the crease that is left over stays.
        if lean.abs() != (run as i64 + 1) % 2 {
            return false;
        }
        angles.rotate_left(first);
        ways.rotate_left(first);
        if run % 2 == 1 {
            // The angles on both sides and the one between them become one.
            if run + 1 >= n {
                return false;
            }
            let joined = angles[n - 1] + angles[run] - least;
            angles[n - 1] = joined;
            angles.drain(..=run);
            ways.drain(..=run);
        } else {
            ways[run] = if lean > 0 {
                FoldWay::Mountain
            } else {
                FoldWay::Valley
            };
            angles.drain(..run);
            ways.drain(..run);
        }
    }
}

/// The direction of the crease that lets the paper fold flat with those along `ways`, in the gap `gap` between them. The
/// gaps are counted anticlockwise from the first crease.
pub(crate) fn completion(ways: &[Vec2], gap: u8) -> Option<Vec2> {
    let angle = |v: &Vec2| v.y.atan2(v.x);
    let first = angle(ways.first()?);
    let mut rays: Vec<(f64, Option<FoldWay>)> = (ways.iter())
        .map(|v| ((angle(v) - first).rem_euclid(TAU), None))
        .collect();
    rays.sort_by(|a, b| a.0.total_cmp(&b.0));
    let fan = Fan { rays, inside: true };
    let found = fan.completions();
    let (_, angle) = found.iter().find(|(i, _)| *i == usize::from(gap))?;
    let (sin, cos) = (angle + first).sin_cos();
    Some(Vec2::new(cos, sin))
}

impl Construction {
    fn stretch(id: ObjectId, line: &StraightGeometry, sheet: &Sheet) -> Option<Stretch> {
        let long = line.direction.length();
        let (low, high) = sheet.chord(line.origin, line.direction)?;
        let (low, high) = (low.max(line.min), high.min(line.max));
        ((high - low) * long > PARAMETER_TOLERANCE * sheet.reach()).then(|| Stretch {
            id,
            from: line.origin + line.direction * low,
            along: line.direction * (1.0 / long),
            length: (high - low) * long,
        })
    }

    /// The lines that cut one another into parts: every crease that is shown, and what else has a part that is folded.
    fn creased(&self, sheet: &Sheet) -> Vec<Stretch> {
        let lines = self.straight_geometries();
        let of = |o: &&crate::GeometryObject| {
            !o.folds.is_empty()
                || (matches!(
                    o.kind,
                    ObjectKind::Fold { .. } | ObjectKind::FoldLayer { .. }
                ) && !o.hidden)
        };
        self.objects
            .iter()
            .filter(of)
            .filter_map(|o| Self::stretch(o.id, lines.get(&o.id)?, sheet))
            .collect()
    }

    fn parts_of(&self, line: &Stretch, lines: &[Stretch], slack: f64) -> Vec<CreasePart> {
        let mut stops: Vec<(f64, ObjectId)> = lines
            .iter()
            .filter(|other| other.id != line.id)
            .filter_map(|other| Some((line.met(other, slack)?, other.id)))
            .collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut cuts: Vec<(f64, Option<ObjectId>)> = vec![(0.0, None)];
        for (t, id) in &stops {
            if *t < line.length - slack && t - cuts[cuts.len() - 1].0 > slack {
                cuts.push((*t, Some(*id)));
            }
        }
        cuts.push((line.length, None));
        let folds = self.get(line.id).map_or(&[][..], |o| &o.folds);
        let place = |id: Option<ObjectId>| stops.iter().find(|s| Some(s.1) == id).map(|s| s.0);
        cuts.windows(2)
            .map(|pair| {
                let middle = (pair[0].0 + pair[1].0) / 2.0;
                let part = folds.iter().rev().find(|f| {
                    place(f.from).is_none_or(|t| t < middle)
                        && place(f.to).is_none_or(|t| t > middle)
                });
                CreasePart {
                    ends: [line.at(pair[0].0), line.at(pair[1].0)],
                    way: part.map(|f| f.way),
                    angle: part.and_then(|f| f.angle),
                    span: (pair[0].0, pair[1].0),
                    bounds: (pair[0].1, pair[1].1),
                }
            })
            .collect()
    }

    /// The parts of the lines that are folded somewhere, those between them that are not included, and what repeated cells add.
    pub fn crease_parts(&self) -> Vec<(ObjectId, Vec<CreasePart>)> {
        let mut out = self.own_parts();
        for (id, creases) in self.repeats() {
            let part = |(a, b, folded): Crease| CreasePart {
                ends: [a, b],
                way: Some(folded.way),
                angle: folded.angle,
                span: (0.0, a.distance(b)),
                bounds: (None, None),
            };
            out.push((id, creases.into_iter().map(part).collect()));
        }
        out
    }

    fn repeats(&self) -> Vec<(ObjectId, Vec<Crease>)> {
        let any = (self.objects.iter()).any(|o| matches!(o.kind, ObjectKind::Repeat { .. }));
        match self.paper_sheet().filter(|_| any) {
            Some(sheet) => self.repeated(&sheet, &self.marked_creases()),
            None => Vec::new(),
        }
    }

    fn own_parts(&self) -> Vec<(ObjectId, Vec<CreasePart>)> {
        let Some(sheet) = self.paper_sheet() else {
            return Vec::new();
        };
        let (lines, slack) = (self.creased(&sheet), PARAMETER_TOLERANCE * sheet.reach());
        lines
            .iter()
            .filter(|line| self.get(line.id).is_some_and(|o| !o.folds.is_empty()))
            .map(|line| (line.id, self.parts_of(line, &lines, slack)))
            .collect()
    }

    /// The parts of the line `id` on the paper, and which of them is nearest to `at`.
    fn parts_near(
        &self,
        id: ObjectId,
        at: Vec2,
    ) -> Result<(Vec<CreasePart>, usize), GeometryError> {
        let sheet = self.paper_sheet().ok_or_else(|| {
            GeometryError::InvalidProject("there is no paper to fold here".into())
        })?;
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        let line = (!object.kind.is_paper())
            .then(|| self.straight_geometries().get(&id).copied())
            .flatten()
            .and_then(|line| Self::stretch(id, &line, &sheet))
            .ok_or_else(|| {
                GeometryError::InvalidProject("only a straight line on the paper is folded".into())
            })?;
        let parts = self.parts_of(
            &line,
            &self.creased(&sheet),
            PARAMETER_TOLERANCE * sheet.reach(),
        );
        let t = dot(at - line.from, line.along);
        let here = parts.iter().position(|p| t <= p.span.1);
        let here = here.unwrap_or(parts.len() - 1);
        Ok((parts, here))
    }

    /// The part of the line `id` at the place `at`: what a crease would be folded along there.
    pub fn crease_part_at(&self, id: ObjectId, at: Vec2) -> Option<CreasePart> {
        let (parts, here) = self.parts_near(id, at).ok()?;
        parts.get(here).copied()
    }

    /// Says how the part of the line `id` at the place `at` is folded; with `None` it is not.
    pub fn fold_part(
        &mut self,
        id: ObjectId,
        at: Vec2,
        way: Option<FoldWay>,
    ) -> Result<(), GeometryError> {
        let (mut parts, here) = self.parts_near(id, at)?;
        parts[here].way = way;
        if way.is_none() {
            parts[here].angle = None;
        }
        let mut folds: Vec<FoldedPart> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let Some(way) = part.way else { continue };
            match folds.last_mut() {
                // The part before is folded the same way: they are one.
                Some(last)
                    if i > 0 && (parts[i - 1].way, last.angle) == (Some(way), part.angle) =>
                {
                    last.to = part.bounds.1
                }
                _ => folds.push(FoldedPart {
                    way,
                    angle: part.angle,
                    from: part.bounds.0,
                    to: part.bounds.1,
                }),
            }
        }
        if folds.len() > MAX_PARTS {
            return Err(GeometryError::InvalidProject(
                "this line is folded in too many parts".into(),
            ));
        }
        let object = self.objects.iter_mut().find(|o| o.id == id);
        object.ok_or(GeometryError::UnknownObject(id))?.folds = folds;
        Ok(())
    }

    /// The same for the whole of the line `id`.
    pub fn fold_line(&mut self, id: ObjectId, way: Option<FoldWay>) -> Result<(), GeometryError> {
        self.parts_near(id, Vec2::ZERO)?;
        let object = self.objects.iter_mut().find(|o| o.id == id);
        let folds = &mut object.ok_or(GeometryError::UnknownObject(id))?.folds;
        let angle = folds.first().and_then(|part| part.angle);
        let whole = |way| FoldedPart {
            angle,
            ..FoldedPart::whole(way)
        };
        *folds = way.into_iter().map(whole).collect();
        Ok(())
    }

    /// Says how far the folded parts of the line `id` are folded when all is, in degrees: 180, or less.
    pub fn fold_to(&mut self, id: ObjectId, angle: f64) -> Result<(), GeometryError> {
        if !(angle > 0.0 && angle <= 180.0) {
            return Err(GeometryError::Refused(
                "a crease is folded by more than 0 and up to 180 degrees".into(),
            ));
        }
        let object = self.objects.iter_mut().find(|o| o.id == id);
        for part in &mut object.ok_or(GeometryError::UnknownObject(id))?.folds {
            part.angle = Some(angle).filter(|a| *a < 180.0);
        }
        Ok(())
    }

    /// The creases that are folded on lines of the figure, as long as they stay the same way.
    pub(crate) fn marked_creases(&self) -> Vec<Crease> {
        let mut out: Vec<Crease> = Vec::new();
        for (_, parts) in self.own_parts() {
            let mut before = None;
            for part in parts {
                let folded = part.way.map(|way| Bend {
                    way,
                    angle: part.angle,
                });
                if let Some(folded) = folded {
                    match out.last_mut() {
                        Some(last) if before == Some(folded) => last.1 = part.ends[1],
                        _ => out.push((part.ends[0], part.ends[1], folded)),
                    }
                }
                before = folded;
            }
        }
        out
    }

    /// The sheet cut along its folded creases, and where scissors have cut it; `None` when it is whole and nothing is folded, or
    /// too much.
    pub fn pattern(&self) -> Option<Pattern> {
        let sheet = self.paper_sheet()?;
        let mut creases = self.marked_creases();
        creases.extend(self.repeats().into_iter().flat_map(|(_, new)| new));
        let cuts = self.cuts();
        if creases.is_empty() && cuts.gone.is_empty() || creases.len() > MAX_FOLDED {
            return None;
        }
        Some(Pattern::cut(&sheet, &creases, &cuts)).filter(|p| !p.faces.is_empty())
    }

    /// Whether any crease is folded.
    pub fn is_folded(&self) -> bool {
        self.is_origami() && self.objects.iter().any(|o| !o.folds.is_empty())
    }

    /// The creases round the point `id`. When some of them are folded only those count; otherwise every line on the paper
    /// that goes through the point does.
    pub fn fan_at(&self, id: ObjectId) -> Option<Fan> {
        self.corner_at(id).map(|(fan, _)| fan)
    }

    /// The creases round a point, and what each of them is a part of.
    fn corner_at(&self, id: ObjectId) -> Option<(Fan, Vec<End>)> {
        let sheet = self.paper_sheet()?;
        let at = self.point_position(id)?;
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let creased = self.creased(&sheet);
        type Ray = (f64, Option<FoldWay>, End);
        let mut rays: Vec<Ray> = Vec::new();
        let mut add = |along: Vec2, part: Option<&CreasePart>, back: bool, line: ObjectId| {
            let Some(part) = part else { return };
            let (way, middle) = (part.way, (part.ends[0] + part.ends[1]) * 0.5);
            let of = End { line, back, middle };
            let angle = along.y.atan2(along.x);
            let known = rays.iter_mut().find(|(other, ..)| {
                ((angle - *other + PI).rem_euclid(TAU) - PI).abs() <= PARAMETER_TOLERANCE * TAU
            });
            match known {
                Some(ray) if ray.1.is_none() && way.is_some() => *ray = (angle, way, of),
                Some(_) => {}
                None => rays.push((angle, way, of)),
            }
        };
        for (line_id, line) in self.straight_geometries() {
            let drawn = self
                .get(line_id)
                .is_some_and(|o| !o.kind.is_paper() && (!o.hidden || !o.folds.is_empty()));
            let Some(line) = Self::stretch(line_id, &line, &sheet).filter(|_| drawn) else {
                continue;
            };
            let Some(t) = line.holds(at, slack) else {
                continue;
            };
            let parts = self.parts_of(&line, &creased, slack);
            if t > slack {
                let part = parts.iter().find(|p| p.span.1 >= t - slack);
                add(line.along * -1.0, part, true, line_id);
            }
            if t < line.length - slack {
                let part = parts.iter().rfind(|p| p.span.0 <= t + slack);
                add(line.along, part, false, line_id);
            }
        }
        for (id, creases) in self.repeats() {
            for (a, b, folded) in creases {
                let Some((line, t)) = Stretch::between(a, b, slack)
                    .and_then(|line| Some((line, line.holds(at, slack)?)))
                else {
                    continue;
                };
                let part = CreasePart {
                    ends: [a, b],
                    way: Some(folded.way),
                    angle: folded.angle,
                    span: (0.0, line.length),
                    bounds: (None, None),
                };
                if t > slack {
                    add(line.along * -1.0, Some(&part), true, id);
                }
                if t < line.length - slack {
                    add(line.along, Some(&part), false, id);
                }
            }
        }
        if rays.iter().any(|r| r.1.is_some()) {
            rays.retain(|r| r.1.is_some());
        }
        rays.sort_by(|a, b| a.0.total_cmp(&b.0));
        let inside = match sheet.round {
            Some(r) => at.length() < r - slack,
            None => sheet
                .sides()
                .all(|(a, b)| cross(b - a, at - a) > slack * a.distance(b)),
        };
        let of = rays.iter().map(|r| r.2).collect();
        let rays = rays.into_iter().map(|r| (r.0, r.1)).collect();
        Some((Fan { rays, inside }, of))
    }

    /// Makes the paper fold flat round the point `id`: an odd number of creases gets one more, which then follows the
    /// others; of an even number one that hangs on a free point is turned; and what cannot be folded as it is marked gets as
    /// few other marks as will do.
    pub fn flatten_corner(&mut self, id: ObjectId) -> Result<Mended, GeometryError> {
        let refuse = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        let Some((fan, of)) = self.corner_at(id) else {
            return refuse("only a point on the paper is a corner of its creases");
        };
        match fan.verdict() {
            Verdict::Border => return refuse("on the border of the paper nothing has to fit"),
            Verdict::Nothing => return refuse("no crease goes through this point"),
            Verdict::Flat | Verdict::Possible => {
                return refuse("the paper folds flat here already")
            }
            _ => {}
        }
        if fan.rays.len() > MAX_MARKED {
            return refuse("too many creases meet here");
        }
        let mut mended = Mended::default();
        if fan.rays.len() % 2 == 1 {
            mended.added = Some(self.complete_corner(id, &fan, of)?);
        } else if fan.verdict() == Verdict::Angles {
            mended.turned = Some(self.turn_crease(id, &fan, &of)?);
        }
        let Some((fan, of)) = self.corner_at(id) else {
            return refuse("only a point on the paper is a corner of its creases");
        };
        if !fan.verdict().is_flat() {
            mended.marked = self.mark_corner(&fan, &of)?;
        }
        Ok(mended)
    }

    /// Adds the crease that makes every other angle half a turn, in the gap where the fewest marks have to change.
    fn complete_corner(
        &mut self,
        point: ObjectId,
        fan: &Fan,
        of: Vec<End>,
    ) -> Result<ObjectId, GeometryError> {
        let marked = fan.rays.iter().all(|r| r.1.is_some());
        let [mountains, valleys] = fan.count();
        // One more of the kind that there is more of, or of the other when that is too many.
        let ways: &[Option<FoldWay>] = if !marked {
            &[None]
        } else if mountains > valleys + 1 {
            &[Some(FoldWay::Valley), Some(FoldWay::Mountain)]
        } else {
            &[Some(FoldWay::Mountain), Some(FoldWay::Valley)]
        };
        let ends: Vec<Vec2> = (fan.rays.iter())
            .map(|(angle, _)| Vec2::new(angle.cos(), angle.sin()))
            .collect();
        let mut choice = None;
        for gap in 0..fan.rays.len() as u8 {
            let Some(along) = completion(&ends, gap) else {
                continue;
            };
            for way in ways {
                let mut rays = fan.rays.clone();
                rays.push((along.y.atan2(along.x), *way));
                rays.sort_by(|a, b| a.0.total_cmp(&b.0));
                let flat = Fan { rays, inside: true }.verdict().is_flat();
                if choice.is_none() || flat {
                    choice = Some((gap, *way));
                }
                if flat {
                    break;
                }
            }
            if choice.is_some() && !marked {
                break;
            }
        }
        let (gap, way) = choice.ok_or_else(|| {
            GeometryError::InvalidProject("no single crease makes the paper fold flat here".into())
        })?;
        let new = self.push_object(ObjectKind::Completion {
            point,
            creases: of.iter().map(|end| (end.line, end.back)).collect(),
            gap,
        })?;
        if let (Some(way), Some(object)) = (way, self.objects.iter_mut().find(|o| o.id == new)) {
            object.folds.push(FoldedPart::whole(way));
        }
        Ok(new)
    }

    /// Turns one of the creases round a point, the last that ends in a free point, until every other angle makes half a turn.
    fn turn_crease(
        &mut self,
        point: ObjectId,
        fan: &Fan,
        of: &[End],
    ) -> Result<ObjectId, GeometryError> {
        let (angles, [even, _]) = (fan.angles(), fan.sums());
        let n = angles.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|i| std::cmp::Reverse(of[*i].line));
        let at = self.point_position(point).unwrap_or(Vec2::ZERO);
        for i in order {
            let by = if i % 2 == 0 { even - PI } else { PI - even };
            let room = PARAMETER_TOLERANCE * TAU;
            if by <= room - angles[(i + n - 1) % n] || by >= angles[i] - room {
                continue;
            }
            // A line through the point would turn its other half as well.
            if of.iter().filter(|end| end.line == of[i].line).count() > 1 {
                continue;
            }
            let end = match self.get(of[i].line).map(|o| &o.kind) {
                Some(ObjectKind::Segment { start, end }) if *start == point => *end,
                Some(ObjectKind::Ray { start, through }) if *start == point => *through,
                Some(ObjectKind::Segment { start, end }) if *end == point => *start,
                _ => continue,
            };
            let free = matches!(
                self.get(end).map(|o| &o.kind),
                Some(ObjectKind::Point { .. })
            );
            let Some(from) = self.point_position(end).filter(|_| free) else {
                continue;
            };
            let angle = fan.rays[i].0 + by;
            let along = Vec2::new(angle.cos(), angle.sin());
            let far = self.paper_sheet().and_then(|s| s.chord(at, along));
            let long = far.map_or(at.distance(from), |(_, far)| at.distance(from).min(far));
            self.move_point(end, at + along * long)?;
            return Ok(of[i].line);
        }
        Err(GeometryError::InvalidProject(
            "none of the creases here can be turned: they do not end in a free point".into(),
        ))
    }

    /// Marks as few of the creases round a point as will do the other way, so that the paper folds flat there.
    fn mark_corner(&mut self, fan: &Fan, of: &[End]) -> Result<Vec<ObjectId>, GeometryError> {
        let n = fan.rays.len();
        let mut choices: Vec<u32> = (0..1_u32 << n).collect();
        choices.sort_by_key(|c| c.count_ones());
        let turned = |choice: u32| {
            let rays = fan.rays.iter().enumerate();
            let rays = rays.map(|(i, (angle, way))| {
                let other = choice >> i & 1 == 1;
                (*angle, way.map(|w| if other { w.other() } else { w }))
            });
            Fan {
                rays: rays.collect(),
                inside: fan.inside,
            }
        };
        let found = choices
            .into_iter()
            .map(turned)
            .find(|f| f.verdict().is_flat());
        let found = found.ok_or_else(|| {
            GeometryError::InvalidProject("no mountains and valleys fold flat here".into())
        })?;
        let mut out = Vec::new();
        for (i, (_, way)) in found.rays.iter().enumerate() {
            if *way != fan.rays[i].1 {
                self.fold_part(of[i].line, of[i].middle, *way)?;
                out.push(of[i].line);
            }
        }
        Ok(out)
    }

    /// What is said of every corner that is checked: the measurement, its place and the creases round it.
    pub fn corner_checks(&self) -> Vec<(ObjectId, Vec2, Fan)> {
        let shown = self.objects.iter().filter(|o| !o.hidden);
        shown
            .filter_map(|o| match &o.kind {
                ObjectKind::Measure {
                    quantity: crate::measure::Quantity::Corner,
                    targets,
                } => {
                    let point = *targets.first()?;
                    Some((o.id, self.point_position(point)?, self.fan_at(point)?))
                }
                _ => None,
            })
            .collect()
    }

    /// What all creases on the sheet make, folded or not.
    fn creased_pattern(&self) -> Option<Pattern> {
        let sheet = self.paper_sheet()?;
        let creases: Vec<Crease> = (self.creased(&sheet).iter())
            .map(|line| (line.from, line.at(line.length), FoldWay::Valley.into()))
            .collect();
        (creases.len() <= MAX_FOLDED).then(|| Pattern::cut(&sheet, &creases, &self.cuts()))
    }

    /// The faces between all creases in two colours, and the corners where that cannot be done. As long as nothing is
    /// folded, every crease on the sheet counts.
    pub fn two_colours(&self) -> (Vec<(bool, Vec<Vec2>)>, Vec<Vec2>) {
        let folded = self.pattern().filter(|_| self.is_folded());
        let Some(pattern) = folded.or_else(|| self.creased_pattern()) else {
            return Default::default();
        };
        let (colours, odd) = pattern.colours(pattern.base());
        let place = |i: &usize| pattern.corners[*i];
        let faces = (pattern.faces.iter().zip(colours))
            .map(|(ring, back)| (back, ring.iter().map(place).collect()))
            .collect();
        (faces, odd.iter().map(place).collect())
    }

    /// Makes `kept` the simulation of what is marked, or of `all` creases: what was worked out before stays unless the creases
    /// have changed.
    fn simulate(&self, kept: &mut Option<Simulation>, pattern: Pattern, all: bool) -> Option<()> {
        let sheet = self.paper_sheet()?;
        if kept.as_ref().is_none_or(|s| **s.pattern() != pattern) {
            let new = Simulation::new(&sheet, pattern, None);
            *kept = match (new, kept.take()) {
                (Some(new), Some(old)) => Some(new.after(old)),
                (new, _) => new,
            };
        }
        if let Some(simulation) = kept {
            simulation.comes_of(self, all);
        }
        Some(())
    }

    /// The pattern of the creases that are folded, out of `kept` if that is of this drawing.
    pub fn folded_pattern(&self, kept: Option<&Simulation>) -> Option<Rc<Pattern>> {
        match kept.filter(|s| s.is_of(self, false)) {
            Some(simulation) => Some(simulation.pattern().clone()),
            None => self.pattern().map(Rc::new),
        }
    }

    /// The paper with everything that is marked folded `share` of the way. `kept` is what was worked out for it before.
    /// Where nothing is marked it is the sheet as it lies, in its faces, if `faces` asks for them.
    pub fn folded_all(
        &self,
        kept: &mut Option<Simulation>,
        share: f64,
        faces: bool,
    ) -> Option<Rc<Laid>> {
        let folded = self.is_folded();
        let share = if folded { share } else { 0.0 };
        // While the slider moves the drawing stays as it is, and so do its creases.
        let known = kept.as_ref().is_some_and(|s| {
            (folded || !faces) && s.is_of(self, false) || faces && s.is_of(self, true)
        });
        if !known {
            // Its faces are shown between all creases as long as none is folded.
            let (pattern, all) = match self.pattern() {
                Some(pattern) if folded || !faces => (pattern, false),
                None if !faces => return None,
                _ => (self.creased_pattern()?, true),
            };
            self.simulate(kept, pattern, all)?;
        }
        kept.as_mut().map(|s| s.laid(share))
    }

    /// Works out one more step of the folding ahead of time; whether there are any left.
    pub fn prepare_fold(&self, kept: &mut Option<Simulation>) -> bool {
        let known = kept.as_ref().is_some_and(|s| s.is_of(self, false))
            || (self.pattern())
                .and_then(|pattern| self.simulate(kept, pattern, false))
                .is_some();
        known && kept.as_mut().is_some_and(Simulation::prepare)
    }
}

/// One of the creases that leave a corner: the line it is a part of, whether it goes against the direction of that line, and
/// the middle of the part.
#[derive(Debug, Clone, Copy)]
struct End {
    line: ObjectId,
    back: bool,
    middle: Vec2,
}

/// What was done to make the paper fold flat at a corner.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mended {
    pub added: Option<ObjectId>,
    pub turned: Option<ObjectId>,
    /// The lines that are folded another way now.
    pub marked: Vec<ObjectId>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{PaperConfig, PaperKind};
    use crate::origami::FoldCondition;
    use FoldWay::{Mountain, Valley};

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn turn(degrees: f64, long: f64) -> Vec2 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        at(cos, sin) * long
    }

    /// Rays from the middle of the paper in these directions, folded these ways.
    fn star(rays: &[(f64, FoldWay)]) -> (Construction, ObjectId, Vec<ObjectId>) {
        let mut c = Construction::new_origami();
        let middle = c.add_point(at(0.0, 0.0)).unwrap();
        let lines = (rays.iter())
            .map(|(angle, way)| {
                let end = c.add_point(turn(*angle, 2.0)).unwrap();
                let ray = c.add_ray(middle, end).unwrap();
                c.fold_part(ray, turn(*angle, 1.0), Some(*way)).unwrap();
                ray
            })
            .collect();
        (c, middle, lines)
    }

    #[test]
    fn a_part_of_a_crease_is_folded_between_those_that_cross_it() {
        let mut c = Construction::new_origami();
        let through = |c: &mut Construction, p: Vec2, q: Vec2| {
            let (p, q) = (c.add_point(p).unwrap(), c.add_point(q).unwrap());
            let conditions = vec![
                FoldCondition::Through { point: p },
                FoldCondition::Through { point: q },
            ];
            c.add_fold(conditions, 0).unwrap()
        };
        let long = through(&mut c, at(-3.0, 0.0), at(3.0, 0.0));
        let left = through(&mut c, at(-1.0, 1.0), at(-1.0, -1.0));
        let right = through(&mut c, at(2.0, 1.0), at(2.0, -1.0));
        c.fold_part(long, at(0.5, 0.0), Some(Valley)).unwrap();
        let ways = |c: &Construction| -> Vec<Option<FoldWay>> {
            // From the left, whichever way the crease itself goes.
            let mut parts = c.crease_parts()[0].1.clone();
            parts.sort_by(|a, b| a.ends[0].x.total_cmp(&b.ends[0].x));
            parts.iter().map(|p| p.way).collect()
        };
        assert_eq!(ways(&c), [None, Some(Valley), None]);
        // Its neighbours are folded the same way and the other.
        let ends = [at(-3.0, 0.0), at(3.0, 0.0)];
        c.fold_part(long, ends[0], Some(Valley)).unwrap();
        c.fold_part(long, ends[1], Some(Mountain)).unwrap();
        assert_eq!(ways(&c), [Some(Valley), Some(Valley), Some(Mountain)]);
        assert_eq!(c.get(long).unwrap().folds.len(), 2);
        c.validate().unwrap();
        assert_eq!(c.pattern().unwrap().faces.len(), 2);
        c.fold_part(left, at(-1.0, 1.0), Some(Mountain)).unwrap();
        assert_eq!(c.pattern().unwrap().faces.len(), 3);
        c.remove_object(right).unwrap();
        // Without the line between them two parts are one, and folded one way.
        assert_eq!(ways(&c)[1..].len(), 1);
        assert!(ways(&c)[1].is_some());
    }

    #[test]
    fn a_crease_keeps_the_angle_it_is_folded_by() {
        let mut c = Construction::new_origami();
        let ends = [at(-3.0, 0.0), at(3.0, 0.0)].map(|p| c.add_point(p).unwrap());
        let line = c.add_segment(ends[0], ends[1]).unwrap();
        let angles = |c: &Construction| -> Vec<Option<f64>> {
            c.get(line).unwrap().folds.iter().map(|p| p.angle).collect()
        };
        c.fold_part(line, at(0.0, 0.0), Some(Valley)).unwrap();
        c.fold_to(line, 90.0).unwrap();
        assert_eq!(angles(&c), [Some(90.0)]);
        for wrong in [0.0, -20.0, 181.0, f64::NAN] {
            assert!(c.fold_to(line, wrong).is_err());
        }
        // Folded the other way it goes as far as before; taken off and folded again, all the way.
        c.fold_part(line, at(0.0, 0.0), Some(Mountain)).unwrap();
        assert_eq!(angles(&c), [Some(90.0)]);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(angles(&again), [Some(90.0)]);
        c.fold_part(line, at(0.0, 0.0), None).unwrap();
        c.fold_part(line, at(0.0, 0.0), Some(Valley)).unwrap();
        assert_eq!(angles(&c), [None]);
        c.fold_to(line, 90.0).unwrap();
        c.fold_to(line, 180.0).unwrap();
        assert_eq!(angles(&c), [None]);
    }

    #[test]
    fn a_pattern_covers_the_sheet_once() {
        let kinds = [PaperKind::Square, PaperKind::Hexagon, PaperKind::Circle];
        for kind in kinds {
            let sheet = PaperConfig::of(kind).sheet();
            let creases: Vec<_> = (0..7)
                .map(|i| {
                    let a = turn(f64::from(i) * 51.0 + 7.0, 1.0);
                    let origin = turn(f64::from(i) * 20.0, 0.9);
                    let (low, high) = sheet.chord(origin, a).unwrap();
                    let way = if i % 2 == 0 { Mountain } else { Valley };
                    (origin + a * low, origin + a * high, way)
                })
                .collect();
            let pattern = Pattern::of(&sheet, &creases);
            assert!(pattern.loose.is_empty(), "{kind:?}");
            let area = |ring: &[Vec2]| crate::norm::polygon_area(ring).abs();
            let sum: f64 = (pattern.faces.iter())
                .map(|f| area(&f.iter().map(|i| pattern.corners[*i]).collect::<Vec<_>>()))
                .sum();
            let whole = area(&sheet.outline);
            // On a round sheet the ends of the creases are on the rim itself, a little beside the drawn one.
            assert!((sum - whole).abs() < 1e-3 * whole, "{kind:?} {sum} {whole}");
            // Euler: corners - edges + faces = 1 without the outside.
            let used: std::collections::BTreeSet<usize> =
                pattern.edges.iter().flat_map(|e| e.ends).collect();
            assert_eq!(used.len() + pattern.faces.len(), pattern.edges.len() + 1);
            // Whole lines across a sheet can always be told apart in two colours.
            let (colours, odd) = pattern.colours(pattern.base());
            assert!(odd.is_empty());
            for (_, left, right) in pattern.hinges() {
                assert_ne!(colours[left], colours[right]);
            }
        }
    }

    #[test]
    fn a_crease_that_ends_on_the_paper_is_left_out() {
        let sheet = PaperConfig::of(PaperKind::Square).sheet();
        let creases = [
            (at(-4.0, 0.0), at(4.0, 0.0), Valley),
            (at(1.0, 0.0), at(1.0, 2.0), Mountain),
            (at(1.0, 2.0), at(2.0, 3.0), Mountain),
            (at(-2.0, -1.0), at(-1.0, -1.0), Valley),
            (at(-1.0, -1.0), at(-1.0, -2.0), Valley),
            (at(-1.0, -2.0), at(-2.0, -1.0), Valley),
        ];
        let pattern = Pattern::of(&sheet, &creases);
        assert_eq!(pattern.faces.len(), 2);
        assert!(pattern.loose.contains(&at(2.0, 3.0)));
        // The triangle in the middle of a face touches nothing.
        assert_eq!(pattern.loose.len(), 2);
    }

    #[test]
    fn a_corner_folds_flat_when_kawasaki_and_maekawa_say_so() {
        let verdict = |rays: &[(f64, FoldWay)]| {
            let (c, middle, _) = star(rays);
            c.fan_at(middle).unwrap().verdict()
        };
        // 80° and 100° twice: a corner of Miura's map fold.
        let miura = |ways: [FoldWay; 4]| {
            verdict(&[
                (0.0, ways[0]),
                (80.0, ways[1]),
                (180.0, ways[2]),
                (280.0, ways[3]),
            ])
        };
        assert_eq!(miura([Valley, Mountain, Mountain, Mountain]), Verdict::Flat);
        assert_eq!(miura([Mountain, Valley, Mountain, Mountain]), Verdict::Flat);
        assert_eq!(miura([Mountain, Valley, Mountain, Valley]), Verdict::Count);
        let bent = [
            (0.0, Valley),
            (70.0, Mountain),
            (180.0, Mountain),
            (280.0, Mountain),
        ];
        assert_eq!(verdict(&bent), Verdict::Angles);
        assert_eq!(verdict(&bent[..3]), Verdict::Odd);
        // 45°, 70°, 135° and 110°: the creases beside the smallest angle must differ.
        let small = |a, b| verdict(&[(0.0, a), (45.0, b), (115.0, Mountain), (250.0, Mountain)]);
        assert_eq!(small(Mountain, Valley), Verdict::Flat);
        assert_eq!(small(Valley, Mountain), Verdict::Flat);
        let swapped = [
            (0.0, Mountain),
            (45.0, Mountain),
            (115.0, Valley),
            (250.0, Mountain),
        ];
        assert_eq!(verdict(&swapped), Verdict::Order);
        // Eight equal angles: any five and three.
        let eight = |ways: [FoldWay; 8]| {
            let rays: Vec<_> = (0..8).map(|i| (45.0 * i as f64, ways[i])).collect();
            verdict(&rays)
        };
        let (m, v) = (Mountain, Valley);
        assert_eq!(eight([m, m, m, m, m, v, v, v]), Verdict::Flat);
        assert_eq!(eight([m, v, m, v, m, v, m, m]), Verdict::Flat);
        assert_eq!(eight([m, m, m, m, v, v, v, v]), Verdict::Count);
    }

    #[test]
    fn a_corner_is_made_to_fold_flat() {
        let flat = |c: &Construction, at: ObjectId| c.fan_at(at).unwrap().verdict();
        // Three creases get a fourth, which stays the right one while the others move.
        let (mut c, middle, lines) = star(&[(0.0, Valley), (70.0, Mountain), (180.0, Mountain)]);
        let mended = c.flatten_corner(middle).unwrap();
        let new = mended.added.unwrap();
        assert_eq!(flat(&c, middle), Verdict::Flat);
        let end = |c: &Construction, id: ObjectId| match c.get(id).unwrap().kind {
            ObjectKind::Ray { through, .. } => through,
            _ => unreachable!(),
        };
        c.move_point(end(&c, lines[1]), turn(80.0, 1.7)).unwrap();
        assert_eq!(flat(&c, middle), Verdict::Flat);
        c.validate().unwrap();
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.get(new), c.get(new));
        assert!(c.flatten_corner(middle).is_err());
        // Of four that do not fit the last is turned, and of marks that do not fit as few as will do are changed.
        let wrong = [
            (0.0, Valley),
            (70.0, Mountain),
            (180.0, Mountain),
            (280.0, Mountain),
        ];
        let (mut c, middle, lines) = star(&wrong);
        let mended = c.flatten_corner(middle).unwrap();
        assert_eq!(mended.turned, Some(lines[3]));
        assert_eq!(flat(&c, middle), Verdict::Flat);
        let wrong = [
            (0.0, Mountain),
            (80.0, Mountain),
            (180.0, Mountain),
            (280.0, Mountain),
        ];
        let (mut c, middle, _) = star(&wrong);
        assert_eq!(c.flatten_corner(middle).unwrap().marked.len(), 1);
        assert_eq!(flat(&c, middle), Verdict::Flat);
        // Without any marks only the angles count.
        let mut c = Construction::new_origami();
        let middle = c.add_point(at(0.0, 0.0)).unwrap();
        for angle in [10.0, 100.0, 200.0] {
            let end = c.add_point(turn(angle, 2.0)).unwrap();
            c.add_segment(middle, end).unwrap();
        }
        assert_eq!(flat(&c, middle), Verdict::Odd);
        c.flatten_corner(middle).unwrap();
        assert_eq!(flat(&c, middle), Verdict::Possible);
    }

    #[test]
    fn what_is_folded_stays_on_the_paper() {
        let (mut c, middle, lines) = star(&[(0.0, Valley), (70.0, Mountain), (180.0, Mountain)]);
        c.add_measure(crate::measure::Quantity::Corner, vec![middle])
            .unwrap();
        assert_eq!(c.corner_checks().len(), 1);
        // A copy is folded as the original is.
        let folds = c.get(lines[0]).unwrap().folds.clone();
        assert_eq!(folds.len(), 1);
        // The check has no meaning off the paper, and is asked about; the folds are gone.
        let flat = crate::geometry::GeometryFamily::Euclidean;
        let refused = c.switched(flat, false).unwrap().unwrap_err();
        assert_eq!(refused.objects.len(), 1);
        let off = c.switched(flat, true).unwrap().unwrap();
        assert!(off.objects.iter().all(|o| o.folds.is_empty()));
        off.validate().unwrap();
        // Neither a side of the paper nor a circle is folded.
        let side = c
            .objects
            .iter()
            .find(|o| o.kind.is_paper() && o.kind.is_straight());
        let side = side.unwrap().id;
        assert!(c.fold_part(side, Vec2::ZERO, Some(Valley)).is_err());
    }

    #[test]
    fn folding_away_the_smallest_angles_agrees_with_folding_the_paper() {
        // Every way to fold a corner, tried as strips of paper whose ends must not pass through one another.
        let mut seed = 5_u64;
        let mut random = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as f64 / f64::from(1_u32 << 31)
        };
        let mut flat = 0;
        for round in 0..60 {
            let n = [4, 6][round % 2];
            // Every other angle sums to half a turn; in some rounds many are equal.
            let mut angles = vec![0.0; n];
            for part in 0..2 {
                let pick = |r: f64| {
                    if round % 3 == 0 {
                        (3.0 * r).floor() + 1.0
                    } else {
                        r + 0.1
                    }
                };
                let some: Vec<f64> = (0..n / 2).map(|_| pick(random())).collect();
                let sum: f64 = some.iter().sum();
                for (i, a) in some.iter().enumerate() {
                    angles[2 * i + part] = a * PI / sum;
                }
            }
            for choice in 0..1_u32 << n {
                let ways: Vec<FoldWay> = (0..n)
                    .map(|i| {
                        if choice >> i & 1 == 1 {
                            Mountain
                        } else {
                            Valley
                        }
                    })
                    .collect();
                let [m, v] = [Mountain, Valley].map(|w| ways.iter().filter(|x| **x == w).count());
                let told = m.abs_diff(v) == 2 && folds_flat(angles.clone(), ways.clone());
                assert_eq!(told, stacks(&angles, &ways), "{angles:?} {ways:?}");
                flat += usize::from(told);
            }
        }
        assert!(flat > 100);
    }

    /// Whether the sectors of a corner can be stacked: tried for every order of them.
    fn stacks(angles: &[f64], ways: &[FoldWay]) -> bool {
        let n = angles.len();
        // Sector `i` goes from place `i` to place `i + 1` of the folded strip, every other one backwards.
        let mut places = vec![0.0];
        for (i, a) in angles.iter().enumerate() {
            places.push(places[i] + if i % 2 == 0 { *a } else { -a });
        }
        let span = |i: usize| {
            let (a, b) = (places[i], places[i + 1]);
            (a.min(b) + 1e-9, a.max(b) - 1e-9)
        };
        let fold = |i: usize| places[i];
        let mut order: Vec<usize> = (0..n).collect();
        permutations(&mut order, 0, &mut |order| {
            let mut height = vec![0; n];
            for (h, i) in order.iter().enumerate() {
                height[*i] = h;
            }
            (0..n).all(|i| {
                // Crease `i` is between sector `i - 1` and sector `i`. A sector with its front up is every other one, and over
                // a valley the next one comes to lie on the front.
                let (a, b) = ((i + n - 1) % n, i);
                let up = a % 2 == 0;
                let above = height[b] > height[a];
                if above != (up == (ways[i] == Valley)) {
                    return false;
                }
                let between = |h: usize| (h > height[a]) != (h > height[b]);
                (0..n).filter(|c| *c != a && *c != b).all(|c| {
                    let (low, high) = span(c);
                    !(between(height[c]) && low < fold(i) && fold(i) < high)
                }) && (0..n).filter(|j| *j != i).all(|j| {
                    // Two folds at the same place are inside one another or beside, never linked.
                    let (c, d) = ((j + n - 1) % n, j);
                    let linked = between(height[c]) != between(height[d]);
                    let shared = [c, d].iter().any(|x| *x == a || *x == b);
                    let side = |s: usize| span(s).0 > fold(i) - 1e-6;
                    !(linked && !shared && (fold(i) - fold(j)).abs() < 1e-9 && side(a) == side(c))
                })
            })
        })
    }

    fn permutations(
        list: &mut Vec<usize>,
        k: usize,
        good: &mut dyn FnMut(&[usize]) -> bool,
    ) -> bool {
        if k == list.len() {
            return good(list);
        }
        for i in k..list.len() {
            list.swap(k, i);
            if permutations(list, k + 1, good) {
                list.swap(k, i);
                return true;
            }
            list.swap(k, i);
        }
        false
    }
}
