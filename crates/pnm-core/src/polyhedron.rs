//! The surface of a box or of a solid with equal edges, such as the regular ones, drawn as the net it folds out of.
//!
//! The plane of the document is the net: the surface cut open along some of its edges and laid flat, as it is seen from
//! inside. A free point keeps its place there. A place on a cut edge is twice in the net, and one at a corner more often;
//! it is kept where the first of its faces has it.
//!
//! * The segment between two points is the shortest way over the surface. The faces it goes through, unfolded into one
//!   plane, make it straight, so every row of faces through which one point sees the other is tried and the shortest of
//!   these straight ways is taken. On a convex solid it goes through no corner, and through no face twice;
//! * a line is such a way carried straight on over the edges. As on the glued surfaces it has no end, so it is followed for
//!   [`REACH`] times the size of the solid each way and on to the next cut edge, and one that comes back to where it was is
//!   drawn once. At a corner there is no straight on: a line or a ray that comes to one ends there;
//! * a circle is every point that far from its centre. Where two parts of the front have met, what lies behind is nearer
//!   another way round, so those parts are left out;
//! * in space the faces turn stiffly about the edges they share, from the net to the closed solid, and the figure with them.
//!
//! There are no polygons: a closed line on such a surface has two sides, both may have corners of the solid in them, and
//! neither is the inside.

use crate::bend::Blockers;
use crate::geometry::{GeometryConfig, GeometryFamily, PolyhedronConfig, PolyhedronKind};
use crate::marks::angle_mark;
use crate::measure::{lower_side, Dimension, Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::net::{self, turned};
use crate::space::{Item, ItemKind, Vec3};
use crate::surfaces::{ANGLE_ARC, ANGLE_WORDS, DIMENSION_OFFSET};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE,
    RELATIVE_TOLERANCE,
};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

/// How long and how short an edge of a box may be.
pub const MIN_EDGE: f64 = 0.5;
pub const MAX_EDGE: f64 = 6.0;
/// The edges of the regular solids.
const TETRAHEDRON_EDGE: f64 = 4.0;
const OCTAHEDRON_EDGE: f64 = 3.0;
/// The edge of another solid, so that all of them have about as much surface.
fn edge_of(kind: PolyhedronKind) -> f64 {
    match kind {
        PolyhedronKind::Dodecahedron => 1.5,
        PolyhedronKind::Icosahedron => 2.2,
        PolyhedronKind::Cuboctahedron => 2.0,
        PolyhedronKind::TruncatedOctahedron => 1.2,
        PolyhedronKind::Pyramid => 3.6,
        _ => 3.0,
    }
}

/// How far a line or a ray is followed each way, in sides of a square as large as the surface.
const REACH: f64 = 3.0;
/// The most faces it is followed over, whatever happens.
const MOST_PIECES: usize = 4096;
/// What is this close, in world units, is the same place.
const SAME: f64 = 1.0e4 * RELATIVE_TOLERANCE;
/// Two ways whose lengths differ by less are equally long, and the first of them is taken.
const TIE: f64 = 10.0 * RELATIVE_TOLERANCE;
/// Straight pieces a whole circle is drawn with.
const CIRCLE_STEPS: f64 = 128.0;
/// The mark before another run of a drawn curve, as the flat view reads it (see `quotient`).
const NEXT_RUN: f64 = 3.0;

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

fn angle(v: Vec2) -> f64 {
    v.y.atan2(v.x)
}

fn heading(angle: f64) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    Vec2::new(cos, sin)
}

/// The place of the piece `a`-`b` nearest `p`.
fn closest(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let along = b - a;
    a + along * (dot(p - a, along) / dot(along, along)).clamp(0.0, 1.0)
}

/// A turn and a shift of the plane.
#[derive(Debug, Clone, Copy)]
struct Motion {
    /// Where the direction of the x axis goes.
    turn: Vec2,
    shift: Vec2,
}

impl Motion {
    const STAY: Self = Self {
        turn: Vec2::new(1.0, 0.0),
        shift: Vec2::ZERO,
    };

    /// The motion that lays `a`-`b` on `c`-`d`, which is as long.
    fn onto(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Self {
        let (u, v) = (b - a, d - c);
        let size = u.length() * v.length();
        let turned = Self {
            turn: Vec2::new(dot(u, v) / size, cross(u, v) / size),
            shift: Vec2::ZERO,
        };
        Self {
            shift: c - turned.way(a),
            ..turned
        }
    }

    fn way(self, v: Vec2) -> Vec2 {
        Vec2::new(
            self.turn.x * v.x - self.turn.y * v.y,
            self.turn.y * v.x + self.turn.x * v.y,
        )
    }

    fn back_way(self, v: Vec2) -> Vec2 {
        Vec2::new(
            self.turn.x * v.x + self.turn.y * v.y,
            self.turn.x * v.y - self.turn.y * v.x,
        )
    }

    fn at(self, p: Vec2) -> Vec2 {
        self.way(p) + self.shift
    }

    fn back(self, p: Vec2) -> Vec2 {
        self.back_way(p - self.shift)
    }

    /// This motion after `first`.
    fn after(self, first: Self) -> Self {
        Self {
            turn: self.way(first.turn),
            shift: self.at(first.shift),
        }
    }
}

/// What lies over an edge of a face.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// The face there, and which of its sides this edge is.
    face: usize,
    side: usize,
    /// Takes a place of that face, as it is in the net, to where it is when the face is unfolded next to this one.
    motion: Motion,
    /// Whether they are next to each other in the net already.
    fold: bool,
    /// How far the face there is turned against this one on the closed solid.
    turn: f64,
}

/// A face as it lies in the net, anticlockwise; side `i` goes from corner `i` to the next.
#[derive(Debug, Clone)]
struct Face {
    corners: Vec<Vec2>,
    sides: Vec<Side>,
}

impl Face {
    fn edge(&self, i: usize) -> (Vec2, Vec2) {
        (self.corners[i], self.corners[(i + 1) % self.corners.len()])
    }

    /// How far inside of side `i` a place is.
    fn depth(&self, i: usize, p: Vec2) -> f64 {
        let (a, b) = self.edge(i);
        cross(b - a, p - a) / (b - a).length()
    }

    fn holds(&self, p: Vec2) -> bool {
        (0..self.corners.len()).all(|i| self.depth(i, p) >= -SAME)
    }
}

/// A solid with flat faces, cut open into a net.
#[derive(Debug, Clone)]
pub(crate) struct Solid {
    faces: Vec<Face>,
    area: f64,
}

/// The place a straight line comes from, as it is seen in one face when the faces it went through are unfolded next to it.
#[derive(Debug, Clone, Copy)]
struct Image {
    face: usize,
    at: Vec2,
    /// The face it started in, and the motion that takes this one next to that.
    first: usize,
    motion: Motion,
    /// The right and the left border of what is seen of this face from there; the first face is seen whole.
    cone: Option<[Vec2; 2]>,
}

impl Image {
    fn sees(&self, p: Vec2) -> bool {
        self.cone.is_none_or(|[right, left]| {
            let v = p - self.at;
            cross(right, v) >= -SAME && cross(v, left) >= -SAME
        })
    }
}

/// The part of a straight line inside one face, in the net.
#[derive(Debug, Clone, Copy)]
struct Piece {
    face: usize,
    from: Vec2,
    to: Vec2,
    way: Vec2,
    /// How far along the line it begins, and its length.
    start: f64,
    length: f64,
}

impl Piece {
    /// Where a line starts that leaves `at` in the direction `way`.
    fn seed(face: usize, at: Vec2, way: Vec2) -> Self {
        Self {
            face,
            from: at,
            to: at,
            way,
            start: 0.0,
            length: 0.0,
        }
    }

    fn turned(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            way: self.way * -1.0,
            start: -(self.start + self.length),
            ..self
        }
    }

    /// How far along the line a place of this face is, if it is on this piece.
    fn holds(&self, p: Vec2) -> Option<f64> {
        let v = p - self.from;
        let along = dot(v, self.way);
        (cross(self.way, v).abs() <= SAME && along >= -SAME && along <= self.length + SAME)
            .then_some(self.start + along)
    }
}

/// Why a line went no farther.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Corner,
    /// It came back to where it was.
    Closed,
    Reached,
}

/// A straight line on the surface, by its length from where it starts.
#[derive(Debug, Clone)]
struct Straight {
    pieces: Vec<Piece>,
    /// How long a parameter of 1 is.
    unit: f64,
    closed: bool,
}

impl Straight {
    fn new(pieces: Vec<Piece>, unit: f64, closed: bool) -> Option<Self> {
        let pieces: Vec<Piece> = pieces.into_iter().filter(|p| p.length > 0.0).collect();
        (!pieces.is_empty()).then_some(Self {
            pieces,
            unit,
            closed,
        })
    }

    fn range(&self) -> (f64, f64) {
        let last = self.pieces[self.pieces.len() - 1];
        (self.pieces[0].start, last.start + last.length)
    }

    fn length(&self) -> f64 {
        let (lo, hi) = self.range();
        hi - lo
    }

    fn turned(self) -> Self {
        let length = self.length();
        Self {
            pieces: self
                .pieces
                .iter()
                .rev()
                .map(|p| Piece {
                    start: length - p.start - p.length,
                    ..p.turned()
                })
                .collect(),
            ..self
        }
    }

    /// The face, the place and the direction there, at a length along the line.
    fn at(&self, s: f64) -> (usize, Vec2, Vec2) {
        let (lo, hi) = self.range();
        let s = if self.closed {
            (s - lo).rem_euclid(hi - lo) + lo
        } else {
            s.clamp(lo, hi)
        };
        let after = self.pieces.partition_point(|p| p.start <= s);
        let piece = self.pieces[after.saturating_sub(1)];
        let along = (s - piece.start).clamp(0.0, piece.length);
        (piece.face, piece.from + piece.way * along, piece.way)
    }

    /// The pieces, those that lie along an edge of the solid in both of its faces.
    fn both_sides(&self, solid: &Solid) -> Vec<Piece> {
        let mut out = Vec::new();
        for piece in &self.pieces {
            out.push(*piece);
            let face = &solid.faces[piece.face];
            let along = |i: &usize| {
                face.depth(*i, piece.from).abs() <= SAME && face.depth(*i, piece.to).abs() <= SAME
            };
            if let Some(i) = (0..face.sides.len()).find(along) {
                let side = face.sides[i];
                out.push(Piece {
                    face: side.face,
                    from: side.motion.back(piece.from),
                    to: side.motion.back(piece.to),
                    way: side.motion.back_way(piece.way),
                    ..*piece
                });
            }
        }
        out
    }
}

/// What a face has of the directions round a point.
#[derive(Debug, Clone, Copy)]
struct Fan {
    face: usize,
    at: Vec2,
    /// The direction of its right border in the net, and how far it opens from there.
    from: f64,
    sweep: f64,
    /// How far round the point it begins.
    start: f64,
}

/// The faces round a point, anticlockwise. A direction there is counted as the net has it in the face the point is kept in,
/// and on over the edges from there; at a corner of the solid the whole way round is less than a full turn.
#[derive(Debug, Clone)]
struct Star {
    fans: Vec<Fan>,
    total: f64,
}

impl Star {
    /// How far round the point the direction `way` of the net is, in the face `face`.
    fn turn(&self, face: usize, way: Vec2) -> f64 {
        let Some(fan) = self.fans.iter().find(|f| f.face == face) else {
            return 0.0;
        };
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

    /// The face and the place a direction leaves from, and its angle in the net there.
    fn way(&self, turn: f64) -> (usize, Vec2, f64) {
        let from = self.fans[0].start;
        let past = from + (turn - from).rem_euclid(self.total);
        let after = self.fans.partition_point(|f| f.start <= past);
        let fan = self.fans[after.saturating_sub(1)];
        (fan.face, fan.at, fan.from + past - fan.start)
    }

    fn seed(&self, turn: f64) -> Piece {
        let (face, at, angle) = self.way(turn);
        Piece::seed(face, at, heading(angle))
    }
}

/// The part of a circle inside one face that one image of its centre draws.
#[derive(Debug, Clone, Copy)]
struct Arc {
    face: usize,
    middle: Vec2,
    from: f64,
    sweep: f64,
    /// How far round the centre it begins.
    start: f64,
}

#[derive(Debug, Clone)]
struct Round {
    center: Vec2,
    radius: f64,
    star: Star,
    /// In the order they are met going round the centre, with gaps where the front has met itself.
    arcs: Vec<Arc>,
}

impl Arc {
    fn at(&self, radius: f64, angle: f64) -> Vec2 {
        self.middle + heading(angle) * radius
    }

    /// How far along the arc the direction of `p` from the middle is, if it is there.
    fn past(&self, radius: f64, p: Vec2) -> Option<f64> {
        let slack = SAME / radius;
        let past = (angle(p - self.middle) - self.from).rem_euclid(TAU);
        if past <= self.sweep + slack {
            Some(past.min(self.sweep))
        } else {
            (past >= TAU - slack).then_some(0.0)
        }
    }
}

impl Round {
    fn length(&self) -> f64 {
        self.radius * self.arcs.iter().map(|a| a.sweep).sum::<f64>()
    }

    /// The place `turn` round the centre; `None` where the circle has a gap.
    fn at(&self, turn: f64) -> Option<(usize, Vec2)> {
        let total = self.star.total;
        self.arcs.iter().find_map(|arc| {
            let past = (turn - arc.start).rem_euclid(total);
            let past = if past > total - PARAMETER_TOLERANCE {
                0.0
            } else {
                past
            };
            (past <= arc.sweep + PARAMETER_TOLERANCE)
                .then(|| (arc.face, arc.at(self.radius, arc.from + past)))
        })
    }
}

enum Curve<'a> {
    Straight(&'a Straight),
    Round(&'a Round),
}

/// A run of places in one face.
type Stroke = (usize, Vec<Vec2>);

/// The faces laid out in space: where the origin of the net would be if all of it moved with the face, and its axes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
}

/// A face that is where the net has it.
const FLAT: Frame = Frame {
    origin: Vec3::new(0.0, 0.0, 0.0),
    x: Vec3::new(1.0, 0.0, 0.0),
    y: Vec3::new(0.0, 1.0, 0.0),
};

impl Frame {
    pub fn lay(&self, p: Vec2) -> Vec3 {
        self.origin.add(self.x.scale(p.x)).add(self.y.scale(p.y))
    }

