//! Kaleidoscopes: a figure repeated by the symmetries of a tiling.
//!
//! Three mirrors that meet at the angles π/p, π/q and π/2 make a triangle whose reflections, over and over, cover
//! the sphere, the Euclidean plane or the hyperbolic plane, as `1/p + 1/q` is more than, equal to or less than ½.
//! Every tile is the image of the first under exactly one element of the group they generate.
//!
//! A point `p` of the document (the stereographic plane, the plane itself, the Poincaré disk) is written as
//! `(2p, 1 - k|p|²)` for `k = 1, 0, -1`, on which an element is a 3 × 3 matrix. `1 + k|p|²` belongs to that point as its
//! size, which no element changes, so the way back is `X.xy / (X.z + size)` and nothing has to be normalised.

use std::f64::consts::PI;

use crate::export::{arc_run, clip_parameters, function_runs, implicit_runs, runs_within};
use crate::export::{Scene, ScenePath, ScenePoint};
use crate::geometry::GeometryFamily;
use crate::space::Vec3;
use crate::surfaces::between;
use crate::view::ViewMap;
use crate::{Construction, Lift, ObjectId, ObjectKind, Style, Vec2, PARAMETER_TOLERANCE};
use serde::{Deserialize, Serialize};

/// The least and the most of the two numbers of a kaleidoscope.
pub const MIN_ORDER: u8 = 3;
pub const MAX_ORDER: u8 = 12;
/// How far the middle of a tile of the Euclidean plane is from its mirrors that do not pass through it.
const FLAT_TILE: f64 = 2.0;
/// The most copies that are listed, and the most tiles looked at on the way to them.
const MAX_COPIES: usize = 6000;
const MAX_VISITED: usize = 60_000;
/// How far a straight line of the flat plane is repeated, and how far the graph of a function or an open conic.
const FLAT_REACH: f64 = 400.0;
const FLAT_GRAPH: f64 = 12.0;
/// The copies in space: how small they get beside the figure, and the points of all of them.
const SPACE_LEAST: f64 = 0.03;
const SPACE_POINTS: usize = 90_000;
/// How long the pieces of their curves are, and how far they turn from one to the next, in radians: first of the copies as
/// large as the figure, and then of those half as large, a quarter as large, ...
const SPACE_CUTS: [(f64, f64); 5] = [
    (0.1, 0.1),
    (0.14, 0.14),
    (0.2, 0.2),
    (0.28, 0.3),
    (0.4, 0.5),
];
/// The copies in an exported picture: their pieces, the smallest in pixels for a unit of the plane, and the most.
const EXPORT_STEP: f64 = 0.2;
const EXPORT_LEAST: f64 = 6.0;
const EXPORT_COPIES: usize = 1500;
/// Copies of this size, in pixels for a unit of the plane, are drawn with lines of full width, smaller ones thinner.
const FULL_WIDTH: f64 = 110.0;
/// Reflections spent to bring a point into the first tile; more only happens at the boundary itself.
const MAX_FOLDS: usize = 4000;

/// The kaleidoscope of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymmetryConfig {
    pub p: u8,
    pub q: u8,
    /// Whether only the turns belong to it, and none of the reflections.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turns: bool,
    /// Whether the tiles and their mirrors are left out of the picture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
}

impl SymmetryConfig {
    /// The sign of the curvature its tiles need: 1, 0 or -1.
    pub fn curvature(self) -> i8 {
        // 1/p + 1/q against 1/2, in whole numbers.
        let (p, q) = (i32::from(self.p), i32::from(self.q));
        (2 * (p + q) - p * q).signum() as i8
    }

    /// The family of planes it repeats a figure in.
    pub fn family(self) -> GeometryFamily {
        match self.curvature() {
            1 => GeometryFamily::Spherical,
            0 => GeometryFamily::Euclidean,
            _ => GeometryFamily::Hyperbolic,
        }
    }

    pub(crate) fn is_valid(self, family: GeometryFamily) -> bool {
        let orders = MIN_ORDER..=MAX_ORDER;
        orders.contains(&self.p) && orders.contains(&self.q) && self.family() == family
    }
}

pub type Row = [f64; 3];

fn dot(a: Row, b: Row) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// An element of the group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deck(pub [Row; 3]);

impl Deck {
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    fn apply(self, x: Row) -> Row {
        self.0.map(|row| dot(row, x))
    }

    fn then(self, first: Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| self.0[i][k] * first.0[k][j]).sum();
            }
        }
        Self(out)
    }
}

/// One of the copies: how the figure gets there, how large it is there, and whether it is a mirror image.
#[derive(Debug, Clone, Copy)]
pub struct Copy {
    pub deck: Deck,
    /// How much longer a short length is drawn than it is in the plane.
    pub size: f64,
    /// How far it is from the figure itself, in the plane.
    pub away: f64,
    pub mirrored: bool,
}

/// The mirrors of one tile and the reflections in them.
#[derive(Debug, Clone, Copy)]
pub struct Kaleidoscope {
    k: f64,
    turns: bool,
    /// A point is inside the first tile when all three are positive on it.
    pub walls: [Row; 3],
    flips: [Deck; 3],
    /// A point inside the first tile, and its corners: of the angle π/p, the right one, and that of π/q.
    middle: Row,
    corners: [Row; 3],
}

