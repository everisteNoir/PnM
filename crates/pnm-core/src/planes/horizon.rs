//! The space about a black hole as it is for those who fall in: one direction of space through its middle, and time.
//!
//! A place is `x`, and its distance from the middle `r = |x|`. The time `T` is the one on the clocks of all who fall from rest
//! far away (the chart of Painlevé and Gullstrand), and with `β = √(2M/r)` the metric is `-dT² + (dx ± β·dT)²`: as if space
//! itself flowed into the hole with the speed `β`, and light went through it with the speed 1. At `r = 2M` it flows as fast as
//! light, and no light gets out. With `M = 0` this is Minkowski's plane.
//!
//! Events are kept as `(T, x)`, for nothing here changes with `T`. They are drawn in this chart, in the one of Penrose, where
//! light goes at 45° and everything has room, or on the way from one to the other.

use super::laid::{under, Raised};
use super::lorentz::{check, supports, Figure, Made, Path, World};
use super::shared::Kept;
use super::{Built, Drawn, Plane, PlaneConfig};
use crate::export::{Scene, ScenePath};
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, ItemKind, Vec3};
use crate::style::{Dash, Style};
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
use std::ops::RangeInclusive;
use std::rc::Rc;

/// How far out, and how long before and after the time 0, events are followed.
const FAR: f64 = 1.0e3;
/// How near the middle paths are followed, where everything ends, and how near to it a point can be.
const MIDDLE: f64 = 1.0e-5;
const NEAREST: f64 = 0.01;
const MASSES: RangeInclusive<f64> = 0.0..=2.0;
/// Holes that are lighter than this are only passed on the way to none at all. Their diagram turns into that of Minkowski's
/// plane.
const LIGHT: f64 = 0.1;
/// How many units of the picture a right angle of the diagrams is, with a hole and without one.
const WIDE: f64 = 1.5;
const OPEN: f64 = 2.0;
/// How far from the middle of Minkowski's plane half of its diagram is.
const HALFWAY: f64 = 2.5;
/// How much the diagram of a hole is stretched along its light: so the line on which everything ends is nearly level.
const LEVEL: f64 = 2.078;
/// How long before the time 0, in times of the mass, and how near to the horizon light is not followed in the diagram.
const LONG: f64 = 48.0;
const NEAR: f64 = 1.0e-7;
/// How near to its far past a point is pulled in the diagram.
const MARGIN: f64 = 2.0e-3;
/// The places and times whose lines are drawn in the diagram are at most this.
const DRAWN: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Horizon {
    pub mass: f64,
    /// How far the picture has come from the chart of those who fall to the diagram of Penrose.
    #[serde(default)]
    pub penrose: f64,
}

impl Default for Horizon {
    fn default() -> Self {
        Self {
            mass: 1.0,
            penrose: 0.0,
        }
    }
}

