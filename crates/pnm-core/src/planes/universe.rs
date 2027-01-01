//! An expanding universe with one dimension of space: `ds² = -dt² + a(t)²·dx²`.
//!
//! A galaxy stays at its `x`; what grows is `a`, how many units of length one of `x` is. `a` is a curve through a few nodes
//! that are shaped by hand, and a power of the time wherever those nodes lie on one: `t^(2/3)` in a universe of matter,
//! `t^(1/2)` in one of radiation. Before the first node and after the last it goes on as such a power. The universe begins
//! at the time 0.
//!
//! The chart has `x` to the right and the time of the galaxies upwards.

use super::laid::{under, Corner as Seen, Raised};
use super::lorentz::{check, supports, Figure, Made, Path, World};
use super::shared::Kept;
use super::{Built, Drawn, Plane};
use crate::geometry::Corners;
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, Vec3};
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

/// Nothing is followed farther than this from the middle of the chart.
const FAR: f64 = 1.0e3;
/// How close to the beginning a path is followed, and how close to it a point can be.
const FIRST: f64 = 1.0e-7;
const EARLIEST: f64 = 0.01;
/// What the nodes may be: times and sizes, and how fast `a` may grow as a power. By hand it is made less steep than a file
/// may have it, since a curve between two universes can be a little steeper than either.
const TIMES: std::ops::RangeInclusive<f64> = 0.1..=10.0;
const SIZES: std::ops::RangeInclusive<f64> = 0.05..=6.5;
const STEEPEST: f64 = 3.0;
const MOST_POWER: f64 = 5.0;
const LEAST_NODES: usize = 2;
/// How many nodes there are at most by hand.
const MOST_NODES: usize = 6;
/// By how much a time has to be later than the one before, as a factor, and how near to its neighbour a node is gone.
const APART: f64 = 1.1;
const NEAREST: f64 = 0.3;

/// The times and weights of Gauss's rule with eight places, for half of the symmetric ones.
const GAUSS: [(f64, f64); 4] = [
    (0.183_434_642_495_649_8, 0.362_683_783_378_361_96),
    (0.525_532_409_916_329, 0.313_706_645_877_887_27),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
];
/// The longest stretch of the logarithm of the time that is added up at once.
const CELL: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Universe {
    /// The nodes of the curve of `a`: each a time and the size then.
    pub nodes: Corners,
}

impl Default for Universe {
    fn default() -> Self {
        Self::growing_as(2.0 / 3.0)
    }
}

/// The names of the universes to begin with.
pub const NAMES: [&str; 3] = ["matter", "radiation", "faster"];

impl Universe {
    /// The universe in which `a` is a power of the time.
    fn growing_as(power: f64) -> Self {
        Self::through([0.5, 1.5, 4.0, 8.0].map(|t: f64| Vec2::new(t, t.powf(power))))
    }

