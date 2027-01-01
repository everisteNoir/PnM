//! An expanding universe with one dimension of space: `ds² = -dt² + a(t)²·dx²`.
//!
//! A galaxy stays at its `x`; what grows is `a`, how many units of length one of `x` is. `a` is a curve through a few nodes
//! that are shaped by hand, and a power of the time wherever those nodes lie on one: `t^(2/3)` in a universe of matter,
//! `t^(1/2)` in one of radiation. Before the first node and after the last it goes on as such a power.
//!
//! With a `bounce` of `b` the time in that curve is `√(t² + b²)`: then `a` is never 0, and the universe was larger before it
//! was smallest. Without one it begins at the time 0.
//!
//! The chart has `x` to the right and a time upwards: that of the galaxies, or the one in which light runs at 45°, which is
//! `η` with `dη = dt/a`. `conformal` leads from one to the other.

use super::lorentz::{common, preview, signals, Figure, Made, Path, World};
use super::raised::Raised;
use super::shared::{packed, Kept};
use super::{Built, Drawn, Plane, PlaneConfig};
use crate::geometry::Corners;
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, Vec3};
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::rc::Rc;

/// Nothing is followed farther than this from the middle of the chart.
const FAR: f64 = 60.0;
/// The first moment there is in a universe with a beginning.
const FIRST: f64 = 1.0e-4;
/// What the nodes may be: times and sizes, how near two times may be to each other, and how fast `a` may grow as a power.
const TIMES: std::ops::RangeInclusive<f64> = 0.1..=40.0;
const SIZES: std::ops::RangeInclusive<f64> = 0.02..=100.0;
const APART: f64 = 1.05;
const MOST_POWER: f64 = 2.5;
const NODES: std::ops::RangeInclusive<usize> = 2..=6;
const MOST_BOUNCE: f64 = 2.0;
/// The times of the nodes that a named universe begins with.
const USUAL_TIMES: [f64; 4] = [0.5, 1.5, 4.0, 8.0];
/// The widest step of the table of conformal times, in the logarithm of the time.
const CELL: f64 = 0.5;
const MOST_SIGNALS: f64 = 100.0;

/// The times and weights of Gauss's rule with eight places, for half of the symmetric ones.
const GAUSS: [(f64, f64); 4] = [
    (0.183_434_642_495_649_8, 0.362_683_783_378_361_96),
    (0.525_532_409_916_329, 0.313_706_645_877_887_27),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Universe {
    /// The nodes of the curve of `a`: each a time and the size then.
    pub nodes: Corners,
    #[serde(default)]
    pub bounce: f64,
    #[serde(default)]
    pub conformal: f64,
}

impl Default for Universe {
    fn default() -> Self {
        Self::growing_as(2.0 / 3.0)
    }
}

impl Universe {
    /// The universe in which `a` is a power of the time.
    pub fn growing_as(power: f64) -> Self {
        let nodes = USUAL_TIMES.map(|t| Vec2::new(t, t.powf(power)));
        Self {
            nodes: Corners::new(&nodes).unwrap_or(Corners::NONE),
            bounce: 0.0,
            conformal: 0.0,
        }
    }

    /// The universes that have a name.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "matter" => Self::growing_as(2.0 / 3.0),
            "radiation" => Self::growing_as(0.5),
            "coasting" => Self::growing_as(1.0),
            "bounce" => Self {
                bounce: 1.0,
                ..Self::growing_as(1.0)
            },
            _ => return None,
        })
    }
}

/// A node of the curve: the logarithms of its time and size, and the power `a` grows as there.
#[derive(Debug, Clone, Copy)]
struct Knot {
    time: f64,
    size: f64,
    power: f64,
}

