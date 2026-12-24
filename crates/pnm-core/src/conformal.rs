//! A plane whose lengths are stretched by a factor `λ(x) > 0` from place to place: `ds = λ |dx|`.
//!
//! Angles are those of the drawing. A straight line is a path of stationary length, which is traced from a point
//! and a direction together with its Jacobi field: how far a neighbouring line has moved away. That field turns
//! "find the line from `a` to `b`" into Newton's method, and gives the length of a circle.
//!
//! The factors used here are `(1 + Σ mᵢ/rᵢ)²`, the optical metric of black holes at rest, and those of three
//! surfaces (see `docs/RIEMANNIAN.md` and `surfaces`). All but the ring are curved negatively everywhere, so there is
//! exactly one line from `a` to `b` for each way round the holes; the shortest of them is the distance. On the ring,
//! which is curved both ways, several paths are pulled tight and the shortest is taken.

use std::f64::consts::{PI, TAU};

use crate::quotient::Glue;
use crate::surfaces::{ring_glue, RING_WIDTH};
use crate::{Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};

/// A step of a traced line, as a part of the distance to the nearest hole.
const STEP: f64 = 0.16;
/// The same for the first, rough path between two points.
const ROUGH: f64 = 0.3;
/// How far an endless line is traced from the origin, in world units.
pub(crate) const REACH: f64 = 1.0e4;
/// The same on the ring, where a line goes round and round, as a length.
const RING_REACH: f64 = 30.0;
/// An endless line has fallen into a hole when it is this near, as a part of the mass.
const FALLEN: f64 = 0.02;
/// The most steps of one line. One that circles a hole for ever stops here.
const MAX_STEPS: usize = 2000;

pub(crate) fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

/// A quarter turn to the left.
pub(crate) fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

pub(crate) fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.length();
    (l > 0.0 && l.is_finite()).then(|| v * (1.0 / l))
}

/// `ln λ` and its derivatives at a point.
struct Jet {
    value: f64,
    slope: Vec2,
    xx: f64,
    xy: f64,
    yy: f64,
}

/// What the lengths are stretched by.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Shape {
    /// `(1 + Σ mᵢ/rᵢ)²`
    #[default]
    Holes,
    /// `1 + a²/r²`, the catenoid. Its other plane is inside the circle `r = a`, with the middle for its infinity, which
    /// is infinitely far away as a hole is: it stands among the holes, with `a` for its mass.
    Neck,
    /// `1 + s²r²`, Enneper's surface.
    Saddle(f64),
    /// `1 + ρ cos φ`, the torus of revolution whose tube has `ρ` times the radius of the ring. The chart is a rectangle
    /// with its sides glued, `y` the height at which angles are kept.
    Ring(f64),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Field {
    pub shape: Shape,
    /// Where each hole is, and its mass.
    pub holes: Vec<(Vec2, f64)>,
}

/// A point of a traced line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Node {
    /// The length so far.
    pub s: f64,
    pub at: Vec2,
    /// The direction there, of length 1 in the drawing.
    pub way: Vec2,
    /// The Jacobi field across the line, as a length, and its rate.
    pub spread: f64,
    pub rate: f64,
}

/// The shortest line between two points. The spread of its nodes means nothing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Join {
    pub length: f64,
    pub nodes: Vec<Node>,
}

impl Join {
    pub(crate) fn way(&self) -> Vec2 {
        self.nodes[0].way
    }

    /// The direction in which it arrives.
    pub(crate) fn arrival(&self) -> Vec2 {
        self.nodes[self.nodes.len() - 1].way
    }
}

impl Field {
    /// How fast the angle of the ring's tube goes with the height in the chart.
    fn winding(part: f64) -> f64 {
        TAU * (1.0 - part * part).sqrt() / (part * RING_WIDTH)
    }

    /// The rectangle of a chart whose sides are glued.
    pub(crate) fn glue(&self) -> Option<Glue> {
        match self.shape {
            Shape::Ring(part) => Some(ring_glue(part)),
            _ => None,
        }
    }

    /// The copy of `p` that is nearest to `near` in the chart.
    pub(crate) fn close(&self, p: Vec2, near: Vec2) -> Vec2 {
        self.glue().map_or(p, |g| g.nearest(p, near).0)
    }

    /// The point of the plane at `p` of its chart.
    pub(crate) fn wrap(&self, p: Vec2) -> Vec2 {
        match self.glue().and_then(|g| g.wrap(p)) {
            Some((at, _)) => at,
            None => p,
        }
    }

    fn jet(&self, x: Vec2) -> Jet {
        // `ln(1 + g)` for a `g` that depends on the distance from the middle, given with its first derivative over the
        // distance and with that of the latter.
        let round = |g: f64, first: f64, second: f64| {
            let slope = x * (first / (1.0 + g));
            Jet {
                value: g.ln_1p(),
                slope,
                xx: (first + second * x.x * x.x) / (1.0 + g) - slope.x * slope.x,
                xy: second * x.x * x.y / (1.0 + g) - slope.x * slope.y,
                yy: (first + second * x.y * x.y) / (1.0 + g) - slope.y * slope.y,
            }
        };
        match self.shape {
            Shape::Holes => {}
            Shape::Neck => {
                let q = 1.0 / dot(x, x);
                let g = self.neck() * q;
                return round(g, -2.0 * g * q, 8.0 * g * q * q);
            }
            Shape::Saddle(s) => return round(s * s * dot(x, x), 2.0 * s * s, 0.0),
            Shape::Ring(part) => {
                let w = Self::winding(part);
                let (sin, cos) = (w * x.y).sin_cos();
                let below = 1.0 - part * cos;
                return Jet {
                    value: ((1.0 - part * part) / below).ln(),
                    slope: Vec2::new(0.0, -part * w * sin / below),
                    xx: 0.0,
                    xy: 0.0,
                    yy: -part * w * w * (cos - part) / (below * below),
                };
            }
        }
        let (mut u, mut s) = (1.0, Vec2::ZERO);
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for (h, m) in &self.holes {
            let d = x - *h;
            let q = 1.0 / dot(d, d);
            let v = m * q.sqrt();
            let w = v * q;
            u += v;
            s = s - d * w;
            xx += w * (3.0 * d.x * d.x * q - 1.0);
            xy += w * 3.0 * d.x * d.y * q;
            yy += w * (3.0 * d.y * d.y * q - 1.0);
        }
        let s = s * (1.0 / u);
        Jet {
            value: 2.0 * u.ln(),
            slope: s * 2.0,
            xx: 2.0 * (xx / u - s.x * s.x),
            xy: 2.0 * (xy / u - s.x * s.y),
            yy: 2.0 * (yy / u - s.y * s.y),
        }
    }