    /// Where a ray meets the plane of the face, and how far along it.
    pub fn met(&self, origin: Vec3, direction: Vec3) -> Option<(f64, Vec2)> {
        let normal = self.x.cross(self.y);
        let speed = normal.dot(direction);
        if speed.abs() <= RELATIVE_TOLERANCE * direction.length() {
            return None;
        }
        let t = normal.dot(self.origin.sub(origin)) / speed;
        let hit = origin.add(direction.scale(t)).sub(self.origin);
        (t > 0.0).then(|| (t, Vec2::new(hit.dot(self.x), hit.dot(self.y))))
    }
}

/// Strokes one after another as runs, a new one wherever the next does not go on where the last ended.
fn joined<P: Copy>(
    strokes: impl IntoIterator<Item = Vec<P>>,
    same: impl Fn(P, P) -> bool,
) -> Vec<Vec<P>> {
    let mut out: Vec<Vec<P>> = Vec::new();
    for stroke in strokes {
        let Some(first) = stroke.first() else {
            continue;
        };
        match out.last_mut() {
            Some(run) if run.last().is_some_and(|end| same(*end, *first)) => {
                run.extend_from_slice(&stroke[1..]);
            }
            _ => out.push(stroke),
        }
    }
    out
}

/// Strokes as they are drawn in the net, with a NaN and `mark` between the runs.
fn in_net(strokes: &[Stroke], mark: f64) -> Vec<Vec2> {
    let runs = joined(strokes.iter().map(|(_, s)| s.clone()), |a: Vec2, b| {
        a.distance(b) <= SAME
    });
    let mut out: Vec<Vec2> = Vec::new();
    for run in runs {
        if !out.is_empty() {
            out.push(Vec2::new(f64::NAN, mark));
        }
        out.extend(run);
    }
    out
}

/// The net of a solid whose edges are all equal, with the names of the corners of its faces.
fn opened(kind: PolyhedronKind) -> (Option<net::Net>, Vec<Vec<(usize, Vec2)>>) {
    let points: Vec<Vec3> = (net::corners(kind).iter())
        .map(|p| p.scale(edge_of(kind)))
        .collect();
    let mut faces = net::hull(&points).unwrap_or_default();
    // Seen from inside, and laid out round a largest face.
    for ring in &mut faces {
        ring.reverse();
    }
    faces.sort_by_key(|ring| std::cmp::Reverse(ring.len()));
    let rings: Vec<Vec<Vec3>> = (faces.iter())
        .map(|ring| ring.iter().map(|i| points[*i]).collect())
        .collect();
    let net = net::Net::of(&rings);
    let flat = net.as_ref().map(net::Net::flat).unwrap_or_default();
    let named = (faces.into_iter().zip(flat))
        .map(|(names, at)| names.into_iter().zip(at).collect())
        .collect();
    (net, named)
}

thread_local! {
    /// The solid asked for last.
    static LAID_OUT: RefCell<Option<(PolyhedronConfig, Rc<Solid>)>> = const { RefCell::new(None) };
}

impl Solid {
    /// The solid with its net, kept until another is asked for: many faces take a while to lay out.
    pub(crate) fn of(config: PolyhedronConfig) -> Rc<Self> {
        LAID_OUT.with(|kept| {
            let mut kept = kept.borrow_mut();
            match &*kept {
                Some((of, solid)) if *of == config => Rc::clone(solid),
                _ => {
                    let solid = Rc::new(Self::laid_out(config));
                    *kept = Some((config, Rc::clone(&solid)));
                    solid
                }
            }
        })
    }

    fn laid_out(config: PolyhedronConfig) -> Self {
        let at = Vec2::new;
        // The faces with the names of their corners. The first one has the middle of the net. The faces of these three solids
        // are turned against each other by the same angle over every edge.
        let mut net = None;
        let (turn, faces): (f64, Vec<Vec<(usize, Vec2)>>) = match config.kind {
            PolyhedronKind::Box => {
                let [length, width, height] = config.size.unwrap_or([1.0; 3]);
                let (x, y, z) = (length / 2.0, width / 2.0, height);
                // A corner is named by the sides it is on: 1 is right, 2 is back, 4 is up.
                let face = |names: [usize; 4], low: Vec2, high: Vec2| {
                    let corners = [low, at(high.x, low.y), high, at(low.x, high.y)];
                    names.into_iter().zip(corners).collect()
                };
                let faces = vec![
                    face([4, 5, 7, 6], at(-x, -y), at(x, y)),
                    face([5, 1, 3, 7], at(x, -y), at(x + z, y)),
                    face([1, 0, 2, 3], at(x + z, -y), at(x + z + length, y)),
                    face([0, 4, 6, 2], at(-x - z, -y), at(-x, y)),
                    face([0, 1, 5, 4], at(-x, -y - z), at(x, -y)),
                    face([6, 7, 3, 2], at(-x, y), at(x, y + z)),
                ];
                (FRAC_PI_2, faces)
            }
            PolyhedronKind::Tetrahedron => {
                let e = TETRAHEDRON_EDGE;
                let third = e * 3f64.sqrt() / 6.0;
                let low = (0, at(0.0, -2.0 * third));
                let right = (1, at(e / 2.0, third));
                let left = (2, at(-e / 2.0, third));
                let faces = vec![
                    vec![low, right, left],
                    vec![low, (3, at(e, -2.0 * third)), right],
                    vec![right, (3, at(0.0, 4.0 * third)), left],
                    vec![left, (3, at(-e, -2.0 * third)), low],
                ];
                ((-1.0f64 / 3.0).acos(), faces)
            }
            PolyhedronKind::Octahedron => {
                let e = OCTAHEDRON_EDGE;
                let h = e * 3f64.sqrt() / 2.0;
                // A band of six triangles between the corners 0, 1, 2 above and 3, 4, 5 below.
                let above = |k: usize| (k % 3, at((k as f64 - 1.5) * e, h / 3.0));
                let below = |k: usize| (3 + k % 3, at((k as f64 - 1.0) * e, -2.0 * h / 3.0));
                let down = |k: usize| vec![above(k), below(k), above(k + 1)];
                let up = |k: usize| vec![below(k), below(k + 1), above(k + 1)];
                let faces = vec![
                    down(1),
                    up(1),
                    down(2),
                    up(0),
                    down(0),
                    up(2),
                    vec![above(1), above(2), (0, at(0.0, 4.0 * h / 3.0))],
                    vec![below(1), (3, at(e / 2.0, -5.0 * h / 3.0)), below(2)],
                ];
                ((1.0f64 / 3.0).acos(), faces)
            }
            kind => {
                let (found, faces) = opened(kind);
                net = found;
                (0.0, faces)
            }
        };
        let sides = |(f, face): (usize, &Vec<(usize, Vec2)>)| -> Vec<Side> {
            let n = face.len();
            (0..n)
                .filter_map(|i| {
                    let ((a, from), (b, to)) = (face[i], face[(i + 1) % n]);
                    faces.iter().enumerate().find_map(|(other, corners)| {
                        let m = corners.len();
                        let j =
                            (0..m).find(|j| corners[*j].0 == b && corners[(*j + 1) % m].0 == a)?;
                        let (start, end) = (corners[j].1, corners[(j + 1) % m].1);
                        let fold = start.distance(to) <= SAME && end.distance(from) <= SAME;
                        Some(Side {
                            face: other,
                            side: j,
                            motion: if fold {
                                Motion::STAY
                            } else {
                                Motion::onto(start, end, to, from)
                            },
                            fold,
                            // From inside, every face leans the other way.
                            turn: net.as_ref().map_or(turn, |net| -net.turn(f, i)),
                        })
                    })
                })
                .collect()
        };
        let made: Vec<Face> = faces
            .iter()
            .enumerate()
            .map(|(f, face)| Face {
                corners: face.iter().map(|(_, at)| *at).collect(),
                sides: sides((f, face)),
            })
            .collect();
        let area = made
            .iter()
            .flat_map(|f| (0..f.corners.len()).map(|i| f.edge(i)))
            .map(|(a, b)| cross(a, b) / 2.0)
            .sum();
        Self { faces: made, area }
    }

    /// Every place of the net that is the same point of the surface as `p`, with its face; none outside the net.
    fn places(&self, p: Vec2) -> Vec<(usize, Vec2)> {
        let mut found: Vec<(usize, Vec2)> = (0..self.faces.len())
            .filter(|i| self.faces[*i].holds(p))
            .map(|i| (i, p))
            .collect();
        let mut next = 0;
        while let Some((face, at)) = found.get(next).copied() {
            let face = &self.faces[face];
            for (i, side) in face.sides.iter().enumerate() {
                if face.depth(i, at) <= SAME && found.iter().all(|(f, _)| *f != side.face) {
                    found.push((side.face, side.motion.back(at)));
                }
            }
            next += 1;
        }
        found.sort_by_key(|(face, _)| *face);
        found
    }

    /// The one place a point of the net is kept in; `None` outside the net.
    pub(crate) fn home(&self, p: Vec2) -> Option<Vec2> {
        self.places(p).first().map(|(_, at)| *at)
    }

    /// The place of the net nearest `p` as it is seen, and how far that is from `p`.
    fn onto(&self, p: Vec2) -> (Vec2, f64) {
        if self.home(p).is_some() {
            return (p, 0.0);
        }
        let mut best = (p, f64::INFINITY);
        for face in &self.faces {
            for i in 0..face.corners.len() {
                let (a, b) = face.edge(i);
                let at = closest(p, a, b);
                if at.distance(p) < best.1 - TIE {
                    best = (at, at.distance(p));
                }
            }
        }
        best
    }

    /// The place on the net nearest `p`, as a point there is kept.
    fn nearest(&self, p: Vec2) -> Vec2 {
        let at = self.onto(p).0;
        self.home(at).unwrap_or(at)
    }

    /// Whether two places of the net are one point of the surface.
    fn same(&self, a: Vec2, b: Vec2) -> bool {
        let others = self.places(b);
        self.places(a).iter().any(|(face, at)| {
            others
                .iter()
                .any(|(f, other)| f == face && at.distance(*other) <= 10.0 * SAME)
        })
    }

    /// Shows `visit` every face as it is seen straight from `source`, with the sides gone through on the way there. What is
    /// farther than `reach`, which `visit` may draw closer, is left out.
    fn look(
        &self,
        source: Vec2,
        mut reach: f64,
        visit: &mut dyn FnMut(&Image, &[usize], &mut f64),
    ) {
        for (face, at) in self.places(source) {
            let image = Image {
                face,
                at,
                first: face,
                motion: Motion::STAY,
                cone: None,
            };
            self.look_on(&image, 1 << face, &mut Vec::new(), &mut reach, visit);
        }
    }

    fn look_on(
        &self,
        image: &Image,
        seen: u32,
        way: &mut Vec<usize>,
        reach: &mut f64,
        visit: &mut dyn FnMut(&Image, &[usize], &mut f64),
    ) {
        visit(image, way, reach);
        let face = &self.faces[image.face];
        for (i, side) in face.sides.iter().enumerate() {
            // Nothing is seen through a side the place itself is on.
            if seen >> side.face & 1 == 1 || face.depth(i, image.at) <= SAME {
                continue;
            }
            let (a, b) = face.edge(i);
            if closest(image.at, a, b).distance(image.at) > *reach {
                continue;
            }
            let border = |p: Vec2| (p - image.at) * (1.0 / p.distance(image.at));
            let (mut right, mut left) = (border(a), border(b));
            if let Some([before, after]) = image.cone {
                if cross(before, right) < 0.0 {
                    right = before;
                }
                if cross(left, after) < 0.0 {
                    left = after;
                }
            }
            if cross(right, left) <= TIE {
                continue;
            }
            let next = Image {
                face: side.face,
                at: side.motion.back(image.at),
                first: image.first,
                motion: image.motion.after(side.motion),
                cone: Some([side.motion.back_way(right), side.motion.back_way(left)]),
            };
            way.push(i);
            self.look_on(&next, seen | 1 << side.face, way, reach, visit);
            way.pop();
        }
    }

    /// Every image of a place that is no farther than `reach` from what it sees.
    fn images(&self, source: Vec2, reach: f64) -> Vec<Image> {
        let mut out = Vec::new();
        self.look(source, reach, &mut |image, _, _| out.push(*image));
        out
    }

    /// The shortest way from `a` to `b`; `None` when they are one point. It is the same whichever of them is first.
    fn path(&self, a: Vec2, b: Vec2) -> Option<Straight> {
        let (a, b) = (self.home(a)?, self.home(b)?);
        if (b.x, b.y) < (a.x, a.y) {
            self.path_on(b, a).map(Straight::turned)
        } else {
            self.path_on(a, b)
        }
    }

    fn path_on(&self, a: Vec2, b: Vec2) -> Option<Straight> {
        let ends = self.places(b);
        let mut best: Option<(f64, Image, Vec2, Vec<usize>)> = None;
        self.look(a, f64::INFINITY, &mut |image, way, reach| {
            for (_, end) in ends.iter().filter(|(face, _)| *face == image.face) {
                let length = image.at.distance(*end);
                if length < *reach - TIE && image.sees(*end) {
                    *reach = length;
                    best = Some((length, *image, *end, way.to_vec()));
                }
            }
        });
        let (length, image, end, sides) = best.filter(|(length, ..)| *length > SAME)?;
        let mut at = image.motion.at(image.at);
        let mut way = (image.motion.at(end) - at) * (1.0 / length);
        let (mut face, mut start) = (image.first, 0.0);
        let mut pieces = Vec::new();
        for i in sides {
            let there = &self.faces[face];
            let (a, b) = there.edge(i);
            let speed = -cross(b - a, way) / (b - a).length();
            let gone = if speed > 0.0 {
                (there.depth(i, at) / speed).clamp(0.0, length - start)
            } else {
                0.0
            };
            let to = at + way * gone;
            pieces.push(Piece {
                face,
                from: at,
                to,
                way,
                start,
                length: gone,
            });
            let side = there.sides[i];
            at = side.motion.back(to);
            way = side.motion.back_way(way);
            face = side.face;
            start += gone;
        }
        pieces.push(Piece {
            face,
            from: at,
            to: end,
            way,
            start,
            length: length - start,
        });
        Straight::new(pieces, length, false)
    }