/// The universe with what is worked out of its curve once.
#[derive(Debug, Clone)]
struct Cosmos {
    config: Universe,
    knots: Vec<Knot>,
    /// Conformal times at places of the variable they are added up in.
    table: Vec<(f64, f64)>,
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
            config,
            knots: knots.collect(),
            table: Vec::new(),
        };
        out.table = out.added_up();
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

    /// The time in the curve of `a`.
    fn since(&self, t: f64) -> f64 {
        t.hypot(self.config.bounce)
    }

    /// `a` and how fast it grows.
    fn size(&self, t: f64) -> (f64, f64) {
        let since = self.since(t);
        let (log, power) = self.growth(since.ln());
        let a = log.exp();
        (a, a * power / since * (t / since))
    }

    /// The variable in which conformal times are added up: the logarithm of the time, or what goes over into it far from a
    /// bounce.
    fn variable(&self, t: f64) -> f64 {
        if self.config.bounce > 0.0 {
            (t / self.config.bounce).asinh()
        } else {
            t.ln()
        }
    }

    /// The conformal time that passes between two places of that variable, with no node between them.
    fn passed(&self, from: f64, to: f64) -> f64 {
        let b = self.config.bounce;
        let rate = |v: f64| {
            let since = if b > 0.0 { b * v.cosh() } else { v.exp() };
            since / self.growth(since.ln()).0.exp()
        };
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
        let both = |(x, w): &(f64, f64)| w * (rate(middle - half * x) + rate(middle + half * x));
        half * GAUSS.iter().map(both).sum::<f64>()
    }

    fn added_up(&self) -> Vec<(f64, f64)> {
        let b = self.config.bounce;
        let (lo, hi) = if b > 0.0 {
            (self.variable(-4.0 * FAR), self.variable(4.0 * FAR))
        } else {
            (self.variable(FIRST / 4.0), self.variable(4.0 * FAR))
        };
        let mut cuts = vec![lo, hi, self.variable(1.0)];
        for knot in &self.knots {
            let since = knot.time.exp();
            if b == 0.0 {
                cuts.push(knot.time);
            } else if since > b {
                let v = (since / b).acosh();
                cuts.extend([-v, v]);
            }
        }
        cuts.retain(|v| (lo..=hi).contains(v));
        cuts.sort_by(f64::total_cmp);
        let mut table = vec![(lo, 0.0)];
        for pair in cuts.windows(2) {
            let steps = ((pair[1] - pair[0]) / CELL).ceil();
            for i in 1..=steps as usize {
                let v = pair[0] + (pair[1] - pair[0]) * i as f64 / steps;
                let (from, sum) = table[table.len() - 1];
                table.push((v, sum + self.passed(from, v)));
            }
        }
        // It is 1 at the time 1, as the time of the galaxies is.
        let one = self.variable(1.0);
        let now = (table.iter()).min_by(|p, q| (p.0 - one).abs().total_cmp(&(q.0 - one).abs()));
        let shift = 1.0 - now.map_or(0.0, |(_, sum)| *sum);
        table.iter().map(|(v, sum)| (*v, sum + shift)).collect()
    }

    fn conformal(&self, t: f64) -> f64 {
        let v = self.variable(t);
        let after = self.table.partition_point(|(u, _)| *u <= v);
        let (from, sum) = self.table[after.saturating_sub(1)];
        sum + self.passed(from, v)
    }

    /// The conformal time of the beginning; `None` where there is none, or where it is infinitely long ago.
    fn beginning(&self) -> Option<f64> {
        let first = self.knots[0];
        if self.config.bounce > 0.0 || first.power >= 1.0 {
            return None;
        }
        let (a, _) = self.size(FIRST);
        Some(self.conformal(FIRST) - FIRST / (a * (1.0 - first.power)))
    }

    /// The conformal time that never comes; `None` where light gets as far as one waits for it.
    fn end(&self) -> Option<f64> {
        let last = self.knots[self.knots.len() - 1];
        let t = 2.0 * FAR;
        (last.power > 1.0).then(|| {
            let (a, _) = self.size(t);
            // Far from a bounce the time in the curve is the time.
            self.conformal(t) + t / (a * (last.power - 1.0))
        })
    }

    /// The height at which a moment is drawn.
    fn height(&self, t: f64) -> f64 {
        let share = self.config.conformal;
        if share == 0.0 {
            return t;
        }
        (1.0 - share) * t + share * self.conformal(t)
    }

    /// The moment that is drawn at a height.
    fn moment(&self, height: f64) -> Option<f64> {
        let share = self.config.conformal;
        let (mut lo, mut hi) = (self.earliest() / 2.0, 2.0 * FAR);
        if self.config.bounce > 0.0 {
            lo = -hi;
        }
        if share == 0.0 {
            return (lo..=hi).contains(&height).then_some(height);
        }
        if !(self.height(lo)..=self.height(hi)).contains(&height) {
            return None;
        }
        let mut t = height.clamp(lo, hi);
        for _ in 0..200 {
            let off = self.height(t) - height;
            if off > 0.0 {
                hi = t;
            } else {
                lo = t;
            }
            let pace = (1.0 - share) + share / self.size(t).0;
            let next = t - off / pace;
            let next = if next > lo && next < hi {
                next
            } else {
                (lo + hi) / 2.0
            };
            if off == 0.0 || (next - t).abs() <= f64::EPSILON * t.abs() {
                break;
            }
            t = next;
        }
        Some(t)
    }

    fn earliest(&self) -> f64 {
        if self.config.bounce > 0.0 {
            -FAR
        } else {
            FIRST
        }
    }

    /// Light that leaves or reaches an event, exactly: where it is at another moment.
    fn light_at(&self, e: Vec2, index: usize, t: f64) -> Vec2 {
        let way = if index == 0 { 1.0 } else { -1.0 };
        Vec2::new(e.x + way * (self.conformal(t) - self.conformal(e.y)), t)
    }

    /// The lengths, at the moment of an event, to the farthest galaxies whose light has come there, and to the nearest whose
    /// light will never come.
    fn horizons(&self, e: Vec2) -> [Option<f64>; 2] {
        let (a, now) = (self.size(e.y).0, self.conformal(e.y));
        [
            self.beginning().map(|begun| a * (now - begun)),
            self.end().map(|end| a * (end - now)),
        ]
    }
}