    /// The square of the radius of the neck, 0 when it is closed.
    fn neck(&self) -> f64 {
        self.holes.first().map_or(0.0, |(_, a)| a * a)
    }

    /// The factor `λ`; infinite at a hole.
    pub(crate) fn factor(&self, x: Vec2) -> f64 {
        match self.shape {
            Shape::Holes => {}
            Shape::Neck if self.holes.is_empty() => return 1.0,
            Shape::Neck => return 1.0 + self.neck() / dot(x, x),
            Shape::Saddle(s) => return 1.0 + s * s * dot(x, x),
            Shape::Ring(part) => {
                return (1.0 - part * part) / (1.0 - part * (Self::winding(part) * x.y).cos())
            }
        }
        let u: f64 = 1.0
            + self
                .holes
                .iter()
                .map(|(h, m)| m / x.distance(*h))
                .sum::<f64>();
        u * u
    }

    /// The size of the strongest curvature on a surface, or on the ring of its smallest hole; 0 on a flat plane.
    pub(crate) fn strongest(&self) -> f64 {
        match self.shape {
            Shape::Holes => {
                let least = self.holes.iter().map(|h| h.1).fold(f64::INFINITY, f64::min);
                1.0 / (32.0 * least * least)
            }
            Shape::Neck if self.holes.is_empty() => 0.0,
            Shape::Neck => 0.25 / self.neck(),
            Shape::Saddle(s) => 4.0 * s * s,
            // On the innermost circle.
            Shape::Ring(part) => self
                .curvature(Vec2::new(0.0, ring_glue(part).height * 0.5))
                .abs(),
        }
    }

    /// The Gaussian curvature.
    pub(crate) fn curvature(&self, x: Vec2) -> f64 {
        let j = self.jet(x);
        -(j.xx + j.yy) * (-2.0 * j.value).exp()
    }

    /// Whether the plane has this point: a hole is infinitely far away.
    pub(crate) fn holds(&self, x: Vec2) -> bool {
        x.is_valid() && self.factor(x).is_finite()
    }

    /// The length in the chart over which the factor changes: the distance to the nearest hole, or to the nearest place
    /// where the factor would have one if coordinates could be complex.
    fn scale(&self, x: Vec2) -> f64 {
        match self.shape {
            Shape::Saddle(s) if s > 0.0 => return x.length().hypot(1.0 / s),
            Shape::Ring(part) => return (1.0 / part).acosh() / Self::winding(part),
            _ => {}
        }
        self.holes
            .iter()
            .map(|(h, _)| x.distance(*h))
            .fold(f64::INFINITY, f64::min)
    }

    /// `(factor, turning to the left, growth of the spread)`, each for one unit of length.
    fn law(&self, x: Vec2, way: Vec2) -> (f64, f64, f64) {
        if self.shape != Shape::Holes {
            let j = self.jet(x);
            let slow = (-j.value).exp();
            return (
                slow,
                dot(j.slope, left(way)) * slow,
                (j.xx + j.yy) * slow * slow,
            );
        }
        let (mut u, mut s, mut lap) = (1.0, Vec2::ZERO, 0.0);
        for (h, m) in &self.holes {
            let d = x - *h;
            let q = 1.0 / dot(d, d);
            let v = m * q.sqrt();
            u += v;
            s = s - d * (v * q);
            lap += v * q;
        }
        let i = 1.0 / u;
        let slow = i * i;
        let s = s * i;
        (
            slow,
            2.0 * dot(s, left(way)) * slow,
            2.0 * (lap * i - dot(s, s)) * slow * slow,
        )
    }

    /// One step of length `h` along the line, by the fifth-order method of Dormand and Prince.
    pub(crate) fn step(&self, n: &Node, h: f64) -> Node {
        const A: [&[f64]; 6] = [
            &[],
            &[0.2],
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
        ];
        const B: [f64; 6] = [
            35.0 / 384.0,
            0.0,
            500.0 / 1113.0,
            125.0 / 192.0,
            -2187.0 / 6784.0,
            11.0 / 84.0,
        ];
        let mut slopes = [(Vec2::ZERO, Vec2::ZERO, 0.0, 0.0); 6];
        let moved = |slopes: &[(Vec2, Vec2, f64, f64)], parts: &[f64]| {
            let mut to = (n.at, n.way, n.spread, n.rate);
            for (k, part) in slopes.iter().zip(parts) {
                let part = part * h;
                to.0 = to.0 + k.0 * part;
                to.1 = to.1 + k.1 * part;
                to.2 += k.2 * part;
                to.3 += k.3 * part;
            }
            to
        };
        for i in 0..6 {
            let (at, way, spread, rate) = moved(&slopes, A[i]);
            let (slow, turn, growth) = self.law(at, way);
            slopes[i] = (way * slow, left(way) * turn, rate, growth * spread);
        }
        let (at, way, spread, rate) = moved(&slopes, &B);
        Node {
            s: n.s + h,
            at,
            way: way * (1.0 / way.length()),
            spread,
            rate,
        }
    }