impl Kaleidoscope {
    pub fn new(config: SymmetryConfig) -> Self {
        let k = f64::from(config.curvature());
        let (p, q) = (PI / f64::from(config.p), PI / f64::from(config.q));
        // The corner of p is the origin, the right angle on the x axis at the distance c from it.
        let (sin, cos, far) = if k == 0.0 {
            (2.0 * FLAT_TILE, 1.0, 1.0 / p.cos())
        } else {
            let cos = q.cos() / p.sin();
            ((k * (1.0 - cos * cos)).sqrt(), cos, 1.0)
        };
        let walls = [[0.0, 1.0, 0.0], [p.sin(), -p.cos(), 0.0], [-cos, 0.0, sin]];
        let flips = walls.map(|wall| {
            // The mirror's normal, for which wall(normal) = 1.
            let normal = [wall[0], wall[1], k * wall[2]];
            let mut m = Deck::IDENTITY.0;
            for (row, n) in m.iter_mut().zip(normal) {
                for (cell, w) in row.iter_mut().zip(wall) {
                    *cell -= 2.0 * n * w;
                }
            }
            Deck(m)
        });
        // The corner of q, where the last two mirrors meet.
        let corner = if k == 0.0 {
            [sin * far * p.cos(), sin * far * p.sin(), 1.0]
        } else {
            let cos_r = 1.0 / (p.tan() * q.tan());
            let sin_r = (k * (1.0 - cos_r * cos_r)).sqrt();
            [sin_r * p.cos(), sin_r * p.sin(), cos_r]
        };
        let right = [sin, 0.0, cos];
        let sum = [
            corner[0] + right[0],
            corner[1] + right[1],
            corner[2] + right[2] + 1.0,
        ];
        let size = if k == 0.0 {
            3.0
        } else {
            (k * (sum[0] * sum[0] + sum[1] * sum[1]) + sum[2] * sum[2]).sqrt()
        };
        Self {
            k,
            turns: config.turns,
            walls,
            flips,
            middle: sum.map(|v| v / size),
            corners: [[0.0, 0.0, 1.0], right, corner],
        }
    }

    /// The mirrors of the first tile, and a point inside it.
    pub fn tile(self) -> [Row; 4] {
        [self.walls[0], self.walls[1], self.walls[2], self.middle]
    }

    /// The point `(2p, 1 - k|p|²)` and its size.
    fn lift(self, p: Vec2) -> (Row, f64) {
        let r = self.k * (p.x * p.x + p.y * p.y);
        ([2.0 * p.x, 2.0 * p.y, 1.0 - r], 1.0 + r)
    }

    fn lower(x: Row, size: f64) -> Vec2 {
        let d = x[2] + size;
        Vec2::new(x[0] / d, x[1] / d)
    }

    /// Where an element takes a point of the document; what is past the edge of the hyperbolic plane counts as at its edge.
    pub fn moved(self, deck: Deck, p: Vec2) -> Vec2 {
        let edge = if self.k < 0.0 { 0.9999 } else { f64::MAX };
        let p = if p.length() > edge {
            p * (edge / p.length())
        } else {
            p
        };
        let (x, size) = self.lift(p);
        Self::lower(deck.apply(x), size)
    }

    /// A run after an element as it is drawn, as far as it is seen in a frame.
    fn drawn(self, map: ViewMap, frame: (Vec2, Vec2), deck: Deck, run: &[Vec2]) -> Vec<Vec<Vec2>> {
        let run: Vec<Vec2> = run
            .iter()
            .map(|p| map.point(self.moved(deck, *p)))
            .collect();
        if self.k != 0.0 {
            return run
                .split(|p| !near(frame, *p))
                .filter(|piece| piece.len() > 1)
                .map(<[Vec2]>::to_vec)
                .collect();
        }
        // The two ends of a straight line are far outside the picture.
        let mut runs: Vec<Vec<Vec2>> = Vec::new();
        for piece in run.split(|p| !p.x.is_finite()) {
            for w in piece.windows(2) {
                let d = w[1] - w[0];
                let Some((a, b)) = clip_parameters(w[0], d, 0.0, 1.0, frame.0, frame.1) else {
                    continue;
                };
                let (a, b) = (w[0] + d * a, w[0] + d * b);
                match runs.last_mut() {
                    Some(last) if last[last.len() - 1] == a => last.push(b),
                    _ => runs.push(vec![a, b]),
                }
            }
        }
        runs
    }

    /// How far two points of size 1 are from one another.
    fn distance(self, a: Row, b: Row) -> f64 {
        let flat = self.k * (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2];
        if self.k < 0.0 {
            flat.max(1.0).acosh()
        } else if self.k > 0.0 {
            flat.clamp(-1.0, 1.0).acos()
        } else {
            0.5 * (a[0] - b[0]).hypot(a[1] - b[1])
        }
    }

    /// How much longer a short length is drawn at `p` than it is in the plane.
    fn stretch(self, p: Vec2) -> f64 {
        if self.k == 0.0 {
            1.0
        } else {
            0.5 * (1.0 + self.k * (p.x * p.x + p.y * p.y))
        }
    }

    /// A run of the document with a point only where it has gone on for `step` or turned by `turn`.
    fn thinned(self, run: &[f64], (step, turn): (f64, f64)) -> Vec<Vec2> {
        let run: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        let mut out: Vec<Vec2> = Vec::new();
        let (mut long, mut turned) = (0.0, 0.0);
        for (i, p) in run.iter().enumerate() {
            let next = run.get(i + 1).filter(|n| n.x.is_finite());
            let inside = out.last().is_some_and(|l| l.x.is_finite()) && p.x.is_finite();
            if let (true, Some(next)) = (inside, next) {
                let (a, b) = (*p - run[i - 1], *next - *p);
                long += a.length() / self.stretch(*p);
                turned += (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y).abs();
                if long < step && turned < turn {
                    continue;
                }
            }
            (long, turned) = (0.0, 0.0);
            out.push(*p);
        }
        out
    }

    /// The outline of the first tile in the document, in pieces no longer than `step`.
    fn outline(self, step: f64) -> Vec<Vec2> {
        let mut out = Vec::new();
        for i in 0..=3 {
            let (a, b) = (self.corners[i % 3], self.corners[(i + 1) % 3]);
            let n = if i < 3 {
                (self.distance(a, b) / step).ceil() as usize
            } else {
                1
            };
            for j in 0..n {
                let t = j as f64 / n as f64;
                let p = [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t);
                // What lies between two places of the plane is brought back into it.
                let size = (self.k * (p[0] * p[0] + p[1] * p[1]) + p[2] * p[2]).sqrt();
                out.push(Self::lower(p, size));
            }
        }
        out
    }

