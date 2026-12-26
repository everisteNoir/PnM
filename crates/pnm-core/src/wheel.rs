//! The potter's wheel: a surface made by turning an outline about an axis, the outline shaped by hand.
//!
//! The outline is a smooth curve through its nodes, `(r, z)` for the distance from the axis and the height. It leaves the
//! axis at right angles, so the middle is round and no tip, and after the last node it goes on straight, as a cone. What
//! is kept of it is its tilt `θ` over its length `s`, so that it can be unrolled: with a tilt of `size · θ` it goes from the
//! flat plane, where `r = s`, to the surface.
//!
//! On the chart that keeps angles the circle at `s` has the radius `ρ` with `d ln ρ = ds / r`, and as large a scale in the
//! middle as the surface has. The factor is `λ = r / ρ`, and the curvature is `−(d²r/ds²) / r`.

use crate::geometry::Corners;
use crate::shape::{Handle, HandleKind};
use crate::Vec2;
use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

/// How many nodes an outline has, the one on the axis among them.
pub const LEAST_NODES: usize = 3;
pub const MOST_NODES: usize = 8;
/// How far from the axis a node may be, and how far above and below the middle of the picture.
const WIDEST: f64 = 6.0;
const HIGHEST: f64 = 4.0;
/// The least distance of an outline from the axis, once it has left it, and between two of its nodes.
const THINNEST: f64 = 0.2;
const NEAREST: f64 = 0.4;
/// The most an outline may lean back over the axis, and the least it must open at its end.
const STEEPEST: f64 = 0.85 * PI;
const LEAST_OPEN: f64 = 0.15;
/// Pieces between two nodes.
const PIECES: usize = 24;
/// Places and weights of Gauss's rule of five points on `[0, 1]`.
const GAUSS: [(f64, f64); 5] = [
    (0.046_910_077_030_668_0, 0.118_463_442_528_094_54),
    (0.230_765_344_947_158_45, 0.239_314_335_249_683_24),
    (0.5, 0.284_444_444_444_444_44),
    (0.769_234_655_052_841_6, 0.239_314_335_249_683_24),
    (0.953_089_922_969_332, 0.118_463_442_528_094_54),
];

/// The outlines to begin with: their names and their nodes.
const OUTLINES: [(&str, &[(f64, f64)]); 5] = [
    ("cone", &[(0.0, 2.2), (1.0, 1.5), (2.2, -0.2), (3.4, -1.9)]),
    (
        "bowl",
        &[(0.0, -1.8), (1.0, -1.45), (2.0, -0.4), (3.0, 1.35)],
    ),
    (
        "bell",
        &[(0.0, 2.2), (1.1, 1.7), (1.5, 0.2), (1.9, -1.2), (3.2, -2.1)],
    ),
    (
        "vase",
        &[
            (0.0, -2.0),
            (1.9, -1.6),
            (2.5, -0.2),
            (1.3, 1.1),
            (2.1, 2.2),
        ],
    ),
    (
        "horn",
        &[
            (0.0, -2.9),
            (0.5, -2.5),
            (0.7, -1.2),
            (1.1, 0.4),
            (2.0, 1.7),
            (3.8, 2.5),
        ],
    ),
];

/// One of the outlines to begin with.
pub fn outline(name: &str) -> Option<Corners> {
    let (_, nodes) = OUTLINES.iter().find(|(n, _)| *n == name)?;
    Corners::new(
        &nodes
            .iter()
            .map(|(r, z)| Vec2::new(*r, *z))
            .collect::<Vec<_>>(),
    )
}

/// The name of an outline to begin with, when it is one.
pub(crate) fn named(outline: &Corners) -> Option<&'static str> {
    let names = OUTLINES.iter().map(|(name, _)| *name);
    names
        .into_iter()
        .find(|name| self::outline(name).as_ref() == Some(outline))
}

/// The outline at one place.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Spot {
    /// The length from the axis, the distance from it and the height.
    pub s: f64,
    pub r: f64,
    pub z: f64,
    /// The radius on the chart.
    pub rho: f64,
    /// The tilt, and how fast it changes with the length.
    pub tilt: f64,
    pub bend: f64,
}