    /// The line from a point in a direction, over `length`, which may be infinite: then it ends far out, in a
    /// hole, or after going round one many times. `fan` starts its neighbours at the same point in other
    /// directions, otherwise they start beside it in the same direction.
    pub(crate) fn trace(&self, at: Vec2, way: Vec2, length: f64, fan: bool) -> Vec<Node> {
        let mut n = Node {
            s: 0.0,
            at,
            way,
            spread: f64::from(u8::from(!fan)),
            rate: f64::from(u8::from(fan)),
        };
        let mut nodes = vec![n];
        let length = match self.shape {
            Shape::Ring(_) => length.min(RING_REACH),
            _ => length,
        };
        let endless = length.is_infinite();
        // The factors of the surfaces change more within that distance.
        let part = match self.shape {
            Shape::Holes => STEP,
            _ => STEP * 0.6,
        };
        // The other plane of a neck goes on as far as this one.
        let fallen = |m: f64| match self.shape {
            Shape::Neck => m * m / REACH,
            _ => FALLEN * m,
        };
        for _ in 0..MAX_STEPS {
            let near = self.scale(n.at);
            if endless
                && (n.at.length() > REACH
                    || self
                        .holes
                        .iter()
                        .any(|(h, m)| n.at.distance(*h) < fallen(*m)))
            {
                break;
            }
            // Without a hole one step reaches the end.
            let h = part * near * self.factor(n.at);
            let rest = length - n.s;
            if h.is_infinite() && endless {
                n = self.step(&n, REACH);
                nodes.push(n);
                break;
            }
            // Two steps to the end rather than one and a very small one.
            let h = if rest <= h {
                rest
            } else if rest < 2.0 * h {
                rest * 0.5
            } else {
                h
            };
            if h <= 0.0 {
                break;
            }
            n = self.step(&n, h);
            if rest <= h {
                n.s = length;
            }
            if !n.at.is_finite() || !n.way.is_finite() {
                break;
            }
            nodes.push(n);
            if n.s >= length {
                break;
            }
        }
        nodes
    }

    /// The point of a traced line at a length.
    pub(crate) fn along(&self, nodes: &[Node], s: f64) -> Node {
        let i = nodes
            .partition_point(|n| n.s <= s)
            .saturating_sub(1)
            .min(nodes.len() - 1);
        self.step(&nodes[i], s - nodes[i].s)
    }

    /// Pulls a path tight between its ends, by Newton's method on its energy. The path keeps to its side of
    /// every hole, where the energy is infinite.
    fn tighten(&self, path: &mut [Vec2]) {
        let n = path.len() - 1;
        // The energy is Σ λ² |dx|²/dt; each piece takes the time its length asks for at the start.
        let time: Vec<f64> = path
            .windows(2)
            .map(|w| w[0].distance(w[1]) * self.factor((w[0] + w[1]) * 0.5))
            .collect();
        let total: f64 = time.iter().sum();
        let time: Vec<f64> = time.iter().map(|t| 1.0 / t.max(total * 1e-6)).collect();
        let energy = |p: &[Vec2]| -> f64 {
            p.windows(2)
                .zip(&time)
                .map(|(w, t)| {
                    let l = w[0].distance(w[1]) * self.factor((w[0] + w[1]) * 0.5);
                    l * l * t
                })
                .sum()
        };
        let mut now = energy(path);
        let mut damp = 0.0;
        let mut next = path.to_vec();
        // Row `i` stands for the inner point `i + 1`: its diagonal block, the block to its right and its force.
        let mut diagonal = vec![[0.0; 3]; n - 1];
        let mut right = vec![[0.0; 4]; n - 1];
        let mut force = vec![Vec2::ZERO; n - 1];
        for _ in 0..40 {
            diagonal.fill([0.0; 3]);
            force.fill(Vec2::ZERO);
            for i in 0..n {
                let d = path[i + 1] - path[i];
                let j = self.jet((path[i] + path[i + 1]) * 0.5);
                let w = (2.0 * j.value).exp() * time[i];
                let (g, q) = (j.slope * (2.0 * w), dot(d, d));
                // A quarter of |d|² times the second derivatives of the weight.
                let c = q * 0.25 * w;
                let hxx = c * (4.0 * j.slope.x * j.slope.x + 2.0 * j.xx);
                let hxy = c * (4.0 * j.slope.x * j.slope.y + 2.0 * j.xy);
                let hyy = c * (4.0 * j.slope.y * j.slope.y + 2.0 * j.yy);
                let cross = [2.0 * d.x * g.x, d.x * g.y + d.y * g.x, 2.0 * d.y * g.y];
                let mut add = |row: usize, sign: f64| {
                    let b = &mut diagonal[row];
                    b[0] += 2.0 * w + sign * cross[0] + hxx;
                    b[1] += sign * cross[1] + hxy;
                    b[2] += 2.0 * w + sign * cross[2] + hyy;
                    force[row] = force[row] - d * (2.0 * w * sign) - g * (q * 0.5);
                };
                if i + 1 < n {
                    add(i, 1.0);
                }
                if i > 0 {
                    add(i - 1, -1.0);
                }
                if i > 0 && i + 1 < n {
                    let skew = g.x * d.y - g.y * d.x;
                    right[i - 1] = [-2.0 * w + hxx, skew + hxy, -skew + hxy, -2.0 * w + hyy];
                }
            }
            let moved = solve(&diagonal, &right, &force, damp).map(|step| {
                let mut size = 0.0_f64;
                for (i, d) in step.iter().enumerate() {
                    next[i + 1] = path[i + 1] + *d;
                    size = size.max(d.length() / self.scale(path[i + 1]).min(1e300));
                }
                (energy(&next), size)
            });
            match moved {
                // A point may move only a part of its distance to a hole, so that it cannot jump over one.
                Some((e, size)) if e <= now * (1.0 + 1e-12) && size < 0.6 => {
                    path.copy_from_slice(&next);
                    now = e;
                    damp = if damp < 1e-3 { 0.0 } else { damp * 0.2 };
                    if size < 1e-4 {
                        break;
                    }
                }
                _ => {
                    damp = if damp == 0.0 { 0.03 } else { damp * 5.0 };
                    if damp > 1e8 {
                        break;
                    }
                }
            }
        }
    }