    fn through(nodes: [Vec2; 4]) -> Self {
        Self {
            nodes: Corners::new(&nodes).unwrap_or(Corners::NONE),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "matter" => Self::growing_as(2.0 / 3.0),
            "radiation" => Self::growing_as(0.5),
            // First as with matter, and then ever faster: twice the time is four times the size.
            "faster" => {
                let early = |t: f64| Vec2::new(t, 0.6 * t.powf(2.0 / 3.0));
                let last = early(4.0);
                let late = Vec2::new(8.0, 4.0 * last.y);
                Self::through([early(0.5), early(1.5), last, late])
            }
            _ => return None,
        })
    }

    /// The universe with these nodes, `t, a` of each: the one a change by hand began with. Without any it is this one.
    fn begun(&self, nodes: &[f64]) -> Option<Self> {
        if nodes.is_empty() {
            return Some(*self);
        }
        let (pairs, rest) = nodes.as_chunks::<2>();
        let nodes: Vec<Vec2> = pairs.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        let nodes = Corners::new(&nodes).filter(|_| rest.is_empty())?;
        Some(Self { nodes }).filter(Plane::is_valid)
    }

    /// The curve with its handle `index` dragged to `to`, and where the handle is then: a node, or a place between two that
    /// becomes one. It stops where `a` would shrink or grow too fast. A node that comes to one of its neighbours is gone.
    fn dragged(&self, index: usize, to: Vec2) -> Option<(Vec<Vec2>, Vec2)> {
        let mut nodes = self.nodes.as_slice().to_vec();
        let i = if index < nodes.len() {
            index
        } else {
            let (i, at) = *self.sides().get(index - nodes.len())?;
            nodes.insert(i, at);
            i
        };
        if !to.is_finite() {
            return None;
        }
        let beside = [i.checked_sub(1), Some(i + 1)].map(|k| nodes.get(k?).copied());
        let met = beside.iter().flatten().find(|p| p.distance(to) < NEAREST);
        if let Some(met) = met.filter(|_| nodes.len() > LEAST_NODES) {
            nodes.remove(i);
            return Some((nodes, *met));
        }
        let [before, after] = beside;
        let earliest = before.map_or(*TIMES.start(), |p| p.x * APART);
        let latest = after.map_or(*TIMES.end(), |p| p.x / APART);
        let t = to.x.max(earliest).min(latest);
        // How much larger it is at most after this long.
        let most = |from: f64, to: f64| (to / from).powf(STEEPEST);
        let least = after.map_or(0.0, |p| p.y / most(t, p.x));
        let least = before.map_or(*SIZES.start(), |p| p.y).max(least);
        let largest = before.map_or(f64::INFINITY, |p| p.y * most(p.x, t));
        let largest = after.map_or(*SIZES.end(), |p| p.y).min(largest);
        nodes[i] = Vec2::new(t, to.y.max(least).min(largest));
        let at = nodes[i];
        Some((nodes, at))
    }

    /// The places between two nodes where there is room for another, each with the index it would have.
    fn sides(&self) -> Vec<(usize, Vec2)> {
        let nodes = self.nodes.as_slice();
        if nodes.len() >= MOST_NODES {
            return Vec::new();
        }
        let cosmos = Cosmos::new(*self);
        let between = nodes.windows(2).zip(1..);
        between
            .filter(|(pair, _)| pair[1].x > pair[0].x * APART * APART)
            .map(|(pair, i)| {
                let t = (pair[0].x * pair[1].x).sqrt();
                (i, Vec2::new(t, cosmos.size(t).0))
            })
            .collect()
    }

    /// The nodes of a universe on the way from this one to another, `part` of the way.
    fn toward(&self, other: &Self, part: f64) -> Vec<Vec2> {
        let (from, to) = (Cosmos::new(*self), Cosmos::new(*other));
        let all = self.nodes.as_slice().iter().chain(other.nodes.as_slice());
        let mut times: Vec<f64> = all.map(|p| p.x).collect();
        times.sort_by(f64::total_cmp);
        times.dedup();
        let size = |t: f64| ((1.0 - part) * from.size(t).0.ln() + part * to.size(t).0.ln()).exp();
        times.iter().map(|t| Vec2::new(*t, size(*t))).collect()
    }

    fn solved(self, c: &Construction) -> Rc<Figure<Cosmos>> {
        KEPT.with(|kept| kept.figure(self, c, || Figure::solve(Cosmos::new(self), c)))
    }
}

thread_local! {
    static KEPT: Kept<Universe, Figure<Cosmos>> = const { Kept::new() };
}

/// A node of the curve: the logarithms of its time and size, and the power `a` grows as there.
#[derive(Debug, Clone, Copy)]
struct Knot {
    time: f64,
    size: f64,
    power: f64,
}

/// The conformal time in which the logarithm of the time grows by `over`, while `a` is such a power; `start` is the time by the
/// size at its beginning.
fn by_power(start: f64, power: f64, over: f64) -> f64 {
    let rate = 1.0 - power;
    if rate == 0.0 {
        start * over
    } else {
        start * (rate * over).exp_m1() / rate
    }
}

/// The universe with what is worked out of its curve once.
#[derive(Debug, Clone)]
struct Cosmos {
    knots: Vec<Knot>,
    /// The conformal time since the first node, at logarithms of times from there to the last.
    passed: Vec<(f64, f64)>,
}