impl World for Cosmos {
    fn form(&self, t: f64) -> [f64; 6] {
        let (a, grows) = self.size(t);
        [a * a, 0.0, -1.0, 2.0 * a * grows, 0.0, 0.0]
    }

    fn holds(&self, e: Vec2) -> bool {
        e.x.abs() <= FAR && e.y <= FAR && e.y >= self.earliest() * (1.0 - PARAMETER_TOLERANCE)
            || e.x.abs() <= FAR && self.config.bounce > 0.0 && e.y.abs() <= FAR
    }

    fn lay(&self, e: Vec2) -> Vec2 {
        Vec2::new(e.x, self.height(e.y))
    }

    fn read(&self, at: Vec2) -> Option<Vec2> {
        let e = Vec2::new(at.x, self.moment(at.y)?);
        self.holds(e).then_some(e)
    }

    fn light(&self, e: Vec2) -> [Vec2; 2] {
        let way = 1.0 / self.size(e.y).0;
        [Vec2::new(way, 1.0), Vec2::new(-way, 1.0)]
    }

    fn rest(&self, _e: Vec2) -> Vec2 {
        Vec2::new(0.0, 1.0)
    }
}

struct Solved {
    cosmos: Rc<Cosmos>,
    figure: Figure,
}

thread_local! {
    static KEPT: Kept<Universe, Solved> = const { Kept::new() };
    static COSMOS: Kept<Universe, Cosmos> = const { Kept::new() };
}

impl Universe {
    fn cosmos(self) -> Rc<Cosmos> {
        COSMOS.with(|kept| kept.figure(self, &Construction::new(), || Cosmos::new(self)))
    }

    fn solved(self, c: &Construction) -> Rc<Solved> {
        KEPT.with(|kept| {
            kept.figure(self, c, || {
                let cosmos = self.cosmos();
                let figure = Figure::solve(&*cosmos, c, &|figure, what, of, numbers| {
                    made(&cosmos, figure, what, of, numbers)
                });
                Solved { cosmos, figure }
            })
        })
    }
}

/// What only this geometry builds.
fn made(
    cosmos: &Cosmos,
    figure: &Figure,
    what: Built,
    of: &[ObjectId],
    numbers: &[f64],
) -> Option<Made> {
    let all = f64::INFINITY;
    let event = |i: usize| figure.events.get(of.get(i)?).copied();
    let straight = |from: Vec2, to: Vec2| Path::between(cosmos, from, to, 0.0, 1.0);
    match what {
        Built::Galaxy => {
            let e = event(0)?;
            Path::from(cosmos, e, cosmos.rest(e), -all, all).map(Made::Path)
        }
        Built::LightCone => {
            let e = event(0)?;
            let both = cosmos.light(e).into_iter();
            let both = both.filter_map(|way| Path::from(cosmos, e, way, -all, all));
            Some(Made::Picture(both.collect()))
        }
        // The light that has come since the beginning, and the galaxies it comes from.
        Built::ParticleHorizon => {
            let e = event(0)?;
            let reach = cosmos.conformal(e.y) - cosmos.beginning()?;
            let mut out = Vec::new();
            for (index, way) in cosmos.light(e).into_iter().enumerate() {
                out.extend(Path::from(cosmos, e, way, -all, 0.0));
                let x = e.x + if index == 0 { -reach } else { reach };
                let far = Vec2::new(x, e.y);
                out.extend(Path::from(cosmos, far, cosmos.rest(far), -all, all));
            }
            Some(Made::Picture(out))
        }
        // The last light that reaches the galaxy of the event, if one waits for ever.
        Built::EventHorizon => {
            let e = event(0)?;
            let reach = cosmos.end()? - cosmos.conformal(e.y);
            let sides = [1.0, -1.0].into_iter().enumerate();
            let paths = sides.filter_map(|(i, way)| {
                let at = Vec2::new(e.x + way * reach, e.y);
                Path::from(cosmos, at, cosmos.light(at)[1 - i], -all, all)
            });
            Some(Made::Picture(paths.collect()))
        }
        Built::Signals => {
            let (from, to) = (figure.paths.get(of.first()?)?, figure.paths.get(of.get(1)?)?);
            let [every, count] = numbers else {
                return None;
            };
            Some(Made::Picture(signals(cosmos, from, to, *every, *count as usize)))
        }
        // The way light takes from the earlier event to the galaxy of the later one.
        #[allow(unreachable_patterns)]
        _ => straight(event(0)?, event(1)?).map(Made::Path),
    }
}