    /// Points along a chain of corners, near enough to one another for the factor.
    fn dotted(&self, corners: &[Vec2]) -> Vec<Vec2> {
        let mut out = vec![corners[0]];
        for w in corners.windows(2) {
            let size = w[0].distance(w[1]);
            let mut t = 0.0;
            loop {
                let at = w[0] + (w[1] - w[0]) * t;
                let h = (ROUGH * self.scale(at)).max(size * 1e-4) / size;
                if t + h * 1.4 >= 1.0 {
                    break;
                }
                t += h;
                out.push(w[0] + (w[1] - w[0]) * t);
            }
            out.push(w[1]);
        }
        out
    }

    /// The line the path stands for: pulled tight, then hit exactly by shooting from its start.
    fn settle(&self, path: &mut Vec<Vec2>, under: Option<f64>) -> Option<Join> {
        if path.len() < 3 {
            path.insert(1, (path[0] + path[1]) * 0.5);
        }
        self.tighten(path);
        let (a, b) = (path[0], path[path.len() - 1]);
        let mut way = unit(path[1] - a)?;
        // The first piece leans by half of its bend.
        let bend = unit(path[2] - path[1])?;
        let turn = (way.x * bend.y - way.y * bend.x).atan2(dot(way, bend))
            * path[0].distance(path[1])
            / path[0].distance(path[2]);
        way = turned(way, -turn);
        let mut length: f64 = path
            .windows(2)
            .map(|w| w[0].distance(w[1]) * self.factor((w[0] + w[1]) * 0.5))
            .sum();
        if under.is_some_and(|u| length > u * 1.1) {
            return None;
        }
        let size = a.distance(b);
        let weight = self.factor(b);
        let mut best: Option<(f64, Vec2, f64, Vec<Node>)> = None;
        let (mut turn, mut longer) = (0.0, 0.0);
        for _ in 0..24 {
            let nodes = self.trace(a, way, length, true);
            let end = nodes[nodes.len() - 1];
            let miss = b - end.at;
            let off = if end.s == length {
                miss.length()
            } else {
                f64::INFINITY
            };
            if best.as_ref().is_some_and(|(o, ..)| off >= *o) {
                // Not nearer: half of the last step, or done when it is as near as numbers get.
                let (o, w, l, _) = best.as_ref()?;
                if *o <= PARAMETER_TOLERANCE * size {
                    break;
                }
                turn *= 0.5;
                longer *= 0.5;
                way = turned(*w, turn);
                length = l + longer;
                continue;
            }
            best = Some((off, way, length, nodes));
            if off <= RELATIVE_TOLERANCE * size {
                break;
            }
            turn = dot(miss, left(end.way)) * weight / end.spread;
            longer = dot(miss, end.way) * weight;
            way = turned(way, turn);
            length += longer;
            if length <= 0.0 || !length.is_finite() || !way.is_finite() {
                return None;
            }
        }
        let (off, _, length, nodes) = best?;
        (off <= PARAMETER_TOLERANCE * size).then_some(Join { length, nodes })
    }

    /// The shortest line from `a` to `b`; `None` when either is a hole, or they are one point.
    pub(crate) fn join(&self, a: Vec2, b: Vec2) -> Option<Join> {
        if let Some(glue) = self.glue() {
            return self.join_round(a, b, glue);
        }
        // It is looked for from the end nearer to a hole: seen from there the other end is a large target, while a
        // ray that comes from outside spreads far apart on its way in.
        if self.scale(a) <= self.scale(b) {
            return self.search(a, b);
        }
        let mut j = self.search(b, a)?;
        j.nodes.reverse();
        for n in &mut j.nodes {
            (n.s, n.way) = (j.length - n.s, n.way * -1.0);
        }
        Some(j)
    }

    /// The shortest line on the ring, from `a` to the copy of `b` it ends at.
    fn join_round(&self, a: Vec2, b: Vec2, glue: Glue) -> Option<Join> {
        let Shape::Ring(part) = self.shape else {
            return None;
        };
        // Going farther round the ring only takes longer, and so does going round the tube by more than one turn: a
        // path that does can be folded back at the innermost and the outermost circle. So `b` is above or below.
        let near = glue.nearest(b, a).0;
        if !near.is_finite() || near == a {
            return None;
        }
        let other = near + Vec2::new(0.0, glue.height.copysign(a.y - near.y));
        // Lines of this length and less have no neighbours that come together again, so they are the only ones of
        // their kind; a longer one may have a shorter one on either side.
        let alone = PI * RING_WIDTH / TAU * (part * (1.0 + part)).sqrt();
        let mut best: Option<Join> = None;
        for end in [near, other] {
            let under = best.as_ref().map(|j| j.length);
            if under.is_some_and(|u| a.distance(end) * (1.0 - part) >= u) {
                continue;
            }
            let bulge = glue.height / 6.0;
            let bends: &[f64] = if a.distance(end) * (1.0 + part) < alone {
                &[0.0]
            } else {
                &[-1.0, 1.0]
            };
            for bend in bends {
                let mut path = self.dotted(&[a, end]);
                let count = path.len() - 1;
                for (i, p) in path.iter_mut().enumerate() {
                    p.y += bend * bulge * (PI * i as f64 / count as f64).sin();
                }
                (path[0], path[count]) = (a, end);
                let under = best.as_ref().map(|j| j.length);
                if let Some(j) = self.settle(&mut path, under) {
                    if under.is_none_or(|u| j.length < u) {
                        best = Some(j);
                    }
                }
            }
        }
        best
    }