impl Cosmos {
    fn new(config: Universe) -> Self {
        let logs: Vec<(f64, f64)> = (config.nodes.as_slice().iter())
            .map(|p| (p.x.ln(), p.y.ln()))
            .collect();
        let powers: Vec<f64> = logs
            .windows(2)
            .map(|p| (p[1].1 - p[0].1) / (p[1].0 - p[0].0))
            .collect();
        let last = powers.len() - 1;
        let knots = logs.iter().enumerate().map(|(i, (time, size))| {
            let power = if i == 0 {
                powers[0]
            } else if i > last {
                powers[last]
            } else {
                // The harmonic mean lets `a` go nowhere down between the nodes.
                let (p, q) = (powers[i - 1], powers[i]);
                if p * q > 0.0 {
                    2.0 * p * q / (p + q)
                } else {
                    0.0
                }
            };
            Knot {
                time: *time,
                size: *size,
                power,
            }
        });
        let mut out = Self {
            knots: knots.collect(),
            passed: vec![(logs[0].0, 0.0)],
        };
        for pair in logs.windows(2) {
            let (from, long) = (pair[0].0, pair[1].0 - pair[0].0);
            let cells = (long / CELL).ceil();
            for i in 1..=cells as usize {
                let (before, sum) = out.passed[out.passed.len() - 1];
                let to = from + long * i as f64 / cells;
                out.passed.push((to, sum + out.cell(before, to)));
            }
        }
        out
    }

    /// `ln a` and the power it grows as, at the logarithm of a time.
    fn growth(&self, time: f64) -> (f64, f64) {
        let after = self.knots.partition_point(|k| k.time <= time);
        let on = |k: &Knot| (k.size + k.power * (time - k.time), k.power);
        if after == 0 {
            return on(&self.knots[0]);
        }
        let Some(q) = self.knots.get(after) else {
            return on(&self.knots[after - 1]);
        };
        let p = self.knots[after - 1];
        let h = q.time - p.time;
        let t = (time - p.time) / h;
        let slope = (q.size - p.size) / h;
        // The cubic through both with the powers they have there.
        let (b, c) = (
            3.0 * slope - 2.0 * p.power - q.power,
            p.power + q.power - 2.0 * slope,
        );
        (
            p.size + h * t * (p.power + t * (b + t * c)),
            p.power + t * (2.0 * b + 3.0 * t * c),
        )
    }

    /// `a` and how fast it grows.
    fn size(&self, t: f64) -> (f64, f64) {
        let (log, power) = self.growth(t.ln());
        let a = log.exp();
        (a, a * power / t)
    }

    /// The conformal time `∫ dt/a` between the logarithms of two times that are close together, with no node between them.
    fn cell(&self, from: f64, to: f64) -> f64 {
        let rate = |v: f64| (v - self.growth(v).0).exp();
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
        let both = |(x, w): &(f64, f64)| w * (rate(middle - half * x) + rate(middle + half * x));
        half * GAUSS.iter().map(both).sum::<f64>()
    }

    /// The conformal time since the first node: light goes as far in `x` as this grows.
    fn conformal(&self, t: f64) -> f64 {
        let v = t.ln();
        let after = self.passed.partition_point(|(u, _)| *u <= v);
        let (from, sum) = self.passed[after.saturating_sub(1)];
        let beyond = |k: &Knot| by_power((k.time - k.size).exp(), k.power, v - k.time);
        sum + if after == 0 {
            beyond(&self.knots[0])
        } else if after == self.passed.len() {
            beyond(&self.knots[self.knots.len() - 1])
        } else {
            self.cell(from, v)
        }
    }

    /// How far in `x` light has come since the beginning; `None` where it came from everywhere.
    fn since_beginning(&self, t: f64) -> Option<f64> {
        let first = self.knots[0];
        let before = (first.time - first.size).exp() / (1.0 - first.power);
        (first.power < 1.0).then(|| self.conformal(t) + before)
    }

    /// How far in `x` light will ever get; `None` where it gets everywhere, if one waits.
    fn until_end(&self, t: f64) -> Option<f64> {
        let last = self.knots[self.knots.len() - 1];
        let after = (last.time - last.size).exp() / (last.power - 1.0);
        let sum = self.passed[self.passed.len() - 1].1;
        (last.power > 1.0).then(|| sum + after - self.conformal(t))
    }
}

impl World for Cosmos {
    fn form(&self, t: f64) -> [f64; 6] {
        let (a, grows) = self.size(t);
        [a * a, 0.0, -1.0, 2.0 * a * grows, 0.0, 0.0]
    }

    fn holds(&self, e: Vec2) -> bool {
        let times = FIRST * (1.0 - PARAMETER_TOLERANCE)..=FAR;
        e.x.abs() <= FAR && times.contains(&e.y)
    }

    fn stride(&self, e: Vec2) -> f64 {
        0.5 * e.y
    }

    fn lay(&self, e: Vec2) -> Vec2 {
        e
    }

    fn read(&self, at: Vec2) -> Option<Vec2> {
        self.holds(at).then_some(at)
    }