    /// Carries a line straight on from the end of `last` over the edges: exactly to the length `until`, or from there on to
    /// the next cut edge. It ends before that at a corner, or where it comes back to the start of `first`, if there is one.
    fn go_on(
        &self,
        last: &Piece,
        until: f64,
        exact: bool,
        first: Option<&Piece>,
    ) -> (Vec<Piece>, End) {
        let mut out = Vec::new();
        let (mut face, mut at, mut way) = (last.face, last.to, last.way);
        let mut start = last.start + last.length;
        let mut entered = None;
        while out.len() < MOST_PIECES {
            let there = &self.faces[face];
            let leaving = (0..there.sides.len())
                .filter(|i| Some(*i) != entered)
                .filter_map(|i| {
                    let (a, b) = there.edge(i);
                    let speed = -cross(b - a, way) / (b - a).length();
                    (speed > TIE).then(|| (there.depth(i, at).max(0.0) / speed, i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((mut length, i)) = leaving else {
                break;
            };
            let mut end = None;
            if exact && start + length >= until {
                (length, end) = (until - start, Some(End::Reached));
            }
            if let Some(first) = first.filter(|p| p.face == face && p.way.distance(way) <= SAME) {
                let back = first.from - at;
                let along = dot(back, way);
                if cross(way, back).abs() <= SAME && start + along > SAME && along <= length + SAME
                {
                    (length, end) = (along.max(0.0), Some(End::Closed));
                }
            }
            let to = at + way * length;
            out.push(Piece {
                face,
                from: at,
                to,
                way,
                start,
                length,
            });
            start += length;
            let side = there.sides[i];
            let (a, b) = there.edge(i);
            if end.is_none() && a.distance(to).min(b.distance(to)) <= SAME {
                end = Some(End::Corner);
            }
            if end.is_none() && !exact && !side.fold && start >= until {
                end = Some(End::Reached);
            }
            if let Some(end) = end {
                return (out, end);
            }
            at = side.motion.back(to);
            way = side.motion.back_way(way);
            face = side.face;
            entered = Some(side.side);
        }
        (out, End::Reached)
    }

    /// The whole line `core` is a part of, or the ray when it is not carried on `both` ways.
    fn carried_on(&self, core: &[Piece], both: bool, unit: f64) -> Option<Straight> {
        let (first, last) = (core.first()?, core.last()?);
        let reach = REACH * self.area.sqrt();
        let (ahead, end) = self.go_on(last, reach, false, Some(first));
        let closed = end == End::Closed;
        let mut pieces = Vec::new();
        if both && !closed {
            let back = Piece::seed(first.face, first.from, first.way * -1.0);
            let (behind, _) = self.go_on(&back, reach, false, None);
            pieces.extend(behind.into_iter().rev().map(Piece::turned));
        }
        pieces.extend_from_slice(core);
        pieces.extend(ahead);
        Straight::new(pieces, unit, closed)
    }

    /// The straight way of the given length that leaves as `seed` says; `None` when a corner is in it.
    fn walk(&self, seed: Piece, length: f64) -> Option<Straight> {
        let (pieces, end) = self.go_on(&seed, length, true, None);
        (end == End::Reached).then(|| Straight::new(pieces, length, false))?
    }

    fn star(&self, p: Vec2) -> Option<Star> {
        let places = self.places(p);
        let (home, at) = *places.first()?;
        if places.len() == 1 {
            let whole = Fan {
                face: home,
                at,
                from: 0.0,
                sweep: TAU,
                start: 0.0,
            };
            return Some(Star {
                fans: vec![whole],
                total: TAU,
            });
        }
        let mut fans: Vec<Fan> = Vec::new();
        let (mut face, mut total) = (home, 0.0);
        while fans.len() < places.len() {
            let at = places.iter().find(|(f, _)| *f == face)?.1;
            let there = &self.faces[face];
            let n = there.corners.len();
            let on = |i: usize| there.depth(i, at) <= SAME;
            // The side to its right, and the one to its left: on an edge they are the same.
            let right = (0..n).find(|i| on(*i) && (on((i + n - 1) % n) || !on((i + 1) % n)))?;
            let last = (right + n - 1) % n;
            let (a, b) = there.edge(right);
            let from = angle(b - a);
            let (sweep, over) = if on(last) {
                let back = there.corners[last] - a;
                ((angle(back) - from).rem_euclid(TAU), last)
            } else {
                (PI, right)
            };
            let start = fans
                .last()
                .map_or(from.rem_euclid(TAU), |f| f.start + f.sweep);
            fans.push(Fan {
                face,
                at,
                from,
                sweep,
                start,
            });
            total += sweep;
            face = there.sides[over].face;
        }
        // All round an edge is a full turn, whatever has been rounded.
        let total = if places.len() == 2 { TAU } else { total };
        Some(Star { fans, total })
    }

    /// Every point `radius` from `center`; `None` when there is none.
    fn circle(&self, center: Vec2, radius: f64) -> Option<Round> {
        if radius <= SAME || !radius.is_finite() {
            return None;
        }
        let (center, star) = (self.home(center)?, self.star(center)?);
        let images = self.images(center, radius);
        let mut arcs = Vec::new();
        for (k, image) in images.iter().enumerate() {
            let face = &self.faces[image.face];
            // Where the circle may stop being the front: at a side, at a border of what is seen, or where it meets the
            // circle about another image.
            let mut cuts: Vec<f64> = Vec::new();
            for i in 0..face.corners.len() {
                let (a, b) = face.edge(i);
                let along = (b - a) * (1.0 / a.distance(b));
                let across = cross(along, a - image.at);
                if across.abs() < radius {
                    let (base, half) = (angle(left(along)), (across / radius).acos());
                    cuts.extend([base - half, base + half]);
                }
            }
            cuts.extend(image.cone.into_iter().flatten().map(angle));
            for (j, other) in images.iter().enumerate() {
                let between = other.at - image.at;
                let half = between.length() / 2.0;
                if j != k && other.face == image.face && half > SAME && half < radius {
                    let turn = (half / radius).acos();
                    cuts.extend([angle(between) - turn, angle(between) + turn]);
                }
            }
            for cut in &mut cuts {
                *cut = cut.rem_euclid(TAU);
            }
            cuts.sort_by(f64::total_cmp);
            if cuts.is_empty() {
                cuts.push(0.0);
            }
            let ends = cuts.iter().skip(1).copied().chain([cuts[0] + TAU]);
            let mut whole: Option<(f64, f64)> = None;
            let mut keep = |part: Option<(f64, f64)>| {
                let Some((from, to)) = part.filter(|(from, to)| to - from > SAME / radius) else {
                    return;
                };
                let seen = image.motion.way(heading((from + to) / 2.0));
                let half = (to - from) / 2.0;
                arcs.push(Arc {
                    face: image.face,
                    middle: image.at,
                    from,
                    sweep: to - from,
                    start: (star.turn(image.first, seen) - half).rem_euclid(star.total),
                });
            };
            for (from, to) in cuts.iter().copied().zip(ends) {
                let p = image.at + heading((from + to) / 2.0) * radius;
                let front = face.holds(p)
                    && image.sees(p)
                    && images.iter().all(|other| {
                        other.face != image.face
                            || p.distance(other.at) >= radius - TIE
                            || !other.sees(p)
                    });
                if front {
                    whole = Some((whole.map_or(from, |(start, _)| start), to));
                } else {
                    keep(whole.take());
                }
            }
            keep(whole);
        }
        arcs.sort_by(|a, b| a.start.total_cmp(&b.start));
        (!arcs.is_empty()).then_some(Round {
            center,
            radius,
            star,
            arcs,
        })
    }

    /// The area of the points no farther from the centre than the circle, by Green's theorem face by face.
    fn area_inside(&self, round: &Round) -> f64 {
        let r = round.radius;
        let images = self.images(round.center, r);
        let mut twice = 0.0;
        for arc in &round.arcs {
            let (from, to) = (heading(arc.from), heading(arc.from + arc.sweep));
            twice += r * r * arc.sweep + r * cross(arc.middle, to - from);
        }
        for (f, face) in self.faces.iter().enumerate() {
            let near: Vec<&Image> = images.iter().filter(|i| i.face == f).collect();
            for i in 0..face.corners.len() {
                let (a, b) = face.edge(i);
                let length = a.distance(b);
                let along = (b - a) * (1.0 / length);
                let mut cuts = vec![0.0, length];
                for image in &near {
                    let across = cross(along, a - image.at);
                    if across.abs() < r {
                        let foot = dot(image.at - a, along);
                        let half = (r * r - across * across).sqrt();
                        cuts.extend([foot - half, foot + half]);
                    }
                }
                cuts.retain(|t| (0.0..=length).contains(t));
                cuts.sort_by(f64::total_cmp);
                for pair in cuts.windows(2) {
                    let middle = a + along * ((pair[0] + pair[1]) / 2.0);
                    if near
                        .iter()
                        .any(|i| i.at.distance(middle) <= r && i.sees(middle))
                    {
                        twice += cross(a + along * pair[0], a + along * pair[1]);
                    }
                }
            }
        }
        twice / 2.0
    }

    /// The line through `p` that meets `line` at a right angle. A segment or a ray counts as the line it is part of, but its
    /// own foot goes before one that is only as near beyond its end.
    fn perpendicular(&self, p: Vec2, line: &Straight) -> Option<Straight> {
        let whole = if line.closed {
            line.clone()
        } else {
            self.carried_on(&line.pieces, true, line.unit)?
        };
        let (lo, hi) = line.range();
        let mut best: Option<(f64, Piece)> = None;
        for image in self.images(p, f64::INFINITY) {
            for piece in whole.pieces.iter().filter(|q| q.face == image.face) {
                let along = dot(image.at - piece.from, piece.way);
                let foot = piece.from + piece.way * along;
                if along < -SAME || along > piece.length + SAME || !image.sees(foot) {
                    continue;
                }
                let s = piece.start + along;
                let mut beyond = (lo - s).max(s - hi).max(0.0);
                if whole.closed {
                    beyond = beyond.min(whole.length() - s);
                }
                let rank = image.at.distance(foot) + beyond;
                if best.as_ref().is_none_or(|(least, _)| rank < least - TIE) {
                    // To the left of the line it stands on, whichever side `p` is on.
                    let way = image.motion.way(left(piece.way));
                    let seed = Piece::seed(image.first, image.motion.at(image.at), way);
                    best = Some((rank, seed));
                }
            }
        }
        self.carried_on(&[best?.1], true, 1.0)
    }

    /// Where two curves meet, in an order that lasts while they move: outwards along the first straight one from where it
    /// starts, or for two circles round the first from the direction of the other's centre.
    fn meetings(&self, first: &Curve, second: &Curve) -> Vec<Vec2> {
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
        match (first, second) {
            (Curve::Straight(a), Curve::Straight(b)) => {
                let others = b.both_sides(self);
                let own = a.both_sides(self);
                for p in &own {
                    for q in others.iter().filter(|q| q.face == p.face) {
                        let det = cross(p.way, q.way);
                        if det.abs() <= SAME {
                            continue;
                        }
                        let s = cross(q.from - p.from, q.way) / det;
                        let t = cross(q.from - p.from, p.way) / det;
                        let on = |s: f64, length: f64| s >= -SAME && s <= length + SAME;
                        if on(s, p.length) && on(t, q.length) {
                            found.push((outward(a, p.start + s), p.from + p.way * s));
                        }
                    }
                }
                // They may also touch end to end over an edge or at a corner, with no face in common.
                let ends = |line: &Straight| {
                    let (lo, hi) = line.range();
                    [(lo, line.at(lo).1), (hi, line.at(hi).1)]
                };
                let faces = |pieces: &[Piece], at: Vec2| -> Vec<usize> {
                    let places = self.places(at);
                    pieces
                        .iter()
                        .filter(|p| {
                            places
                                .iter()
                                .any(|(f, at)| *f == p.face && p.holds(*at).is_some())
                        })
                        .map(|p| p.face)
                        .collect()
                };
                if !a.closed && !b.closed {
                    for (s, at) in ends(a) {
                        for (_, other) in ends(b) {
                            if self.same(at, other) {
                                let theirs = faces(&others, at);
                                if faces(&own, at).iter().all(|f| !theirs.contains(f)) {
                                    found.push((outward(a, s), at));
                                }
                            }
                        }
                    }
                }
            }
            (Curve::Straight(line), Curve::Round(round))
            | (Curve::Round(round), Curve::Straight(line)) => {
                let r = round.radius;
                for piece in line.both_sides(self) {
                    for arc in round.arcs.iter().filter(|a| a.face == piece.face) {
                        let foot = dot(arc.middle - piece.from, piece.way);
                        let away = cross(piece.way, arc.middle - piece.from).abs();
                        if away > r + SAME {
                            continue;
                        }
                        let half = if away >= r - SAME {
                            0.0
                        } else {
                            (r * r - away * away).sqrt()
                        };
                        for s in [foot - half, foot + half] {
                            let at = piece.from + piece.way * s;
                            if s >= -SAME && s <= piece.length + SAME && arc.past(r, at).is_some() {
                                found.push((outward(line, piece.start + s), at));
                            }
                        }
                    }
                }
            }
            (Curve::Round(a), Curve::Round(b)) => {
                let toward = self
                    .path(a.center, b.center)
                    .map_or(0.0, |p| a.star.turn(p.pieces[0].face, p.pieces[0].way));
                let total = a.star.total;
                for p in &a.arcs {
                    for q in b.arcs.iter().filter(|q| q.face == p.face) {
                        let between = q.middle - p.middle;
                        let d = between.length();
                        let (r, other) = (a.radius, b.radius);
                        if d <= SAME || d > r + other + SAME || d < (r - other).abs() - SAME {
                            continue;
                        }
                        let along = (r * r - other * other + d * d) / (2.0 * d);
                        let touching = d >= r + other - SAME || d <= (r - other).abs() + SAME;
                        let across = if touching {
                            0.0
                        } else {
                            (r * r - along * along).max(0.0).sqrt()
                        };
                        let u = between * (1.0 / d);
                        for across in [across, -across] {
                            let at = p.middle + u * along + left(u) * across;
                            if let (Some(past), Some(_)) = (p.past(r, at), q.past(other, at)) {
                                let turn = (p.start + past - toward).rem_euclid(total);
                                let turn = if turn > total - SAME { 0.0 } else { turn };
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
            if kept.iter().all(|k| !self.same(*k, at)) {
                kept.extend(self.home(at));
                if kept.len() == crate::quotient::MOST_MEETINGS {
                    break;
                }
            }
        }
        kept
    }

    /// The middle of the surface when the faces are where `frames` has them. They need not be equally large.
    fn middle(&self, frames: impl IntoIterator<Item = Frame>) -> Vec3 {
        let mut middle = Vec3::new(0.0, 0.0, 0.0);
        for (face, frame) in self.faces.iter().zip(frames) {
            let corners = &face.corners;
            let area: f64 = (0..corners.len())
                .map(|i| face.edge(i))
                .map(|(a, b)| cross(a, b) / 2.0)
                .sum();
            let sum = corners.iter().fold(Vec2::ZERO, |sum, c| sum + *c);
            let centre = frame.lay(sum * (1.0 / corners.len() as f64));
            middle = middle.add(centre.scale(area / self.area));
        }
        middle
    }

    /// The place of the net that is in the middle of space when it lies flat there.
    pub(crate) fn net_middle(&self) -> Vec2 {
        let middle = self.middle(std::iter::repeat(FLAT));
        Vec2::new(middle.x, middle.y)
    }

    /// Where every face is in space, `fold` of the way from the net to the closed solid, about the middle of the surface. The
    /// net is seen from above, and its sides fold up from the first face like the walls of a room.
    fn frames(&self, fold: f64) -> Vec<Frame> {
        let fold = fold.clamp(0.0, 1.0);
        let mut frames = vec![None; self.faces.len()];
        frames[0] = Some(FLAT);
        let mut open = vec![0];
        while let Some(face) = open.pop() {
            let frame = frames[face].unwrap_or(FLAT);
            for (i, side) in self.faces[face].sides.iter().enumerate() {
                if !side.fold || frames[side.face].is_some() {
                    continue;
                }
                let (a, b) = self.faces[face].edge(i);
                let along = (b - a) * (1.0 / a.distance(b));
                let axis = frame.x.scale(along.x).add(frame.y.scale(along.y));
                let hinge = frame.lay(a);
                let turn = -side.turn * fold;
                frames[side.face] = Some(Frame {
                    origin: hinge.add(turned(frame.origin.sub(hinge), axis, turn)),
                    x: turned(frame.x, axis, turn),
                    y: turned(frame.y, axis, turn),
                });
                open.push(side.face);
            }
        }
        let mut frames: Vec<Frame> = frames.into_iter().map(|f| f.unwrap_or(FLAT)).collect();
        let middle = self.middle(frames.iter().copied());
        for frame in &mut frames {
            frame.origin = frame.origin.sub(middle);
        }
        frames
    }

    /// The place of the net under a ray in space, on the nearest face it meets.
    fn under(&self, origin: Vec3, direction: Vec3, fold: f64) -> Option<Vec2> {
        let mut best: Option<(f64, Vec2)> = None;
        for (face, frame) in self.faces.iter().zip(self.frames(fold)) {
            let Some((t, at)) = frame.met(origin, direction) else {
                continue;
            };
            if best.is_none_or(|(near, _)| t < near) && face.holds(at) {
                best = Some((t, at));
            }
        }
        self.home(best?.1)
    }
}

/// The dimension line beside a way, and the short lines to its ends, with the middle of the line.
struct Beside {
    line: Vec<Stroke>,
    feet: [Vec<Stroke>; 2],
    middle: (usize, Vec2),
}

fn strokes(line: &Straight) -> Vec<Stroke> {
    line.pieces
        .iter()
        .map(|p| (p.face, vec![p.from, p.to]))
        .collect()
}

fn round_strokes(round: &Round) -> Vec<Stroke> {
    round
        .arcs
        .iter()
        .map(|arc| {
            let steps = (arc.sweep / TAU * CIRCLE_STEPS).ceil().max(1.0) as usize;
            let run = (0..=steps)
                .map(|k| arc.at(round.radius, arc.from + arc.sweep * k as f64 / steps as f64))
                .collect();
            (arc.face, run)
        })
        .collect()
}

impl Solid {
    /// The line that keeps `offset` away from a way, on its lower side or, when a corner of the solid is in between, on the
    /// other; `None` when there is one on both.
    fn beside(&self, path: &Straight, offset: f64) -> Option<Beside> {
        let length = path.unit;
        let (first, last) = (path.pieces[0], path.pieces[path.pieces.len() - 1]);
        let (start, end) = (self.star(first.from)?, self.star(last.to)?);
        let (out, back) = (
            start.turn(first.face, first.way),
            end.turn(last.face, last.way * -1.0),
        );
        let lower = lower_side(Vec2::ZERO, left(path.at(length / 2.0).2));
        let sides = if lower { [1.0, -1.0] } else { [-1.0, 1.0] };
        sides.into_iter().find_map(|side: f64| {
            let feet = [
                start.seed(out + side * FRAC_PI_2),
                end.seed(back - side * FRAC_PI_2),
            ];
            let (face, at, up) = {
                let foot = self.walk(feet[0], offset)?;
                foot.at(offset)
            };
            let line = self.walk(Piece::seed(face, at, left(up) * -side), length)?;
            let corner = self.walk(feet[1], offset)?.at(offset).1;
            if !self.same(line.at(length).1, corner) {
                return None;
            }
            let foot = |seed: Piece| {
                self.walk(seed, offset * 1.15)
                    .map_or_else(Vec::new, |foot| strokes(&foot))
            };
            let (face, middle, _) = line.at(length / 2.0);
            Some(Beside {
                line: strokes(&line),
                feet: feet.map(foot),
                middle: (face, middle),
            })
        })
    }
}

/// An angle at a point of the surface: where its first arm leaves and how far it opens, round the point.
#[derive(Debug, Clone)]
struct Corner {
    star: Star,
    first: f64,
    sweep: f64,
}

/// Where everything of a construction is.
#[derive(Debug, Clone)]
struct Solution {
    solid: Rc<Solid>,
    points: HashMap<ObjectId, Vec2>,
    straights: HashMap<ObjectId, Straight>,
    rounds: HashMap<ObjectId, Round>,
    angles: HashMap<ObjectId, Corner>,
}

impl Solution {
    fn solve(construction: &Construction, config: PolyhedronConfig) -> Self {
        let mut out = Self {
            solid: Solid::of(config),
            points: HashMap::new(),
            straights: HashMap::new(),
            rounds: HashMap::new(),
            angles: HashMap::new(),
        };
        let mut ordered: Vec<&GeometryObject> = construction.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        for object in ordered {
            out.add(object);
        }
        out
    }

    fn curve(&self, id: ObjectId) -> Option<Curve<'_>> {
        let straight = self.straights.get(&id).map(Curve::Straight);
        straight.or_else(|| self.rounds.get(&id).map(Curve::Round))
    }

    fn path(&self, a: ObjectId, b: ObjectId) -> Option<Straight> {
        self.solid
            .path(*self.points.get(&a)?, *self.points.get(&b)?)
    }

    fn meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        match (self.curve(first), self.curve(second)) {
            (Some(a), Some(b)) => self.solid.meetings(&a, &b),
            _ => Vec::new(),
        }
    }

    fn add(&mut self, object: &GeometryObject) {
        if let Some(home) = self.point(&object.kind).and_then(|p| self.solid.home(p)) {
            self.points.insert(object.id, home);
        } else if let Some(line) = self.straight(&object.kind) {
            self.straights.insert(object.id, line);
        } else if let Some(round) = self.round(&object.kind) {
            self.rounds.insert(object.id, round);
        } else if let Some(corner) = self.corner(&object.kind) {
            self.angles.insert(object.id, corner);
        }
    }

    fn point(&self, kind: &ObjectKind) -> Option<Vec2> {
        match kind {
            ObjectKind::Point { position } => Some(*position),
            ObjectKind::Midpoint { a, b } => {
                let (from, to) = (*self.points.get(a)?, *self.points.get(b)?);
                let path = self.solid.path(from, to);
                Some(path.map_or(from, |p| p.at(p.unit / 2.0).1))
            }
            ObjectKind::Center { of } => Some(self.rounds.get(of)?.center),
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => (self.meetings(*first, *second).get(usize::from(*index))).copied(),
            ObjectKind::PointOn {
                curve, parameter, ..
            } => match self.curve(*curve)? {
                Curve::Straight(line) => Some(line.at(parameter * line.unit).1),
                Curve::Round(round) => round.at(*parameter).map(|(_, at)| at),
            },
            _ => None,
        }
    }

    fn straight(&self, kind: &ObjectKind) -> Option<Straight> {
        match kind {
            ObjectKind::Segment { start, end } => self.path(*start, *end),
            ObjectKind::Line { start, end } => {
                let path = self.path(*start, *end)?;
                self.solid.carried_on(&path.pieces, true, path.unit)
            }
            ObjectKind::Ray { start, through } => {
                let path = self.path(*start, *through)?;
                self.solid.carried_on(&path.pieces, false, path.unit)
            }
            ObjectKind::Perpendicular { through, reference } => {
                let (p, line) = (self.points.get(through)?, self.straights.get(reference)?);
                self.solid.perpendicular(*p, line)
            }
            _ => None,
        }
    }

    fn round(&self, kind: &ObjectKind) -> Option<Round> {
        let (center, radius) = match kind {
            ObjectKind::Circle { center, through } => (center, self.path(*center, *through)?.unit),
            ObjectKind::CircleCompass { center, a, b } => (center, self.path(*a, *b)?.unit),
            ObjectKind::CircleRadius { center, radius } => (center, *radius),
            _ => return None,
        };
        self.solid.circle(*self.points.get(center)?, radius)
    }

    fn corner(&self, kind: &ObjectKind) -> Option<Corner> {
        let ObjectKind::Angle {
            a,
            vertex,
            b,
            inner,
        } = kind
        else {
            return None;
        };
        let star = self.solid.star(*self.points.get(vertex)?)?;
        let arm = |end: &ObjectId| -> Option<f64> {
            let piece = self.path(*vertex, *end)?.pieces[0];
            Some(star.turn(piece.face, piece.way))
        };
        let (mut first, second) = (arm(a)?, arm(b)?);
        let mut sweep = (second - first).rem_euclid(star.total);
        if *inner && sweep > star.total / 2.0 {
            (first, sweep) = (second, star.total - sweep);
        }
        Some(Corner { star, first, sweep })
    }
}

/// The net of a polyhedral document, for the view that draws it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Net {
    pub kind: PolyhedronKind,
    /// The three edges of a box; none for the other solids.
    pub size: Option<[f64; 3]>,
    /// The corners of every face, anticlockwise.
    pub faces: Vec<Vec<Vec2>>,
    /// The edges the faces are folded about: both ends.
    pub folds: Vec<[Vec2; 2]>,
    pub cuts: Vec<Cut>,
}

/// An edge of the solid the net is cut along. It is twice in the net: `first[0]` is glued to `second[0]`, and `first[1]` to
/// `second[1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Cut {
    pub first: [Vec2; 2],
    pub second: [Vec2; 2],
}

/// What a measurement is worth and where it is written, before it is drawn in the net or in space.
struct Measured {
    id: ObjectId,
    value: Option<f64>,
    anchor: Option<(usize, Vec2)>,
    beside: Option<Beside>,
}

type Kept = Option<(PolyhedronConfig, Vec<GeometryObject>, Rc<Solution>)>;

thread_local! {
    static KEPT: RefCell<Kept> = const { RefCell::new(None) };
}

impl Construction {
    /// Whether the document is the surface of a solid with flat faces.
    pub fn is_polyhedral(&self) -> bool {
        self.geometry.family == GeometryFamily::Polyhedral
    }

    /// An empty box.
    pub fn new_polyhedral() -> Self {
        let mut construction = Self::new();
        construction.geometry = GeometryConfig::new(GeometryFamily::Polyhedral);
        construction
    }

    fn polyhedron_config(&self) -> PolyhedronConfig {
        (self.geometry.polyhedron).unwrap_or(PolyhedronConfig::of(PolyhedronKind::Box))
    }

    pub(crate) fn polyhedron_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        )
    }

    pub(crate) fn validate_polyhedral(&self) -> Result<(), GeometryError> {
        let refused = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        if !self.solids.is_empty() || !self.space.is_empty() || !self.constraints.is_empty() {
            return refused("solids and constraints are not supported on a polyhedron");
        }
        if !(self.objects.iter()).all(|o| Self::polyhedron_kind_supported(&o.kind)) {
            return refused("some of these objects are not supported on a polyhedron");
        }
        let solid = Solid::of(self.polyhedron_config());
        if !self.outside_of(&solid).is_empty() {
            return refused("a point lies outside the net of the polyhedron");
        }
        Ok(())
    }

    /// The free points that are not on the net.
    fn outside_of(&self, solid: &Solid) -> Vec<ObjectId> {
        self.objects
            .iter()
            .filter(|o| matches!(o.kind, ObjectKind::Point { position } if solid.home(position).is_none()))
            .map(|o| o.id)
            .collect()
    }

    /// The solution of this document, made once for all that is asked about it.
    fn polyhedron_solution(&self) -> Rc<Solution> {
        let config = self.polyhedron_config();
        let kept = KEPT.with_borrow(|kept| match kept {
            Some((of, objects, solution)) if *of == config && *objects == self.objects => {
                Some(solution.clone())
            }
            _ => None,
        });
        kept.unwrap_or_else(|| {
            let solution = Rc::new(Solution::solve(self, config));
            KEPT.set(Some((config, self.objects.clone(), solution.clone())));
            solution
        })
    }

    pub(crate) fn polyhedron_positions(&self) -> HashMap<ObjectId, Vec2> {
        self.polyhedron_solution().points.clone()
    }

    /// The place a point of the net is kept in; `None` outside the net.
    pub(crate) fn polyhedron_home(&self, p: Vec2) -> Option<Vec2> {
        Solid::of(self.polyhedron_config()).home(p)
    }

    pub(crate) fn polyhedron_curve_defined(&self, id: ObjectId) -> bool {
        self.polyhedron_solution().curve(id).is_some()
    }

    pub(crate) fn polyhedron_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let solved = self.polyhedron_solution();
        match &object.kind {
            kind if !Self::polyhedron_kind_supported(kind) => false,
            kind if kind.is_point() => solved.points.contains_key(&id),
            ObjectKind::Angle { .. } => solved.angles.contains_key(&id),
            ObjectKind::Measure { .. } | ObjectKind::Text { .. } => true,
            _ => solved.curve(id).is_some(),
        }
    }

    pub(crate) fn polyhedron_meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        self.polyhedron_solution().meetings(first, second)
    }

    /// The parameter of the point of the curve that is drawn nearest to `near`.
    pub(crate) fn polyhedron_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let solved = self.polyhedron_solution();
        let mut places = vec![near];
        places.extend(solved.solid.places(near).into_iter().map(|(_, at)| at));
        let mut best: Option<(f64, f64)> = None;
        let mut offer = |away: f64, parameter: f64| {
            if best.is_none_or(|(least, _)| away < least - TIE) {
                best = Some((away, parameter));
            }
        };
        for p in places {
            match solved.curve(curve)? {
                Curve::Straight(line) => {
                    for piece in &line.pieces {
                        let at = closest(p, piece.from, piece.to);
                        let s = piece.start + at.distance(piece.from);
                        offer(at.distance(p), s / line.unit);
                    }
                }
                Curve::Round(round) => {
                    for arc in &round.arcs {
                        let mut turns = vec![0.0, arc.sweep];
                        turns.extend(arc.past(round.radius, p));
                        for past in turns {
                            let at = arc.at(round.radius, arc.from + past);
                            offer(at.distance(p), arc.start + past);
                        }
                    }
                }
            }
        }
        best.map(|(_, parameter)| parameter)
    }