    fn search(&self, a: Vec2, b: Vec2) -> Option<Join> {
        if !self.holds(a) || !self.holds(b) {
            return None;
        }
        let along = unit(b - a)?;
        // Along the straight line, but not through a hole on it.
        let mut corners = vec![(0.0, a), (a.distance(b), b)];
        for (h, m) in &self.holes {
            let (t, off) = (dot(*h - a, along), dot(*h - a, left(along)));
            if t > 0.0 && t < a.distance(b) && off.abs() < 0.5 * m {
                let side = if off > 0.0 { -1.0 } else { 1.0 };
                corners.push((t, *h + left(along) * (side * m)));
            }
        }
        corners.sort_by(|p, q| p.0.total_cmp(&q.0));
        let corners: Vec<Vec2> = corners.into_iter().map(|(_, p)| p).collect();
        let mut path = self.dotted(&corners);
        let mut best = self.settle(&mut path, None);
        // Then round the other side of each hole, for as long as that is shorter.
        let mut tried = vec![false; self.holes.len()];
        while let Some(i) = (0..self.holes.len()).find(|i| {
            let h = self.holes[*i].0;
            !tried[*i]
                && best
                    .as_ref()
                    .is_none_or(|j| j.length > a.distance(h) + h.distance(b))
        }) {
            tried[i] = true;
            let (h, m) = self.holes[i];
            let Some(near) = path
                .iter()
                .copied()
                .min_by(|p, q| p.distance(h).total_cmp(&q.distance(h)))
            else {
                break;
            };
            let reach = 2.0 * near.distance(h).max(m);
            let first = path.iter().position(|p| p.distance(h) <= reach)?;
            let last = path.iter().rposition(|p| p.distance(h) <= reach)?;
            // From where the path comes near to where it leaves, by a spiral the other way.
            let went: f64 = path[first..=last]
                .windows(2)
                .map(|w| {
                    let (p, q) = (w[0] - h, w[1] - h);
                    (p.x * q.y - p.y * q.x).atan2(dot(p, q))
                })
                .sum();
            let back = went - TAU.copysign(went);
            let (from, to) = (path[first] - h, path[last] - h);
            let steps = (back.abs() / 0.6).ceil();
            let mut corners = path[..=first].to_vec();
            for k in 1..steps as usize {
                let t = k as f64 / steps;
                let r = from.length().powf(-t) * to.length().powf(t);
                corners.push(h + turned(from, back * t) * r);
            }
            corners.extend_from_slice(&path[last..]);
            let mut other = self.dotted(&corners);
            let found = self.settle(&mut other, best.as_ref().map(|b| b.length));
            if let Some(j) = found {
                if best.as_ref().is_none_or(|b| j.length < b.length) {
                    best = Some(j);
                    path = other;
                    tried.fill(false);
                    tried[i] = true;
                }
            }
        }
        best
    }

    /// The point of a line nearest to `p`, as the length along it, and the shortest line from there to `p`.
    /// `None` when that is an end of the line, which is not at a right angle.
    pub(crate) fn foot(&self, p: Vec2, line: &[Node]) -> Option<(f64, Join)> {
        // The distance falls as fast as the line to `p` leans along the given one, and is least where the lean
        // goes from forwards to backwards. That happens once for each way round the holes.
        let lean = |s: f64| {
            let n = self.along(line, s);
            self.join(n.at, p).map(|j| (dot(j.way(), n.way), j))
        };
        let every = line.len().div_ceil(24);
        let mut places: Vec<&Node> = line.iter().step_by(every).chain(line.last()).collect();
        places.dedup_by(|a, b| a.s <= b.s);
        // The nearest are looked at first. A step along the line changes the distance by no more than its length, so
        // most of the others are known to be too far away, and so is all that lies next to them.
        let mut order: Vec<usize> = (0..places.len()).collect();
        let off = |i: &usize| self.close(p, places[*i].at).distance(places[*i].at);
        order.sort_by(|a, b| off(a).total_cmp(&off(b)));
        let gap = |i: usize| {
            let step = |j: usize| (places[j].s - places[i].s).abs();
            step(i.saturating_sub(1)).max(step((i + 1).min(places.len() - 1)))
        };
        let mut looked: Vec<Option<(f64, f64, f64)>> = vec![None; places.len()];
        let mut least = f64::INFINITY;
        for i in order {
            let s = places[i].s;
            let bound = looked
                .iter()
                .flatten()
                .map(|l| l.2 - (l.0 - s).abs())
                .fold(0.0, f64::max);
            if bound > least + gap(i) {
                continue;
            }
            if let Some((f, j)) = lean(s) {
                least = least.min(j.length);
                looked[i] = Some((s, f, j.length));
            }
        }
        let mut best: Option<(f64, Join)> = None;
        for w in looked.windows(2) {
            let [Some(a), Some(b)] = w else { continue };
            if a.1 < 0.0 || b.1 > 0.0 {
                continue;
            }
            let w = [*a, *b];
            // Between the two by false position; an end that stays put counts half each time.
            let (mut lo, mut hi) = ((w[0].0, w[0].1), (w[1].0, w[1].1));
            let mut last = 0.0;
            for _ in 0..60 {
                let s = lo.0 + (hi.0 - lo.0) * lo.1 / (lo.1 - hi.1).max(f64::MIN_POSITIVE);
                let Some((f, j)) = lean(s) else { break };
                if f.abs() <= PARAMETER_TOLERANCE
                    || hi.0 - lo.0 <= RELATIVE_TOLERANCE * hi.0.abs().max(1.0)
                {
                    if f.abs() < 1e-6 && best.as_ref().is_none_or(|(_, b)| j.length < b.length) {
                        best = Some((s, j));
                    }
                    break;
                }
                let again = f * last > 0.0;
                last = f;
                if f > 0.0 {
                    lo = (s, f);
                    if again {
                        hi.1 *= 0.5;
                    }
                } else {
                    hi = (s, f);
                    if again {
                        lo.1 *= 0.5;
                    }
                }
            }
        }
        best
    }