    fn light(&self, e: Vec2) -> [Vec2; 2] {
        let way = 1.0 / self.size(e.y).0;
        [Vec2::new(way, 1.0), Vec2::new(-way, 1.0)]
    }

    fn arrival(&self, e: Vec2) -> f64 {
        self.conformal(e.y) + e.x
    }

    fn leaves_late(&self, e: Vec2) -> bool {
        e.y > 1.0
    }

    fn make(&self, what: Built, e: Vec2) -> Option<Made> {
        const ALL: f64 = f64::INFINITY;
        const STILL: Vec2 = Vec2::new(0.0, 1.0);
        let beside = |reach: f64| [reach, -reach].map(|x| Vec2::new(e.x + x, e.y));
        // How far it is: what the size of a horizon measures.
        let apart = |reach: f64| Path::level(self, e, 0.0, reach);
        match what {
            Built::Galaxy => Path::from(self, e, STILL, -ALL, ALL).map(Made::Path),
            Built::ParticleHorizon => {
                let reach = self.since_beginning(e.y)?;
                let light = self.light(e).into_iter();
                let light = light.filter_map(|way| Path::from(self, e, way, -ALL, 0.0));
                let far = beside(reach).into_iter();
                let far = far.filter_map(|at| Path::from(self, at, STILL, -ALL, ALL));
                Some(Made::Picture(
                    light.chain(far).chain(apart(reach)).collect(),
                ))
            }
            Built::EventHorizon => {
                let reach = self.until_end(e.y)?;
                let places = beside(reach);
                // From the right it goes to the left, and from the left to the right.
                let ways = [1, 0].map(|i| self.light(e)[i]);
                let light = places.into_iter().zip(ways);
                let light = light.filter_map(|(at, way)| Path::from(self, at, way, -ALL, ALL));
                Some(Made::Picture(light.chain(apart(reach)).collect()))
            }
            _ => None,
        }
    }

    fn horizon(&self, what: Built, e: Vec2) -> Option<(f64, Vec2)> {
        let reach = match what {
            Built::ParticleHorizon => self.since_beginning(e.y),
            Built::EventHorizon => self.until_end(e.y),
            _ => None,
        }?;
        Some((self.size(e.y).0 * reach, Vec2::new(e.x + reach, e.y)))
    }
}

/// The lines of one galaxy and of one moment, `step` apart, in a window of the chart, and the beginning.
fn grid(lo: Vec2, hi: Vec2, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let low = lo.y.max(0.0);
    if hi.y <= low {
        return out;
    }
    let mut add = |faint: bool, a: Vec2, b: Vec2| {
        out.extend([f64::NAN, f64::from(u8::from(faint)), a.x, a.y, b.x, b.y]);
    };
    let lines = |from: f64, to: f64| {
        let (i, j) = ((from / step).ceil() as i64, (to / step).floor() as i64);
        (i..=j.min(i + 400)).map(move |k| (k != 0, k as f64 * step))
    };
    for (faint, x) in lines(lo.x, hi.x) {
        add(faint, Vec2::new(x, low), Vec2::new(x, hi.y));
    }
    for (faint, t) in lines(low, hi.y) {
        add(faint, Vec2::new(lo.x, t), Vec2::new(hi.x, t));
    }
    out
}

/// How many units of the plane one of space has.
const UNIT: f64 = 2.5;
/// How the universe is rolled up: a turn round it is so many times `2π` of `x`, and its circumference as many times `a`.
const ROUND: f64 = 1.25;
/// The time that is in the middle of the 3D view, and how late and how large it is there at most.
const MIDDLE: f64 = 4.0;
const LATEST: f64 = 9.0;
const WIDEST: f64 = 4.4;
/// How many pieces the surface has round and up.
const ACROSS: usize = 96;
const UP: usize = 48;

impl Cosmos {
    /// Up to when the universe is shown in space.
    fn top(&self) -> f64 {
        if self.size(LATEST).0 <= WIDEST {
            return LATEST;
        }
        let (mut lo, mut hi) = (FIRST, LATEST);
        for _ in 0..50 {
            let middle = 0.5 * (lo + hi);
            if self.size(middle).0 < WIDEST {
                lo = middle;
            } else {
                hi = middle;
            }
        }
        lo
    }