    /// The elements from the nearest to the farthest, each once, as long as `keep` holds for them: for an element, its
    /// inverse and the distance it moves the middle of the tile.
    ///
    /// A tile other than the first has a mirror between itself and the first one; crossing the one of the smallest
    /// number leads to a tile that is nearer. So every element has one parent, and only its parent lists it.
    fn walk(self, mut keep: impl FnMut(Deck, Deck, f64, bool) -> bool) {
        let mut row = vec![(Deck::IDENTITY, Deck::IDENTITY, false)];
        let mut seen = 1;
        keep(Deck::IDENTITY, Deck::IDENTITY, 0.0, false);
        while !row.is_empty() {
            let mut next = Vec::new();
            for (g, back, odd) in row {
                let from = back.apply(self.middle);
                for s in 0..3 {
                    if dot(self.walls[s], from) < 0.0 {
                        continue;
                    }
                    let inverse = self.flips[s].then(back);
                    let from = inverse.apply(self.middle);
                    if (0..s).any(|t| dot(self.walls[t], from) < 0.0) {
                        continue;
                    }
                    let h = g.then(self.flips[s]);
                    let away = self.distance(h.apply(self.middle), self.middle);
                    if seen < MAX_VISITED && keep(h, inverse, away, !odd) {
                        seen += 1;
                        next.push((h, inverse, !odd));
                    }
                }
            }
            row = next;
        }
    }

    /// The element that takes the first tile to the one with `p` in it, its inverse, whether it is a mirror image, and
    /// where `p` comes from. `None` for a point on the boundary or beyond it.
    fn fold(self, p: Vec2) -> Option<(Deck, Deck, bool, Vec2)> {
        let (mut x, size) = self.lift(p);
        if size <= 0.0 {
            return None;
        }
        let (mut g, mut back, mut odd) = (Deck::IDENTITY, Deck::IDENTITY, false);
        for _ in 0..MAX_FOLDS {
            let Some(s) = (0..3).find(|s| dot(self.walls[*s], x) < 0.0) else {
                return Some((g, back, odd, Self::lower(x, size)));
            };
            x = self.flips[s].apply(x);
            g = g.then(self.flips[s]);
            back = self.flips[s].then(back);
            odd = !odd;
        }
        None
    }

    /// The copies of the first tile that are seen in a view, from the nearest to its middle to the farthest. `seen` says
    /// for a point of the document how large a unit of the plane is drawn there, or `None` where a copy cannot be seen,
    /// and whether to look any farther beyond it.
    fn copies(
        self,
        about: Vec2,
        mut seen: impl FnMut(Vec2, f64) -> (Option<f64>, bool),
    ) -> Vec<Copy> {
        let Some((base, _, turned, _)) = self.fold(about) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        self.walk(|h, _, _, odd| {
            let deck = base.then(h);
            let at = deck.apply(self.middle);
            let p = Self::lower(at, 1.0);
            let (size, further) = seen(p, self.stretch(p));
            let mirrored = odd != turned;
            if let Some(size) = size.filter(|_| !(self.turns && mirrored)) {
                out.push(Copy {
                    deck,
                    size,
                    away: self.distance(at, self.middle),
                    mirrored,
                });
            }
            further
        });
        out
    }

    /// The places from which a copy of the figure, no farther than `reach` from the first tile, comes to lie at `p`:
    /// for each the place, how large the plane is drawn there against `p`, and the element that takes `p` to it.
    pub fn sources(self, p: Vec2, reach: f64) -> Vec<(Vec2, f64, Deck)> {
        let Some((_, back, turned, home)) = self.fold(p) else {
            return Vec::new();
        };
        let here = self.stretch(p);
        let mut out = Vec::new();
        self.walk(|h, _, away, odd| {
            if away > reach || out.len() >= MAX_COPIES {
                return false;
            }
            if !(self.turns && odd != turned) {
                let q = self.moved(h, home);
                out.push((q, self.stretch(q) / here, h.then(back)));
            }
            true
        });
        out
    }
}

/// Whether a place is in a frame of the drawing or not far outside it.
fn near((low, high): (Vec2, Vec2), p: Vec2) -> bool {
    let (from, half) = (p - (low + high) * 0.5, high - low);
    from.x.abs() < half.x && from.y.abs() < half.y
}

/// An object in all its copies of about the same size, on a surface in space.
pub struct SpaceCopies {
    /// The object, or 0 for the mirrors.
    pub id: u32,
    /// How large the copies are beside the figure, and how strongly they show.
    pub size: f64,
    pub strength: f64,
    /// Whether every place is a point; else each is said to be one that a curve runs on to from the place before, or not.
    pub points: bool,
    pub places: Vec<(Vec3, bool)>,
}

impl Construction {
    pub fn kaleidoscope(&self) -> Option<Kaleidoscope> {
        self.geometry.symmetry.map(Kaleidoscope::new)
    }

    /// The copies of the figure seen in a rectangle of the drawing, the figure itself left out: those that are at least
    /// `least` long for a unit of the plane, drawn with `scale` pixels for a unit of the drawing. The largest come first.
    /// There are no more than `most`; the size given with them is the one below which there are none, so that the
    /// smallest can be faint.
    pub fn symmetry_copies(
        &self,
        map: ViewMap,
        low: Vec2,
        high: Vec2,
        scale: f64,
        least: f64,
        most: usize,
    ) -> (f64, Vec<Copy>) {
        let Some(group) = self.kaleidoscope() else {
            return (least, Vec::new());
        };
        let most = most.min(MAX_COPIES);
        let middle = (low + high) * 0.5;
        let half = (high - low) * 0.5;
        // The view may be past the edge of the plane: then the copies are looked for from the figure.
        let about = map.back(middle);
        let about = if group.fold(about).is_some() {
            about
        } else {
            Vec2::ZERO
        };
        let reach = self.symmetry_reach(group);
        let mut out = group.copies(about, |p, stretch| {
            let at = map.point(p);
            let step = 1e-4;
            let (u, v) = (
                map.point(p + Vec2::new(step, 0.0)) - at,
                map.point(p + Vec2::new(0.0, step)) - at,
            );
            let area = (u.x * v.y - u.y * v.x).abs() / (step * step);
            let size = stretch * area.sqrt() * scale;
            if !size.is_finite() {
                return (None, false);
            }
            // The copy of the figure reaches out of its tile.
            let around = 1.5 * reach * size / scale;
            let off = |more: f64| {
                (at.x - middle.x).abs() > half.x + more || (at.y - middle.y).abs() > half.y + more
            };
            let large = size >= least;
            (
                (large && !off(around)).then_some(size),
                size >= 0.5 * least && !off(around + 2.0 * half.length()),
            )
        });
        out.retain(|c| c.away > PARAMETER_TOLERANCE);
        out.sort_by(|a, b| b.size.total_cmp(&a.size));
        let least = if group.k == 0.0 {
            // On the flat plane they are all of one size: there are as many as the square of how small they are.
            let one = out.first().map_or(0.0, |c| c.size);
            least.max(one * (out.len() as f64 / most as f64).sqrt())
        } else {
            out.get(most).map_or(least, |c| c.size.max(least))
        };
        out.truncate(most);
        (least, out)
    }