    /// The area a closed outline goes round, counted as often as it does; `None` when there is a hole in it, whose
    /// surroundings have no end. Each edge is a pair of points with the directions of the curve there.
    pub(crate) fn area(&self, edges: &[[(Vec2, Vec2); 2]]) -> Option<f64> {
        let density = |x: Vec2| {
            let f = self.factor(x);
            f * f
        };
        // Across a line at the height `y`: where the outline crosses it, and which way.
        let crossings = |y: f64| {
            let mut out: Vec<(f64, f64)> = edges
                .iter()
                .filter_map(|[(p, _), (q, _)]| {
                    let up = p.y <= y && y < q.y;
                    let down = q.y <= y && y < p.y;
                    (up || down).then(|| {
                        let x = p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y);
                        (x, if up { -1.0 } else { 1.0 })
                    })
                })
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out
        };
        for (h, _) in &self.holes {
            let round: f64 = crossings(h.y)
                .iter()
                .filter(|(x, _)| *x < h.x)
                .map(|(_, w)| w)
                .sum();
            if round != 0.0 {
                return None;
            }
        }
        let mut heights: Vec<f64> = edges.iter().map(|e| e[0].0.y).collect();
        heights.sort_by(f64::total_cmp);
        let mut sum = 0.0;
        for w in heights.windows(2).filter(|w| w[1] > w[0]) {
            for side in [-1.0, 1.0] {
                let y = (w[0] + w[1]) * 0.5 + side * (w[1] - w[0]) * 0.5 / 3.0_f64.sqrt();
                let mut round = 0.0;
                for pair in crossings(y).windows(2) {
                    round += pair[0].1;
                    if round != 0.0 {
                        let row = self.row(Vec2::new(pair[0].0, y), pair[1].0, &density);
                        sum += round * row * (w[1] - w[0]) * 0.5;
                    }
                }
            }
        }
        // Between each chord and its curve.
        for [(p, u), (q, v)] in edges {
            let d = *q - *p;
            let l = d.length();
            if l > 0.0 {
                let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
                let lens = 0.1 * l * (cross(d, *v) - cross(d, *u)) - l * l * cross(*u, *v) / 60.0;
                sum += lens * density((*p + *q) * 0.5);
            }
        }
        Some(sum.abs())
    }

    /// The integral of `density` along a row, from `from` to `x`, in pieces that suit the distance of the holes.
    fn row(&self, from: Vec2, x: f64, density: &dyn Fn(Vec2) -> f64) -> f64 {
        const GAUSS: [(f64, f64); 4] = [
            (0.069_431_844_202_973_71, 0.173_927_422_568_726_93),
            (0.330_009_478_207_571_87, 0.326_072_577_431_273_07),
            (0.669_990_521_792_428_1, 0.326_072_577_431_273_07),
            (0.930_568_155_797_026_3, 0.173_927_422_568_726_93),
        ];
        let (mut at, mut sum) = (from.x, 0.0);
        while at < x {
            let here = Vec2::new(at, from.y);
            let size = (0.6 * self.scale(here))
                .max((x - from.x) * 1e-3)
                .min(x - at);
            sum += size
                * GAUSS
                    .iter()
                    .map(|(t, w)| w * density(Vec2::new(at + size * t, from.y)))
                    .sum::<f64>();
            at += size;
        }
        sum
    }

    /// The closed line round a hole, where light goes round for ever: the circle `r = m` of a single hole.
    pub(crate) fn ring(&self, hole: usize) -> Option<Vec<Vec2>> {
        const N: usize = 72;
        let (h, m) = self.holes[hole];
        if m <= 0.0 {
            return None;
        }
        let way: Vec<Vec2> = (0..N)
            .map(|k| turned(Vec2::new(1.0, 0.0), TAU * k as f64 / N as f64))
            .collect();
        let near = self
            .holes
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != hole)
            .map(|(_, (o, _))| o.distance(h))
            .fold(f64::INFINITY, f64::min);
        let mut r = vec![m.min(near * 0.5); N];
        for _ in 0..40 {
            // Newton's method on the length of the polygon, whose corners stay on their rays from the hole.
            // Each corner has only its two neighbours: `side[i]` joins corner `i` to the next.
            let (mut main, mut side) = (vec![0.0; N], vec![0.0; N]);
            let mut force = vec![0.0; N];
            for i in 0..N {
                let k = (i + 1) % N;
                let (p, q) = (h + way[i] * r[i], h + way[k] * r[k]);
                let d = q - p;
                let l = d.length();
                let j = self.jet((p + q) * 0.5);
                let f = j.value.exp();
                let (t, g) = (d * (1.0 / l), j.slope * f);
                let bend = |a: Vec2, b: Vec2| {
                    f * (a.x * (j.slope.x * j.slope.x + j.xx) * b.x
                        + (a.x * b.y + a.y * b.x) * (j.slope.x * j.slope.y + j.xy)
                        + a.y * (j.slope.y * j.slope.y + j.yy) * b.y)
                        * l
                        * 0.25
                };
                let across = |a: Vec2, b: Vec2| f * (dot(a, b) - dot(a, t) * dot(b, t)) / l;
                let (u, v) = (way[i], way[k]);
                main[i] += across(u, u) - dot(u, t) * dot(u, g) + bend(u, u);
                main[k] += across(v, v) + dot(v, t) * dot(v, g) + bend(v, v);
                side[i] = -across(u, v)
                    + 0.5 * (dot(u, g) * dot(v, t) - dot(u, t) * dot(v, g))
                    + bend(u, v);
                force[i] -= -f * dot(u, t) + 0.5 * l * dot(u, g);
                force[k] -= f * dot(v, t) + 0.5 * l * dot(v, g);
            }
            let step = round_band(&main, &side, &force)?;
            let size = step
                .iter()
                .zip(&r)
                .map(|(d, r)| (d / r).abs())
                .fold(0.0, f64::max);
            // Each corner moves by a part of its distance at most.
            let part = (0.5 / size).min(1.0);
            r.iter_mut().zip(&step).for_each(|(r, d)| *r += d * part);
            if size < PARAMETER_TOLERANCE {
                return r
                    .iter()
                    .all(|r| *r > 0.0)
                    .then(|| (0..N).map(|i| h + way[i] * r[i]).collect());
            }
        }
        None
    }
}