    /// Where an event is in space, `rise` of the way from the flat picture: it is rolled up, and as wide as it is then.
    fn rolled(&self, e: Vec2, rise: f64) -> Vec3 {
        let wide = (1.0 + (self.size(e.y.max(FIRST)).0 - 1.0) * rise) * ROUND / UNIT;
        let up = (e.y - MIDDLE) / UNIT;
        if rise == 0.0 {
            return Vec3::new(0.0, e.x / UNIT, up);
        }
        let (sin, cos) = (rise * e.x / ROUND).sin_cos();
        let out = (cos - 1.0) / rise + rise;
        Vec3::new(wide * out, wide * sin / rise, up)
    }

    /// The surface in rows, each a moment.
    fn rows(&self, rise: f64) -> Vec<Vec<Seen>> {
        let (top, half) = (self.top(), PI * ROUND / rise.max(0.3));
        let row = |i: usize| {
            let t = top * i as f64 / UP as f64;
            let place = |j: usize| Vec2::new(half * (2.0 * j as f64 / ACROSS as f64 - 1.0), t);
            let places = (0..=ACROSS).map(place);
            places.map(|e| (e, self.rolled(e, rise))).collect()
        };
        (0..=UP).map(row).collect()
    }
}

impl Plane for Universe {
    fn is_valid(&self) -> bool {
        let nodes = self.nodes.as_slice();
        nodes.len() >= LEAST_NODES
            && nodes
                .iter()
                .all(|p| TIMES.contains(&p.x) && SIZES.contains(&p.y))
            && nodes.windows(2).all(|p| {
                let (long, grown) = ((p[1].x / p[0].x).ln(), (p[1].y / p[0].y).ln());
                long > PARAMETER_TOLERANCE && (0.0..=MOST_POWER * long).contains(&grown)
            })
    }

    fn is_spacetime(&self) -> bool {
        true
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        supports(
            kind,
            &[Built::Galaxy, Built::ParticleHorizon, Built::EventHorizon],
        )
    }