    /// The whole of the copies for the 3D view, the nearest first: all of the sphere, and of the hyperbolic plane those that
    /// draw it no smaller than `least`.
    fn symmetry_all(&self, group: Kaleidoscope, least: f64) -> Vec<Copy> {
        let round = group.k > 0.0;
        let mut out = group.copies(Vec2::ZERO, |_, stretch| {
            let large = round || stretch >= least;
            (large.then_some(stretch), large)
        });
        out.retain(|c| c.away > PARAMETER_TOLERANCE);
        out.sort_by(|a, b| a.away.total_cmp(&b.away));
        out
    }

    /// The copies in the 3D view as far from the figure as `front`, and with them the mirrors: on the sphere, or on the
    /// surface `lift` of the hyperbolic plane.
    pub fn space_copies(&self, lift: Lift, front: f64) -> Vec<SpaceCopies> {
        let tiles = self.geometry.symmetry.is_some_and(|s| !s.plain);
        let Some(group) = self.kaleidoscope().filter(|g| g.k != 0.0) else {
            return Vec::new();
        };
        let up = |x: Row, size: f64| {
            if group.k > 0.0 {
                Some(Vec3::new(x[0] / size, x[1] / size, x[2] / size))
            } else {
                lift.point(Kaleidoscope::lower(x, size))
            }
        };
        // The figure and the outline of its tile, cut for each size of copy.
        let shown = |id: &ObjectId| self.get(*id).is_some_and(|o| !o.hidden);
        let runs = self.symmetry_runs(SPACE_CUTS[0].0);
        let runs: Vec<_> = runs.into_iter().filter(|(id, _)| shown(id)).collect();
        let cuts = SPACE_CUTS.map(|cut| {
            let thin = |(id, run): &(ObjectId, Vec<f64>)| (*id, group.thinned(run, cut));
            let figure: Vec<(ObjectId, Vec<Vec2>)> = runs.iter().map(thin).collect();
            (figure, group.outline(cut.0))
        });
        // How large the figure is drawn after an element: the longer of two short arrows from the middle of its tile.
        let size_of = |deck: Deck| -> f64 {
            let arrow = 1e-3;
            let at = Kaleidoscope::lower(group.middle, 1.0);
            let ends = [Vec2::ZERO, Vec2::new(arrow, 0.0), Vec2::new(0.0, arrow)].map(|d| {
                let (x, size) = group.lift(at + d);
                up(deck.apply(x), size)
            });
            let [Some(o), Some(a), Some(b)] = ends else {
                return 0.0;
            };
            a.sub(o).length().max(b.sub(o).length())
        };
        let figure = size_of(Deck::IDENTITY).max(f64::MIN_POSITIVE);
        let copies: Vec<(Copy, usize)> = self
            .symmetry_all(group, SPACE_LEAST)
            .into_iter()
            .map(|c| (c, size_of(c.deck) / figure))
            .filter(|(_, size)| *size >= SPACE_LEAST)
            .map(|(c, size)| (c, (-size.log2()).round().max(0.0) as usize))
            .collect();
        // Coarser cuts for all of them when they would be too many points, and then only the nearest.
        let last = SPACE_CUTS.len() - 1;
        let cut = |class: usize, coarser: usize| &cuts[(class + coarser).min(last)];
        let points = |coarser: usize| {
            copies.iter().scan(0, move |sum, (_, class)| {
                let (figure, outline) = cut(*class, coarser);
                let edges = if tiles { outline.len() / 2 } else { 0 };
                *sum += figure.iter().map(|(_, run)| run.len()).sum::<usize>() + edges;
                Some(*sum)
            })
        };
        let coarser = (0..last)
            .find(|c| points(*c).last().unwrap_or(0) <= SPACE_POINTS)
            .unwrap_or(last);
        let many = points(coarser).take_while(|n| *n <= SPACE_POINTS).count();
        let copies = &copies[..many];
        let mut out = Vec::new();
        let classes = copies
            .iter()
            .map(|(_, class)| *class + 1)
            .max()
            .unwrap_or(0);
        for class in 0..classes {
            let size = 0.5_f64.powi(class as i32);
            // The smallest fade into the edge.
            let strong = 0.6 * ((size / SPACE_LEAST).log2() / 2.0).clamp(0.2, 1.0);
            let (figure, outline) = cut(class, coarser);
            let these: Vec<Copy> = copies
                .iter()
                .filter(|(c, of)| *of == class && c.away <= front)
                .map(|(c, _)| *c)
                .collect();
            let mut lay = |id: u32, run: &[Vec2], decks: &mut dyn Iterator<Item = Deck>| {
                let mut places = Vec::new();
                for deck in decks {
                    let mut on = false;
                    for p in run {
                        let (x, size) = group.lift(*p);
                        let at = p.x.is_finite().then(|| up(deck.apply(x), size)).flatten();
                        places.extend(at.map(|at| (at, on)));
                        on = at.is_some();
                    }
                }
                let style = self.get(ObjectId(id)).and_then(|o| o.style.as_ref());
                let own = style.and_then(|s| s.opacity).unwrap_or(1.0);
                if !places.is_empty() {
                    out.push(SpaceCopies {
                        id,
                        size,
                        strength: strong * if id == 0 { 0.5 } else { own },
                        points: run.len() == 1,
                        places,
                    });
                }
            };
            if tiles {
                let turned = these.iter().filter(|c| !c.mirrored).map(|c| c.deck);
                let own = (class == 0).then_some(Deck::IDENTITY);
                lay(0, outline, &mut own.into_iter().chain(turned));
            }
            for (id, run) in figure {
                lay(id.0, run, &mut these.iter().map(|c| c.deck));
            }
        }
        out
    }