/// Solves a symmetric system whose matrix is a band that closes on itself: `side[i]` stands between the unknowns
/// `i` and `i + 1`, and the last between the last and the first (the method of Sherman and Morrison).
fn round_band(main: &[f64], side: &[f64], force: &[f64]) -> Option<Vec<f64>> {
    let n = main.len();
    let corner = side[n - 1];
    let pivot = -main[0];
    let mut main = main.to_vec();
    main[0] -= pivot;
    main[n - 1] -= corner * corner / pivot;
    let band = |force: &[f64]| -> Option<Vec<f64>> {
        let (mut below, mut x) = (main.clone(), force.to_vec());
        for i in 1..n {
            let part = side[i - 1] / below[i - 1];
            below[i] -= part * side[i - 1];
            x[i] -= part * x[i - 1];
        }
        for i in (0..n).rev() {
            let next = if i + 1 < n { side[i] * x[i + 1] } else { 0.0 };
            x[i] = (x[i] - next) / below[i];
        }
        x.iter().all(|v| v.is_finite()).then_some(x)
    };
    let mut ends = vec![0.0; n];
    (ends[0], ends[n - 1]) = (pivot, corner);
    let (x, z) = (band(force)?, band(&ends)?);
    let part = (x[0] + corner * x[n - 1] / pivot) / (1.0 + z[0] + corner * z[n - 1] / pivot);
    Some(x.iter().zip(&z).map(|(x, z)| x - part * z).collect())
}

pub(crate) fn turned(v: Vec2, by: f64) -> Vec2 {
    let (s, c) = by.sin_cos();
    v * c + left(v) * s
}