    /// The parameters that lead along all of the curve once.
    pub(crate) fn polyhedron_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        Some(match self.polyhedron_solution().curve(id)? {
            Curve::Straight(line) => {
                let (lo, hi) = line.range();
                (lo / line.unit, hi / line.unit)
            }
            Curve::Round(round) => (0.0, round.star.total),
        })
    }

    /// Every line and circle as it lies in the net: runs one after another with marks between them (a NaN `x`, the kind of
    /// break in `y`).
    pub(crate) fn polyhedron_curves(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let solved = self.polyhedron_solution();
        self.objects
            .iter()
            .filter_map(|object| {
                let run = in_net(&solved.strokes(object.id)?, NEXT_RUN);
                Some((object.id, run.iter().flat_map(|p| [p.x, p.y]).collect()))
            })
            .collect()
    }

    /// Every angle as `(id, vertex, first arm, anticlockwise sweep, the same sweep)`. A vertex that is several times in the
    /// net is taken where the first arm leaves it, and the arc is drawn there as if the paper went on.
    pub(crate) fn polyhedron_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let solved = self.polyhedron_solution();
        self.objects
            .iter()
            .filter_map(|object| {
                let corner = solved.angles.get(&object.id)?;
                let (_, at, first) = corner.star.way(corner.first);
                Some((object.id, at, first, corner.sweep, corner.sweep))
            })
            .collect()
    }

    pub(crate) fn polyhedron_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let run = |strokes: &Vec<Stroke>| in_net(strokes, f64::NAN);
        self.polyhedron_solution()
            .measured(self, offset)
            .into_iter()
            .map(|m| Measurement {
                id: m.id,
                value: m.value,
                anchor: m.anchor.map_or(Vec2::ZERO, |(_, at)| at),
                dimension: m.beside.map(|b| Dimension {
                    line: run(&b.line),
                    feet: [run(&b.feet[0]), run(&b.feet[1])],
                    middle: b.middle.1,
                }),
            })
            .collect()
    }

    /// The net of the solid; `None` in another geometry.
    pub fn polyhedron_net(&self) -> Option<Net> {
        let config = self.geometry.polyhedron?;
        let solid = Solid::of(config);
        let (mut folds, mut cuts) = (Vec::new(), Vec::new());
        for (f, face) in solid.faces.iter().enumerate() {
            for (i, side) in face.sides.iter().enumerate().filter(|(_, s)| s.face > f) {
                let (a, b) = face.edge(i);
                if side.fold {
                    folds.push([a, b]);
                } else {
                    // The two faces have the edge the opposite way round.
                    let (d, c) = solid.faces[side.face].edge(side.side);
                    cuts.push(Cut {
                        first: [a, b],
                        second: [c, d],
                    });
                }
            }
        }
        Some(Net {
            kind: config.kind,
            size: config.size,
            faces: solid.faces.iter().map(|f| f.corners.clone()).collect(),
            folds,
            cuts,
        })
    }

    /// The place of the net nearest `p`, as a point there is kept, and how far `p` is from the net; `None` in another
    /// geometry.
    pub fn polyhedron_place(&self, p: Vec2) -> Option<(Vec2, f64)> {
        let solid = Solid::of(self.geometry.polyhedron?);
        Some((solid.nearest(p), solid.onto(p).1))
    }

    /// Where else in the net the points are that lie on an edge it is cut along.
    pub fn polyhedron_twins(&self) -> Vec<(ObjectId, Vec2)> {
        if !self.is_polyhedral() {
            return Vec::new();
        }
        let solved = self.polyhedron_solution();
        let mut out = Vec::new();
        for object in &self.objects {
            let Some(at) = solved.points.get(&object.id) else {
                continue;
            };
            let mut seen = vec![*at];
            for (_, other) in solved.solid.places(*at) {
                if seen.iter().all(|p| p.distance(other) > 10.0 * SAME) {
                    seen.push(other);
                    out.push((object.id, other));
                }
            }
        }
        out
    }

    /// The point halfway along the shortest way between two places.
    pub(crate) fn polyhedron_middle(&self, a: Vec2, b: Vec2) -> Option<Vec2> {
        let solid = Solid::of(self.geometry.polyhedron?);
        let (a, b) = (solid.nearest(a), solid.nearest(b));
        let path = solid.path(a, b);
        path.map_or(Some(a), |p| solid.home(p.at(p.unit / 2.0).1))
    }

    /// What a `"line"`, `"segment"`, `"ray"` or `"circle"` through two loose places would look like in the net, with a `NaN`
    /// pair between the runs.
    pub(crate) fn polyhedron_preview(&self, kind: &str, a: Vec2, b: Vec2) -> Vec<f64> {
        let solid = Solid::of(self.polyhedron_config());
        let Some(path) = solid.path(solid.nearest(a), solid.nearest(b)) else {
            return Vec::new();
        };
        let drawn = match kind {
            "segment" => Some(strokes(&path)),
            "line" | "ray" => solid
                .carried_on(&path.pieces, kind == "line", path.unit)
                .map(|l| strokes(&l)),
            "circle" => solid
                .circle(solid.nearest(a), path.unit)
                .map(|r| round_strokes(&r)),
            _ => None,
        };
        in_net(&drawn.unwrap_or_default(), f64::NAN)
            .iter()
            .flat_map(|p| [p.x, p.y])
            .collect()
    }

    /// The place of the net under a ray of the 3D view.
    pub fn polyhedron_under(&self, origin: Vec3, direction: Vec3, fold: f64) -> Option<Vec2> {
        Solid::of(self.geometry.polyhedron?).under(origin, direction, fold)
    }

    /// The solid as 3D items, `fold` of the way from the net (0) to the closed solid (1): its faces and edges, and the figure
    /// on them. One unit of space is one of the net.
    pub fn polyhedron_items(&self, fold: f64) -> Vec<Item> {
        if !self.is_polyhedral() {
            return Vec::new();
        }
        let solved = self.polyhedron_solution();
        let solid = &solved.solid;
        let frames = solid.frames(fold);
        let mut out = Vec::new();
        for (face, frame) in solid.faces.iter().zip(&frames) {
            out.push(Item {
                id: None,
                label: Some("face".into()),
                hidden: false,
                color: Some("#8aa0b8".into()),
                opacity: 0.12,
                detail: 0,
                kind: ItemKind::Polygon {
                    ring: face.corners.iter().map(|p| frame.lay(*p)).collect(),
                },
            });
        }
        let edges = |fold_edges: bool| -> Vec<Vec<Vec3>> {
            let mut runs = Vec::new();
            for (f, face) in solid.faces.iter().enumerate() {
                for (i, side) in face.sides.iter().enumerate() {
                    // Both edges of a cut, until they have come together.
                    let once = side.fold || fold >= 1.0;
                    if side.fold == fold_edges && (side.face > f || !once) {
                        let (a, b) = face.edge(i);
                        runs.push(vec![frames[f].lay(a), frames[f].lay(b)]);
                    }
                }
            }
            runs
        };
        for (label, fold_edges) in [("fold", true), ("cut", false)] {
            let mut lines = Item::polyline(Some(label.into()), edges(fold_edges));
            lines.color = Some("#d8e1ee".into());
            lines.opacity = 0.5;
            out.push(lines);
        }

        let lay = |strokes: &[Stroke]| -> Vec<Vec<Vec3>> {
            let laid = strokes
                .iter()
                .map(|(face, run)| run.iter().map(|p| frames[*face].lay(*p)).collect());
            joined(laid, |a: Vec3, b| a.sub(b).length() <= SAME)
        };
        let line = |object: &GeometryObject, runs: Vec<Vec<Vec3>>, opacity: f64| {
            let style = object.style.as_ref();
            let mut item = Item::polyline(None, runs);
            item.id = Some(object.id.0);
            item.color = style.and_then(|s| s.color.clone());
            item.opacity = style.and_then(|s| s.opacity).unwrap_or(1.0) * opacity;
            item
        };
        let words = |object: &GeometryObject, words: String, (face, at): (usize, Vec2)| Item {
            id: Some(object.id.0),
            label: Some(words),
            hidden: false,
            color: object.style.as_ref().and_then(|s| s.color.clone()),
            opacity: 1.0,
            detail: 0,
            kind: ItemKind::Label {
                position: frames[face].lay(at),
            },
        };
        // The marks are as large beside the solid as they are beside a sphere of the same area.
        let unit = (solid.area / (2.0 * TAU)).sqrt();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            if let Some(strokes) = solved.strokes(object.id) {
                out.push(line(object, lay(&strokes), 1.0));
            } else if let Some(at) = solved.points.get(&object.id) {
                let place = solid.places(*at)[0];
                let name = object
                    .label
                    .clone()
                    .unwrap_or_else(|| format!("P{}", object.id.0));
                let mut point = Item::point(Some(name), frames[place.0].lay(place.1));
                point.id = Some(object.id.0);
                point.color = object.style.as_ref().and_then(|s| s.color.clone());
                out.push(point);
            } else if let Some(corner) = solved.angles.get(&object.id) {
                let radius = ANGLE_ARC * unit;
                let at = |part: f64, radius: f64| {
                    let seed = corner.star.seed(corner.first + corner.sweep * part);
                    let there = solid.walk(seed, radius)?.at(radius);
                    Some((there.0, there.1))
                };
                let right = self.is_right_angle(corner.sweep);
                let mark = angle_mark(object.style.as_ref(), corner.sweep, right);
                let runs = mark
                    .runs
                    .iter()
                    .map(|run| {
                        run.iter()
                            .filter_map(|(part, distance)| at(*part, radius * distance))
                            .map(|(face, p)| frames[face].lay(p))
                            .collect::<Vec<Vec3>>()
                    })
                    .filter(|run| run.len() > 1)
                    .collect();
                out.push(line(object, runs, 0.85));
                let hidden = object.style.as_ref().is_some_and(|s| s.size_hidden);
                let place = at(0.5, radius * (ANGLE_WORDS + mark.outward));
                if let Some(place) = place.filter(|_| !hidden) {
                    let size = format!("{:.1}°", corner.sweep.to_degrees());
                    out.push(words(object, size, place));
                }
            }
        }
        for m in solved.measured(self, DIMENSION_OFFSET * unit) {
            let Some(object) = self.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, .. } = &object.kind else {
                continue;
            };
            if let Some(beside) = &m.beside {
                let runs = [&beside.line, &beside.feet[0], &beside.feet[1]];
                let runs = runs.into_iter().flat_map(|s| lay(s)).collect();
                out.push(line(object, runs, 0.7));
            }
            let value = m
                .value
                .map_or("undefined".into(), crate::sconstruct::measure_number);
            if let Some(anchor) = m.anchor {
                let text = format!("{} = {value}", quantity.symbol());
                out.push(words(object, text, anchor));
            }
        }
        let (texts, live) = (self.text_positions(), self.live_texts());
        for object in self.objects.iter().filter(|o| !o.hidden) {
            if let (ObjectKind::Text { content, .. }, Some(at)) =
                (&object.kind, texts.get(&object.id))
            {
                let shown = live.get(&object.id).map_or(content, |text| &text.shown);
                // Words beside the net go to the nearest place on it.
                let place = solid.places(solid.nearest(*at))[0];
                out.push(words(object, shown.clone(), place));
            }
        }
        out
    }

    /// The same construction on the surface of a solid, every point where it is in the net. Refused when something has no
    /// meaning or no place there; with `remove`, that is deleted instead, with what is built on it.
    pub(crate) fn on_polyhedron(
        &self,
        config: PolyhedronConfig,
        remove: bool,
    ) -> Result<Result<Self, Blockers>, GeometryError> {
        if !config.is_valid() {
            return Err(GeometryError::InvalidProject(
                "there is no polyhedron of this size".into(),
            ));
        }
        let mut out = if self.is_polyhedral() {
            self.clone()
        } else {
            match self.switched(GeometryFamily::Euclidean, remove)? {
                Ok(flat) => flat,
                Err(blockers) => return Ok(Err(blockers)),
            }
        };
        let solid = Solid::of(config);
        let mut blockers = out.unsupported_in(GeometryFamily::Polyhedral);
        blockers.objects.extend(out.outside_of(&solid));
        blockers.objects.sort_unstable();
        if !blockers.is_empty() {
            if !remove {
                return Ok(Err(blockers));
            }
            out.drop_blockers(&blockers, GeometryFamily::Polyhedral)?;
        }
        let before = out.clone();
        out.geometry = GeometryConfig {
            polyhedron: Some(config),
            ..GeometryConfig::new(GeometryFamily::Polyhedral)
        };
        for object in &mut out.objects {
            if let ObjectKind::Point { position } = &mut object.kind {
                *position = solid.home(*position).unwrap_or(*position);
            }
        }
        out.rematch(&before, |p| p);
        out.validate()?;
        Ok(Ok(out))
    }

    /// Gives a box other edges. What is on a face stays in the same part of it.
    pub(crate) fn with_box_size(&self, size: [f64; 3]) -> Result<Self, GeometryError> {
        let was = (self.geometry.polyhedron).filter(|p| p.kind == PolyhedronKind::Box);
        let Some(was) = was else {
            return Err(GeometryError::InvalidProject(
                "only a box has edges to choose".into(),
            ));
        };
        let mut out = self.clone();
        let config = PolyhedronConfig {
            size: Some(size),
            ..was
        };
        out.geometry.polyhedron = Some(config);
        out.geometry.validate()?;
        let (was, now) = (Solid::of(was), Solid::of(config));
        for object in &mut out.objects {
            let (ObjectKind::Point { position }
            | ObjectKind::Text {
                position,
                anchor: None,
                ..
            }) = &mut object.kind
            else {
                continue;
            };
            if let Some((face, at)) = was.places(*position).first() {
                let part =
                    |[corner, along, up, _]: [Vec2; 4]| (corner, along - corner, up - corner);
                let square = |solid: &Solid| {
                    let c = &solid.faces[*face].corners;
                    part([c[0], c[1], c[3], c[2]])
                };
                let ((corner, along, up), (new, wide, high)) = (square(&was), square(&now));
                let v = *at - corner;
                let share = |side: Vec2| (dot(v, side) / dot(side, side)).clamp(0.0, 1.0);
                *position = new + wide * share(along) + high * share(up);
            }
        }
        out.validate()?;
        Ok(out)
    }
}