thread_local! {
    static KEPT: Kept<Horizon, Figure<Horizon>> = const { Kept::new() };
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `asinh(z/2)` for a `z` that is told by its logarithm: nearly `z/2` where it is small, and nearly `ln z` where it is large.
fn soft(log: f64) -> f64 {
    if log > 30.0 {
        log
    } else {
        (log.exp() / 2.0).asinh()
    }
}

/// Where a number that grows from `lo` to `hi` is 0 as exactly as `least`, or the end that is nearer to it.
fn between(mut lo: f64, mut hi: f64, least: f64, number: impl Fn(f64) -> f64) -> f64 {
    let (mut low, mut high) = (number(lo), number(hi));
    if low >= 0.0 {
        return lo;
    }
    if high <= 0.0 {
        return hi;
    }
    for i in 0..200 {
        let share = if i % 3 == 2 { 0.5 } else { low / (low - high) };
        let at = lo + (hi - lo) * share;
        if !(at > lo && at < hi) {
            break;
        }
        let now = number(at);
        if now.abs() <= least {
            return at;
        }
        if now < 0.0 {
            (lo, low) = (at, now);
        } else {
            (hi, high) = (at, now);
        }
    }
    if -low < high {
        lo
    } else {
        hi
    }
}

/// Times and distances by a number that is spread out evenly in the diagrams.
fn spread(n: f64) -> f64 {
    HALFWAY * n.sinh()
}

impl Horizon {
    /// How fast space flows, to the right.
    fn flow(&self, x: f64) -> f64 {
        if self.mass == 0.0 {
            return 0.0;
        }
        -(2.0 * self.mass / x.abs()).sqrt().copysign(x)
    }

    /// Where the horizon is, if there is one.
    fn edge(&self) -> f64 {
        2.0 * self.mass
    }

    /// The least distance from the middle that events have.
    fn inmost(&self) -> f64 {
        if self.mass == 0.0 {
            0.0
        } else {
            MIDDLE
        }
    }

    /// Whether this is a picture to stay with, and not one on the way to another.
    fn rests(&self) -> bool {
        (self.penrose == 0.0 || self.penrose == 1.0)
            && (self.mass == 0.0 || self.mass >= LIGHT || self.penrose == 0.0)
    }

    /// At the distance `r` from a hole: the logarithm of a number that stays the same along light inwards, and of one that does
    /// along light outwards, with its sign, which is negative outside. Both are divided by `4M`.
    fn logs(&self, time: f64, r: f64) -> [(f64, f64); 2] {
        let (t, y) = (time / (4.0 * self.mass), (r / self.edge()).sqrt());
        let inwards = t + y * y / 2.0 - y + y.ln_1p();
        let outwards = -t + y * y / 2.0 + y + (y - 1.0).abs().ln();
        let side = if y < 1.0 { 1.0 } else { -1.0 };
        [(inwards, 1.0), (outwards, side)]
    }

    /// Where the event at the time `time` and the distance `r` is in the diagram of Penrose, by its light: the first number stays
    /// the same along light inwards and the second along light outwards. It is as far out as the first is larger than the
    /// second, and as high up as both together.
    fn diagram(&self, time: f64, r: f64) -> [f64; 2] {
        let open = || [time + r, time - r].map(|n| (n / HALFWAY).atan() * OPEN / FRAC_PI_2);
        if self.mass == 0.0 {
            return open();
        }
        let angles = self.logs(time, r);
        let [p, q] = angles.map(|(log, side)| side * (LEVEL * soft(log)).atan());
        // So the last moment of the inside stands over the middle, and the mirror image is on its other side.
        let whole = [(p + FRAC_PI_4) * WIDE, (q - FRAC_PI_4) * WIDE];
        if self.mass >= LIGHT {
            return whole;
        }
        let (part, open) = (smooth(self.mass / LIGHT), open());
        [0, 1].map(|i| whole[i] * part + open[i] * (1.0 - part))
    }

    /// How far the picture has come to the diagram sideways, and how far up or down. It goes sideways first: so no two events
    /// are ever drawn at one place.
    fn stages(&self) -> (f64, f64) {
        (smooth(2.0 * self.penrose), smooth(2.0 * self.penrose - 1.0))
    }

    /// Where an event is drawn.
    fn drawn(&self, e: Vec2) -> Vec2 {
        if self.penrose == 0.0 {
            return Vec2::new(e.y, e.x);
        }
        let [p, q] = self.diagram(e.x, e.y.abs());
        let (across, up) = self.stages();
        Vec2::new(
            e.y + ((p - q).copysign(e.y) - e.y) * across,
            e.x + (p + q - e.x) * up,
        )
    }

    /// The event that is drawn at a place, or one near it if there is none. At one time what is farther out is drawn farther
    /// out, and of the events that are drawn equally far out the later ones are higher up.
    fn nearest(&self, at: Vec2, inmost: f64) -> Vec2 {
        let (time, r) = (at.y.clamp(-FAR, FAR), at.x.abs());
        if self.penrose == 0.0 {
            return Vec2::new(time, r.clamp(inmost, FAR).copysign(at.x));
        }
        let least = f64::EPSILON * (1.0 + at.length());
        let most = (FAR / HALFWAY).asinh();
        let inner = (inmost / HALFWAY).asinh();
        let out = |time: f64| {
            let off = |n: f64| self.drawn(Vec2::new(time, spread(n))).x - r;
            spread(between(inner, most, least, off))
        };
        let up = self.stages().1;
        let time = if up == 0.0 {
            time
        } else {
            spread(between(-most, most, least, |n| {
                let time = spread(n);
                // What is straight above an event has come to the middle before this time.
                let past = self.drawn(Vec2::new(time, inmost)).x - r;
                if past > 0.0 {
                    return past;
                }
                // Long before, all that is not far out is so near to the horizon that only light can tell it apart.
                let height = 2.0 * self.diagram(time, out(time))[0] - r;
                time + (height - time) * up - at.y
            }))
        };
        Vec2::new(time, out(time).copysign(at.x))
    }

    fn solved(self, c: &Construction) -> Rc<Figure<Self>> {
        KEPT.with(|kept| kept.figure(self, c, || Figure::solve(self, c)))
    }

    /// The same with the time and the place as the chart's coordinates.
    fn falling(self) -> Self {
        Self {
            penrose: 0.0,
            ..self
        }
    }
}

impl World for Horizon {
    fn form(&self, x: f64) -> [f64; 6] {
        if self.mass == 0.0 {
            return [-1.0, 0.0, 1.0, 0.0, 0.0, 0.0];
        }
        let flow = self.flow(x);
        let square = flow * flow;
        [square - 1.0, -flow, 1.0, -square / x, flow / (2.0 * x), 0.0]
    }

    fn holds(&self, e: Vec2) -> bool {
        // Long before, light outwards is so near to the horizon that `r` does not tell it from other light any more, and the
        // diagram would show it where it is not. It is at the border there.
        let blurred = || {
            let y = (e.y.abs() / self.edge()).sqrt();
            e.x < -LONG * self.mass && (y - 1.0).abs() < NEAR
        };
        e.x.abs() <= FAR
            && (self.inmost()..=FAR).contains(&e.y.abs())
            && !(self.penrose > 0.0 && blurred())
    }

    fn stride(&self, e: Vec2) -> f64 {
        if self.mass == 0.0 {
            FAR
        } else {
            0.5 * e.y.abs()
        }
    }

    fn lay(&self, e: Vec2) -> Vec2 {
        self.drawn(e)
    }

    fn read(&self, at: Vec2) -> Option<Vec2> {
        if !at.is_finite() {
            return None;
        }
        let e = self.nearest(at, self.inmost());
        let near = self.drawn(e).distance(at) <= PARAMETER_TOLERANCE * (1.0 + at.length());
        near.then_some(e)
    }

    fn light(&self, e: Vec2) -> [Vec2; 2] {
        let flow = self.flow(e.y);
        [Vec2::new(1.0, flow + 1.0), Vec2::new(1.0, flow - 1.0)]
    }

    fn arrival(&self, e: Vec2) -> f64 {
        if self.mass == 0.0 {
            return e.x + e.y;
        }
        let y = (e.y / self.edge()).sqrt();
        e.x + e.y + 4.0 * self.mass * (y.ln_1p() - y)
    }

    /// On the left of a hole light to the left goes outwards.
    fn mirrored(&self, e: Vec2) -> bool {
        self.mass > 0.0 && e.y < 0.0
    }

    /// Nothing goes through the middle of a hole.
    fn together(&self, a: Vec2, b: Vec2) -> bool {
        self.mass == 0.0 || (a.y > 0.0) == (b.y > 0.0)
    }

    fn leaves_late(&self, e: Vec2) -> bool {
        self.swallows(e) || e.x > FAR - 1.0
    }

    fn swallows(&self, e: Vec2) -> bool {
        self.mass > 0.0 && e.y.abs() < 2.0 * MIDDLE
    }

    /// The last ones may be lost, or take very long. In the diagram the first ones are close to the clocks.
    fn beside(&self, count: usize) -> [(usize, f64, f64); 2] {
        let later = count.saturating_sub(1).min(3);
        [
            (0, 1.0 / 3.0, 1.0 - self.penrose),
            (later, 0.5, self.penrose),
        ]
    }

    fn make(&self, what: Built, e: Vec2) -> Option<Made> {
        const ALL: f64 = f64::INFINITY;
        let path = match what {
            // Without a hole what was at rest stays so.
            Built::Faller => Path::from(self, e, Vec2::new(1.0, self.flow(e.y)), -ALL, ALL),
            // On the horizon only light could do that, and inside nothing.
            Built::Hovering if self.form(e.y)[0] < -PARAMETER_TOLERANCE => {
                Path::level(self, e, -ALL, ALL)
            }
            _ => None,
        };
        path.map(Made::Path)
    }
}

impl Horizon {
    /// The lines of one place and of one moment, `step` apart. In the chart they fill a window, in the diagram there are the
    /// ones near the middle.
    fn grid(&self, lo: Vec2, hi: Vec2, step: f64) -> Vec<f64> {
        let mut out = Vec::new();
        let flat = self.penrose == 0.0;
        let (wide, high) = if flat {
            ((lo.x, hi.x), (lo.y, hi.y))
        } else {
            ((-DRAWN, DRAWN), (-DRAWN, DRAWN))
        };
        // Where a line of the chart is straight it needs two places, and many in the diagram.
        let along = |(lo, hi): (f64, f64)| -> Vec<f64> {
            if flat {
                return vec![lo, hi];
            }
            let end = (FAR / HALFWAY).asinh();
            (-60..=60)
                .map(|i| spread(end * f64::from(i) / 60.0))
                .collect()
        };
        let mut add = |strong: bool, events: &mut dyn Iterator<Item = Vec2>| {
            out.extend([f64::NAN, f64::from(u8::from(!strong))]);
            out.extend(events.flat_map(|e| {
                let at = self.drawn(e);
                [at.x, at.y]
            }));
        };
        let lines = |(from, to): (f64, f64)| {
            let (i, j) = ((from / step).ceil() as i64, (to / step).floor() as i64);
            (i..=j.min(i + 400)).map(move |k| k as f64 * step)
        };
        for x in lines(wide) {
            if x != 0.0 || self.mass == 0.0 {
                let times = along(high);
                add(x == 0.0, &mut times.iter().map(|t| Vec2::new(*t, x)));
            }
        }
        for t in lines(high) {
            let inner = self.inmost();
            // The two sides of a hole are apart in the diagram.
            let sides: &[f64] = if flat { &[0.0] } else { &[-1.0, 1.0] };
            for side in sides {
                let places: Vec<f64> = along(wide)
                    .into_iter()
                    .filter(|x| flat || x * side >= 0.0)
                    .map(|x| if flat { x } else { x.abs().max(inner) * side })
                    .collect();
                add(t == 0.0, &mut places.iter().map(|x| Vec2::new(t, *x)));
            }
        }
        out
    }

    /// The lines at which the picture ends or changes. Before each is its kind, 0 for a horizon, 1 for the middle of a hole and 2
    /// for the border of a diagram, and how strongly it is seen: they come and go with the hole and with the diagram.
    fn edges(&self) -> Vec<f64> {
        let mut out = Vec::new();
        let most = (FAR / HALFWAY).asinh();
        let mut add = |kind: f64, strength: f64, places: &mut dyn Iterator<Item = Vec2>| {
            if strength > 0.0 {
                out.extend([f64::NAN, kind, strength, 0.0]);
                out.extend(places.flat_map(|at| [at.x, at.y]));
            }
        };
        let there = smooth(self.mass / LIGHT);
        let border = smooth(5.0 * self.penrose - 4.0);
        let q = FRAC_PI_2 * WIDE;
        for side in [1.0, -1.0] {
            for (kind, r) in [(0.0, self.edge()), (1.0, MIDDLE)] {
                let times = (-120..=120).map(|i| spread(most * f64::from(i) / 120.0));
                let mut places = times.map(|t| self.drawn(Vec2::new(t, r * side)));
                add(kind, there, &mut places);
            }
            // From the end of the inside down to the far past, out to where space ends and up to the far future.
            let ring = [(0.0, q), (2.0 * q, -q), (3.0 * q, 0.0), (2.0 * q, q)];
            let mut ring = ring.into_iter().map(|(x, y)| Vec2::new(x * side, y));
            add(2.0, border * there, &mut ring);
        }
        let w = 2.0 * OPEN;
        let ring = [(w, 0.0), (0.0, w), (-w, 0.0), (0.0, -w), (w, 0.0)];
        let mut ring = ring.into_iter().map(|(x, y)| Vec2::new(x, y));
        add(2.0, border * (1.0 - there), &mut ring);
        out
    }

    /// The proper time that one who falls from rest far away still has at the distance `r`.
    fn left(&self, r: f64) -> f64 {
        r * (r / self.edge()).sqrt() * 2.0 / 3.0
    }
}

/// How many units of the plane one of space has.
const UNIT: f64 = 2.5;
/// How far up and down the horizon is shown in space, and how many pieces it has round and up.
const HIGH: f64 = 5.0;
const ROUND: usize = 72;
const UP: usize = 12;
/// How high a light cone is in space, how many there are round the hole, and how many lines each has.
const CONE: f64 = 0.9;
const CONES: usize = 6;
const RIBS: usize = 24;

impl Horizon {
    /// Where an event is in space when it is turned round the middle by `angle`; the flat picture stands upright.
    fn turned(e: Vec2, angle: f64, aside: f64) -> Vec3 {
        let (sin, cos) = angle.sin_cos();
        Vec3::new(
            (e.y * sin + aside * cos) / UNIT,
            (e.y * cos - aside * sin) / UNIT,
            e.x / UNIT,
        )
    }

    /// The horizon, a tube round the middle, which is flat at first.
    fn tube(&self, rise: f64) -> Vec<Vec<Vec3>> {
        let row = |i: usize| {
            let time = HIGH * (2.0 * i as f64 / UP as f64 - 1.0);
            let place = |j: usize| {
                let at = Self::turned(
                    Vec2::new(time, self.edge()),
                    TAU * j as f64 / ROUND as f64,
                    0.0,
                );
                Vec3::new(at.x * rise, at.y, at.z)
            };
            (0..=ROUND).map(place).collect()
        };
        (0..=UP).map(row).collect()
    }

    /// The light from an event into all directions of a plane, for as long as it is nearly straight: with the flow its middle
    /// goes inwards. Turned round the hole by `angle`, and `rise` of the way from the two lines it is in the flat picture.
    fn cone(&self, e: Vec2, angle: f64, rise: f64) -> [Vec<Vec<Vec3>>; 2] {
        // It ends before its inner side would reach the middle.
        let flow = self.flow(e.y);
        let room = 0.9 * e.y.abs() / (flow.abs() + 1.0);
        let high = if self.mass == 0.0 {
            CONE
        } else {
            CONE.min(room)
        };
        let tip = Self::turned(e, angle, 0.0);
        let rim: Vec<Vec3> = (0..=RIBS)
            .map(|i| {
                let (sin, cos) = (TAU * i as f64 / RIBS as f64).sin_cos();
                let at = Vec2::new(e.x + high, e.y + high * (flow + cos));
                Self::turned(at, angle, high * sin * rise)
            })
            .collect();
        let faces = rim.windows(2).map(|p| vec![tip, p[0], p[1]]).collect();
        let sides = [0, RIBS / 2].map(|i| vec![tip, rim[i]]);
        let lines = std::iter::once(rim).chain(sides).collect();
        [lines, faces]
    }

    /// The light cones of the events that have both lines of light, all round the hole.
    fn cones(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let figure = self.solved(c);
        let mut out = Vec::new();
        // Without a hole there is nothing to go round.
        let round = rise * smooth(self.mass / LIGHT);
        for object in c.objects.iter().filter(|o| !o.hidden) {
            let ObjectKind::NullLine { through, index: 0 } = object.kind else {
                continue;
            };
            let other = |o: &&crate::GeometryObject| matches!(o.kind, ObjectKind::NullLine { through: at, index: 1 } if at == through);
            let Some(e) = figure.events.get(&through) else {
                continue;
            };
            if !c.objects.iter().any(|o| other(&o) && !o.hidden) {
                continue;
            }
            for k in 0..CONES {
                let angle = TAU * k as f64 / CONES as f64 * round;
                let [lines, faces] = self.cone(*e, angle, rise);
                let strong = if k == 0 { 1.0 } else { 0.55 * round };
                let mut add = |label: Option<String>, runs, opacity: f64| {
                    let mut item = Item::polyline(label, runs);
                    item.id = Some(object.id.0);
                    item.color = object.style.as_ref().and_then(|s| s.color.clone());
                    item.opacity = opacity * strong;
                    out.push(item);
                };
                add(None, lines, 0.9 * rise);
                add(Some("fill".into()), faces, 0.2 * rise);
            }
        }
        out
    }
}

impl Plane for Horizon {
    fn is_valid(&self) -> bool {
        MASSES.contains(&self.mass) && (0.0..=1.0).contains(&self.penrose)
    }

    fn is_spacetime(&self) -> bool {
        true
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        supports(kind, &[Built::Faller, Built::Hovering])
    }

    fn measures(&self, quantity: Quantity) -> bool {
        matches!(
            quantity,
            Quantity::Distance | Quantity::Length | Quantity::Redshift
        )
    }

    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        check(c)
    }

    /// A point stays as near as it can to where nothing is. On the way from one picture to another nothing is put anywhere.
    fn admit(&self, at: Vec2) -> Option<Vec2> {
        if !at.is_finite() || !self.rests() {
            return at.is_finite().then_some(at);
        }
        let inmost = if self.mass == 0.0 { 0.0 } else { NEAREST };
        let put = |at: Vec2| self.drawn(self.nearest(at, inmost));
        let to = put(at);
        if to.distance(at) <= PARAMETER_TOLERANCE * (1.0 + at.length()) {
            return Some(at);
        }
        let short = WIDE * FRAC_PI_4 + MARGIN - (at.x.abs() + at.y) / 2.0;
        if self.penrose == 0.0 || self.mass == 0.0 || short <= 0.0 {
            return Some(to);
        }
        let inside = Vec2::new((at.x.abs() + short).copysign(at.x), at.y + short);
        Some(put(inside))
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

    /// The horizon, the middle and the border of the diagram are part of the picture.
    fn scene(&self, c: &Construction) -> Option<Scene> {
        let mut scene = crate::export_curved::scene(c);
        let whole = self.penrose == 1.0;
        if whole {
            let size = if self.mass == 0.0 {
                Vec2::new(2.0 * OPEN, 2.0 * OPEN)
            } else {
                Vec2::new(3.0 * WIDE * FRAC_PI_2, WIDE * FRAC_PI_2)
            };
            scene.max = size + Vec2::new(0.4, 0.4);
            scene.min = scene.max * -1.0;
        }
        let (lo, hi) = (scene.min, scene.max);
        let mut lines = [Vec::new(), Vec::new(), Vec::new()];
        for run in self.edges().split(|n| n.is_nan()).filter(|r| r.len() > 3) {
            let places = run[3..].chunks(2).map(|p| Vec2::new(p[0], p[1]));
            // In the chart they are upright, and as long as the picture is high.
            let places: Vec<Vec2> = if whole {
                places.collect()
            } else {
                let x = run[3];
                let seen = (lo.x..=hi.x).contains(&x);
                let ends = seen.then_some([Vec2::new(x, lo.y), Vec2::new(x, hi.y)]);
                ends.into_iter().flatten().collect()
            };
            if places.len() > 1 {
                lines[run[0] as usize].push(places);
            }
        }
        let looks = [
            (1.2, Dash::Dashed, 0.7),
            (2.0, Dash::Solid, 0.9),
            (0.9, Dash::Solid, 0.4),
        ];
        for (runs, (width, dash, opacity)) in lines.into_iter().zip(looks) {
            if !runs.is_empty() {
                let style = Style {
                    width: Some(width),
                    dash,
                    opacity: Some(opacity),
                    ..Style::default()
                };
                let path = ScenePath {
                    runs,
                    filled: false,
                    style,
                };
                scene.paths.insert(0, path);
            }
        }
        Some(scene)
    }

    /// In space it is the chart of those who fall that stands upright through the hole.
    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let now = Self {
            penrose: self.penrose * (1.0 - rise),
            ..*self
        };
        let Ok(c) = c.with_plane(PlaneConfig::Horizon(now)) else {
            return Vec::new();
        };
        let place = |at: Vec2| {
            let seen = at.x.abs() <= 12.0 && at.y.abs() <= 9.0;
            seen.then(|| (Vec3::new(0.0, at.x / UNIT, at.y / UNIT), true))
        };
        let raised = Raised {
            unit: UNIT,
            step: 0.5,
            place: &place,
        };
        let mut out = Vec::new();
        if self.mass > 0.0 {
            let tube = now.tube(rise);
            let mut runs: Vec<Vec<Vec3>> =
                (0..=UP).step_by(UP / 4).map(|i| tube[i].clone()).collect();
            runs.extend(
                (0..ROUND)
                    .step_by(ROUND / 12)
                    .map(|j| vec![tube[0][j], tube[UP][j]]),
            );
            let mut ground = raised.ground(&[]);
            ground.kind = ItemKind::Polyline { runs };
            out.push(ground);
            // The middle, where everything ends.
            let mut middle = raised.ground(&[vec![Vec2::new(0.0, -HIGH), Vec2::new(0.0, HIGH)]]);
            middle.opacity = 0.8 * smooth(self.mass / LIGHT);
            out.push(middle);
        }
        out.extend(now.cones(&c, rise));
        out.extend(raised.items(&now, &c));
        out
    }

    fn skin(&self, rise: f64) -> Vec<f64> {
        if self.mass == 0.0 {
            return Vec::new();
        }
        let mut out = vec![(ROUND + 1) as f64, ((ROUND + 1) * (UP + 1)) as f64];
        let places = self.tube(rise).into_iter().flatten();
        out.extend(places.flat_map(|at| [at.x, at.y, at.z, 0.0]));
        out
    }

    fn under(&self, _c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let corner = |x: f64, y: f64| (Vec2::new(x, y), Vec3::new(0.0, x / UNIT, y / UNIT));
        let [a, b, c, d] =
            [(-12.0, -9.0), (12.0, -9.0), (12.0, 9.0), (-12.0, 9.0)].map(|(x, y)| corner(x, y));
        let at = under([[a, b, c], [a, c, d]], origin, direction)?;
        let e = self.falling().read(self.falling().admit(at)?)?;
        self.admit(self.drawn(e))
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((UNIT, 1, Vec2::ZERO))
    }

    /// An event stays the same, at its time and its place, and is drawn elsewhere.
    fn changed(&self, c: &mut Construction) {
        let Some(PlaneConfig::Horizon(was)) = c.geometry.plane else {
            return;
        };
        for object in &mut c.objects {
            if let ObjectKind::Point { position } = &mut object.kind {
                let at = was.read(*position).map_or(*position, |e| self.drawn(e));
                *position = self.admit(at).unwrap_or(at);
            }
        }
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
        match (what, with) {
            ("grid", [x0, y0, x1, y1, step]) if *step > 0.0 => {
                self.grid(Vec2::new(*x0, *y0), Vec2::new(*x1, *y1), *step)
            }
            ("edges", []) => self.edges(),
            // What the surface in space depends on.
            ("flat", []) => vec![self.mass],
            // What is shown first.
            ("sides", []) => {
                let (wide, high) = match (self.penrose > 0.5, self.mass == 0.0) {
                    (false, _) => (7.0, 4.0),
                    (true, true) => (2.0 * OPEN, 2.0 * OPEN),
                    (true, false) => (3.0 * WIDE * FRAC_PI_2, WIDE * FRAC_PI_2),
                };
                vec![-wide, -high, wide, high]
            }
            ("preview", [kind, ax, ay, bx, by]) => {
                let figure = self.solved(c);
                let run = figure.preview(*kind, Vec2::new(*ax, *ay), Vec2::new(*bx, *by));
                run.unwrap_or_default()
            }
            // How far from the middle an event is, how long one who falls through it from rest far away still has, and
            // whether it is on the horizon or inside.
            ("left", [x, y]) => {
                let e = self.read(Vec2::new(*x, *y));
                e.map_or_else(Vec::new, |e| {
                    let inside = self.form(e.y)[0] >= -PARAMETER_TOLERANCE;
                    let r = e.y.abs();
                    vec![r, self.left(r), f64::from(u8::from(inside))]
                })
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