    /// The tiles whose outlines are all the mirrors: each belongs to one that is a mirror image and to one that is not.
    fn whole_tiles(copies: &[Copy]) -> impl Iterator<Item = Deck> + '_ {
        let turned = copies.iter().filter(|c| !c.mirrored).map(|c| c.deck);
        std::iter::once(Deck::IDENTITY).chain(turned)
    }

    /// Puts the copies seen in the frame of an exported picture under the figure, and with them the mirrors.
    pub(crate) fn export_copies(&self, scene: &mut Scene, map: ViewMap) {
        let (Some(group), Some(config)) = (self.kaleidoscope(), self.geometry.symmetry) else {
            return;
        };
        let (least, copies) = self.exported_copies(scene, map);
        let frame = (scene.min, scene.max);
        let laid = |deck: Deck, run: &[Vec2]| group.drawn(map, frame, deck, run);
        let fine = |size: f64| (size / FULL_WIDTH).sqrt().min(1.0);
        let faint = |size: f64| ((size - least) / (2.0 * least)).clamp(0.0, 1.0);
        let mut paths = Vec::new();
        if !config.plain {
            let outline = group.outline(EXPORT_STEP);
            let runs: Vec<Vec<Vec2>> = Self::whole_tiles(&copies)
                .flat_map(|deck| laid(deck, &outline))
                .collect();
            paths.push(ScenePath {
                runs,
                filled: false,
                style: Style {
                    width: Some(0.8),
                    opacity: Some(0.3),
                    ..Style::default()
                },
            });
        }
        let mut points = Vec::new();
        for (id, run) in self.symmetry_runs(EXPORT_STEP) {
            let Some(object) = self.get(id).filter(|o| !o.hidden) else {
                continue;
            };
            let run: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            let own = object.style.clone().unwrap_or_default();
            let filled = matches!(
                object.kind,
                ObjectKind::Polygon { .. } | ObjectKind::Sector { .. }
            );
            for copy in &copies {
                let style = Style {
                    width: Some(own.width.unwrap_or(2.0) * fine(copy.size)),
                    opacity: Some(0.8 * own.opacity.unwrap_or(1.0) * faint(copy.size)),
                    point_size: Some(
                        own.point_size.unwrap_or(4.5) * copy.size.min(FULL_WIDTH) / FULL_WIDTH,
                    ),
                    name_hidden: true,
                    arrow: false,
                    ..own.clone()
                };
                if let [p] = run[..] {
                    let position = map.point(group.moved(copy.deck, p));
                    if near(frame, position) && copy.size > 0.2 * FULL_WIDTH {
                        points.push(ScenePoint {
                            label: String::new(),
                            position,
                            derived: false,
                            style,
                        });
                    }
                    continue;
                }
                let runs = laid(copy.deck, &run);
                if !runs.is_empty() {
                    // An outline that is cut by the frame has no inside to fill.
                    let whole = runs.len() == 1 && runs[0].len() == run.len();
                    paths.push(ScenePath {
                        filled: filled && whole,
                        runs,
                        style,
                    });
                }
            }
        }
        scene.paths.splice(0..0, paths);
        scene.points.splice(0..0, points);
    }

    fn exported_copies(&self, scene: &Scene, map: ViewMap) -> (f64, Vec<Copy>) {
        let scale = 1200.0 / scene.width();
        let (low, high) = (scene.min, scene.max);
        self.symmetry_copies(map, low, high, scale, EXPORT_LEAST, EXPORT_COPIES)
    }

    /// Whether an exported picture leaves copies out that belong in it: in the hyperbolic plane there is no end of them,
    /// and elsewhere there may be too many.
    pub fn export_leaves_copies_out(&self) -> bool {
        self.kaleidoscope().is_some_and(|group| {
            let cut =
                |scene| self.exported_copies(&scene, self.view_map()).1.len() >= EXPORT_COPIES;
            group.k < 0.0 || crate::export::build_scene(self).is_ok_and(cut)
        })
    }

    /// The curves and points of the largest `most` copies in a rectangle of the drawing, as they are drawn, for a page that
    /// has no graphics card to repeat the figure: `(id, [x0, y0, ...])` with NaN between two runs, and those of the
    /// mirrors with the ID 0. A point is a run of one place.
    pub fn symmetry_lines(
        &self,
        map: ViewMap,
        frame: (Vec2, Vec2),
        scale: f64,
        most: usize,
        front: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        let (Some(group), Some(config)) = (self.kaleidoscope(), self.geometry.symmetry) else {
            return Vec::new();
        };
        let (_, mut copies) =
            self.symmetry_copies(map, frame.0, frame.1, scale, EXPORT_LEAST, most);
        copies.retain(|c| c.away <= front);
        let runs = self.symmetry_runs(EXPORT_STEP);
        let mut out: Vec<(ObjectId, Vec<f64>)> = Vec::new();
        let mut lay = |id: ObjectId, run: &[Vec2], decks: &mut dyn Iterator<Item = Deck>| {
            let mut flat = Vec::new();
            for deck in decks {
                let pieces = match run {
                    [p] => vec![vec![map.point(group.moved(deck, *p))]],
                    _ => group.drawn(map, frame, deck, run),
                };
                for piece in pieces {
                    flat.extend(piece.iter().flat_map(|p| [p.x, p.y]));
                    flat.extend([f64::NAN, f64::NAN]);
                }
            }
            out.push((id, flat));
        };
        if !config.plain {
            let outline = group.outline(EXPORT_STEP);
            lay(ObjectId(0), &outline, &mut Self::whole_tiles(&copies));
        }
        for (id, run) in runs {
            let run: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            lay(id, &run, &mut copies.iter().map(|c| c.deck));
        }
        out
    }

    /// How far the points of the figure are from the middle of the first tile.
    fn symmetry_reach(&self, group: Kaleidoscope) -> f64 {
        self.positions()
            .values()
            .filter_map(|p| {
                let (x, size) = group.lift(*p);
                (size > 0.0).then(|| group.distance(x.map(|v| v / size), group.middle))
            })
            .fold(0.0, f64::max)
            + 0.5
    }

    /// The places of the figure that a pointer at `p` may mean when copies are seen there: see
    /// [`Kaleidoscope::sources`].
    pub fn symmetry_sources(&self, p: Vec2) -> Vec<(Vec2, f64, Deck)> {
        self.kaleidoscope()
            .map_or_else(Vec::new, |g| g.sources(p, self.symmetry_reach(g)))
    }

    /// The free or derived point nearest to a place `p` where copies are seen, no farther than `reach` in the plane, and
    /// the way from that copy to the figure.
    pub fn symmetry_point(&self, p: Vec2, reach: f64) -> Option<(ObjectId, Deck)> {
        let group = self.kaleidoscope()?;
        let positions = self.positions();
        let unit = |p: Vec2| {
            let (x, size) = group.lift(p);
            x.map(|v| v / size)
        };
        self.symmetry_sources(p)
            .into_iter()
            .flat_map(|(at, _, deck)| {
                let at = unit(at);
                let far = move |q: Vec2| group.distance(at, unit(q));
                positions.iter().map(move |(id, q)| (*id, far(*q), deck))
            })
            .filter(|(_, d, _)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _, deck)| (id, deck))
    }

    /// The curves of the figure in pieces no longer than `step` in the plane, so that they stay fine when they are
    /// moved: `(id, [x0, y0, ...])` with NaN between two runs. A point is a run of one place.
    pub fn symmetry_runs(&self, step: f64) -> Vec<(ObjectId, Vec<f64>)> {
        let Some(group) = self.kaleidoscope() else {
            return Vec::new();
        };
        let mut curves = match self.geometry.family {
            GeometryFamily::Euclidean => self.flat_outlines(),
            // As fine as the pieces are short: they bend away from the curve by the square of their length.
            family => self.document_outlines(
                family == GeometryFamily::Spherical,
                9.0 / (step * step),
                0.2,
            ),
        };
        for (_, run) in &mut curves {
            let mut out: Vec<f64> = Vec::with_capacity(run.len());
            for i in (0..run.len()).step_by(2) {
                let b = Vec2::new(run[i], run[i + 1]);
                if i > 0 && !run[i - 2].is_nan() && !b.x.is_nan() {
                    let a = Vec2::new(run[i - 2], run[i - 1]);
                    // A straight line of the flat plane stays one.
                    let long = a.distance(b) / group.stretch((a + b) * 0.5).max(1e-3);
                    let n = if group.k == 0.0 {
                        1
                    } else {
                        (long / step).ceil().clamp(1.0, 256.0) as usize
                    };
                    for j in 1..n {
                        let p = a + (b - a) * (j as f64 / n as f64);
                        out.extend([p.x, p.y]);
                    }
                }
                out.extend([b.x, b.y]);
            }
            *run = out;
        }
        curves.extend(self.positions().iter().map(|(id, p)| (*id, vec![p.x, p.y])));
        curves
    }

    /// The curves of a document of the Euclidean plane as they are repeated: what goes on without end is cut off far
    /// from the figure.
    pub(crate) fn flat_outlines(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let positions = self.positions();
        let (straights, circles, arcs, conics) = (
            self.straight_geometries(),
            self.circle_geometries(),
            self.arc_geometries(),
            self.conic_geometries(),
        );
        let box_of = |r: f64| (Vec2::new(-r, -r), Vec2::new(r, r));
        let (far_low, far_high) = box_of(FLAT_REACH);
        let (low, high) = box_of(FLAT_GRAPH);
        let mut out = Vec::new();
        for object in &self.objects {
            let id = object.id;
            let runs: Vec<Vec<Vec2>> = if let Some(g) = straights.get(&id) {
                clip_parameters(g.origin, g.direction, g.min, g.max, far_low, far_high)
                    .map(|(a, b)| vec![g.origin + g.direction * a, g.origin + g.direction * b])
                    .into_iter()
                    .collect()
            } else if let Some((center, radius)) = circles.get(&id) {
                vec![arc_run((*center, *radius, 0.0, 2.0 * PI), false)]
            } else if let Some(arc) = arcs.get(&id) {
                vec![arc_run(
                    *arc,
                    matches!(object.kind, ObjectKind::Sector { .. }),
                )]
            } else if let Some(run) = conics.get(&id) {
                runs_within(run, low, high)
            } else {
                match &object.kind {
                    ObjectKind::Function { .. } => {
                        function_runs(self, id, low, high).unwrap_or_default()
                    }
                    ObjectKind::Implicit { .. } => {
                        implicit_runs(self, id, low, high).unwrap_or_default()
                    }
                    ObjectKind::Polygon { vertices } => vertices
                        .iter()
                        .chain(vertices.first())
                        .map(|v| positions.get(v).copied())
                        .collect::<Option<Vec<Vec2>>>()
                        .into_iter()
                        .collect(),
                    _ => Vec::new(),
                }
            };
            if runs.is_empty() {
                continue;
            }
            let mut flat = Vec::new();
            for run in runs {
                if !flat.is_empty() {
                    flat.extend([f64::NAN, f64::NAN]);
                }
                flat.extend(run.iter().flat_map(|p| [p.x, p.y]));
            }
            out.push((id, flat));
        }
        out
    }

    /// The insides of the polygons and sectors as triangles `[x0, y0, x1, y1, x2, y2, ...]`, so small that they stay
    /// triangles when they are moved: the outline has pieces no longer than `step` and is cut into `cells` each way.
    pub fn symmetry_fills(&self, step: f64, cells: usize) -> Vec<(ObjectId, Vec<f64>)> {
        let filled = |id: &ObjectId| {
            matches!(
                self.get(*id).map(|o| &o.kind),
                Some(ObjectKind::Polygon { .. } | ObjectKind::Sector { .. })
            )
        };
        let cells = cells.clamp(1, 32);
        self.symmetry_runs(step)
            .into_iter()
            .filter(|(id, run)| filled(id) && run.len() > 6 && run.iter().all(|v| v.is_finite()))
            .map(|(id, run)| {
                let ring: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
                let (mut lo, mut hi) = (ring[0], ring[0]);
                for p in &ring {
                    lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                    hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
                }
                let size = (hi - lo) * (1.0 / cells as f64);
                let mut out = Vec::new();
                for j in 0..cells {
                    let y = lo.y + size.y * j as f64;
                    let row = between(&ring, |p| p.y, y, y + size.y);
                    for i in 0..cells {
                        let x = lo.x + size.x * i as f64;
                        let cell = between(&row, |p| p.x, x, x + size.x);
                        for k in 2..cell.len() {
                            for p in [cell[0], cell[k - 1], cell[k]] {
                                out.extend([p.x, p.y]);
                            }
                        }
                    }
                }
                (id, out)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::GeometryConfig;

    fn group(p: u8, q: u8) -> Kaleidoscope {
        Kaleidoscope::new(SymmetryConfig {
            p,
            q,
            turns: false,
            plain: false,
        })
    }

    /// Every element that moves the middle of the tile no farther than `reach`.
    fn within(g: Kaleidoscope, reach: f64) -> Vec<(Deck, Deck)> {
        let mut out = Vec::new();
        g.walk(|h, back, away, _| {
            let inside = away <= reach;
            if inside {
                out.push((h, back));
            }
            inside
        });
        out
    }

    #[test]
    fn the_sphere_has_as_many_symmetries_as_its_solid() {
        for (p, q, n) in [(3, 3, 24), (3, 4, 48), (4, 3, 48), (3, 5, 120), (5, 3, 120)] {
            assert_eq!(within(group(p, q), 10.0).len(), n, "{{{p}, {q}}}");
        }
    }

    #[test]
    fn the_two_numbers_choose_the_plane() {
        let sign = |p, q| {
            SymmetryConfig {
                p,
                q,
                turns: false,
                plain: false,
            }
            .curvature()
        };
        assert_eq!([sign(3, 5), sign(5, 3)], [1, 1]);
        assert_eq!([sign(4, 4), sign(3, 6), sign(6, 3)], [0, 0, 0]);
        assert_eq!([sign(7, 3), sign(3, 7), sign(5, 4), sign(12, 12)], [-1; 4]);
    }

    #[test]
    fn every_tile_is_listed_once_and_the_mirrors_generate_nothing_else() {
        for (p, q, reach) in [
            (3, 5, 10.0),
            (4, 4, 9.0),
            (6, 3, 9.0),
            (7, 3, 3.0),
            (3, 7, 3.0),
            (5, 4, 3.5),
            (12, 12, 5.5),
        ] {
            let g = group(p, q);
            let all = within(g, reach);
            let places: Vec<Row> = all.iter().map(|(h, _)| h.apply(g.middle)).collect();
            for (i, a) in places.iter().enumerate() {
                for b in &places[..i] {
                    assert!(g.distance(*a, *b) > 0.02, "{{{p}, {q}}} lists a tile twice");
                }
            }
            // The neighbours of a tile are in the list, or too far away.
            for (h, back) in &all {
                for flip in g.flips {
                    let at = h.then(flip).apply(g.middle);
                    assert!(
                        g.distance(at, g.middle) > reach - 1e-9
                            || places.iter().any(|b| g.distance(at, *b) < 1e-3),
                        "{{{p}, {q}}} misses a tile"
                    );
                }
                let one = h.then(*back);
                for (row, plain) in one.0.iter().zip(Deck::IDENTITY.0) {
                    for (a, b) in row.iter().zip(plain) {
                        assert!((a - b).abs() < 1e-6);
                    }
                }
            }
            if g.k < 0.0 {
                // As many as the area has room for: a tile has π (1/2 - 1/p - 1/q).
                let tile = PI * (0.5 - 1.0 / f64::from(p) - 1.0 / f64::from(q));
                let room = 2.0 * PI * (f64::cosh(reach) - 1.0) / tile;
                let n = all.len() as f64;
                assert!((n / room - 1.0).abs() < 0.2, "{{{p}, {q}}}: {n} of {room}");
            }
        }
    }

    #[test]
    fn a_point_is_folded_into_the_first_tile_and_back() {
        for (p, q) in [(3, 5), (4, 4), (7, 3), (12, 3)] {
            let g = group(p, q);
            for at in [
                Vec2::new(0.31, -0.44),
                Vec2::new(-0.7, 0.2),
                Vec2::new(0.05, 0.93),
            ] {
                let (deck, back, _, home) = g.fold(at).unwrap();
                assert!(g.moved(deck, home).distance(at) < 1e-9);
                assert!(g.moved(back, at).distance(home) < 1e-9);
                let (x, _) = g.lift(home);
                assert!(g.walls.iter().all(|w| dot(*w, x) >= 0.0));
                // A pointer there may mean any of the places its tile comes from.
                let sources = g.sources(at, 2.0);
                assert!(sources.len() > 3);
                for (place, ratio, deck) in sources {
                    assert!(g.moved(deck, at).distance(place) < 1e-7 * (1.0 + place.length()));
                    assert!(ratio > 0.0);
                }
            }
        }
        assert!(group(7, 3).fold(Vec2::new(1.0, 0.0)).is_none());
    }

    #[test]
    fn copies_keep_every_distance() {
        for (p, q) in [(3, 4), (4, 4), (7, 3)] {
            let g = group(p, q);
            let place = |v: Vec2| {
                let (x, size) = g.lift(v);
                x.map(|v| v / size)
            };
            let (a, b) = (Vec2::new(0.2, 0.1), Vec2::new(-0.3, 0.45));
            let plain = g.distance(place(a), place(b));
            for (h, _) in within(g, 3.0) {
                let moved = g.distance(place(g.moved(h, a)), place(g.moved(h, b)));
                assert!(
                    (moved - plain).abs() < 1e-6,
                    "{{{p}, {q}}}: {moved} for {plain}"
                );
            }
        }
    }

    fn document(p: u8, q: u8) -> Construction {
        let config = SymmetryConfig {
            p,
            q,
            turns: false,
            plain: false,
        };
        let mut c = Construction::new();
        let far = if config.curvature() == 0 { 1.0 } else { 0.1 };
        let a = c.add_point(Vec2::new(1.2 * far, 0.3 * far)).unwrap();
        let b = c.add_point(Vec2::new(0.4 * far, 0.2 * far)).unwrap();
        let d = c.add_point(Vec2::new(0.9 * far, 0.7 * far)).unwrap();
        c.add_segment(a, b).unwrap();
        c.add_polygon(&[a, b, d]).unwrap();
        c.add_circle(a, b).unwrap();
        c.geometry = GeometryConfig {
            family: config.family(),
            model: config.family().default_model(),
            symmetry: Some(config),
            ..GeometryConfig::default()
        };
        c.validate().unwrap();
        c.opened().unwrap()
    }

    #[test]
    fn a_copy_leads_back_to_the_figure() {
        for (p, q) in [(3, 5), (4, 4), (7, 3)] {
            let c = document(p, q);
            let group = c.kaleidoscope().unwrap();
            let a = c.positions()[&ObjectId(1)];
            let corner = Vec2::new(0.9, 0.9);
            let (_, copies) =
                c.symmetry_copies(ViewMap::PLAIN, corner * -1.0, corner, 300.0, 5.0, 500);
            assert!(copies.len() > 5, "{{{p}, {q}}} has {} copies", copies.len());
            for copy in copies.iter().take(40) {
                let there = group.moved(copy.deck, a);
                let found = c.symmetry_sources(there);
                let back = found
                    .iter()
                    .find(|(place, _, _)| place.distance(a) < 1e-6)
                    .expect("the copied point is found");
                // Whatever is under the pointer keeps being so while it is dragged.
                let moved = there + Vec2::new(1e-4, -1e-4);
                let to = group.moved(back.2, moved);
                assert!(group.moved(copy.deck, to).distance(moved) < 1e-6);
                let (id, deck) = c.symmetry_point(there, 1e-4).expect("the point is found");
                assert!(group.moved(deck, there).distance(c.positions()[&id]) < 1e-3);
            }
        }
    }

    #[test]
    fn a_kaleidoscope_is_saved_and_needs_its_own_plane() {
        let c = document(7, 3);
        let read = Construction::from_json(&c.to_json().unwrap())
            .unwrap()
            .opened()
            .unwrap();
        assert_eq!(read.geometry, c.geometry);
        assert!(c.geometry.symmetry.is_some());
        // Bent the other way there is no such tiling, and a file that says so is refused.
        assert!(c.bent(0.5, false).unwrap().geometry.symmetry.is_none());
        assert!(c.bent(-0.5, false).unwrap().geometry.symmetry.is_some());
        let wrong = c.to_json().unwrap().replace("\"p\": 7", "\"p\": 4");
        assert_ne!(wrong, c.to_json().unwrap());
        assert!(Construction::from_json(&wrong.replace("\"q\": 3", "\"q\": 4")).is_err());
    }

    #[test]
    fn exports_and_space_show_the_copies() {
        for (p, q) in [(3, 5), (4, 4), (7, 3)] {
            let c = document(p, q);
            let mut plain = c.clone();
            plain.geometry.symmetry = None;
            let (with, without) = (
                crate::export::build_scene(&c).unwrap(),
                crate::export::build_scene(&plain).unwrap(),
            );
            assert!(with.paths.len() > without.paths.len() + 20, "{{{p}, {q}}}");
            assert!(with.points.len() > without.points.len(), "{{{p}, {q}}}");
            assert_eq!(c.export_leaves_copies_out(), (p, q) == (7, 3));
            // What is drawn without a graphics card has the same copies, no more than it is told.
            let frame = (with.min, with.max);
            let lines = c.symmetry_lines(c.view_map(), frame, 100.0, 20, f64::MAX);
            let runs = |id| {
                let run = lines.iter().find(|(of, _)| *of == ObjectId(id));
                run.unwrap().1.chunks(2).filter(|p| p[0].is_nan()).count()
            };
            assert!((10..=20).contains(&runs(1)), "{{{p}, {q}}}: {}", runs(1));
            assert!(runs(0) > 5);
            assert_eq!(with.texts, without.texts);
            let disk = crate::Surface::Disk;
            let items = c.space_copies(Lift::between(disk, disk, 1.0), f64::MAX);
            assert_eq!(items.is_empty(), (p, q) == (4, 4));
            if (p, q) == (3, 5) {
                // All 119 other copies of a point lie on the sphere, as large as the point itself.
                let points: Vec<_> = items.iter().filter(|i| i.points).collect();
                assert_eq!(points.len(), 3);
                assert!(points
                    .iter()
                    .all(|i| i.places.len() == 119 && i.size == 1.0));
                let mut places = items.iter().flat_map(|i| &i.places);
                assert!(places.all(|(p, _)| (p.length() - 1.0).abs() < 1e-9));
            }
        }
    }

    #[test]
    fn the_insides_are_cut_into_triangles_of_the_same_area() {
        let c = document(4, 4);
        let [(_, fill)] = &c.symmetry_fills(1.0, 5)[..] else {
            panic!("one polygon");
        };
        let area: f64 = fill
            .as_chunks::<6>()
            .0
            .iter()
            .map(|t| 0.5 * ((t[2] - t[0]) * (t[5] - t[1]) - (t[4] - t[0]) * (t[3] - t[1])).abs())
            .sum();
        let whole: f64 = 0.5 * ((0.4 - 1.2) * (0.7 - 0.3) - (0.9 - 1.2) * (0.2 - 0.3_f64)).abs();
        assert!((area - whole).abs() < 1e-9, "{area} {whole}");
    }
}