/// The factor of the chart between two spots, as a polynomial: lines ask for it at so many places that what a spot takes to be
/// worked out is too much.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    /// The radius on the chart at which it begins, and `1` over its width.
    from: f64,
    over: f64,
    /// By the powers of the part of the way. The first piece goes by the even ones, from the square on.
    parts: [f64; 6],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wheel {
    spots: Vec<Spot>,
    /// The factor from each spot to the next.
    pieces: Vec<Piece>,
    /// The length of the outline at each node.
    nodes: Vec<f64>,
    /// At each spot, the length over which the surface goes on as it is there.
    even: Vec<f64>,
    /// The strongest curvature, whichever way it is bent.
    pub strongest: f64,
    /// The radii on the chart of the circles round its necks, the shortest lines round the axis there.
    pub necks: Vec<f64>,
    /// Lines up to this length are the shortest between their ends.
    pub alone: f64,
    /// How far from the middle of the picture the outline goes, up to its last node.
    pub extent: f64,
}

/// An outline and how far it is turned up, with its surface when there is one.
type Kept = (Corners, f64, Option<Rc<Wheel>>);

thread_local! {
    /// The surface that was asked for last: a figure asks for the same one again and again.
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// The cubic through values at even or uneven places whose second derivatives are given back: 0 at the end, and at the
/// start 0 too or, with `level`, so that the curve starts level.
fn spline(u: &[f64], y: &[f64], level: bool) -> Vec<f64> {
    let n = u.len();
    let (mut over, mut right) = (vec![0.0; n], vec![0.0; n]);
    if level {
        let h = u[1] - u[0];
        (over[0], right[0]) = (0.5, 3.0 * (y[1] - y[0]) / (h * h));
    }
    for i in 1..n - 1 {
        let (h, g) = (u[i] - u[i - 1], u[i + 1] - u[i]);
        let below = 2.0 * (h + g) - h * over[i - 1];
        over[i] = g / below;
        let jump = 6.0 * ((y[i + 1] - y[i]) / g - (y[i] - y[i - 1]) / h);
        right[i] = (jump - h * right[i - 1]) / below;
    }
    let mut out = vec![0.0; n];
    for i in (0..n - 1).rev() {
        out[i] = right[i] - over[i] * out[i + 1];
    }
    out
}

/// The polynomial over a gap of the width `h` that has a value and its first two derivatives at both ends, by the powers of the
/// part of the way.
fn joining(a: [f64; 3], b: [f64; 3], h: f64) -> [f64; 6] {
    let (a1, a2, b1, b2) = (a[1] * h, a[2] * h * h, b[1] * h, b[2] * h * h);
    let d = b[0] - a[0] - a1 - 0.5 * a2;
    let e = b1 - a1 - a2;
    let f = b2 - a2;
    let c3 = 10.0 * d - 4.0 * e + 0.5 * f;
    let c4 = -15.0 * d + 7.0 * e - f;
    let c5 = 6.0 * d - 3.0 * e + 0.5 * f;
    [a[0], a1, 0.5 * a2, c3, c4, c5]
}

/// Its value at `t` of the way.
fn between(a: [f64; 3], b: [f64; 3], h: f64, t: f64) -> f64 {
    let c = joining(a, b, h);
    c.iter().rev().fold(0.0, |sum, part| sum * t + part)
}

impl Piece {
    /// The factor on the way from one spot to the next.
    fn new(a: &Spot, b: &Spot) -> Self {
        let h = b.rho - a.rho;
        let parts = if a.rho > 0.0 {
            joining(a.stretch(), b.stretch(), h)
        } else {
            // About the axis it is a function of the square of the distance.
            let [value, first, second] = b.stretch();
            let rise = value - 1.0;
            let slope = 0.5 * first * h;
            let turn = 0.25 * second * h * h - 0.5 * slope;
            let sixth = 0.5 * turn - slope + rise;
            let fourth = slope - rise - 2.0 * sixth;
            [rise - fourth - sixth, fourth, sixth, 0.0, 0.0, 0.0]
        };
        Self {
            from: a.rho,
            over: 1.0 / h,
            parts,
        }
    }
}

impl Wheel {
    /// The surface of an outline, unrolled to the part `size` of its tilt. `None` when there is no such surface.
    pub(crate) fn new(nodes: &[Vec2], size: f64) -> Option<Self> {
        let fits = |p: &Vec2| p.is_valid() && p.x <= WIDEST && p.y.abs() <= HIGHEST;
        if !(LEAST_NODES..=MOST_NODES).contains(&nodes.len())
            || !(0.0..=1.0).contains(&size)
            || nodes[0].x != 0.0
            || !nodes.iter().all(fits)
            || !nodes[1..].iter().all(|p| p.x >= THINNEST)
            || nodes.windows(2).any(|w| w[0].distance(w[1]) < NEAREST)
        {
            return None;
        }
        let whole = Self::unrolled(nodes, 1.0)?;
        if size == 1.0 {
            return Some(whole);
        }
        Self::unrolled(nodes, size)
    }

    fn unrolled(nodes: &[Vec2], size: f64) -> Option<Self> {
        let mut u = vec![0.0];
        for w in nodes.windows(2) {
            u.push(u[u.len() - 1] + w[0].distance(w[1]));
        }
        let (x, y): (Vec<f64>, Vec<f64>) = nodes.iter().map(|p| (p.x, p.y)).unzip();
        let (xx, yy) = (spline(&u, &x, false), spline(&u, &y, true));
        // The first two derivatives of one of them at `t` of the way over a gap.
        let slopes = |v: &[f64], vv: &[f64], i: usize, t: f64| {
            let h = u[i + 1] - u[i];
            let first = (v[i + 1] - v[i]) / h
                + h / 6.0
                    * ((3.0 * t * t - 1.0) * vv[i + 1] - (3.0 * (1.0 - t).powi(2) - 1.0) * vv[i]);
            (first, vv[i] + (vv[i + 1] - vv[i]) * t)
        };
        let mut spots = vec![Spot {
            z: y[0] * size,
            ..Spot::default()
        }];
        let mut at_nodes = vec![0.0];
        let mut tilt = 0.0;
        for i in 0..nodes.len() - 1 {
            for k in 0..PIECES {
                let part = |t: f64| (k as f64 + t) / PIECES as f64;
                let long: f64 = GAUSS
                    .iter()
                    .map(|(t, w)| {
                        let t = part(*t);
                        w * slopes(&x, &xx, i, t).0.hypot(slopes(&y, &yy, i, t).0)
                    })
                    .sum::<f64>()
                    * (u[i + 1] - u[i])
                    / PIECES as f64;
                let ends = [0.0, 1.0].map(|t| {
                    let ((a, aa), (b, bb)) =
                        (slopes(&x, &xx, i, part(t)), slopes(&y, &yy, i, part(t)));
                    (b.atan2(a), (a * bb - b * aa) / a.hypot(b).powi(3))
                });
                // The tilt goes on without a jump of a whole turn.
                let from = tilt;
                tilt += (ends[1].0 - ends[0].0 + PI).rem_euclid(2.0 * PI) - PI;
                if !(long > 0.0 && tilt.abs() <= STEEPEST) {
                    return None;
                }
                if spots.len() == 1 {
                    spots[0].bend = ends[0].1 * size;
                }
                let last = spots[spots.len() - 1];
                let next =
                    last.after(long, [from, ends[0].1, tilt, ends[1].1].map(|v| v * size))?;
                spots.push(next);
            }
            at_nodes.push(spots[spots.len() - 1].s);
        }
        if tilt.cos() < LEAST_OPEN {
            return None;
        }
        // How fast the surface turns, along the outline or round the axis, and how far off it turns faster.
        let mut even: Vec<f64> = spots
            .iter()
            .map(|p| {
                1.0 / p.bend.hypot(if p.r > 0.0 {
                    p.tilt.sin() / p.r
                } else {
                    p.bend
                })
            })
            .collect();
        for i in 1..even.len() {
            even[i] = even[i].min(even[i - 1] + 0.5 * (spots[i].s - spots[i - 1].s));
        }
        for i in (1..even.len()).rev() {
            even[i - 1] = even[i - 1].min(even[i] + 0.5 * (spots[i].s - spots[i - 1].s));
        }
        let mut out = Self {
            pieces: spots.windows(2).map(|w| Piece::new(&w[0], &w[1])).collect(),
            spots,
            nodes: at_nodes,
            even,
            strongest: 0.0,
            necks: Vec::new(),
            alone: f64::INFINITY,
            extent: 0.0,
        };
        let necks = out.necks();
        // Two lines between the same ends hold a hump between them, or a neck. A hump that turns them back to one another
        // holds as much curvature as half a ball, and so has no shorter edge than it.
        let most = out.spots.iter().map(Spot::curvature).fold(0.0, f64::max);
        out.alone = 0.5 * 3f64.sqrt() * PI / most.sqrt();
        for neck in &necks {
            out.alone = out.alone.min(PI * neck.r);
        }
        out.necks = necks.iter().map(|spot| spot.rho).collect();
        let strengths = out.spots.iter().map(|p| p.curvature().abs());
        out.strongest = strengths.fold(0.0, f64::max);
        let far = out.spots.iter().map(|p| p.r.hypot(p.z));
        out.extent = far.fold(0.0, f64::max);
        Some(out)
    }

    /// The surface of an outline a document has, kept for the next time.
    pub(crate) fn of(outline: &Corners, size: f64) -> Option<Rc<Self>> {
        KEPT.with_borrow_mut(|kept| match kept {
            Some((o, s, wheel)) if o == outline && *s == size => wheel.clone(),
            _ => {
                let wheel = Self::new(outline.as_slice(), size).map(Rc::new);
                *kept = Some((*outline, size, wheel.clone()));
                wheel
            }
        })
    }

    /// The outline above the circle of the chart with the radius `rho`.
    pub(crate) fn at(&self, rho: f64) -> Spot {
        let last = &self.spots[self.spots.len() - 1];
        if rho >= last.rho {
            let (sin, cos) = last.tilt.sin_cos();
            let r = last.r * (rho / last.rho).powf(cos);
            let on = (r - last.r) / cos;
            return Spot {
                s: last.s + on,
                r,
                z: last.z + sin * on,
                rho,
                tilt: last.tilt,
                bend: 0.0,
            };
        }
        let i = self.spots.partition_point(|spot| spot.rho <= rho).max(1);
        let (a, b) = (&self.spots[i - 1], &self.spots[i]);
        let h = b.rho - a.rho;
        let s = between(a.length(), b.length(), h, (rho - a.rho) / h);
        let mut spot = Self::along(a, b, s);
        spot.rho = rho;
        spot
    }

    /// The outline at a length from the axis.
    pub(crate) fn at_length(&self, s: f64) -> Spot {
        let last = &self.spots[self.spots.len() - 1];
        if s >= last.s {
            let (sin, cos) = last.tilt.sin_cos();
            let r = last.r + (s - last.s) * cos;
            return Spot {
                s,
                r,
                z: last.z + (s - last.s) * sin,
                rho: last.rho * (r / last.r).powf(1.0 / cos),
                tilt: last.tilt,
                bend: 0.0,
            };
        }
        let i = self.spots.partition_point(|spot| spot.s <= s).max(1);
        Self::along(&self.spots[i - 1], &self.spots[i], s)
    }

    fn along(a: &Spot, b: &Spot, s: f64) -> Spot {
        let h = b.s - a.s;
        let t = (s - a.s) / h;
        let (tilt, bend) = a.tilted(b, t);
        let part = |of: &dyn Fn(&Spot) -> [f64; 3]| between(of(a), of(b), h, t);
        Spot {
            s,
            r: part(&|p| [p.r, p.tilt.cos(), -p.tilt.sin() * p.bend]),
            z: part(&|p| [p.z, p.tilt.sin(), p.tilt.cos() * p.bend]),
            rho: part(&|p| {
                if p.s == 0.0 {
                    return [0.0, 1.0, 0.0];
                }
                [p.rho, p.rho / p.r, p.rho * p.open() / (p.r * p.r)]
            }),
            tilt,
            bend,
        }
    }

    /// The piece of the factor at `rho` with the part of the way over it; `None` on the cone beyond the last node.
    fn piece(&self, rho: f64) -> Option<(usize, f64)> {
        if rho >= self.spots[self.spots.len() - 1].rho {
            return None;
        }
        let i = self.pieces.partition_point(|piece| piece.from <= rho);
        let i = i.max(1) - 1;
        let piece = &self.pieces[i];
        Some((i, (rho - piece.from) * piece.over))
    }

    /// The factor of the chart at `rho`.
    pub(crate) fn factor(&self, rho: f64) -> f64 {
        match self.piece(rho) {
            Some((0, t)) => {
                let ([a, b, c, ..], q) = (self.pieces[0].parts, t * t);
                1.0 + q * (a + q * (b + q * c))
            }
            Some((i, t)) => {
                let [a, b, c, d, e, f] = self.pieces[i].parts;
                a + t * (b + t * (c + t * (d + t * (e + t * f))))
            }
            None => {
                let last = &self.spots[self.spots.len() - 1];
                last.factor() * (rho / last.rho).powf(-last.open())
            }
        }
    }

    /// The factor `λ` of the chart with `λ'/ρ` and `(λ'' − λ'/ρ)/ρ²`, which make its second derivatives.
    pub(crate) fn jet(&self, rho: f64) -> [f64; 3] {
        match self.piece(rho) {
            Some((0, t)) => {
                let Piece { over, parts, .. } = &self.pieces[0];
                let ([a, b, c, ..], q, w) = (parts, t * t, over * over);
                [
                    1.0 + q * (a + q * (b + q * c)),
                    2.0 * w * (a + q * (2.0 * b + q * 3.0 * c)),
                    8.0 * w * w * (b + q * 3.0 * c),
                ]
            }
            Some((i, t)) => {
                let Piece { over, parts, .. } = &self.pieces[i];
                let [a, b, c, d, e, f] = parts;
                let slope = b + t * (2.0 * c + t * (3.0 * d + t * (4.0 * e + t * 5.0 * f)));
                let bend = 2.0 * c + t * (6.0 * d + t * (12.0 * e + t * 20.0 * f));
                let first = slope * over / rho;
                [
                    a + t * (b + t * (c + t * (d + t * (e + t * f)))),
                    first,
                    (bend * over * over - first) / (rho * rho),
                ]
            }
            None => {
                let (value, power) = (self.factor(rho), -self.spots[self.spots.len() - 1].open());
                let first = value * power / (rho * rho);
                [value, first, first * (power - 2.0) / (rho * rho)]
            }
        }
    }

    /// The length on the chart at `rho` over which the surface goes on as it is there; infinite on the flat plane.
    pub(crate) fn scale(&self, rho: f64) -> f64 {
        let even = &self.even;
        let factor = self.factor(rho);
        match self.piece(rho) {
            _ if even[0].is_infinite() => f64::INFINITY,
            Some((i, t)) => (even[i] + (even[i + 1] - even[i]) * t) / factor,
            None => {
                let last = &self.spots[self.spots.len() - 1];
                let on = (rho * factor - last.r) / last.tilt.cos();
                (even[even.len() - 1] + 0.5 * on) / factor
            }
        }
    }

    /// The length at which the cone beyond the last node is as far as `far` from the middle of the picture.
    pub(crate) fn out_to(&self, far: f64) -> f64 {
        let last = &self.spots[self.spots.len() - 1];
        let along = last.r * last.tilt.cos() + last.z * last.tilt.sin();
        let short = last.r * last.r + last.z * last.z - far * far;
        last.s + (along * along - short).max(0.0).sqrt() - along
    }

    /// Where the outline has come nearest to the axis and leaves it again.
    fn necks(&self) -> Vec<Spot> {
        self.spots
            .windows(2)
            .filter(|w| w[0].tilt.cos() <= 0.0 && w[1].tilt.cos() > 0.0)
            .map(|w| {
                let (mut lo, mut hi) = (w[0].s, w[1].s);
                for _ in 0..50 {
                    let middle = 0.5 * (lo + hi);
                    if self.at_length(middle).tilt.cos() > 0.0 {
                        hi = middle;
                    } else {
                        lo = middle;
                    }
                }
                self.at_length(hi)
            })
            .collect()
    }
}

/// The places between two nodes where there is room for another, each with the index it would have.
fn sides(outline: &Corners) -> Vec<(usize, Vec2)> {
    let nodes = outline.as_slice();
    let Some(wheel) = Wheel::of(outline, 1.0) else {
        return Vec::new();
    };
    (1..nodes.len())
        .filter_map(|i| {
            let spot = wheel.at_length(0.5 * (wheel.nodes[i - 1] + wheel.nodes[i]));
            let at = Vec2::new(spot.r, spot.z);
            let mut with = nodes.to_vec();
            with.insert(i, at);
            Wheel::new(&with, 1.0).map(|_| (i, at))
        })
        .collect()
}

/// Where an outline can be taken hold of, as `(r, z)`: at its nodes, and between them.
pub(crate) fn handles(outline: &Corners) -> Vec<Handle> {
    let corners = outline
        .as_slice()
        .iter()
        .map(|at| (*at, HandleKind::Corner));
    let sides = sides(outline).into_iter();
    corners
        .chain(sides.map(|(_, at)| (at, HandleKind::Side)))
        .map(|(at, kind)| Handle { at, kind })
        .collect()
}

/// The outline with its handle `index` dragged to `to`, and where the handle is then. It stops where there would be no
/// surface. A node that comes to one of its neighbours is gone; the one on the axis stays there.
pub(crate) fn dragged(outline: &Corners, index: usize, to: Vec2) -> Option<(Corners, Vec2)> {
    let mut nodes = outline.as_slice().to_vec();
    let (i, from) = if index < nodes.len() {
        (index, nodes[index])
    } else {
        let side = *sides(outline).get(index - nodes.len())?;
        nodes.insert(side.0, side.1);
        side
    };
    let to = Vec2::new(if i == 0 { 0.0 } else { to.x }, to.y);
    let beside = [i.checked_sub(1), Some(i + 1)];
    let met = beside
        .into_iter()
        .flatten()
        .filter_map(|k| nodes.get(k).copied())
        .find(|p| p.distance(to) < NEAREST);
    if let Some(met) = met.filter(|_| i > 0 && nodes.len() > LEAST_NODES) {
        let mut fewer = nodes.clone();
        fewer.remove(i);
        if Wheel::new(&fewer, 1.0).is_some() {
            return Some((Corners::new(&fewer)?, met));
        }
    }
    let mut stands = |at: Vec2| {
        nodes[i] = at;
        Wheel::new(&nodes, 1.0).is_some()
    };
    // As far as it goes on the straight way there.
    let mut at = from;
    let mut goes = |at: &mut Vec2, to: Vec2| {
        let (start, mut part) = (*at, 1.0);
        let way = to - start;
        if stands(to) {
            *at = to;
            return;
        }
        for _ in 0..8 {
            part *= 0.5;
            if stands(*at + way * part) {
                *at = *at + way * part;
            }
        }
    };
    goes(&mut at, to);
    // Then along the limit it has come to.
    if at != to {
        let (across, up) = (Vec2::new(to.x, at.y), Vec2::new(at.x, to.y));
        goes(&mut at, across);
        goes(&mut at, up);
    }
    nodes[i] = at;
    Some((Corners::new(&nodes)?, at))
}

impl Spot {
    /// `1 − dr/ds`, exact also where the outline is nearly level.
    fn open(&self) -> f64 {
        2.0 * (0.5 * self.tilt).sin().powi(2)
    }

    /// The length with its derivatives by the radius on the chart.
    fn length(&self) -> [f64; 3] {
        if self.s == 0.0 {
            return [0.0, 1.0, 0.0];
        }
        let scale = self.r / self.rho;
        [self.s, scale, -scale * self.open() / self.rho]
    }

    fn curvature(&self) -> f64 {
        self.bend
            * if self.r > 0.0 {
                self.tilt.sin() / self.r
            } else {
                self.bend
            }
    }

    /// The factor of the chart.
    pub(crate) fn factor(&self) -> f64 {
        if self.rho > 0.0 {
            self.r / self.rho
        } else {
            1.0
        }
    }

    /// The factor with its first two derivatives by the radius on the chart, off the axis.
    fn stretch(&self) -> [f64; 3] {
        let (value, open) = (self.factor(), self.open());
        let turn = self.tilt.sin() * self.bend * self.r;
        let second = value * (open + open * open) - value * turn;
        [
            value,
            -value * open / self.rho,
            second / (self.rho * self.rho),
        ]
    }

    /// The tilt and its change `t` of the way from here to the next spot.
    fn tilted(&self, next: &Self, t: f64) -> (f64, f64) {
        let h = next.s - self.s;
        let (a, b) = (self.bend * h, next.bend * h);
        let d = next.tilt - self.tilt;
        let (c2, c3) = (3.0 * d - 2.0 * a - b, a + b - 2.0 * d);
        (
            self.tilt + t * (a + t * (c2 + t * c3)),
            (a + t * (2.0 * c2 + t * 3.0 * c3)) / h,
        )
    }

    /// The spot `long` further on, with the tilts and their changes at both ends. `None` when it comes too near the axis.
    fn after(&self, long: f64, [from, bend, to, end]: [f64; 4]) -> Option<Self> {
        let a = Self {
            tilt: from,
            bend,
            ..*self
        };
        let b = Self {
            s: a.s + long,
            tilt: to,
            bend: end,
            ..a
        };
        // `r` on the way, by Gauss's rule of the way up to there.
        let along = |t: f64, of: &dyn Fn(f64) -> f64| -> f64 {
            let parts = GAUSS.iter().map(|(p, w)| w * of(a.tilted(&b, p * t).0));
            parts.sum::<f64>() * t * long
        };
        let r = |t: f64| a.r + along(t, &f64::cos);
        // `ln ρ − ln s`, which is smooth on the axis as well.
        let grown: f64 = GAUSS
            .iter()
            .map(|(t, w)| {
                let (r, s) = (r(*t), a.s + t * long);
                w * (s - r) / (r * s)
            })
            .sum::<f64>()
            * long;
        let before = if a.s > 0.0 { a.rho / a.s } else { 1.0 };
        let out = Self {
            r: r(1.0),
            z: a.z + along(1.0, &f64::sin),
            rho: b.s * before * grown.exp(),
            ..b
        };
        (out.r >= THINNEST.min(0.5 * out.s) && out.rho > a.rho && out.rho.is_finite())
            .then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn vase() -> Vec<Vec2> {
        vec![
            v(0.0, -2.8),
            v(2.0, -2.2),
            v(2.4, -0.4),
            v(1.0, 1.2),
            v(2.2, 2.8),
        ]
    }

    #[test]
    fn an_outline_goes_through_its_nodes_and_starts_level() {
        let nodes = vase();
        let wheel = Wheel::new(&nodes, 1.0).unwrap();
        for (s, node) in wheel.nodes.iter().zip(&nodes) {
            let spot = wheel.at_length(*s);
            assert!(
                v(spot.r, spot.z).distance(*node) < 1e-6,
                "{spot:?} {node:?}"
            );
        }
        let first = wheel.at_length(1e-4);
        assert!(first.tilt.abs() < 1e-3 && (first.r - 1e-4).abs() < 1e-9);
        let necks = wheel.necks();
        assert!(
            necks.len() == 1 && (0.9..=1.0).contains(&necks[0].r),
            "{necks:?}"
        );
    }

    #[test]
    fn without_a_tilt_it_is_the_plane() {
        let wheel = Wheel::new(&vase(), 0.0).unwrap();
        for k in 1..40 {
            let rho = 0.37 * f64::from(k);
            let spot = wheel.at(rho);
            assert!((spot.r - rho).abs() < 1e-10 && (spot.s - rho).abs() < 1e-10 && spot.z == 0.0);
            assert!((wheel.factor(rho) - 1.0).abs() < 1e-12 && wheel.jet(rho)[1].abs() < 1e-10);
        }
    }

    #[test]
    fn the_chart_keeps_angles_at_every_place() {
        for size in [0.3, 0.7, 1.0] {
            let wheel = Wheel::new(&vase(), size).unwrap();
            for k in 1..200 {
                let rho = 0.05 * f64::from(k);
                let h = 1e-5 * rho;
                let (a, spot, b) = (wheel.at(rho - h), wheel.at(rho), wheel.at(rho + h));
                // As much longer along the outline as round the axis, and as the outline tilts.
                let along = (b.s - a.s) / (2.0 * h);
                assert!(
                    (along / spot.factor() - 1.0).abs() < 1e-7,
                    "{rho} {along} {spot:?}"
                );
                let ways = (b.r - a.r) / (b.s - a.s);
                assert!((ways - spot.tilt.cos()).abs() < 1e-6, "{rho} {ways}");
                let up = (b.z - a.z) / (b.s - a.s);
                assert!((up - spot.tilt.sin()).abs() < 1e-6, "{rho} {up}");
                // The factor by its polynomials is that of the spot, and its derivatives are its own.
                let [value, first, second] = wheel.jet(rho);
                assert_eq!(value, wheel.factor(rho));
                let off = (value / spot.factor() - 1.0).abs();
                assert!(off < 1e-7, "{size} {rho} {off}");
                let change = (wheel.factor(b.rho) - wheel.factor(a.rho)) / (2.0 * h);
                assert!((change - first * rho).abs() < 1e-5, "{rho} {change}");
                let change =
                    (wheel.jet(b.rho)[1] * b.rho - wheel.jet(a.rho)[1] * a.rho) / (2.0 * h);
                let own = first + second * rho * rho;
                assert!((change - own).abs() < 1e-4, "{rho} {change} {own}");
            }
        }
    }

    #[test]
    fn a_ball_has_the_chart_of_the_sphere() {
        // Half a ball of radius 2 and more, whose chart is the stereographic one.
        let big = 2.2;
        let nodes: Vec<Vec2> = (0..8)
            .map(|k| {
                let turn = 0.2 * f64::from(k);
                v(big * turn.sin(), big * (1.0 - turn.cos()))
            })
            .collect();
        let wheel = Wheel::new(&nodes, 1.0).unwrap();
        for k in 1..10 {
            let turn = 0.12 * f64::from(k);
            let spot = wheel.at_length(big * turn);
            assert!((spot.r - big * turn.sin()).abs() < 2e-3, "{turn} {spot:?}");
            let rho = 2.0 * big * (0.5 * turn).tan();
            assert!(
                (spot.rho / rho - 1.0).abs() < 2e-3,
                "{turn} {} {rho}",
                spot.rho
            );
        }
    }

    #[test]
    fn an_outline_is_dragged_as_far_as_there_is_a_surface() {
        for (name, nodes) in OUTLINES {
            let began = outline(name).unwrap();
            assert!(Wheel::of(&began, 1.0).is_some(), "{name}");
            let count = handles(&began).len();
            assert!(count > nodes.len() + 1, "{name}");
            for index in 0..count {
                for k in 0..24 {
                    let turn = f64::from(k) * 0.7;
                    let from = handles(&began)[index].at;
                    let to = from + v(turn.cos(), turn.sin()) * (0.3 * f64::from(k));
                    let (after, at) = dragged(&began, index, to).unwrap();
                    assert!(Wheel::of(&after, 1.0).is_some(), "{name} {index} {to:?}");
                    let held = handles(&after).iter().any(|h| h.at == at);
                    assert!(held, "{name} {index} {to:?} {at:?}");
                }
            }
        }
        // A new node where a side is taken hold of, and it is gone when it is dropped on the next one.
        let bowl = outline("bowl").unwrap();
        let (more, at) = dragged(&bowl, 5, v(1.6, -0.6)).unwrap();
        assert_eq!((more.as_slice().len(), at), (5, v(1.6, -0.6)));
        let (fewer, at) = dragged(&more, 2, v(1.9, -0.5)).unwrap();
        assert_eq!((fewer, at), (bowl, v(2.0, -0.4)));
        // The one on the axis goes up and down.
        let (_, at) = dragged(&bowl, 0, v(0.5, -2.1)).unwrap();
        assert_eq!(at, v(0.0, -2.1));
    }

    #[test]
    fn what_is_no_surface_is_refused() {
        for nodes in [
            vec![v(0.0, 0.0), v(1.0, 0.0)],
            vec![v(0.5, 0.0), v(1.0, 0.0), v(2.0, 0.0)],
            vec![v(0.0, 0.0), v(1.0, 0.0), v(1.1, 0.1)],
            vec![v(0.0, 0.0), v(2.0, 1.0), v(0.05, 3.0), v(2.0, 5.0)],
            // It closes at the top.
            vec![v(0.0, 0.0), v(2.0, 1.0), v(2.0, 3.0), v(0.6, 4.0)],
            vec![v(0.0, 0.0), v(1.0, f64::NAN), v(3.0, 0.0)],
        ] {
            assert!(Wheel::new(&nodes, 1.0).is_none(), "{nodes:?}");
        }
    }
}