/// The lines of one place and of one moment, `step` apart, in a window of the chart.
fn grid(cosmos: &Cosmos, lo: Vec2, hi: Vec2, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let bottom = cosmos.height(cosmos.earliest());
    let low = lo.y.max(bottom);
    let mut add = |fades: f64, a: Vec2, b: Vec2| {
        out.extend([f64::NAN, fades, a.x, a.y, b.x, b.y]);
    };
    let (Some(first), Some(last)) = (
        cosmos.moment(low.max(cosmos.height(cosmos.earliest()))),
        cosmos.moment(hi.y.min(cosmos.height(FAR))),
    ) else {
        return Vec::new();
    };
    let lines = |from: f64, to: f64| {
        let (i, j) = ((from / step).ceil() as i64, (to / step).floor() as i64);
        (i..=j.min(i + 400)).map(move |k| (k, k as f64 * step))
    };
    for (k, x) in lines(lo.x, hi.x) {
        add(f64::from(u8::from(k != 0)), Vec2::new(x, low), Vec2::new(x, hi.y));
    }
    for (_, t) in lines(first, last) {
        let y = cosmos.height(t);
        add(1.0, Vec2::new(lo.x, y), Vec2::new(hi.x, y));
    }
    if cosmos.config.bounce == 0.0 && (lo.y..=hi.y).contains(&bottom) {
        add(0.0, Vec2::new(lo.x, bottom), Vec2::new(hi.x, bottom));
    }
    out
}

/// How many units of the plane one of space has.
const UNIT: f64 = 2.5;
/// How the universe is rolled up: its circumference is `2π·a·ROUND`, so that much of `x` goes round it once.
const ROUND: f64 = 1.0;
/// The height in the chart that is in the middle of the 3D view.
const MIDDLE: f64 = 4.0;

impl Cosmos {
    /// How far up the surface whose circumference is `a` a moment is. Where `a` grows faster than the surface could widen, it
    /// has none.
    fn up(&self, t: f64) -> Option<f64> {
        // As long a way along the surface as the time takes.
        let slope = |t: f64| (1.0 - (ROUND * self.size(t).1).powi(2)).max(0.0).sqrt();
        if (ROUND * self.size(t).1).abs() > 1.0 {
            return None;
        }
        let (from, to) = (self.widest_start(t), t);
        let steps = (((to - from).abs() / 0.25).ceil()).max(1.0) as usize;
        let h = (to - from) / steps as f64;
        let cell = |i: usize| {
            let middle = from + h * (i as f64 + 0.5);
            let both = |(x, w): &(f64, f64)| {
                w * (slope(middle - h / 2.0 * x) + slope(middle + h / 2.0 * x))
            };
            h / 2.0 * GAUSS.iter().map(both).sum::<f64>()
        };
        Some(from + (0..steps).map(cell).sum::<f64>())
    }

    /// The moment from which the surface is measured up: 0 with a bounce, else the first at which it is there.
    fn widest_start(&self, t: f64) -> f64 {
        if self.config.bounce > 0.0 {
            return 0.0;
        }
        let there = |t: f64| (ROUND * self.size(t).1).abs() <= 1.0;
        if there(FIRST) {
            return 0.0_f64.max(FIRST);
        }
        let (mut lo, mut hi) = (FIRST, t);
        for _ in 0..60 {
            let middle = (lo * hi).sqrt();
            if there(middle) {
                hi = middle;
            } else {
                lo = middle;
            }
        }
        hi
    }