impl Solution {
    /// What is drawn of a line or a circle, face by face.
    fn strokes(&self, id: ObjectId) -> Option<Vec<Stroke>> {
        self.curve(id).map(|curve| match curve {
            Curve::Straight(line) => strokes(line),
            Curve::Round(round) => round_strokes(round),
        })
    }

    fn measured(&self, construction: &Construction, offset: f64) -> Vec<Measured> {
        let mut out = Vec::new();
        for object in &construction.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let round = self.rounds.get(&target);
            let path = match (quantity, construction.get(target).map(|o| &o.kind)) {
                (Quantity::Distance, _) => targets.get(1).map(|b| (target, *b)),
                (Quantity::Length, Some(ObjectKind::Segment { start, end })) => {
                    Some((*start, *end))
                }
                _ => None,
            };
            // Two points that are one are 0 apart.
            let together = path
                .is_some_and(|(a, b)| self.points.contains_key(&a) && self.points.contains_key(&b));
            let line = path.and_then(|(a, b)| self.path(a, b));
            let beside = line.as_ref().and_then(|p| self.solid.beside(p, offset));
            // A place `share` of the way out from the centre, `turn` round it.
            let within = |turn: f64, share: f64| {
                round.map(|r| {
                    let length = r.radius * share;
                    self.solid.walk(r.star.seed(turn), length).map_or(
                        self.solid.places(r.center)[0],
                        |walk| {
                            let (face, at, _) = walk.at(length);
                            (face, at)
                        },
                    )
                })
            };
            let (value, anchor) = match quantity {
                Quantity::Distance | Quantity::Length => match (&line, round) {
                    (Some(path), _) => {
                        let (face, at, _) = path.at(path.unit / 2.0);
                        (Some(path.unit), Some((face, at)))
                    }
                    (None, Some(r)) => {
                        let first = r.arcs[0];
                        let place = r
                            .at(FRAC_PI_2)
                            .unwrap_or((first.face, first.at(r.radius, first.from)));
                        (Some(r.length()), Some(place))
                    }
                    _ => {
                        let at = self.points.get(&target).filter(|_| together);
                        (at.map(|_| 0.0), at.map(|at| self.solid.places(*at)[0]))
                    }
                },
                Quantity::Radius => (round.map(|r| r.radius), within(0.0, 0.5)),
                Quantity::Area => (
                    round.map(|r| self.solid.area_inside(r)),
                    within(-FRAC_PI_2, 0.5),
                ),
                _ => (None, None),
            };
            out.push(Measured {
                id: object.id,
                value,
                anchor: beside.as_ref().map(|b| b.middle).or(anchor),
                beside,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{History, Style};

    const KINDS: [PolyhedronKind; 9] = [
        PolyhedronKind::Box,
        PolyhedronKind::Tetrahedron,
        PolyhedronKind::Octahedron,
        PolyhedronKind::Dodecahedron,
        PolyhedronKind::Icosahedron,
        PolyhedronKind::Cuboctahedron,
        PolyhedronKind::TruncatedOctahedron,
        PolyhedronKind::Prism,
        PolyhedronKind::Pyramid,
    ];

    fn a_box(length: f64, width: f64, height: f64) -> PolyhedronConfig {
        PolyhedronConfig {
            kind: PolyhedronKind::Box,
            size: Some([length, width, height]),
        }
    }

    fn solids() -> Vec<Rc<Solid>> {
        let mut all: Vec<PolyhedronConfig> = KINDS.map(PolyhedronConfig::of).to_vec();
        all.extend([
            a_box(1.0, 1.0, 2.0),
            a_box(6.0, 0.5, 0.5),
            a_box(2.0, 2.0, 2.0),
        ]);
        all.into_iter().map(Solid::of).collect()
    }

    #[test]
    fn a_net_lies_flat_in_space_where_its_picture_does() {
        for solid in solids() {
            let middle = solid.net_middle();
            for (face, frame) in solid.faces.iter().zip(solid.frames(0.0)) {
                for p in &face.corners {
                    let flat = Vec3::new(p.x - middle.x, p.y - middle.y, 0.0);
                    assert!(frame.lay(*p).sub(flat).length() < 1e-9, "{p:?}");
                }
            }
        }
    }

    /// Small deterministic generator, so that the random tests need no dependency.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }

        /// A place of the net, on any of its faces alike.
        fn place(&mut self, solid: &Solid) -> Vec2 {
            let face = &solid.faces[(self.next() * solid.faces.len() as f64) as usize];
            let parts: Vec<f64> = face.corners.iter().map(|_| self.next() + 0.01).collect();
            let all: f64 = parts.iter().sum();
            let sum = (face.corners.iter().zip(&parts))
                .fold(Vec2::ZERO, |sum, (c, part)| sum + *c * (part / all));
            solid.home(sum).unwrap()
        }
    }

    fn distance(solid: &Solid, a: Vec2, b: Vec2) -> f64 {
        solid.path(a, b).map_or(0.0, |p| p.unit)
    }

    /// The shortest way found by unfolding every row of faces there is, whatever is seen through it.
    fn slowly(solid: &Solid, a: Vec2, b: Vec2) -> f64 {
        fn on(
            solid: &Solid,
            face: usize,
            motion: Motion,
            seen: &mut Vec<usize>,
            sides: &mut Vec<(Vec2, Vec2)>,
            (from, ends): (Vec2, &[(usize, Vec2)]),
            best: &mut f64,
        ) {
            for (_, end) in ends.iter().filter(|(f, _)| *f == face) {
                let v = motion.at(*end) - from;
                // The straight way there leaves every face through the side the row goes on over.
                let through = sides.iter().all(|(a, b)| {
                    let (right, left) = (cross(*a - from, v), cross(v, *b - from));
                    right >= -1e-9 && left >= -1e-9
                });
                if through {
                    *best = best.min(v.length());
                }
            }
            // Rows through more faces than these are too many to try, and longer.
            let most = match (solid.faces.len(), solid.faces[0].corners.len()) {
                (0..=8, _) => 8,
                (_, 3) => 10,
                _ => 6,
            };
            for (i, side) in solid.faces[face].sides.iter().enumerate() {
                if seen.len() >= most || seen.contains(&side.face) {
                    continue;
                }
                let (a, b) = solid.faces[face].edge(i);
                seen.push(side.face);
                sides.push((motion.at(a), motion.at(b)));
                let next = motion.after(side.motion);
                on(solid, side.face, next, seen, sides, (from, ends), best);
                seen.pop();
                sides.pop();
            }
        }
        let ends = solid.places(b);
        let mut best = f64::INFINITY;
        for (face, from) in solid.places(a) {
            let (mut seen, mut sides) = (vec![face], Vec::new());
            on(
                solid,
                face,
                Motion::STAY,
                &mut seen,
                &mut sides,
                (from, &ends),
                &mut best,
            );
        }
        best
    }

    fn on(config: PolyhedronConfig) -> Construction {
        let mut c = Construction::new_polyhedral();
        c.geometry.polyhedron = Some(config);
        c
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    fn measured(c: &Construction, id: ObjectId) -> Option<f64> {
        let all = c.measurements(100.0);
        all.iter().find(|m| m.id == id).unwrap().value
    }

    #[test]
    fn a_net_is_the_whole_solid_and_closes() {
        for solid in solids() {
            let n = solid.faces.len();
            let folds = solid.faces.iter().flat_map(|f| &f.sides).filter(|s| s.fold);
            assert_eq!(folds.count(), 2 * (n - 1));
            for face in &solid.faces {
                assert_eq!(face.sides.len(), face.corners.len());
                assert!((0..face.corners.len()).all(|i| face.depth(i, face.corners[0]) >= -1e-12));
            }
            // Closed, the two edges of every cut are one edge in space.
            let frames = solid.frames(1.0);
            for (face, frame) in solid.faces.iter().zip(&frames) {
                for (i, side) in face.sides.iter().enumerate() {
                    let (a, b) = face.edge(i);
                    let (c, d) = solid.faces[side.face].edge(side.side);
                    let there = frames[side.face];
                    assert!(frame.lay(a).sub(there.lay(d)).length() < 1e-12);
                    assert!(frame.lay(b).sub(there.lay(c)).length() < 1e-12);
                }
            }
        }
        let areas: Vec<f64> = KINDS
            .map(|k| Solid::of(PolyhedronConfig::of(k)).area)
            .to_vec();
        for (area, expected) in areas
            .iter()
            .zip([52.0, 16.0 * 3f64.sqrt(), 18.0 * 3f64.sqrt()])
        {
            assert!((area - expected).abs() < 1e-12, "{area}");
        }
    }

    #[test]
    fn a_place_on_an_edge_or_a_corner_is_kept_once() {
        for solid in solids() {
            for face in &solid.faces {
                for (i, corner) in face.corners.iter().enumerate() {
                    let (a, b) = face.edge(i);
                    let middle = (a + b) * 0.5;
                    let side = face.sides[i];
                    assert_eq!(solid.places(middle).len(), 2);
                    let (one, other) = (solid.home(middle), solid.home(side.motion.back(middle)));
                    assert!(one.unwrap().distance(other.unwrap()) < 1e-12);
                    let round = solid.places(*corner).len();
                    assert_eq!(solid.star(*corner).unwrap().fans.len(), round);
                    assert_eq!(
                        solid.home(solid.home(*corner).unwrap()),
                        solid.home(*corner)
                    );
                }
            }
            assert_eq!(solid.home(Vec2::new(50.0, 0.0)), None);
            assert!(solid.home(solid.nearest(Vec2::new(50.0, 3.0))).is_some());
        }
    }

    #[test]
    fn distances_are_symmetric_and_keep_the_triangle_inequality() {
        let mut rng = Rng(7);
        for solid in solids() {
            for _ in 0..300 {
                let p: Vec<Vec2> = (0..3).map(|_| rng.place(&solid)).collect();
                let d = |i: usize, j: usize| distance(&solid, p[i], p[j]);
                assert_eq!(d(0, 1), d(1, 0));
                assert!(d(0, 1) <= d(0, 2) + d(2, 1) + 1e-9);
                assert_eq!(d(0, 0), 0.0);
            }
        }
    }

    #[test]
    fn the_quick_search_finds_what_every_row_of_faces_gives() {
        let mut rng = Rng(11);
        for solid in solids() {
            for _ in 0..150 {
                let (a, b) = (rng.place(&solid), rng.place(&solid));
                let (quick, slow) = (distance(&solid, a, b), slowly(&solid, a, b));
                assert!((quick - slow).abs() < 1e-7, "{a:?} {b:?}: {quick} {slow}");
            }
            // From corners and the middles of edges too.
            let corners: Vec<Vec2> = solid.faces.iter().flat_map(|f| f.corners.clone()).collect();
            for a in &corners {
                let b = (corners[0] + corners[1]) * 0.5;
                for b in [b, corners[0], corners[2]] {
                    if !solid.same(*a, b) {
                        let (quick, slow) = (distance(&solid, *a, b), slowly(&solid, *a, b));
                        assert!((quick - slow).abs() < 1e-7, "{a:?} {b:?}: {quick} {slow}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_way_is_straight_in_every_face_and_as_long_as_its_pieces() {
        let mut rng = Rng(5);
        for solid in solids() {
            for _ in 0..200 {
                let (a, b) = (rng.place(&solid), rng.place(&solid));
                let path = solid.path(a, b).unwrap();
                assert!(solid.same(path.pieces[0].from, a));
                assert!(solid.same(path.pieces[path.pieces.len() - 1].to, b));
                let mut seen: Vec<usize> = path.pieces.iter().map(|p| p.face).collect();
                for pair in path.pieces.windows(2) {
                    // The next piece goes on from the same point at the same angle to the edge.
                    let there = &solid.faces[pair[0].face];
                    let side = (there.sides.iter())
                        .find(|s| s.face == pair[1].face)
                        .expect("they share an edge");
                    assert!(side.motion.at(pair[1].from).distance(pair[0].to) < 1e-9);
                    assert!(side.motion.way(pair[1].way).distance(pair[0].way) < 1e-9);
                }
                for piece in &path.pieces {
                    let face = &solid.faces[piece.face];
                    assert!(face.holds(piece.from) && face.holds(piece.to));
                    assert!((piece.from.distance(piece.to) - piece.length).abs() < 1e-9);
                }
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(seen.len(), path.pieces.len());
            }
        }
    }

    /// On a box 1 × 1 × 2 the point farthest from a corner is not the opposite corner. With the corner at the origin a point
    /// `(x, y)` of the far square is `√(x² + (2 + y)²)` away over one side and `√((1 + y)² + (3 − x)²)` over two, or the same
    /// with `x` and `y` changed round. On the diagonal the two are equal at `x = y = 3/4`, which is `√(65/8)` away; the
    /// opposite corner is only `√8` away.
    #[test]
    fn the_farthest_point_of_a_long_box_is_not_the_opposite_corner() {
        let solid = Solid::of(a_box(1.0, 1.0, 2.0));
        // The top square is the first face, and the corner under its lower left one is that of the left side.
        let corner = solid.faces[3].corners[0];
        let on_top = |x: f64, y: f64| distance(&solid, corner, Vec2::new(x - 0.5, y - 0.5));
        assert!((on_top(1.0, 1.0) - 8f64.sqrt()).abs() < 1e-12);
        let farthest = (65.0f64 / 8.0).sqrt();
        assert!((on_top(0.75, 0.75) - farthest).abs() < 1e-12);
        assert!(farthest > 8f64.sqrt() + 0.02);
        for i in 0..=40 {
            for j in 0..=40 {
                assert!(on_top(f64::from(i) / 40.0, f64::from(j) / 40.0) <= farthest + 1e-12);
            }
        }
        let mut rng = Rng(3);
        for _ in 0..500 {
            assert!(distance(&solid, corner, rng.place(&solid)) <= farthest + 1e-12);
        }
    }

    #[test]
    fn the_angles_round_a_corner_fall_short_of_a_full_turn() {
        // Of the last, the pyramid, not all corners are alike.
        let totals = [270.0f64, 180.0, 240.0, 324.0, 300.0, 300.0, 330.0, 240.0];
        for (kind, total) in KINDS.into_iter().zip(totals) {
            let config = PolyhedronConfig::of(kind);
            let solid = Solid::of(config);
            for corner in solid.faces.iter().flat_map(|f| f.corners.clone()) {
                let star = solid.star(corner).unwrap();
                assert!((star.total.to_degrees() - total).abs() < 1e-9);

                // Three points round the corner: the angles there add up to that, and the triangle of the ways between them
                // has more than 180° by what is missing to a full turn at the corner in it.
                let mut c = on(config);
                let v = c.add_point(corner).unwrap();
                let round: Vec<ObjectId> = (0..3)
                    .map(|k| {
                        let turn = 0.1 + star.total * f64::from(k) / 3.0;
                        let at = solid.walk(star.seed(turn), 0.8).unwrap().at(0.8).1;
                        c.add_point(at).unwrap()
                    })
                    .collect();
                let mut at_corner = Vec::new();
                let mut inside = Vec::new();
                for k in 0..3 {
                    let (p, q, r) = (round[k], round[(k + 1) % 3], round[(k + 2) % 3]);
                    at_corner.push(c.add_angle(p, v, q).unwrap());
                    let angle = c.add_angle(q, p, r).unwrap();
                    inside.push(angle);
                }
                let sizes: HashMap<ObjectId, f64> = (c
                    .polyhedron_angles()
                    .iter()
                    .map(|a| (a.0, a.4.to_degrees())))
                .collect();
                let sum = |ids: &[ObjectId]| ids.iter().map(|id| sizes[id]).sum::<f64>();
                assert!(
                    (sum(&at_corner) - total).abs() < 1e-6,
                    "{}",
                    sum(&at_corner)
                );
                let excess = sum(&inside) - 180.0;
                assert!((excess - (360.0 - total)).abs() < 1e-6, "{kind:?} {excess}");
            }
        }
    }

    #[test]
    fn folding_keeps_every_length() {
        let mut rng = Rng(19);
        for solid in solids() {
            let ways: Vec<Straight> = (0..20)
                .map(|_| solid.path(rng.place(&solid), rng.place(&solid)).unwrap())
                .collect();
            for fold in [0.0, 0.2, 0.5, 0.9, 1.0] {
                let frames = solid.frames(fold);
                for (face, frame) in solid.faces.iter().zip(&frames) {
                    // A stiff face: its axes stay two unit vectors at a right angle.
                    assert!((frame.x.length() - 1.0).abs() < 1e-12);
                    assert!((frame.y.length() - 1.0).abs() < 1e-12);
                    assert!(frame.x.dot(frame.y).abs() < 1e-12);
                    // It keeps to its neighbour along the edge they share in the net.
                    for (i, side) in face.sides.iter().enumerate().filter(|(_, s)| s.fold) {
                        let (a, _) = face.edge(i);
                        let gap = frame.lay(a).sub(frames[side.face].lay(a)).length();
                        assert!(gap < 1e-12);
                    }
                }
                for way in &ways {
                    let laid: f64 = (way.pieces.iter())
                        .map(|p| frames[p.face].lay(p.to).sub(frames[p.face].lay(p.from)))
                        .map(Vec3::length)
                        .sum();
                    assert!((laid - way.length()).abs() < 1e-9);
                }
            }
            // Laid flat it is the net itself, seen from above.
            let flat = solid.frames(0.0);
            assert!(flat.iter().all(|f| f.x.sub(flat[0].x).length() < 1e-12));
            // Closed, no way through space is longer than the one over the faces, and the first face is the lowest.
            let frames = solid.frames(1.0);
            let ground = frames[0].origin.z;
            assert!((solid.faces.iter().zip(&frames))
                .all(|(face, frame)| face.corners.iter().all(|c| frame.lay(*c).z > ground - 1e-9)));
            for way in &ways {
                let (first, last) = (way.pieces[0], way.pieces[way.pieces.len() - 1]);
                let chord = frames[last.face]
                    .lay(last.to)
                    .sub(frames[first.face].lay(first.from));
                assert!(chord.length() <= way.length() + 1e-9);
            }
        }
    }

    #[test]
    fn a_circle_is_every_point_at_its_distance() {
        let mut rng = Rng(23);
        for solid in solids() {
            let size = solid.area.sqrt();
            for k in 0..60 {
                let center = rng.place(&solid);
                let radius = size * (0.05 + 0.5 * rng.next());
                let Some(round) = solid.circle(center, radius) else {
                    // Then nothing is that far away.
                    assert!((0..50).all(|_| distance(&solid, center, rng.place(&solid)) < radius));
                    continue;
                };
                for arc in &round.arcs {
                    for share in [0.0, 0.3, 0.7, 1.0] {
                        let at = arc.at(radius, arc.from + arc.sweep * share);
                        let d = distance(&solid, center, at);
                        assert!((d - radius).abs() < 1e-6, "{d} {radius}");
                    }
                }
                // As it grows, the area grows by the length times how much it grows.
                let area = |r: f64| solid.circle(center, r).map(|c| solid.area_inside(&c));
                let step = 1e-5;
                if let (Some(more), Some(less)) = (area(radius + step), area(radius - step)) {
                    let growth = (more - less) / (2.0 * step);
                    assert!(
                        (growth - round.length()).abs() < 1e-2,
                        "{k}: {growth} {}",
                        round.length()
                    );
                }
                let inside = solid.area_inside(&round);
                assert!(inside > 0.0 && inside < solid.area + 1e-9);
            }
        }
    }

    #[test]
    fn a_circle_round_a_corner_is_shorter_and_loses_what_lies_behind_the_cut_locus() {
        let mut c = on(a_box(2.0, 2.0, 2.0));
        let v = point(&mut c, 1.0, 1.0);
        let small = c.add_circle_radius(v, 0.5).unwrap();
        let length = c.add_measure(Quantity::Length, vec![small]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![small]).unwrap();
        assert!((measured(&c, length).unwrap() - 0.75 * PI).abs() < 1e-12);
        assert!((measured(&c, area).unwrap() - 0.75 * PI / 4.0).abs() < 1e-12);

        // About the middle of the top, a circle that has come round the corners has met itself on the edges below.
        let o = point(&mut c, 0.0, 0.0);
        let large = c.add_circle_radius(o, 1.6).unwrap();
        let on_large = |c: &Construction, turn: f64| {
            let solved = c.polyhedron_solution();
            let Some(Curve::Round(round)) = solved.curve(large) else {
                panic!("a circle");
            };
            round.at(turn).is_some()
        };
        assert!(on_large(&c, 0.0) && on_large(&c, FRAC_PI_2));
        assert!(!on_large(&c, PI / 4.0));
        // A point held at a place that has gone is not anywhere.
        let held = c.add_point_on(large, Vec2::new(1.6, 0.0)).unwrap();
        assert!(c.positions()[&held].distance(Vec2::new(1.6, 0.0)) < 1e-9);
        c.objects.last_mut().unwrap().kind = ObjectKind::PointOn {
            curve: large,
            parameter: PI / 4.0,
            near: None,
        };
        assert!(!c.positions().contains_key(&held));
        assert!(!c.polyhedron_object_defined(held));
    }

    #[test]
    fn a_line_goes_on_over_the_edges_closes_or_ends_at_a_corner() {
        let mut c = on(a_box(4.0, 3.0, 2.0));
        let line = |c: &Construction, id: ObjectId| {
            c.polyhedron_solution().straights.get(&id).cloned().unwrap()
        };
        // Level round the box it closes after 4 + 2 + 4 + 2, and is drawn once.
        let (a, b) = (point(&mut c, -1.0, 0.5), point(&mut c, 1.0, 0.5));
        let level = c.add_line(a, b).unwrap();
        let level = line(&c, level);
        assert!(level.closed && (level.length() - 12.0).abs() < 1e-9);
        let ray = c.add_ray(b, a).unwrap();
        assert!((line(&c, ray).length() - 12.0).abs() < 1e-9);
        // Towards the corner at (2, 1.5) it ends there; the other way it goes on for its reach and then to a cut edge.
        let d = point(&mut c, 1.5, 1.0);
        let e = point(&mut c, 1.0, 0.5 + 1e-3);
        let stops = c.add_line(b, d).unwrap();
        let stops = line(&c, stops);
        let end = stops.pieces.last().unwrap().to;
        assert!(end.distance(Vec2::new(2.0, 1.5)) < 1e-12);
        let (lo, hi) = stops.range();
        assert!((hi - 2f64.sqrt()).abs() < 1e-9 && !stops.closed);
        assert!(lo < -1.0);
        let free = c.add_line(e, d).unwrap();
        let free = line(&c, free);
        assert!(free.range().1 >= REACH * 52f64.sqrt());
        let solid = Solid::of(a_box(4.0, 3.0, 2.0));
        let last = free.pieces.last().unwrap();
        let on_cut = (0..4).any(|i| {
            let face = &solid.faces[last.face];
            !face.sides[i].fold && face.depth(i, last.to).abs() < 1e-9
        });
        assert!(on_cut);
        // The segment keeps to a parameter from 0 to 1.
        let segment = c.add_segment(a, d).unwrap();
        assert_eq!(c.curved_parameter_range(segment), Some((0.0, 1.0)));
    }

    #[test]
    fn a_perpendicular_stands_at_a_right_angle_wherever_it_meets_the_line() {
        let mut rng = Rng(31);
        for kind in KINDS {
            let config = PolyhedronConfig::of(kind);
            let solid = Solid::of(config);
            let mut stood = 0;
            for _ in 0..60 {
                let mut c = on(config);
                let p: Vec<ObjectId> = (0..3)
                    .map(|_| c.add_point(rng.place(&solid)).unwrap())
                    .collect();
                let line = c.add_line(p[0], p[1]).unwrap();
                let Ok(up) = c.add_perpendicular(p[2], line) else {
                    continue;
                };
                stood += 1;
                let solved = c.polyhedron_solution();
                let (base, up) = (&solved.straights[&line], &solved.straights[&up]);
                assert!(up.at(0.0).1.distance(c.positions()[&p[2]]) < 1e-9);
                // Where the line does not come by as far as it is drawn, it stands on the line carried on.
                let on = solid.carried_on(&base.pieces, true, base.unit);
                let on = on.filter(|_| !base.closed).unwrap_or(base.clone());
                let right = up.pieces.iter().any(|p| {
                    on.pieces.iter().any(|q| {
                        let det = cross(q.way, p.way);
                        let s = cross(q.from - p.from, q.way) / cross(p.way, q.way);
                        p.face == q.face
                            && (det - 1.0).abs() < 1e-9
                            && (-1e-9..=p.length + 1e-9).contains(&s)
                    })
                });
                assert!(right, "{kind:?}");
            }
            assert!(stood > 40, "{kind:?} {stood}");
        }
        // A point of the line itself has one too.
        let mut c = on(a_box(4.0, 3.0, 2.0));
        let (a, b) = (point(&mut c, -1.0, 0.0), point(&mut c, 1.0, 0.0));
        let line = c.add_segment(a, b).unwrap();
        let up = c.add_perpendicular(a, line).unwrap();
        let up = c.polyhedron_solution().straights[&up].clone();
        assert!(up.closed && (up.length() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn curves_meet_where_both_of_them_are() {
        let mut rng = Rng(41);
        for kind in KINDS {
            let config = PolyhedronConfig::of(kind);
            let solid = Solid::of(config);
            for _ in 0..40 {
                let mut c = on(config);
                let p: Vec<ObjectId> = (0..4)
                    .map(|_| c.add_point(rng.place(&solid)).unwrap())
                    .collect();
                let lines = [
                    c.add_line(p[0], p[1]).unwrap(),
                    c.add_ray(p[2], p[3]).unwrap(),
                ];
                let circles = [
                    c.add_circle_radius(p[0], 1.0 + rng.next()).unwrap(),
                    c.add_circle(p[2], p[1]).unwrap(),
                ];
                let solved = c.polyhedron_solution();
                let holds = |id: &ObjectId, at: Vec2| match solved.curve(*id).unwrap() {
                    Curve::Straight(line) => solid.places(at).iter().any(|(f, at)| {
                        line.pieces
                            .iter()
                            .any(|p| p.face == *f && p.holds(*at).is_some())
                    }),
                    Curve::Round(round) => {
                        (distance(&solid, round.center, at) - round.radius).abs() < 1e-6
                    }
                };
                for (first, second) in [
                    (lines[0], lines[1]),
                    (lines[0], circles[1]),
                    (circles[0], lines[1]),
                    (circles[0], circles[1]),
                ] {
                    let there = c.polyhedron_meetings(first, second);
                    for at in &there {
                        assert!(holds(&first, *at) && holds(&second, *at));
                    }
                    // The other way round they are the same places.
                    let back = c.polyhedron_meetings(second, first);
                    if there.len() < crate::quotient::MOST_MEETINGS {
                        assert_eq!(there.len(), back.len());
                        assert!(there
                            .iter()
                            .all(|a| back.iter().any(|b| solid.same(*a, *b))));
                    }
                }
            }
        }
        // Two lines that share only a point over an edge, and two circles that touch.
        let mut c = on(a_box(4.0, 3.0, 2.0));
        let (a, b) = (point(&mut c, -1.0, 0.0), point(&mut c, 1.0, 0.0));
        let (left, right) = (
            c.add_circle_radius(a, 1.0).unwrap(),
            c.add_circle_radius(b, 1.0).unwrap(),
        );
        assert_eq!(c.polyhedron_meetings(left, right), vec![Vec2::ZERO]);
        let corner = point(&mut c, 2.0, 1.5);
        let (one, other) = (
            c.add_segment(a, corner).unwrap(),
            c.add_segment(corner, b).unwrap(),
        );
        assert_eq!(c.polyhedron_meetings(one, other).len(), 1);
    }

    #[test]
    fn many_meetings_can_be_chosen_by_place_and_come_back_from_a_file() {
        let mut c = on(a_box(2.0, 2.0, 2.0));
        let p = [(-0.3, 0.1), (0.5, 0.45), (0.2, -0.4), (0.1, 0.6)];
        let p = p.map(|(x, y)| point(&mut c, x, y));
        let (f, g) = (
            c.add_line(p[0], p[1]).unwrap(),
            c.add_line(p[2], p[3]).unwrap(),
        );
        let all = c.polyhedron_meetings(f, g);
        assert!(all.len() > 4, "{}", all.len());
        let chosen = c.add_intersection_near(f, g, all[3]).unwrap();
        assert!(matches!(
            c.get(chosen).unwrap().kind,
            ObjectKind::Intersection { index: 3, .. }
        ));
        assert_eq!(c.positions()[&chosen], all[3]);
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.positions(), c.positions());
        assert!(c.add_intersection(f, g, 64).is_err());
    }

    /// One of everything that has a meaning on a solid.
    fn everything(config: PolyhedronConfig) -> Construction {
        let mut c = on(config);
        let a = point(&mut c, -0.6, -0.3);
        let b = point(&mut c, 0.5, -0.2);
        let d = point(&mut c, 0.1, 0.6);
        let line = c.add_line(a, b).unwrap();
        let segment = c.add_segment(b, d).unwrap();
        let ray = c.add_ray(d, a).unwrap();
        c.add_midpoint(a, d).unwrap();
        let ring = c.add_circle(a, d).unwrap();
        c.add_circle_radius(b, 1.5).unwrap();
        c.add_compass(d, a, b).unwrap();
        c.add_center(ring).unwrap();
        c.add_perpendicular(d, line).unwrap();
        c.add_intersection(line, ring, 0).unwrap();
        c.add_point_on(ray, Vec2::new(0.0, 0.2)).unwrap();
        c.add_point_on(ring, Vec2::new(0.4, 0.0)).unwrap();
        c.add_angle(a, b, d).unwrap();
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        c.add_measure(Quantity::Length, vec![segment]).unwrap();
        c.add_measure(Quantity::Length, vec![ring]).unwrap();
        c.add_measure(Quantity::Radius, vec![ring]).unwrap();
        c.add_measure(Quantity::Area, vec![ring]).unwrap();
        c.add_text("the net", Vec2::new(-1.0, 1.0), None).unwrap();
        c.add_text("A", Vec2::new(0.1, 0.1), Some(a)).unwrap();
        c
    }

    #[test]
    fn a_document_comes_back_is_drawn_and_is_exported() {
        for kind in KINDS {
            let c = everything(PolyhedronConfig::of(kind));
            c.validate().unwrap();
            let json = c.to_json().unwrap();
            assert!(json.contains("\"polyhedral\""));
            assert_eq!(Construction::from_json(&json).unwrap(), c);
            assert!(c.objects.iter().all(|o| c.polyhedron_object_defined(o.id)));

            // Everything drawn stays in the net, and only the known mark stands between its runs.
            let solid = Solid::of(c.geometry.polyhedron.unwrap());
            for (_, curve) in c.polyhedron_curves() {
                for p in curve.chunks(2) {
                    let inside = || solid.home(Vec2::new(p[0], p[1])).is_some();
                    assert!(if p[0].is_nan() {
                        p[1] == NEXT_RUN
                    } else {
                        inside()
                    });
                }
            }
            for m in c.measurements(100.0) {
                assert!(m.value.is_some() && solid.home(m.anchor).is_some());
            }
            let svg = c.to_svg().unwrap();
            assert!(svg.contains("stroke-dasharray") && svg.contains("the net"));
            for item in c.polyhedron_items(0.4) {
                item.validate().unwrap();
            }
        }
    }

    #[test]
    fn a_dimension_line_keeps_its_distance_and_goes_over_the_edges() {
        let mut c = on(a_box(4.0, 3.0, 2.0));
        let (a, b) = (point(&mut c, 1.0, 0.0), point(&mut c, 3.0, 0.5));
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let m = c.measurements(100.0).remove(0);
        let d = m.dimension.unwrap();
        let along = |run: &[Vec2]| -> f64 { run.windows(2).map(|w| w[0].distance(w[1])).sum() };
        assert!((along(&d.line) - m.value.unwrap()).abs() < 1e-9);
        for foot in &d.feet {
            assert!((along(foot) - 1.15 * 0.28).abs() < 1e-9);
        }
        assert_eq!(m.anchor, d.middle);
        // Up to a corner there is room on one side at least, and over a corner between them there is none on that side.
        let corner = point(&mut c, 2.0, 1.5);
        c.add_measure(Quantity::Distance, vec![a, corner]).unwrap();
        assert!(c.measurements(100.0)[1].dimension.is_some());
        // A point and the place it is glued to are one: they are 0 apart.
        let (p, q) = (point(&mut c, 0.5, -3.5), point(&mut c, 4.0 + 1.5, -1.5));
        let apart = c.add_measure(Quantity::Distance, vec![p, q]).unwrap();
        assert!(measured(&c, apart).unwrap().abs() < 1e-12);
    }

    #[test]
    fn the_net_says_which_edges_are_one() {
        for kind in KINDS {
            let c = on(PolyhedronConfig::of(kind));
            let solid = Solid::of(c.geometry.polyhedron.unwrap());
            let net = c.polyhedron_net().unwrap();
            let edges: usize = net.faces.iter().map(Vec::len).sum();
            assert_eq!(2 * (net.folds.len() + net.cuts.len()), edges);
            assert_eq!(net.folds.len(), net.faces.len() - 1);
            for cut in &net.cuts {
                for share in [0.0, 0.3, 1.0] {
                    let at = |e: [Vec2; 2]| e[0] + (e[1] - e[0]) * share;
                    let (p, q) = (at(cut.first), at(cut.second));
                    assert!(solid.home(p).unwrap().distance(solid.home(q).unwrap()) < 1e-9);
                }
            }
        }
        assert!(Construction::new().polyhedron_net().is_none());
    }

    #[test]
    fn a_ray_finds_the_place_of_the_net_it_hits() {
        let mut rng = Rng(53);
        for kind in KINDS {
            let c = on(PolyhedronConfig::of(kind));
            let solid = Solid::of(c.geometry.polyhedron.unwrap());
            for fold in [0.0, 0.3, 1.0] {
                let frames = solid.frames(fold);
                for _ in 0..40 {
                    let p = rng.place(&solid);
                    let (face, at) = solid.places(p)[0];
                    let frame = frames[face];
                    // What is above the net is within the closed solid.
                    let out = frame.y.cross(frame.x);
                    // From just outside, so that no other face is in between.
                    let eye = frame.lay(at).add(out.scale(1e-3));
                    let hit = c.polyhedron_under(eye, out.scale(-1.0), fold).unwrap();
                    assert!(hit.distance(p) < 1e-6, "{hit:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn bad_solids_and_places_outside_the_net_are_refused() {
        let json = |config: &str| {
            format!(
                r#"{{"schema_version":1,"next_id":1,"geometry":{{"family":"polyhedral","model":"polyhedron_net"{config}}},"objects":[]}}"#
            )
        };
        let good = r#","polyhedron":{"kind":"box","size":[4.0,3.0,2.0]}"#;
        assert!(Construction::from_json(&json(good)).is_ok());
        for bad in [
            "",
            r#","polyhedron":{"kind":"box"}"#,
            r#","polyhedron":{"kind":"box","size":[4.0,3.0]}"#,
            r#","polyhedron":{"kind":"box","size":[4.0,3.0,0.1]}"#,
            r#","polyhedron":{"kind":"box","size":[4.0,3.0,1e9]}"#,
            r#","polyhedron":{"kind":"tetrahedron","size":[4.0,4.0,4.0]}"#,
            r#","polyhedron":{"kind":"cube"}"#,
            r#","polyhedron":{"kind":"tetrahedron","edge":3.0}"#,
        ] {
            assert!(Construction::from_json(&json(bad)).is_err(), "{bad}");
        }
        let mut c = on(a_box(4.0, 3.0, 2.0));
        assert!(c.add_point(Vec2::new(3.0, 3.0)).is_err());
        let p = point(&mut c, 1.0, 1.0);
        assert!(c.move_point(p, Vec2::new(-3.0, 3.0)).is_err());
        c.objects[0].kind = ObjectKind::Point {
            position: Vec2::new(3.0, 3.0),
        };
        assert!(Construction::from_json(&serde_json::to_string(&c).unwrap()).is_err());
        // Another geometry has no solid.
        let mut flat = Construction::new();
        flat.geometry.polyhedron = Some(PolyhedronConfig::of(PolyhedronKind::Box));
        assert!(flat.validate().is_err());
        // What has no meaning on a solid is refused where it is asked for.
        let mut c = everything(PolyhedronConfig::of(PolyhedronKind::Box));
        let ids: Vec<ObjectId> = c.objects.iter().take(4).map(|o| o.id).collect();
        assert!(c.add_polygon(&ids[..3]).is_err());
        assert!(c.add_parallel(ids[2], ids[3]).is_err());
        assert!(c.validate().is_ok());
    }

    #[test]
    fn a_figure_goes_onto_a_solid_and_back_and_every_step_is_undone() {
        let mut c = Construction::new();
        let mut history = History::default();
        let a = point(&mut c, -1.0, 0.5);
        let b = point(&mut c, 1.0, 0.0);
        let far = point(&mut c, 3.5, 3.0);
        let line = c.add_line(a, b).unwrap();
        let ring = c.add_circle(a, b).unwrap();
        let cross = c.add_intersection(line, ring, 1).unwrap();
        let triangle = c.add_polygon(&[a, b, far]).unwrap();
        let flat = c.clone();
        let where_it_was = c.positions()[&cross];

        let a_box = PolyhedronConfig::of(PolyhedronKind::Box);
        let report = history.enter_polyhedron(&mut c, a_box, false).unwrap();
        assert_eq!(report.blockers.objects, vec![far, triangle]);
        assert_eq!(c, flat);
        let report = history.enter_polyhedron(&mut c, a_box, true).unwrap();
        assert!(report.blockers.is_empty() && c.is_polyhedral());
        assert_eq!(c.objects.len(), 5);
        assert!(c.positions()[&cross].distance(where_it_was) < 1e-9);
        let on_box = c.clone();

        // One drag of a slider is one step, and the points keep to their part of the face.
        for size in [[4.5, 3.0, 2.0], [5.0, 3.0, 2.0], [6.0, 3.0, 2.0]] {
            history.set_box_size(&mut c, size).unwrap();
        }
        assert!((c.positions()[&a].x + 1.5).abs() < 1e-12);
        let wide = c.clone();
        assert!(history.set_box_size(&mut c, [9.0, 3.0, 2.0]).is_err());
        assert_eq!(c, wide);
        let solid = PolyhedronConfig::of(PolyhedronKind::Octahedron);
        let report = history.enter_polyhedron(&mut c, solid, true).unwrap();
        assert!(report.blockers.is_empty());
        assert!(history.set_box_size(&mut c, [3.0, 3.0, 2.0]).is_err());
        let octahedron = c.clone();
        assert!(history.undo(&mut c));
        assert_eq!(c, wide);
        assert!(history.undo(&mut c));
        assert_eq!(c, on_box);
        assert!(history.undo(&mut c));
        assert_eq!(c, flat);
        for expected in [&on_box, &wide, &octahedron] {
            assert!(history.redo(&mut c));
            assert_eq!(c, *expected);
        }
        // Back in the plane, and on a torus from there.
        assert!(history.undo(&mut c) && history.undo(&mut c));
        let report = history
            .switch_plane(&mut c, GeometryFamily::Euclidean, false)
            .unwrap();
        assert!(report.blockers.is_empty() && !c.is_polyhedral());
        assert!(c.geometry.is_default());
        assert!(c.positions()[&cross].distance(where_it_was) < 1e-9);
        assert!(history.undo(&mut c));
        let report = history
            .switch_plane(&mut c, GeometryFamily::Torus, false)
            .unwrap();
        assert!(report.blockers.is_empty());
        // It is not entered without its solid.
        assert!(history
            .switch_plane(&mut c, GeometryFamily::Polyhedral, false)
            .is_err());
    }

    #[test]
    fn a_meeting_that_the_plane_does_not_have_does_not_stop_leaving() {
        let mut c = on(a_box(2.0, 2.0, 2.0));
        let p = [(-0.3, 0.1), (0.5, 0.45), (0.2, -0.4), (0.1, 0.6)];
        let p = p.map(|(x, y)| point(&mut c, x, y));
        let (f, g) = (
            c.add_line(p[0], p[1]).unwrap(),
            c.add_line(p[2], p[3]).unwrap(),
        );
        c.add_intersection(f, g, 3).unwrap();
        let flat = c
            .switched(GeometryFamily::Euclidean, false)
            .unwrap()
            .unwrap();
        flat.validate().unwrap();
    }

    #[test]
    fn what_a_drag_shows_is_what_it_makes() {
        let mut c = on(a_box(4.0, 3.0, 2.0));
        let (from, to) = (Vec2::new(-1.0, 0.5), Vec2::new(0.5, -2.5));
        let (a, b) = (c.add_point(from).unwrap(), c.add_point(to).unwrap());
        let segment = c.add_segment(a, b).unwrap();
        let ring = c.add_circle(a, b).unwrap();
        let curves: HashMap<ObjectId, Vec<f64>> = c.polyhedron_curves().into_iter().collect();
        let seen =
            |flat: &[f64]| -> Vec<f64> { flat.iter().copied().filter(|v| !v.is_nan()).collect() };
        for (kind, id) in [("segment", segment), ("circle", ring)] {
            let shown = c.glued_preview(kind, from, to);
            let made: Vec<f64> = (curves[&id].chunks(2))
                .filter(|p| !p[0].is_nan())
                .flatten()
                .copied()
                .collect();
            assert_eq!(seen(&shown), made);
        }
        assert!(c.glued_preview("line", from, to).len() > 8);
        // Beside the net the nearest place counts.
        assert!(!c
            .glued_preview("segment", from, Vec2::new(40.0, 0.0))
            .is_empty());
        let (place, away) = c.polyhedron_place(Vec2::new(40.0, 0.0)).unwrap();
        assert_eq!(Some(place), c.polyhedron_home(Vec2::new(8.0, 0.0)));
        assert!((away - 32.0).abs() < 1e-12);
        // Such a point is on an edge the net is cut along, so it is there twice.
        let edge = c.add_point(place).unwrap();
        let twins = c.polyhedron_twins();
        assert_eq!(twins.iter().filter(|(id, _)| *id == edge).count(), 1);
        assert!(twins.iter().all(|(_, p)| c.polyhedron_home(*p).is_some()));
        for x in [-4.0, 8.0] {
            let mut both = twins.iter().map(|(_, p)| *p).chain([place]);
            assert!(both.any(|p| p.distance(Vec2::new(x, 0.0)) < 1e-9));
        }
        assert!(c.glued_wrap(Vec2::new(40.0, 0.0)).is_none());
        let middle = c.glued_middle(from, to).unwrap();
        let m = c.add_midpoint(a, b).unwrap();
        assert!(c.positions()[&m].distance(middle) < 1e-12);
    }

    #[test]
    fn the_items_in_space_are_the_solid_and_the_figure() {
        let mut c = everything(PolyhedronConfig::of(PolyhedronKind::Box));
        let hidden = c.objects[4].id;
        c.objects[4].hidden = true;
        c.objects[0].style = Some(Style {
            color: Some("#ff0000".into()),
            ..Style::default()
        });
        let faces = |items: &[Item]| {
            items
                .iter()
                .filter(|i| matches!(i.kind, ItemKind::Polygon { .. }))
                .count()
        };
        let runs = |items: &[Item], label: &str| {
            let item = items
                .iter()
                .find(|i| i.label.as_deref() == Some(label))
                .unwrap();
            let ItemKind::Polyline { runs } = &item.kind else {
                panic!("lines");
            };
            runs.len()
        };
        let (open, closed) = (c.polyhedron_items(0.3), c.polyhedron_items(1.0));
        assert_eq!((faces(&open), faces(&closed)), (6, 6));
        assert_eq!((runs(&open, "fold"), runs(&open, "cut")), (5, 14));
        assert_eq!((runs(&closed, "fold"), runs(&closed, "cut")), (5, 7));
        for object in &c.objects {
            let there = open.iter().any(|i| i.id == Some(object.id.0));
            assert_eq!(there, object.id != hidden, "{:?}", object.kind);
        }
        let red = open
            .iter()
            .find(|i| i.id == Some(c.objects[0].id.0))
            .unwrap();
        assert_eq!(red.color.as_deref(), Some("#ff0000"));
        // Closed, a line that goes over an edge is one run.
        let line = closed
            .iter()
            .find(|i| i.id == Some(c.objects[3].id.0))
            .unwrap();
        assert!(matches!(&line.kind, ItemKind::Polyline { runs } if runs.len() == 1));
    }
}