    fn measures(&self, quantity: Quantity) -> bool {
        matches!(
            quantity,
            Quantity::Distance | Quantity::Length | Quantity::Radius | Quantity::Redshift
        )
    }

    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        check(c)
    }

    /// Before the beginning there is no place: a point there stays at the beginning.
    fn admit(&self, at: Vec2) -> Option<Vec2> {
        let at = Vec2::new(at.x, at.y.max(EARLIEST));
        (at.x.abs() <= FAR && at.y <= FAR).then_some(at)
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        self.solved(c).positions(c)
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.solved(c).paths.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        match c.get(id).map(|o| &o.kind) {
            Some(ObjectKind::Text { .. } | ObjectKind::Measure { .. }) => true,
            _ => self.solved(c).defined(id),
        }
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        self.solved(c).meetings(first, second)
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        self.solved(c).range(curve)
    }

    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        let figure = self.solved(c);
        let path = figure.paths.get(&curve)?;
        Some(path.nearest(&figure.world, near))
    }

    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        self.solved(c).curves(c, pixels_per_unit, tolerance_px)
    }

    fn measurements(&self, c: &Construction, _pixels_per_unit: f64) -> Vec<Measurement> {
        self.solved(c).measurements(c)
    }

    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let cosmos = Cosmos::new(*self);
        let top = cosmos.top();
        // On the way down the rest of the flat picture comes back from above and from the sides.
        let (latest, half) = (top / rise, (PI * ROUND / rise).min(12.0));
        let place = |e: Vec2| (e.y <= latest).then(|| (cosmos.rolled(e, rise), true));
        let raised = Raised {
            unit: UNIT,
            step: 0.125,
            place: &place,
        };
        let high = latest.min(12.0);
        let across = (-6..=6).map(|i| f64::from(i) / 6.0 * PI * ROUND);
        let mut runs: Vec<Vec<Vec2>> = across
            .map(|x| vec![Vec2::new(x, FIRST), Vec2::new(x, high)])
            .collect();
        let moments = (1..).map(f64::from).take_while(|t| *t < high);
        runs.extend(
            moments
                .chain([top])
                .map(|t| vec![Vec2::new(-half, t), Vec2::new(half, t)]),
        );
        let mut out = vec![raised.ground(&runs)];
        out.extend(raised.items(self, c));
        out
    }

    fn skin(&self, rise: f64) -> Vec<f64> {
        let rows = Cosmos::new(*self).rows(rise);
        let mut out = vec![(ACROSS + 1) as f64, ((ACROSS + 1) * (UP + 1)) as f64];
        let places = rows.iter().flatten();
        out.extend(places.flat_map(|(_, at)| [at.x, at.y, at.z, 0.0]));
        out
    }

    fn under(&self, _c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let rows = Cosmos::new(*self).rows(1.0);
        let faces = rows.windows(2).flat_map(|pair| {
            (0..ACROSS).flat_map(move |j| {
                let (a, b) = (pair[0][j], pair[0][j + 1]);
                let (c, d) = (pair[1][j + 1], pair[1][j]);
                [[a, b, c], [a, c, d]]
            })
        });
        under(faces, origin, direction).and_then(|at| self.admit(at))
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((UNIT, 1, Vec2::new(0.0, MIDDLE)))
    }

    fn pulled(
        &self,
        c: &Construction,
        id: ObjectId,
        from: Vec2,
        to: Vec2,
        reach: f64,
    ) -> Option<Vec<f64>> {
        self.solved(c).pulled(c, id, from, to, reach)
    }

    fn ask(&self, c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let flat = |nodes: &[Vec2]| nodes.iter().flat_map(|p| [p.x, p.y]).collect::<Vec<f64>>();
        match (what, with) {
            ("grid", [x0, y0, x1, y1, step]) if *step > 0.0 => {
                grid(Vec2::new(*x0, *y0), Vec2::new(*x1, *y1), *step)
            }
            // What is shown first: from the beginning to the last moment that is shaped by hand.
            ("sides", []) => vec![-7.0, 0.0, 7.0, 0.0, f64::NAN, f64::NAN, -7.0, 8.0, 7.0, 8.0],
            ("preview", [kind, ax, ay, bx, by]) => {
                let figure = self.solved(c);
                let run = figure.preview(*kind, Vec2::new(*ax, *ay), Vec2::new(*bx, *by));
                run.unwrap_or_default()
            }
            // How far off the farthest galaxies are whose light has come to an event, and the nearest whose light of that
            // moment never will.
            ("horizons", [x, y]) => {
                let (cosmos, e) = (Cosmos::new(*self), Vec2::new(*x, *y));
                let both = [Built::ParticleHorizon, Built::EventHorizon];
                let size = |what| cosmos.horizon(what, e).map_or(f64::NAN, |(size, _)| size);
                both.map(size).to_vec()
            }
            // The curve of `a` in `count` steps up to a time, how many numbers that are, and the handles with their kinds.
            ("outline", [until, count]) if (2.0..=1000.0).contains(count) => {
                let cosmos = Cosmos::new(*self);
                let steps = (1..=*count as u32).map(|i| until * f64::from(i) / count);
                let curve = steps.flat_map(|t| [t, cosmos.size(t).0]);
                let mut out = vec![count.floor()];
                out.extend(curve);
                let nodes = self.nodes.as_slice().iter().map(|at| (*at, 0.0));
                let sides = self.sides().into_iter().map(|(_, at)| (at, 1.0));
                out.extend(nodes.chain(sides).flat_map(|(at, kind)| [at.x, at.y, kind]));
                out
            }
            // Where the handle is then, and the nodes; before the drag they were the last numbers.
            ("dragged", [handle, t, a, from @ ..]) => {
                let begun = self.begun(from);
                let dragged = begun.and_then(|u| u.dragged(*handle as usize, Vec2::new(*t, *a)));
                dragged.map_or_else(Vec::new, |(nodes, at)| {
                    [vec![at.x, at.y], flat(&nodes)].concat()
                })
            }
            // The nodes on the way to a universe with a name, which at the end are its own; the last numbers are those it
            // comes from.
            ("toward", [which, part, from @ ..]) => {
                let name = NAMES.get(*which as usize).copied();
                match (name.and_then(Self::named), self.begun(from)) {
                    (Some(other), _) if *part >= 1.0 => flat(other.nodes.as_slice()),
                    (Some(other), Some(begun)) => flat(&begun.toward(&other, *part)),
                    _ => Vec::new(),
                }
            }
            // What the surface in space depends on: one number, which is another one for another curve.
            ("flat", []) => {
                let nodes = flat(self.nodes.as_slice()).into_iter();
                let digest = nodes.fold(0u64, |sum, n| {
                    sum.rotate_left(7).wrapping_mul(31) ^ n.to_bits()
                });
                vec![(digest >> 12) as f64]
            }
            ("name", []) => {
                let name = NAMES
                    .iter()
                    .position(|name| Self::named(name) == Some(*self));
                name.map_or_else(Vec::new, |i| vec![i as f64])
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