    fn rolled(&self, at: Vec2, rise: f64) -> Option<Vec3> {
        let flat = Vec3::new(0.0, at.x / UNIT, (at.y - MIDDLE) / UNIT);
        if rise == 0.0 {
            return Some(flat);
        }
        let e = self.read(at)?;
        let (up, a) = (self.up(e.y)?, self.size(e.y).0);
        let (sin, cos) = (e.x / ROUND).sin_cos();
        let out = a * ROUND / UNIT;
        let round = Vec3::new(out * cos, out * sin, (up - MIDDLE) / UNIT);
        Some(flat.add(round.sub(flat).scale(rise)))
    }
}

impl Plane for Universe {
    fn is_valid(&self) -> bool {
        let nodes = self.nodes.as_slice();
        NODES.contains(&nodes.len())
            && nodes.iter().all(|p| TIMES.contains(&p.x) && SIZES.contains(&p.y))
            && nodes.windows(2).all(|p| {
                let (long, grown) = (p[1].x / p[0].x, p[1].y / p[0].y);
                long >= APART && grown >= 1.0 && grown.ln() <= MOST_POWER * long.ln()
            })
            && (0.0..=MOST_BOUNCE).contains(&self.bounce)
            && (0.0..=1.0).contains(&self.conformal)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        match kind {
            ObjectKind::Built { what, of, numbers } => match what {
                Built::Galaxy
                | Built::LightCone
                | Built::ParticleHorizon
                | Built::EventHorizon => of.len() == 1 && numbers.is_empty(),
                Built::Signals => {
                    of.len() == 2
                        && matches!(numbers[..], [every, count]
                            if every > 0.0 && (1.0..=MOST_SIGNALS).contains(&count) && count.fract() == 0.0)
                }
                #[allow(unreachable_patterns)]
                _ => false,
            },
            _ => common(kind),
        }
    }

    fn measures(&self, quantity: Quantity) -> bool {
        matches!(
            quantity,
            Quantity::Distance | Quantity::Length | Quantity::Redshift
        )
    }