/// Solves a symmetric system whose matrix is a band of 2×2 blocks; `None` when it is not positive.
fn solve(
    diagonal: &[[f64; 3]],
    right: &[[f64; 4]],
    force: &[Vec2],
    damp: f64,
) -> Option<Vec<Vec2>> {
    let n = diagonal.len();
    let mut inverse = Vec::with_capacity(n);
    let mut y: Vec<Vec2> = Vec::with_capacity(n);
    for i in 0..n {
        let [mut a, mut b, mut c] = diagonal[i];
        let extra = damp * (a.abs() + c.abs());
        a += extra;
        c += extra;
        let mut f = force[i];
        if i > 0 {
            // Take away `Rᵀ D⁻¹ R` of the row above.
            let [p, q, r, s] = right[i - 1];
            let [ia, ib, ic]: [f64; 3] = inverse[i - 1];
            let (up, uq) = (ia * p + ib * r, ia * q + ib * s);
            let (vp, vq) = (ib * p + ic * r, ib * q + ic * s);
            a -= p * up + r * vp;
            b -= p * uq + r * vq;
            c -= q * uq + s * vq;
            let g = y[i - 1];
            f = f - Vec2::new(up * g.x + vp * g.y, uq * g.x + vq * g.y);
        }
        let det = a * c - b * b;
        if !(a > 0.0 && det > 0.0) {
            return None;
        }
        inverse.push([c / det, -b / det, a / det]);
        y.push(f);
    }
    let mut out = vec![Vec2::ZERO; n];
    for i in (0..n).rev() {
        let mut f = y[i];
        if i + 1 < n {
            let ([p, q, r, s], x) = (right[i], out[i + 1]);
            f = f - Vec2::new(p * x.x + q * x.y, r * x.x + s * x.y);
        }
        let [a, b, c] = inverse[i];
        out[i] = Vec2::new(a * f.x + b * f.y, b * f.x + c * f.y);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn field(holes: &[(f64, f64, f64)]) -> Field {
        Field {
            shape: Shape::Holes,
            holes: holes.iter().map(|(x, y, m)| (v(*x, *y), *m)).collect(),
        }
    }

    /// Numbers in `[0, 1)` that are the same on every run.
    fn dice() -> impl FnMut() -> f64 {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 1_000_003) as f64 / 1_000_003.0
        }
    }

    #[test]
    fn light_goes_round_a_hole_at_the_distance_of_its_mass() {
        for m in [0.3, 1.0, 2.5] {
            let f = field(&[(1.0, -2.0, m)]);
            // A turn there is 2π m (1 + 1)² long.
            let nodes = f.trace(v(1.0 + m, -2.0), v(0.0, 1.0), TAU * m * 4.0, true);
            let end = nodes[nodes.len() - 1];
            assert!(end.at.distance(v(1.0 + m, -2.0)) < 1e-4 * m, "{end:?}");
            for p in f.ring(0).unwrap() {
                assert!((p.distance(v(1.0, -2.0)) - m).abs() < 1e-3 * m, "{p:?}");
            }
        }
    }

    #[test]
    fn without_mass_the_plane_is_that_of_euclid() {
        for f in [field(&[]), field(&[(0.5, 0.1, 0.0)])] {
            let (a, b) = (v(-1.0, 0.0), v(3.0, 3.0));
            let j = f.join(a, b).unwrap();
            assert!((j.length - 5.0).abs() < 1e-9, "{}", j.length);
            assert!(j.way().distance(v(0.8, 0.6)) < 1e-9);
            assert_eq!(f.curvature(v(2.0, 1.0)).abs(), 0.0);
        }
    }

    #[test]
    fn the_distance_is_the_same_from_both_ends_and_no_longer_than_any_way_round() {
        let mut r = dice();
        for holes in [1, 2, 3, 6] {
            for _ in 0..40 {
                let f = field(
                    &(0..holes)
                        .map(|_| (r() * 10.0 - 5.0, r() * 10.0 - 5.0, 0.05 + 1.5 * r()))
                        .collect::<Vec<_>>(),
                );
                let a = v(r() * 16.0 - 8.0, r() * 12.0 - 6.0);
                let b = v(r() * 16.0 - 8.0, r() * 12.0 - 6.0);
                let c = v(r() * 16.0 - 8.0, r() * 12.0 - 6.0);
                let (there, back) = (f.join(a, b).unwrap(), f.join(b, a).unwrap());
                let l = there.length;
                assert!((back.length - l).abs() < 1e-5 * l, "{f:?} {a:?} {b:?}");
                assert!(there.nodes[there.nodes.len() - 1].at.distance(b) < 1e-8 * a.distance(b));
                assert!(there.arrival().distance(back.way() * -1.0) < 1e-3);
                let round = f.join(a, c).unwrap().length + f.join(c, b).unwrap().length;
                assert!(l <= round * (1.0 + 1e-7), "{f:?} {a:?} {b:?} {c:?}");
            }
        }
    }

    #[test]
    fn the_angles_of_a_triangle_miss_two_right_ones_by_its_curvature() {
        // Gauss and Bonnet: the sum of the angles is π + ∫ K dA, here for K dA = −Δ ln λ dx dy.
        let f = field(&[(0.0, 0.0, 0.7), (2.5, 1.0, 0.4)]);
        let corners = [v(1.0, 2.0), v(4.0, 3.0), v(2.0, 4.5)];
        let sides: Vec<Join> = (0..3)
            .map(|i| f.join(corners[i], corners[(i + 1) % 3]).unwrap())
            .collect();
        let sum: f64 = (0..3)
            .map(|i| {
                let (out, back) = (sides[i].way(), sides[(i + 2) % 3].arrival() * -1.0);
                dot(out, back).clamp(-1.0, 1.0).acos()
            })
            .sum();
        let edges: Vec<[(Vec2, Vec2); 2]> = sides
            .iter()
            .flat_map(|s| {
                s.nodes
                    .windows(2)
                    .map(|w| [(w[0].at, w[0].way), (w[1].at, w[1].way)])
            })
            .collect();
        // The total curvature is −∮ ∂ₙ ln λ; along the sides by Simpson's rule.
        let mut total = 0.0;
        for s in &sides {
            for w in s.nodes.windows(2) {
                let h = w[1].s - w[0].s;
                let middle = f.along(&s.nodes, w[0].s + 0.5 * h);
                let part = |n: &Node| {
                    // The outline runs anticlockwise, so the outside is on the right.
                    dot(f.jet(n.at).slope, left(n.way) * -1.0) / f.factor(n.at)
                };
                total -= h / 6.0 * (part(&w[0]) + 4.0 * part(&middle) + part(&w[1]));
            }
        }
        assert!(
            (sum - std::f64::consts::PI - total).abs() < 1e-5,
            "{sum} {total}"
        );
        assert!(total < -0.05);
        // And the area itself, against a fine grid of midpoints.
        let area = f.area(&edges).unwrap();
        let inside = |p: Vec2| {
            let mut odd = false;
            for [(a, _), (b, _)] in &edges {
                if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
                {
                    odd = !odd;
                }
            }
            odd
        };
        let n = 900;
        let cell = 5.0 / f64::from(n);
        let mut count = 0.0;
        for i in 0..n {
            for k in 0..n {
                let p = v((f64::from(i) + 0.5) * cell, (f64::from(k) + 0.5) * cell);
                if inside(p) {
                    count += f.factor(p).powi(2) * cell * cell;
                }
            }
        }
        assert!((area / count - 1.0).abs() < 2e-3, "{area} {count}");
    }

    #[test]
    fn an_outline_round_a_hole_has_no_area() {
        let f = field(&[(0.0, 0.0, 0.5)]);
        let square = [v(-1.0, -1.0), v(1.0, -1.0), v(1.0, 1.0), v(-1.0, 1.0)];
        let edges = |by: Vec2| -> Vec<[(Vec2, Vec2); 2]> {
            (0..4)
                .map(|i| {
                    let (p, q) = (square[i] + by, square[(i + 1) % 4] + by);
                    let u = unit(q - p).unwrap();
                    [(p, u), (q, u)]
                })
                .collect()
        };
        assert_eq!(f.area(&edges(Vec2::ZERO)), None);
        assert!(f.area(&edges(v(3.0, 0.0))).unwrap() > 4.0);
        let flat = field(&[]).area(&edges(Vec2::ZERO)).unwrap();
        assert!((flat - 4.0).abs() < 1e-12);
    }

    #[test]
    fn the_foot_of_a_perpendicular_meets_the_line_at_a_right_angle() {
        let f = field(&[(0.0, 0.0, 1.0)]);
        let line = f.join(v(-5.0, 2.0), v(5.0, 2.5)).unwrap();
        for p in [v(1.0, 5.0), v(-2.0, -1.0), v(0.5, -1.5)] {
            let (s, j) = f.foot(p, &line.nodes).unwrap();
            let n = f.along(&line.nodes, s);
            assert!(dot(n.way, j.way()).abs() < 1e-8);
            for t in [0.2, 0.45, 0.6, 0.9] {
                let other = f.along(&line.nodes, line.length * t).at;
                assert!(f.join(other, p).unwrap().length >= j.length - 1e-9);
            }
        }
    }
}