    /// Every picture is made of points, and signals go from one path to another.
    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        super::fits(c, &|what| match what {
            Built::Signals => super::Role::Curve,
            _ => super::Role::Point,
        })
    }

    /// Before the beginning there is no place: a point there is at the beginning.
    fn admit(&self, at: Vec2) -> Option<Vec2> {
        let cosmos = self.cosmos();
        if cosmos.read(at).is_some() {
            return Some(at);
        }
        let first = Vec2::new(at.x, cosmos.height(cosmos.earliest()));
        (at.y < first.y && cosmos.read(first).is_some()).then_some(first)
    }

    fn takes(&self, at: Vec2) -> bool {
        self.cosmos().read(at).is_some()
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        let solved = self.solved(c);
        let events = solved.figure.events.iter();
        let mut out: HashMap<_, _> = events
            .map(|(id, e)| (*id, solved.cosmos.lay(*e)))
            .collect();
        super::exact(c, &mut out);
        out
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.solved(c).figure.paths.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        match c.get(id).map(|o| &o.kind) {
            Some(ObjectKind::Text { .. } | ObjectKind::Measure { .. }) => true,
            _ => self.solved(c).figure.defined(id),
        }
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let solved = self.solved(c);
        let paths = &solved.figure.paths;
        let Some((a, b)) = paths.get(&first).zip(paths.get(&second)) else {
            return Vec::new();
        };
        let met = super::lorentz::meetings(&*solved.cosmos, a, b);
        met.iter().map(|n| solved.cosmos.lay(n.at)).collect()
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        Some(self.solved(c).figure.paths.get(&curve)?.range())
    }

    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        let solved = self.solved(c);
        Some(solved.figure.paths.get(&curve)?.nearest(&*solved.cosmos, near))
    }

    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        let solved = self.solved(c);
        let tolerance = tolerance_px / pixels_per_unit.max(f64::MIN_POSITIVE);
        solved.figure.curves(&*solved.cosmos, c, tolerance)
    }

    fn measurements(&self, c: &Construction, _pixels_per_unit: f64) -> Vec<Measurement> {
        let solved = self.solved(c);
        let cosmos = &solved.cosmos;
        // Light is stretched as much as everything has grown while it was on its way.
        let redshift = |quantity: Quantity, a: Vec2, b: Vec2| {
            let (first, last) = if a.y <= b.y { (a, b) } else { (b, a) };
            (quantity == Quantity::Redshift).then(|| cosmos.size(last.y).0 / cosmos.size(first.y).0)
        };
        solved.figure.measurements(&**cosmos, c, &redshift)
    }

    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let cosmos = self.cosmos();
        let place = |p: Vec2| Some((cosmos.rolled(p, rise)?, true));
        let raised = Raised {
            unit: UNIT,
            step: 0.125,
            place: &place,
        };
        let round = std::f64::consts::PI * ROUND;
        let (bottom, top) = (cosmos.height(cosmos.earliest()), cosmos.height(8.0));
        let across = (-6..=6).map(|i| f64::from(i) / 6.0 * round);
        let mut runs: Vec<Vec<Vec2>> = across
            .map(|x| vec![Vec2::new(x, bottom), Vec2::new(x, top)])
            .collect();
        let moments = if self.bounce > 0.0 { -8..=8 } else { 0..=8 };
        runs.extend(moments.map(|t| {
            let y = cosmos.height(f64::from(t).max(cosmos.earliest()));
            vec![Vec2::new(-round, y), Vec2::new(round, y)]
        }));
        let mut out = vec![raised.ground(&runs)];
        out.extend(raised.items(self, c));
        out
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((UNIT, 1, Vec2::new(0.0, MIDDLE)))
    }

    /// Every event stays at its galaxy and its moment.
    fn changed(&self, c: &mut Construction) {
        let Some(PlaneConfig::Universe(was)) = c.geometry.plane else {
            return;
        };
        let (old, new) = (was.cosmos(), self.cosmos());
        for object in &mut c.objects {
            if let ObjectKind::Point { position } = &mut object.kind {
                if let Some(e) = old.read(*position) {
                    let at = new.lay(Vec2::new(e.x, e.y.max(new.earliest())));
                    *position = self.admit(at).unwrap_or(at);
                }
            }
        }
    }

    fn ask(&self, _c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let cosmos = self.cosmos();
        match (what, with) {
            ("grid", [x0, y0, x1, y1, step]) if *step > 0.0 => {
                grid(&cosmos, Vec2::new(*x0, *y0), Vec2::new(*x1, *y1), *step)
            }
            ("preview", [kind, ax, ay, bx, by]) => {
                preview(&*cosmos, *kind, Vec2::new(*ax, *ay), Vec2::new(*bx, *by))
                    .unwrap_or_default()
            }
            ("cone", [x, y]) => {
                let Some(e) = cosmos.read(Vec2::new(*x, *y)) else {
                    return Vec::new();
                };
                let run = |index: usize| {
                    let (lo, hi) = (cosmos.earliest(), FAR);
                    let steps = (0..=240).map(|i| f64::from(i) / 240.0);
                    let moments = steps.map(|part| {
                        let (bottom, top) = (cosmos.height(lo), cosmos.height(hi));
                        cosmos.moment(bottom + (top - bottom) * part)
                    });
                    let moments = moments.flatten();
                    moments
                        .map(|t| cosmos.lay(cosmos.light_at(e, index, t)))
                        .collect::<Vec<Vec2>>()
                };
                packed(&[run(0), run(1)])
            }
            ("horizons", [x, y]) => {
                let e = cosmos.read(Vec2::new(*x, *y));
                let both = e.map_or([None; 2], |e| cosmos.horizons(e));
                both.iter().map(|d| d.unwrap_or(f64::NAN)).collect()
            }
            // The curve of `a` for its editor: `count` steps from one time to another.
            ("size", [from, to, count]) if (1.0..=1000.0).contains(count) => {
                let steps = (0..=*count as u32).map(|i| from + (to - from) * f64::from(i) / count);
                let there = steps.filter(|t| *t >= cosmos.earliest());
                there.flat_map(|t| [t, cosmos.size(t).0]).collect()
            }
            // The bounce and the nodes of a universe with a name, by its number.
            ("named", [which]) => {
                const NAMES: [&str; 4] = ["matter", "radiation", "coasting", "bounce"];
                let name = NAMES.get(*which as usize);
                let Some(named) = name.and_then(|name| Self::named(name)) else {
                    return Vec::new();
                };
                let nodes = named.nodes.as_slice().iter().flat_map(|p| [p.x, p.y]);
                std::iter::once(named.bounce).chain(nodes).collect()
            }
            // From which moment on the universe can be rolled up in space.
            ("rolled_from", []) => vec![cosmos.widest_start(FAR)],
            _ => Vec::new(),
        }
    }
}
