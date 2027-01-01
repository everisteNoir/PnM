//! Inversive geometry: the plane with one point at infinity, on which circles and lines are one kind of thing.
//!
//! A point is a pair of complex numbers `z : w` that counts as `z / w`, so infinity is `1 : 0` and needs no case of its
//! own. A circle or line is the form `a |z|² + 2 Re(b̄ z) + d = 0`, four numbers with the product
//! `b · b' - (a d' + a' d) / 2`: of two circles of size 1 it is the cosine of the angle they cross at, 1 or -1 where they
//! touch. A point has such a form too, of size 0, so "through a point" and "at right angles to a circle" are one linear
//! condition. A Möbius map is a complex 2 × 2 matrix, and a curve is the image of the real line under one, which gives
//! every curve a parameter that goes along with it.
//!
//! The document keeps the figure as it was built. How it is shown, moved by the flow and by a turn of the Riemann sphere,
//! is a Möbius map of the picture alone (see [`MotionConfig`]).

mod limit;

use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::export::clip_parameters;
use crate::geometry::{GeometryConfig, GeometryFamily};
use crate::hsurface::FADING_SOLIDS;
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, Vec3};
use crate::view::{divide, times};
use crate::{
    cross, Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2,
    MAX_ABS_COORDINATE, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};

/// The radius of the circle of the plane that is the equator of the Riemann sphere.
pub const EQUATOR: f64 = 4.0;
/// Where the flow comes from and goes to until two points are chosen for it.
const POLES: [Vec2; 2] = [Vec2 { x: -4.0, y: 0.0 }, Vec2 { x: 4.0, y: 0.0 }];
/// How much the flow stretches near its poles, in powers of e, at its ends.
const STRETCH: f64 = 2.5;
/// How many circles a Steiner chain has.
pub const CHAIN: std::ops::RangeInclusive<u8> = 3..=36;
/// How deep the gaps of a packing are filled at most.
pub const MOST_DEPTH: u8 = 9;
/// How many steps a group repeats a figure at most, and the most mirrors and maps it has and objects it repeats.
pub const MOST_STEPS: u8 = 60;
pub const MOST_MADE_OF: usize = 8;
/// Circles of a packing smaller than this many pixels are left out, and what lies in the gaps beside them.
const LEAST_CIRCLE_PX: f64 = 1.1;
/// Two points of the sphere nearer than this are one.
const SAME: f64 = 1e-10;
/// A circle with a larger radius, in pixels, is followed like a line.
const LINE_PX: f64 = 2.0e5;
/// As far as a line is drawn, in pixels and in units.
const REACH_PX: f64 = 1.0e6;
const REACH: f64 = 1.0e4;
/// The lines of flow drawn round its poles.
const ORBITS: usize = 12;
/// How strongly these are drawn: they are the ground of the figure, not part of it.
pub(crate) const FLOW_OPACITY: f64 = 0.4;
/// The least gap between two lines of the grid, in pixels; where they would be closer only each fifth is drawn.
const LEAST_GAP_PX: f64 = 9.0;

fn conj(z: Vec2) -> Vec2 {
    Vec2::new(z.x, -z.y)
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn unit(angle: f64) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

fn heading(z: Vec2) -> f64 {
    z.y.atan2(z.x)
}

const ONE: Vec2 = Vec2 { x: 1.0, y: 0.0 };

/// A point of the plane or the one at infinity: `z / w`, with `|z|² + |w|² = 1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    z: Vec2,
    w: Vec2,
}

impl Spot {
    const INFINITY: Self = Self {
        z: ONE,
        w: Vec2::ZERO,
    };

    fn new(z: Vec2, w: Vec2) -> Self {
        let size = z.length().hypot(w.length());
        Self {
            z: z * (1.0 / size),
            w: w * (1.0 / size),
        }
    }

    fn of(p: Vec2) -> Self {
        Self::new(p, ONE)
    }

    /// Its place in the plane; none at infinity.
    fn at(self) -> Option<Vec2> {
        Some(divide(self.z, self.w)).filter(|p| p.is_valid())
    }

    /// `z w' - z' w`: 0 when the two are the same point.
    fn against(self, other: Self) -> Vec2 {
        times(self.z, other.w) - times(other.z, self.w)
    }

    fn is(self, other: Self) -> bool {
        self.against(other).length() <= SAME
    }

    /// The circle of radius 0 that it is.
    fn form(self) -> Cycle {
        Cycle {
            a: dot(self.w, self.w),
            b: times(self.z, conj(self.w)) * -1.0,
            d: dot(self.z, self.z),
        }
    }

    /// Its place on the unit sphere, infinity at the top and the origin at the bottom.
    fn on_sphere(self) -> Vec3 {
        let w = self.w * EQUATOR;
        let (up, down) = (dot(self.z, self.z), dot(w, w));
        let flat = times(self.z, conj(w)) * 2.0;
        let size = up + down;
        Vec3::new(flat.x / size, flat.y / size, (up - down) / size)
    }

    fn from_sphere(p: Vec3) -> Self {
        let flat = Vec2::new(p.x, p.y);
        // The nearer pole gives the better numbers.
        if p.z > 0.0 {
            Self::new(Vec2::new((1.0 + p.z) * EQUATOR, 0.0), conj(flat))
        } else {
            Self::new(flat * EQUATOR, Vec2::new(1.0 - p.z, 0.0))
        }
    }
}

/// The circle or line `a |z|² + 2 Re(b̄ z) + d = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cycle {
    a: f64,
    b: Vec2,
    d: f64,
}

/// The real line.
const REAL: Cycle = Cycle {
    a: 0.0,
    b: Vec2 { x: 0.0, y: 1.0 },
    d: 0.0,
};

impl Cycle {
    fn dot(self, other: Self) -> f64 {
        dot(self.b, other.b) - (self.a * other.d + other.a * self.d) * 0.5
    }

    fn scaled(self, by: f64) -> Self {
        Self {
            a: self.a * by,
            b: self.b * by,
            d: self.d * by,
        }
    }

    fn plus(self, other: Self) -> Self {
        Self {
            a: self.a + other.a,
            b: self.b + other.b,
            d: self.d + other.d,
        }
    }

    fn largest(self) -> f64 {
        self.a.abs().max(self.b.length()).max(self.d.abs())
    }

    /// The same circle with size 1; none when it has no real points.
    fn sized(self) -> Option<Self> {
        let whole = self.largest();
        let one = self.scaled(1.0 / whole);
        let size = one.dot(one);
        (whole > 0.0 && size > RELATIVE_TOLERANCE).then(|| one.scaled(1.0 / size.sqrt()))
    }

    /// The point a circle of size 0 is.
    fn spot(self) -> Spot {
        if self.a.abs() >= self.d.abs() {
            Spot::new(self.b * -1.0, Vec2::new(self.a, 0.0))
        } else {
            Spot::new(Vec2::new(self.d, 0.0), conj(self.b) * -1.0)
        }
    }

    /// The inversion in this circle, as the matrix that is applied to `z̄ : w̄`.
    fn mirror(self) -> [Vec2; 4] {
        [
            self.b * -1.0,
            Vec2::new(-self.d, 0.0),
            Vec2::new(self.a, 0.0),
            conj(self.b),
        ]
    }

    fn image(self, s: Spot) -> Spot {
        let [a, b, c, d] = self.mirror();
        let (z, w) = (conj(s.z), conj(s.w));
        Spot::new(times(a, z) + times(b, w), times(c, z) + times(d, w))
    }

    /// The point of a circle of size 1 nearest to `p`.
    fn nearest(self, p: Vec2) -> Vec2 {
        let to = p * self.a + self.b;
        let value = self.a * dot(p, p) + 2.0 * dot(self.b, p) + self.d;
        let long = to.length();
        if long <= f64::MIN_POSITIVE {
            // The centre is as far from one point of the circle as from the other.
            return p + Vec2::new(1.0 / self.a, 0.0);
        }
        p - to * (value / (long * (1.0 + long)))
    }
}

/// The circle at right angles to three circles, through those of them that are points. Its size is any.
fn across(of: [Cycle; 3]) -> Cycle {
    let row = |c: Cycle| {
        let c = c.scaled(1.0 / c.largest());
        [-c.d * 0.5, c.b.x, c.b.y, -c.a * 0.5]
    };
    let [p, q, r] = of.map(row);
    let minor = |i: usize, j: usize, k: usize| {
        p[i] * (q[j] * r[k] - q[k] * r[j]) - p[j] * (q[i] * r[k] - q[k] * r[i])
            + p[k] * (q[i] * r[j] - q[j] * r[i])
    };
    Cycle {
        a: minor(1, 2, 3),
        b: Vec2::new(-minor(0, 2, 3), minor(0, 1, 3)),
        d: -minor(0, 1, 2),
    }
}

/// A Möbius map `(a z + b) / (c z + d)` with `a d - b c = 1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mobius([Vec2; 4]);

impl Mobius {
    pub const IDENTITY: Self = Self([ONE, Vec2::ZERO, Vec2::ZERO, ONE]);

    fn new(m: [Vec2; 4]) -> Option<Self> {
        let size = m.iter().map(|v| v.length()).fold(0.0, f64::max);
        let m = m.map(|v| v * (1.0 / size));
        let det = times(m[0], m[3]) - times(m[1], m[2]);
        let long = det.length();
        // Also false when a number is not one.
        if !(size > 0.0 && size.is_finite() && long > RELATIVE_TOLERANCE * RELATIVE_TOLERANCE) {
            return None;
        }
        let root = unit(-0.5 * heading(det)) * (1.0 / long.sqrt());
        Some(Self(m.map(|v| times(v, root))))
    }

    /// The map that takes 0, 1 and infinity to three points; none when two of them are the same.
    fn through(to: [Spot; 3]) -> Option<Self> {
        let [zero, one, far] = to;
        if zero.is(one) || one.is(far) || far.is(zero) {
            return None;
        }
        let (p, q) = (one.against(zero), far.against(one));
        Self::new([
            times(p, far.z),
            times(q, zero.z),
            times(p, far.w),
            times(q, zero.w),
        ])
    }

    /// This map after another.
    fn after(self, first: Self) -> Self {
        Self(product(self.0, first.0))
    }

    fn back(self) -> Self {
        let [a, b, c, d] = self.0;
        Self([d, b * -1.0, c * -1.0, a])
    }

    fn spot(self, s: Spot) -> Spot {
        let [a, b, c, d] = self.0;
        Spot::new(times(a, s.z) + times(b, s.w), times(c, s.z) + times(d, s.w))
    }

    /// Where a place of the plane is taken; not a valid place when that is infinity.
    pub fn point(self, p: Vec2) -> Vec2 {
        let s = self.spot(Spot::of(p));
        divide(s.z, s.w)
    }

    pub fn inverse_point(self, p: Vec2) -> Vec2 {
        self.back().point(p)
    }

    fn cycle(self, c: Cycle) -> Cycle {
        let [p, q, r, s] = self.back().0;
        let b = conj(c.b);
        let turn = times(p, conj(q)) * c.a
            + times(b, times(p, conj(s)))
            + times(c.b, times(r, conj(q)))
            + times(r, conj(s)) * c.d;
        Cycle {
            a: c.a * dot(p, p) + 2.0 * times(b, times(p, conj(r))).x + c.d * dot(r, r),
            b: conj(turn),
            d: c.a * dot(q, q) + 2.0 * times(b, times(q, conj(s))).x + c.d * dot(s, s),
        }
    }

    /// How far a direction at a place is turned.
    fn turn(self, at: Vec2) -> f64 {
        -2.0 * heading(times(self.0[2], at) + self.0[3])
    }
}

fn product(m: [Vec2; 4], n: [Vec2; 4]) -> [Vec2; 4] {
    let [a, b, c, d] = m;
    let [p, q, r, s] = n;
    [
        times(a, p) + times(b, r),
        times(a, q) + times(b, s),
        times(c, p) + times(d, r),
        times(c, q) + times(d, s),
    ]
}

/// A circle or line, or a piece of one: the image of the real line, or of its part from `from` to `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Track {
    frame: Mobius,
    /// Whether the parameter is an angle, twice the arc tangent of the place on the real line, and not that place itself.
    round: bool,
    from: f64,
    to: f64,
}

impl Track {
    fn whole(frame: Mobius, round: bool) -> Self {
        Self {
            frame,
            round,
            from: f64::NEG_INFINITY,
            to: f64::INFINITY,
        }
    }

    fn cycle(&self) -> Cycle {
        self.frame.cycle(REAL)
    }

    fn is_whole(&self) -> bool {
        self.from == f64::NEG_INFINITY && self.to == f64::INFINITY
    }

    fn at(&self, t: f64) -> Spot {
        let (z, w) = if self.round {
            (t * 0.5).sin_cos()
        } else if t.abs() > 1.0 {
            (1.0, 1.0 / t)
        } else {
            (t, 1.0)
        };
        self.frame
            .spot(Spot::new(Vec2::new(z, 0.0), Vec2::new(w, 0.0)))
    }

    fn parameter(&self, s: Spot) -> f64 {
        let s = self.frame.back().spot(s);
        let along = if s.z.length() > s.w.length() {
            s.z
        } else {
            s.w
        };
        let (z, w) = (dot(s.z, along), dot(s.w, along));
        if !self.round {
            return z / w;
        }
        let turn = 2.0 * z.atan2(w);
        if turn > PI {
            turn - TAU
        } else if turn <= -PI {
            turn + TAU
        } else {
            turn
        }
    }

    fn holds(&self, t: f64) -> bool {
        self.is_whole()
            || t >= self.from - PARAMETER_TOLERANCE && t <= self.to + PARAMETER_TOLERANCE
    }

    fn moved(&self, by: Mobius) -> Self {
        Self {
            frame: by.after(self.frame),
            ..*self
        }
    }

    fn mirrored(&self, in_circle: Cycle) -> Option<Self> {
        let frame = Mobius::new(product(in_circle.mirror(), self.frame.0.map(conj)))?;
        Some(Self { frame, ..*self })
    }

    /// Where a circle crosses this curve, on it or beyond its ends: the same one stays first while both move.
    fn crossings(&self, other: Cycle) -> [Option<Spot>; 2] {
        // On the real line that is a x² + 2 b x + d = 0.
        let c = self.frame.back().cycle(other);
        let (a, b, d) = (c.a, c.b.x, c.d);
        let part = b * b - a * d;
        if part < -RELATIVE_TOLERANCE || a.abs().max(b.abs()).max(d.abs()) <= RELATIVE_TOLERANCE {
            return [None; 2];
        }
        let root = part.max(0.0).sqrt();
        let (one, two) = if a.abs() <= RELATIVE_TOLERANCE * b.abs().max(d.abs()) {
            // Two lines: they always meet at infinity, and first where they cross.
            ((d, -2.0 * b), (1.0, 0.0))
        } else if b >= 0.0 {
            ((d, -b - root), (-b - root, a))
        } else {
            ((-b + root, a), (d, -b + root))
        };
        [one, two].map(|(z, w)| {
            let (z, w) = (Vec2::new(z, 0.0), Vec2::new(w, 0.0));
            (z.length().max(w.length()) > 0.0).then(|| self.frame.spot(Spot::new(z, w)))
        })
    }

    /// The direction it runs in at one of its points.
    fn way(&self, at: Vec2) -> f64 {
        let c = self.cycle();
        heading(at * c.a + c.b) - FRAC_PI_2
    }
}

/// The line through two points, from one parameter to another: 0 at the first of them, 1 at the second.
fn straight(a: Spot, b: Spot, from: f64, to: f64) -> Option<Track> {
    let frame = Mobius::through([a, b, Spot::INFINITY])?;
    Some(Track {
        from,
        to,
        ..Track::whole(frame, false)
    })
}

/// The circle round a point through another, by the angle about its centre.
fn around(centre: Spot, through: Spot) -> Option<Track> {
    let c = centre.at()?;
    let r = through.at()?.distance(c);
    // That angle is twice the one of the pair (sine, cosine).
    let frame = Mobius::new([
        Vec2::new(c.y, r - c.x),
        c + Vec2::new(r, 0.0),
        Vec2::new(0.0, -1.0),
        ONE,
    ])?;
    Some(Track::whole(frame, true))
}

/// A frame for a circle of which nothing else is known.
fn frame_of(c: Cycle) -> Option<Mobius> {
    let near = c.nearest(Vec2::ZERO);
    let way = near * c.a + c.b;
    let along = Vec2::new(-way.y, way.x);
    let far = c.image(Spot::INFINITY).at();
    let step = far.map_or(1.0, |f| f.distance(near).min(1.0));
    let at = |by: f64| Spot::of(c.nearest(near + along * by));
    Mobius::through([at(0.0), at(step), at(-step)])
}

/// What a circle at right angles or a touching circle is asked of.
#[derive(Debug, Clone, Copy)]
enum Given {
    Spot(Spot),
    Track(Track),
}

impl Given {
    fn form(self) -> Cycle {
        match self {
            Self::Spot(s) => s.form(),
            Self::Track(t) => t.cycle(),
        }
    }
}

/// Three different ones of these points.
fn three(marks: impl IntoIterator<Item = Spot>) -> Option<[Spot; 3]> {
    let mut found: Vec<Spot> = Vec::new();
    for s in marks {
        if found.iter().all(|f| !f.is(s)) {
            found.push(s);
        }
        if let [a, b, c] = found[..] {
            return Some([a, b, c]);
        }
    }
    None
}

fn orthogonal(to: [Given; 3]) -> Option<Track> {
    let circle = across(to.map(Given::form)).sized()?;
    let marks = to.into_iter().flat_map(|g| match g {
        Given::Spot(s) => [Some(s), None],
        Given::Track(t) => t.crossings(circle),
    });
    let frame = three(marks.flatten()).and_then(Mobius::through);
    Some(Track::whole(frame.or_else(|| frame_of(circle))?, true))
}

/// The circle number `index` of those that touch three circles, on one side or the other of each.
fn touching(to: [Given; 3], index: u8) -> Option<Track> {
    let given = to.map(Given::form);
    let side = |i: usize, bit: u8| match to[i] {
        Given::Spot(_) => 0.0,
        Given::Track(_) if index & bit == 0 => 1.0,
        Given::Track(_) => -1.0,
    };
    let sides = [side(0, 0), side(1, 1), side(2, 2)];
    // Every x with x · g = side is one of them and any amount of what is at right angles to all three.
    let free = across(given);
    let free = free.scaled(1.0 / free.largest());
    let some = particular(given, sides)?;
    let (a, b, c) = (free.dot(free), some.dot(free), some.dot(some) - 1.0);
    let part = b * b - a * c;
    if part < 0.0 {
        return None;
    }
    let root = part.sqrt();
    // The two solutions keep their places as `a` goes through 0, where three lines have no second one.
    let (over, under) = match (index & 4 == 0, b >= 0.0) {
        (true, true) => (c, -b - root),
        (true, false) => (-b + root, a),
        (false, true) => (-b - root, a),
        (false, false) => (c, -b + root),
    };
    let circle = some.plus(free.scaled(over / under));
    let largest = circle.largest();
    if largest.is_nan() || largest >= 1.0 / RELATIVE_TOLERANCE {
        return None;
    }
    let mut marks = [Spot::INFINITY; 3];
    for i in 0..3 {
        marks[i] = match to[i] {
            Given::Spot(s) => s,
            Given::Track(_) => {
                let touch = circle.plus(given[i].scaled(-sides[i]));
                // A circle does not touch itself.
                if touch.largest() <= PARAMETER_TOLERANCE * circle.largest() {
                    return None;
                }
                touch.spot()
            }
        };
    }
    let frame = Mobius::through(marks).or_else(|| frame_of(circle))?;
    Some(Track::whole(frame, true))
}

/// The smallest `x` with `x · g` as asked for three circles `g`.
fn particular(given: [Cycle; 3], sides: [f64; 3]) -> Option<Cycle> {
    let rows = given.map(|c| [-c.d * 0.5, c.b.x, c.b.y, -c.a * 0.5]);
    let mut m = [[0.0; 4]; 3];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = (0..4).map(|k| rows[i][k] * rows[j][k]).sum();
        }
        m[i][3] = sides[i];
    }
    for i in 0..3 {
        let best = (i..3).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        m.swap(i, best);
        if m[i][i].abs() <= RELATIVE_TOLERANCE {
            return None;
        }
        for j in 0..3 {
            if j != i {
                let by = m[j][i] / m[i][i];
                for k in i..4 {
                    m[j][k] -= by * m[i][k];
                }
            }
        }
    }
    let x = |k: usize| (0..3).map(|i| rows[i][k] * m[i][3] / m[i][i]).sum::<f64>();
    Some(Cycle {
        a: x(0),
        b: Vec2::new(x(1), x(2)),
        d: x(3),
    })
}

/// The circles of a Steiner chain: `count` of them, each touching the next, between a circle and the one round `point`
/// that makes them fit exactly. That one comes last.
fn chain(circle: Cycle, point: Spot, count: u8, turn: f64) -> Option<Vec<Cycle>> {
    let twin = circle.image(point);
    if twin.is(point) {
        return None;
    }
    // The map that takes the point to 0 and its mirror image to infinity makes the two circles concentric.
    let level = Mobius::new([point.w, point.z * -1.0, twin.w, twin.z * -1.0])?;
    let round = level.cycle(circle);
    let outer = (-round.d / round.a).sqrt();
    if !outer.is_finite() {
        return None;
    }
    let part = (PI / f64::from(count)).sin();
    let inner = outer * (1.0 - part) / (1.0 + part);
    let (far, radius) = ((outer + inner) * 0.5, (outer - inner) * 0.5);
    let about = |centre: Vec2, r: f64| {
        level.back().cycle(Cycle {
            a: 1.0 / r,
            b: centre * (-1.0 / r),
            d: (dot(centre, centre) - r * r) / r,
        })
    };
    let step = TAU / f64::from(count);
    Some(
        (0..count)
            .map(|k| about(unit(turn.to_radians() + step * f64::from(k)) * far, radius))
            .chain([about(Vec2::ZERO, inner)])
            .collect(),
    )
}

/// The three circles that touch one another at three points, and the circle through these.
fn kissing(at: [Spot; 3]) -> Option<[Cycle; 4]> {
    let round = across(at.map(Spot::form)).sized()?;
    let side = |a: Spot, b: Spot| across([a.form(), b.form(), round]).sized();
    let one = side(at[0], at[1])?;
    let facing = |c: Cycle| if one.dot(c) > 0.0 { c.scaled(-1.0) } else { c };
    Some([
        one,
        facing(side(at[1], at[2])?),
        facing(side(at[2], at[0])?),
        round,
    ])
}

/// The packing of circles that three touching ones begin, gap after gap, each at least so large.
fn packed_circles(start: [Cycle; 4], depth: u8, least: f64) -> Vec<Cycle> {
    let [a, b, c, round] = start;
    let mut out = vec![a, b, c];
    if depth == 0 {
        return out;
    }
    let all = a.plus(b).plus(c);
    let mut gaps = Vec::new();
    for side in [2.0, -2.0] {
        let new = all.plus(round.scaled(side));
        out.push(new);
        gaps.push(([a, b, new], c));
        gaps.push(([b, c, new], a));
        gaps.push(([c, a, new], b));
    }
    for _ in 1..depth {
        for ([a, b, c], old) in std::mem::take(&mut gaps) {
            // What touches three circles is one of two, and the other of them is known.
            let new = a.plus(b).plus(c).scaled(2.0).plus(old.scaled(-1.0));
            if new.a.abs() * least > 1.0 {
                continue;
            }
            out.push(new);
            gaps.push(([a, b, new], c));
            gaps.push(([b, c, new], a));
            gaps.push(([c, a, new], b));
        }
    }
    out
}

/// How a circle or line looks in the drawing, and how fine it has to be.
struct Pencil {
    pixels: f64,
    tolerance: f64,
}

impl Pencil {
    /// Adds a curve to an outline: all of it, or the part that goes from one point through another to a third.
    fn draw(&self, c: Cycle, part: Option<[Spot; 3]>, out: &mut Vec<f64>) {
        let radius = 1.0 / c.a.abs();
        let step = (8.0 * self.tolerance / (radius * self.pixels)).sqrt();
        if radius * self.pixels < LINE_PX {
            let centre = c.b * (-1.0 / c.a);
            let (from, sweep) = match part {
                None => (0.0, TAU),
                Some(ends) => {
                    let angle = |s: Spot| {
                        let p = s.at().unwrap_or(centre);
                        heading(p - centre)
                    };
                    let from = angle(ends[0]);
                    let on = |s: Spot| (angle(s) - from).rem_euclid(TAU);
                    let (middle, end) = (on(ends[1]), on(ends[2]));
                    (from, if middle <= end { end } else { end - TAU })
                }
            };
            let pieces = (sweep.abs() / step).ceil().clamp(4.0, 4096.0);
            for i in 0..=pieces as usize {
                let p = centre + unit(from + sweep * i as f64 / pieces) * radius;
                out.extend([p.x, p.y]);
            }
            return;
        }
        // Nearly a line: followed from the point nearest to the origin, `s` along it.
        let foot = c.nearest(Vec2::ZERO);
        let up = foot * c.a + c.b;
        let along = Vec2::new(up.y, -up.x);
        let bend = -c.a;
        let place = |s: f64| {
            let turn = s * bend;
            let (x, y) = if turn.abs() < 1e-6 {
                (s, s * turn * 0.5)
            } else {
                (turn.sin() / bend, (1.0 - turn.cos()) / bend)
            };
            foot + along * x + up * y
        };
        let reach = REACH.min(REACH_PX / self.pixels).min(PI * radius);
        let of = |s: Spot| {
            s.at().map(|p| {
                let (x, y) = (dot(p - foot, along), dot(p - foot, up));
                if bend == 0.0 {
                    x
                } else {
                    (x * bend).atan2(1.0 - y * bend) / bend
                }
            })
        };
        let mut run = |from: f64, to: f64| {
            let (from, to) = (from.clamp(-reach, reach), to.clamp(-reach, reach));
            if to <= from {
                return;
            }
            if !out.is_empty() && !out[out.len() - 2].is_nan() {
                out.extend([f64::NAN, f64::NAN]);
            }
            let mut s = from;
            loop {
                let p = place(s);
                out.extend([p.x, p.y]);
                if s >= to {
                    return;
                }
                let near = 1.0 + s.abs() * self.pixels / 4000.0;
                s = if bend == 0.0 {
                    to
                } else {
                    (s + step * radius * near).min(to)
                };
            }
        };
        let Some(ends) = part else {
            return run(-reach, reach);
        };
        let [from, middle, to] = ends.map(|s| of(s).unwrap_or(f64::INFINITY));
        // One of the two ways between the ends goes round by the far side.
        let (low, high) = (from.min(to), from.max(to));
        if middle > low && middle < high {
            run(low, high);
        } else {
            run(-reach, low);
            run(high, reach);
        }
    }

    fn track(&self, t: &Track, by: Mobius, out: &mut Vec<f64>) {
        let t = t.moved(by);
        let part = (!t.is_whole()).then(|| {
            let middle = if t.to.is_finite() {
                (t.from + t.to) * 0.5
            } else {
                t.from + 1.0
            };
            let end = if t.to.is_finite() {
                t.at(t.to)
            } else {
                t.frame.spot(Spot::INFINITY)
            };
            [t.at(t.from), t.at(middle), end]
        });
        self.draw(t.cycle(), part, out);
    }
}

/// Everything that is computed from the free points.
#[derive(Debug, Clone, Default)]
struct Solution {
    points: HashMap<ObjectId, Spot>,
    /// Circles, lines and their parts; the sides of a polygon.
    curves: HashMap<ObjectId, Vec<Track>>,
    chains: HashMap<ObjectId, Vec<Cycle>>,
    packings: HashMap<ObjectId, ([Cycle; 4], u8)>,
    groups: HashMap<ObjectId, limit::Group>,
    flow: Option<(ObjectId, [Spot; 2])>,
}

impl Solution {
    fn solve(construction: &Construction) -> Self {
        let mut ordered: Vec<&GeometryObject> = construction.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let mut solved = Self::default();
        for object in ordered {
            if let Some(s) = solved.object(object) {
                solved.points.insert(object.id, s);
            }
        }
        solved
    }

    /// The circle or line, or the part of one, that an object is.
    fn curve(&self, id: ObjectId) -> Option<&Track> {
        match self.curves.get(&id)?.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    fn given(&self, to: &[ObjectId]) -> Option<[Given; 3]> {
        let all: Vec<Given> = to
            .iter()
            .map(|id| {
                let spot = self.points.get(id).map(|s| Given::Spot(*s));
                spot.or_else(|| self.curve(*id).map(|t| Given::Track(*t)))
            })
            .collect::<Option<_>>()?;
        all.try_into().ok()
    }

    /// The Möbius map that takes three points to three others.
    fn mapping(&self, from: &[ObjectId], to: &[ObjectId]) -> Option<Mobius> {
        let frame = |ids: &[ObjectId]| {
            let at: Vec<Spot> = ids
                .iter()
                .map(|id| self.points.get(id).copied())
                .collect::<Option<_>>()?;
            Mobius::through(at.try_into().ok()?)
        };
        Some(frame(to)?.after(frame(from)?.back()))
    }

    fn group(
        &self,
        mirrors: &[ObjectId],
        maps: &[[ObjectId; 6]],
        figure: &[ObjectId],
        depth: u8,
    ) -> Option<limit::Group> {
        let mirrors = mirrors
            .iter()
            .map(|id| limit::Map::mirror(self.curve(*id)?.cycle()));
        let maps = maps.iter().map(|ids| {
            let by = self.mapping(&ids[..3], &ids[3..])?;
            Some(limit::Map::of(by))
        });
        let mut group = limit::Group::new(
            mirrors.collect::<Option<_>>()?,
            maps.collect::<Option<_>>()?,
        );
        for id in figure {
            if let Some(spot) = self.points.get(id) {
                group.spots.push(*spot);
            } else {
                group.curves.extend(self.curves.get(id)?);
            }
        }
        group.depth = depth;
        Some(group)
    }

    fn object(&mut self, object: &GeometryObject) -> Option<Spot> {
        let id = object.id;
        let at = |id: &ObjectId| self.points.get(id).copied();
        let curves = match &object.kind {
            ObjectKind::Point { position } => return Some(Spot::of(*position)),
            ObjectKind::Infinity => return Some(Spot::INFINITY),
            ObjectKind::PointOn {
                curve, parameter, ..
            } => {
                let t = self.curve(*curve)?;
                return t.holds(*parameter).then(|| t.at(*parameter));
            }
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => return self.meetings(*first, *second)[usize::from(*index).min(1)],
            ObjectKind::Inversion { point, circle }
            | ObjectKind::Reflect {
                point,
                mirror: circle,
            } => return Some(self.curve(*circle)?.cycle().image(at(point)?)),
            ObjectKind::Center { of } => {
                return Some(self.curve(*of)?.cycle().image(Spot::INFINITY))
            }
            ObjectKind::Midpoint { a, b } => {
                return Some(Spot::of((at(a)?.at()? + at(b)?.at()?) * 0.5))
            }
            ObjectKind::MobiusImage { point, from, to } => {
                return Some(self.mapping(from, to)?.spot(at(point)?))
            }
            ObjectKind::Line { start, end }
            | ObjectKind::Segment { start, end }
            | ObjectKind::Ray {
                start,
                through: end,
            } => {
                let (from, to) = match object.kind {
                    ObjectKind::Segment { .. } => (0.0, 1.0),
                    ObjectKind::Ray { .. } => (0.0, f64::INFINITY),
                    _ => (f64::NEG_INFINITY, f64::INFINITY),
                };
                vec![straight(at(start)?, at(end)?, from, to)?]
            }
            ObjectKind::Circle { center, through } => {
                vec![around(at(center)?, at(through)?)?]
            }
            ObjectKind::CircleThroughThree { a, b, c } => {
                let frame = Mobius::through([at(a)?, at(b)?, at(c)?])?;
                vec![Track::whole(frame, true)]
            }
            ObjectKind::Perpendicular { through, reference } => {
                let line = Given::Track(*self.curve(*reference)?);
                let given = [Given::Spot(at(through)?), Given::Spot(Spot::INFINITY), line];
                vec![orthogonal(given)?]
            }
            ObjectKind::Orthogonal { to } => vec![orthogonal(self.given(to)?)?],
            ObjectKind::Apollonius { to, index } => vec![touching(self.given(to)?, *index)?],
            ObjectKind::Polygon { vertices } => {
                let corners: Vec<Spot> = vertices.iter().map(at).collect::<Option<_>>()?;
                let next = corners.iter().cycle().skip(1);
                let sides = corners.iter().zip(next);
                let sides = sides.map(|(a, b)| straight(*a, *b, 0.0, 1.0));
                sides.collect::<Option<_>>()?
            }
            ObjectKind::CurveInversion { curve, circle } => {
                let mirror = self.curve(*circle)?.cycle();
                let sides = self.curves.get(curve)?.iter();
                sides.map(|t| t.mirrored(mirror)).collect::<Option<_>>()?
            }
            ObjectKind::MobiusCurve { curve, from, to } => {
                let by = self.mapping(from, to)?;
                self.curves
                    .get(curve)?
                    .iter()
                    .map(|t| t.moved(by))
                    .collect()
            }
            ObjectKind::SteinerChain {
                circle,
                point,
                count,
                turn,
            } => {
                let made = chain(self.curve(*circle)?.cycle(), at(point)?, *count, *turn)?;
                self.chains.insert(id, made);
                return None;
            }
            ObjectKind::Gasket { a, b, c, depth } => {
                let made = kissing([at(a)?, at(b)?, at(c)?])?;
                self.packings.insert(id, (made, *depth));
                return None;
            }
            ObjectKind::LimitSet {
                mirrors,
                maps,
                figure,
                depth,
            } => {
                let made = self.group(mirrors, maps, figure, *depth)?;
                self.groups.insert(id, made);
                return None;
            }
            ObjectKind::Flow { from, to } => {
                let ends = [at(from)?, at(to)?];
                if !ends[0].is(ends[1]) {
                    self.flow = Some((id, ends));
                }
                return None;
            }
            _ => return None,
        };
        self.curves.insert(id, curves);
        None
    }

    fn meetings(&self, first: ObjectId, second: ObjectId) -> [Option<Spot>; 2] {
        let (Some(one), Some(two)) = (self.curve(first), self.curve(second)) else {
            return [None; 2];
        };
        one.crossings(two.cycle())
            .map(|s| s.filter(|s| one.holds(one.parameter(*s)) && two.holds(two.parameter(*s))))
    }
}

/// The document a solution was made for, and the solution.
type Kept = (Vec<GeometryObject>, Rc<Solution>);

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// What the flow does round its two poles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowKind {
    /// Everything runs round the poles, and comes back.
    Turn,
    /// Everything runs out of one and into the other, turning as it goes.
    #[default]
    Spiral,
    /// Straight from one to the other.
    Stretch,
}

/// How the figure is moved for the picture; the figure itself stays as it was built.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionConfig {
    /// How far the flow has gone, from -1 to 1.
    #[serde(default)]
    pub flow: f64,
    #[serde(default)]
    pub kind: FlowKind,
    /// The turn of the Riemann sphere, as a quaternion `[w, x, y, z]` of length 1.
    #[serde(default = "unturned")]
    pub ball: [f64; 4],
}

fn unturned() -> [f64; 4] {
    [1.0, 0.0, 0.0, 0.0]
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            flow: 0.0,
            kind: FlowKind::default(),
            ball: unturned(),
        }
    }
}

impl MotionConfig {
    pub fn is_valid(self) -> bool {
        let size: f64 = self.ball.iter().map(|v| v * v).sum();
        (-1.0..=1.0).contains(&self.flow) && (size - 1.0).abs() <= PARAMETER_TOLERANCE
    }

    /// `share` of the way back to where nothing is moved, the sphere on the shortest way.
    pub fn settled(self, share: f64) -> Self {
        let [w, x, y, z] = self.ball;
        let side = if w < 0.0 { -1.0 } else { 1.0 };
        let sine = Vec3::new(x, y, z).length();
        let half = sine.atan2(w.abs()) * (1.0 - share);
        let along = if sine > 0.0 {
            side * half.sin() / sine
        } else {
            0.0
        };
        Self {
            flow: self.flow * (1.0 - share),
            kind: self.kind,
            ball: [half.cos(), x * along, y * along, z * along],
        }
    }

    /// The sphere turned so that what was under one of its points comes under another.
    pub fn dragged(self, from: Vec3, to: Vec3) -> Self {
        let (Some(from), Some(to)) = (from.normalized(), to.normalized()) else {
            return self;
        };
        let axis = from.cross(to);
        Self {
            ball: turned_by(self.ball, [1.0 + from.dot(to), axis.x, axis.y, axis.z]),
            ..self
        }
    }

    /// The turn of the sphere as a map of the plane.
    fn turned(self) -> Mobius {
        let [w, x, y, z] = self.ball;
        // On the plane seen from the top of the sphere, with the equator at 1.
        let (a, b) = (Vec2::new(w, z), Vec2::new(-y, x));
        Mobius([a, b * EQUATOR, conj(b) * (-1.0 / EQUATOR), conj(a)])
    }

    fn flowed(self, poles: [Spot; 2]) -> Mobius {
        let [from, to] = poles;
        // The map that takes the first pole to 0 and the second to infinity.
        let level = Mobius::new([from.w, from.z * -1.0, to.w, to.z * -1.0]);
        let Some(level) = level.filter(|_| self.flow != 0.0) else {
            return Mobius::IDENTITY;
        };
        let (stretch, turn) = match self.kind {
            FlowKind::Turn => (0.0, TAU),
            FlowKind::Spiral => (STRETCH, TAU * 0.5),
            FlowKind::Stretch => (STRETCH, 0.0),
        };
        // Half of each, on either number of the pair.
        let half = unit(self.flow * turn * 0.5) * (self.flow * stretch * 0.5).exp();
        let by = Mobius([half, Vec2::ZERO, Vec2::ZERO, divide(ONE, half)]);
        level.back().after(by).after(level)
    }
}

/// A turn by one quaternion after another.
fn turned_by(ball: [f64; 4], by: [f64; 4]) -> [f64; 4] {
    let ([a, b, c, d], [w, x, y, z]) = (ball, by);
    let out = [
        w * a - x * b - y * c - z * d,
        w * b + x * a + y * d - z * c,
        w * c - x * d + y * a + z * b,
        w * d + x * c - y * b + z * a,
    ];
    let size = out.iter().map(|v| v * v).sum::<f64>().sqrt();
    if size.is_finite() && size > 0.0 {
        out.map(|v| v / size)
    } else {
        ball
    }
}

impl Construction {
    pub fn is_inversive(&self) -> bool {
        self.geometry.family == GeometryFamily::Inversive
    }

    /// An empty inversive document: the plane and its point at infinity.
    pub fn new_inversive() -> Self {
        let mut c = Self::new();
        c.geometry = GeometryConfig::new(GeometryFamily::Inversive);
        c
    }

    pub(crate) fn inversive_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Infinity
                | ObjectKind::PointOn { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Inversion { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleThroughThree { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        ) || Self::only_inversive(kind)
    }

    /// Whether a kind of object exists in inversive geometry alone.
    pub(crate) fn only_inversive(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Infinity
                | ObjectKind::Orthogonal { .. }
                | ObjectKind::Apollonius { .. }
                | ObjectKind::CurveInversion { .. }
                | ObjectKind::MobiusImage { .. }
                | ObjectKind::MobiusCurve { .. }
                | ObjectKind::SteinerChain { .. }
                | ObjectKind::Gasket { .. }
                | ObjectKind::LimitSet { .. }
                | ObjectKind::Flow { .. }
        )
    }

    pub(crate) fn validate_inversive(&self) -> Result<(), GeometryError> {
        if !self.solids.is_empty() || !self.constraints.is_empty() {
            return Err(GeometryError::InvalidProject(
                "solids and constraints are not supported in inversive geometry".into(),
            ));
        }
        let kinds = || self.objects.iter().map(|o| &o.kind);
        if !kinds().all(Self::inversive_kind_supported) {
            return Err(GeometryError::InvalidProject(
                "some of these objects are not supported in inversive geometry".into(),
            ));
        }
        if kinds()
            .filter(|k| matches!(k, ObjectKind::Flow { .. }))
            .count()
            > 1
        {
            return Err(GeometryError::InvalidProject(
                "there is one flow at most".into(),
            ));
        }
        self.objects
            .iter()
            .try_for_each(|o| self.check_inversive_object(&o.kind))
    }

    /// What an object that only this geometry has must be made of.
    fn check_inversive_object(&self, kind: &ObjectKind) -> Result<(), GeometryError> {
        let wrong = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        let kind_of = |id: &ObjectId| {
            let found = self.get(*id).map(|o| &o.kind);
            found.ok_or(GeometryError::UnknownObject(*id))
        };
        let points = |ids: &[&ObjectId]| {
            ids.iter().try_for_each(|id| match kind_of(id)?.is_point() {
                true => Ok(()),
                false => Err(GeometryError::ExpectedPoint(**id)),
            })
        };
        let curve = |id: &ObjectId, polygons: bool| {
            let kind = kind_of(id)?;
            if kind.is_curve() || polygons && matches!(kind, ObjectKind::Polygon { .. }) {
                Ok(())
            } else {
                Err(GeometryError::ExpectedCurve(*id))
            }
        };
        let different = |ids: &[ObjectId]| {
            ids.len() == 3 && ids[0] != ids[1] && ids[1] != ids[2] && ids[2] != ids[0]
        };
        match kind {
            ObjectKind::Orthogonal { to } | ObjectKind::Apollonius { to, .. } => {
                if !different(to) || matches!(kind, ObjectKind::Apollonius { index: 8.., .. }) {
                    return wrong("such a circle needs three different points or circles");
                }
                for id in to {
                    if !kind_of(id)?.is_point() {
                        curve(id, false)?;
                    }
                }
                Ok(())
            }
            ObjectKind::CurveInversion { curve: of, circle } => {
                curve(of, true)?;
                curve(circle, false)
            }
            ObjectKind::MobiusImage { from, to, .. } | ObjectKind::MobiusCurve { from, to, .. } => {
                if !different(from) || !different(to) {
                    return wrong("a Möbius map needs three different points and their images");
                }
                points(&from.iter().chain(to).collect::<Vec<_>>())?;
                match kind {
                    ObjectKind::MobiusCurve { curve: of, .. } => curve(of, true),
                    ObjectKind::MobiusImage { point, .. } => points(&[point]),
                    _ => Ok(()),
                }
            }
            ObjectKind::SteinerChain {
                circle,
                point,
                count,
                turn,
            } => {
                if !CHAIN.contains(count) || !turn.is_finite() || turn.abs() > 360.0 {
                    return wrong("a Steiner chain has 3 to 36 circles");
                }
                curve(circle, false)?;
                points(&[point])
            }
            ObjectKind::Gasket { a, b, c, depth } => {
                if !different(&[*a, *b, *c]) || *depth > MOST_DEPTH {
                    return wrong("a packing needs three different points and a depth up to 9");
                }
                points(&[a, b, c])
            }
            ObjectKind::LimitSet {
                mirrors,
                maps,
                figure,
                depth,
            } => {
                let twice = |ids: &[ObjectId]| {
                    let found = |(i, id): (usize, &ObjectId)| ids[..i].contains(id);
                    ids.iter().enumerate().any(found)
                };
                let made_of = mirrors.len() + maps.len();
                if !(1..=MOST_MADE_OF).contains(&made_of)
                    || figure.len() > MOST_MADE_OF
                    || *depth > MOST_STEPS
                    || twice(mirrors)
                    || twice(figure)
                {
                    return wrong("a limit set needs 1 to 8 different mirrors and maps, at most 8 objects to repeat and at most 60 steps");
                }
                for ids in maps {
                    if !different(&ids[..3]) || !different(&ids[3..]) {
                        return wrong("a Möbius map needs three different points and their images");
                    }
                    points(&ids.iter().collect::<Vec<_>>())?;
                }
                mirrors.iter().try_for_each(|id| curve(id, false))?;
                figure
                    .iter()
                    .try_for_each(|id| match kind_of(id)?.is_point() {
                        true => Ok(()),
                        false => curve(id, true),
                    })
            }
            ObjectKind::Flow { from, to } => {
                if from == to {
                    return wrong("a flow goes from one point to another");
                }
                points(&[from, to])
            }
            _ => Ok(()),
        }
    }

    /// Adds an object that only this geometry has. It must be defined now, a packing or chain included.
    pub fn add_inversive(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        if !self.is_inversive() || !Self::only_inversive(&kind) {
            return Err(GeometryError::InvalidProject(
                "this object exists only in inversive geometry".into(),
            ));
        }
        self.check_inversive_object(&kind)?;
        if matches!(kind, ObjectKind::Flow { .. }) {
            // There is one: the new one takes the place of the old one.
            self.objects
                .retain(|o| !matches!(o.kind, ObjectKind::Flow { .. }));
        }
        let name = matches!(kind, ObjectKind::Infinity).then(|| "∞".into());
        let id = self.push_object(kind)?;
        if self.inversive_object_defined(id) {
            if let Some(object) = self.objects.last_mut() {
                object.label = name;
            }
            Ok(id)
        } else {
            self.objects.pop();
            self.next_id -= 1;
            Err(GeometryError::UndefinedPoint(id))
        }
    }

    /// The numbers of the different circles that touch three circles or points now.
    pub fn touching_circles(&self, to: &[ObjectId]) -> Vec<u8> {
        let Some(given) = self.inversive_solution().given(to) else {
            return Vec::new();
        };
        let mut found: Vec<Cycle> = Vec::new();
        (0..8)
            .filter(|index| {
                let Some(c) = touching(given, *index).map(|t| t.cycle()) else {
                    return false;
                };
                // Through points a circle comes up twice, once for each side of it.
                let new = found.iter().all(|f| {
                    (f.dot(c).abs() - 1.0).abs() > PARAMETER_TOLERANCE || {
                        let gap = |side: f64| f.plus(c.scaled(side)).largest();
                        gap(1.0).min(gap(-1.0)) > PARAMETER_TOLERANCE * c.largest()
                    }
                });
                if new {
                    found.push(c);
                }
                new
            })
            .collect()
    }

    /// Changes how many circles a chain has and where it begins, how deep a packing goes, or how many steps a group repeats
    /// its figure.
    pub(crate) fn set_circle_count(
        &mut self,
        id: ObjectId,
        number: u8,
        start: f64,
    ) -> Result<(), GeometryError> {
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        let kind = match &object.kind {
            ObjectKind::SteinerChain { circle, point, .. } => ObjectKind::SteinerChain {
                circle: *circle,
                point: *point,
                count: number,
                turn: start,
            },
            ObjectKind::Gasket { a, b, c, .. } => ObjectKind::Gasket {
                a: *a,
                b: *b,
                c: *c,
                depth: number,
            },
            ObjectKind::LimitSet {
                mirrors,
                maps,
                figure,
                ..
            } => ObjectKind::LimitSet {
                mirrors: mirrors.clone(),
                maps: maps.clone(),
                figure: figure.clone(),
                depth: number,
            },
            _ => return Err(GeometryError::ExpectedCurve(id)),
        };
        self.check_inversive_object(&kind)?;
        if let Some(object) = self.objects.iter_mut().find(|o| o.id == id) {
            object.kind = kind;
        }
        Ok(())
    }

    /// Moves the picture; the document itself does not change.
    pub fn set_motion(&mut self, motion: MotionConfig) -> Result<(), GeometryError> {
        let chosen = GeometryConfig {
            motion: (motion.flow != 0.0
                || motion.ball != unturned()
                || motion.kind != FlowKind::default())
            .then_some(motion),
            ..self.geometry
        };
        chosen.validate()?;
        self.geometry = chosen;
        Ok(())
    }

    /// The solution of this document, made once for all that is asked about it.
    fn inversive_solution(&self) -> Rc<Solution> {
        let kept = KEPT.with_borrow(|kept| {
            let same = kept
                .as_ref()
                .filter(|(objects, _)| *objects == self.objects);
            same.map(|(_, solution)| solution.clone())
        });
        kept.unwrap_or_else(|| {
            let solution = Rc::new(Solution::solve(self));
            KEPT.set(Some((self.objects.clone(), solution.clone())));
            solution
        })
    }

    /// The map from the document to the picture; none while they are the same.
    pub(crate) fn inversive_motion(&self) -> Option<Mobius> {
        let motion = self.geometry.motion.filter(|_| self.is_inversive())?;
        if motion.flow == 0.0 && motion.ball == unturned() {
            return None;
        }
        let poles = self.flow_poles();
        Some(motion.turned().after(motion.flowed(poles)))
    }

    fn flow_poles(&self) -> [Spot; 2] {
        self.inversive_solution()
            .flow
            .map_or(POLES.map(Spot::of), |(_, ends)| ends)
    }

    /// Whether a point is one that the flow comes from or goes to: these stand still in it.
    pub fn is_flow_pole(&self, id: ObjectId) -> bool {
        self.objects
            .iter()
            .any(|o| matches!(o.kind, ObjectKind::Flow { from, to } if from == id || to == id))
    }

    /// What of the motion moves the poles of the flow: the turn of the sphere alone.
    pub fn pole_back(&self, p: Vec2) -> Vec2 {
        let motion = self.geometry.motion.unwrap_or_default();
        motion.turned().inverse_point(p)
    }

    pub(crate) fn inversive_positions(&self, by: Mobius) -> HashMap<ObjectId, Vec2> {
        let solved = self.inversive_solution();
        let places = solved.points.iter();
        places
            .filter_map(|(id, s)| Some((*id, by.spot(*s).at()?)))
            .collect()
    }

    /// Where the points that are at infinity in the picture are marked: on the edge of the part that is shown, on the side
    /// they are, or in the middle of its upper edge when they are on no side. The point at infinity itself is marked
    /// there wherever it is outside.
    pub fn rim_points(&self, by: Mobius, low: Vec2, high: Vec2) -> Vec<(ObjectId, Vec2)> {
        let solved = self.inversive_solution();
        let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5);
        let mark = |o: &GeometryObject| {
            let at = by.spot(*solved.points.get(&o.id)?).at();
            let to = at.unwrap_or(middle + Vec2::new(0.0, 1.0)) - middle;
            let share = (half.x / to.x.abs()).min(half.y / to.y.abs());
            let far = match o.kind {
                ObjectKind::Infinity => share < 1.0,
                _ => at.is_none_or(|p| p.length() > REACH_PX),
            };
            (far || at.is_none()).then(|| (o.id, middle + to * share))
        };
        self.objects.iter().filter_map(mark).collect()
    }

    pub(crate) fn inversive_curve_defined(&self, id: ObjectId) -> bool {
        self.inversive_solution().curve(id).is_some()
    }

    pub(crate) fn inversive_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let solved = self.inversive_solution();
        match &object.kind {
            kind if !Self::inversive_kind_supported(kind) => false,
            kind if kind.is_point() => solved.points.contains_key(&id),
            kind if kind.is_curve() => solved.curves.contains_key(&id),
            ObjectKind::Polygon { .. } => solved.curves.contains_key(&id),
            ObjectKind::SteinerChain { .. } => solved.chains.contains_key(&id),
            ObjectKind::Gasket { .. } => solved.packings.contains_key(&id),
            ObjectKind::LimitSet { .. } => solved.groups.contains_key(&id),
            ObjectKind::Flow { .. } => solved.flow.is_some_and(|(flow, _)| flow == id),
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                self.inversive_angle(&solved, &object.kind).is_some()
            }
            _ => true,
        }
    }

    pub(crate) fn inversive_curves_meet(
        &self,
        first: ObjectId,
        second: ObjectId,
        index: u8,
    ) -> bool {
        let found = self.inversive_solution().meetings(first, second);
        found.get(usize::from(index)).is_some_and(Option::is_some)
    }

    /// Where two curves meet, not a valid place for a meeting that is not there or at infinity.
    pub(crate) fn inversive_meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let found = self.inversive_solution().meetings(first, second);
        let nowhere = Vec2::new(f64::INFINITY, f64::INFINITY);
        found
            .map(|s| match s {
                Some(s) => s.at().unwrap_or(nowhere),
                None => Vec2::new(f64::NAN, f64::NAN),
            })
            .to_vec()
    }

    /// The parameter of the point of a curve that is nearest to a place, as they are drawn.
    pub(crate) fn inversive_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let by = self.inversive_motion().unwrap_or(Mobius::IDENTITY);
        let track = self.inversive_solution().curve(curve)?.moved(by);
        let place = track.cycle().nearest(by.point(near));
        let t = track.parameter(Spot::of(place));
        Some(if track.is_whole() {
            t.clamp(-MAX_ABS_COORDINATE, MAX_ABS_COORDINATE)
        } else {
            t.clamp(track.from, track.to.min(MAX_ABS_COORDINATE))
        })
    }

    pub(crate) fn inversive_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let track = *self.inversive_solution().curve(id)?;
        Some(if track.round {
            (-PI, PI)
        } else {
            (track.from.max(-10.0), track.to.min(10.0))
        })
    }

    /// Every curve, chain, packing and flow as polylines of the picture, with NaN between the pieces.
    pub(crate) fn inversive_curves(
        &self,
        by: Mobius,
        pixels: f64,
        tolerance: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        let solved = self.inversive_solution();
        let pencil = Pencil { pixels, tolerance };
        let circles = |all: &mut dyn Iterator<Item = Cycle>| {
            let mut out = Vec::new();
            for c in all {
                if !out.is_empty() {
                    out.extend([f64::NAN, f64::NAN]);
                }
                pencil.draw(c, None, &mut out);
            }
            out
        };
        self.objects
            .iter()
            .filter_map(|object| {
                let id = object.id;
                let run = if let Some(tracks) = solved.curves.get(&id) {
                    let mut out: Vec<f64> = Vec::new();
                    for t in tracks {
                        let mut side = Vec::new();
                        pencil.track(t, by, &mut side);
                        // A side begins where the last one ended.
                        let joined = out.len() >= 2 && side.len() >= 2 && {
                            let end = Vec2::new(out[out.len() - 2], out[out.len() - 1]);
                            end.distance(Vec2::new(side[0], side[1])) * pixels < 1.0
                        };
                        if !joined && !out.is_empty() {
                            out.extend([f64::NAN, f64::NAN]);
                        }
                        out.extend_from_slice(if joined { &side[2..] } else { &side });
                    }
                    out
                } else if let Some(chain) = solved.chains.get(&id) {
                    circles(&mut chain.iter().map(|c| by.cycle(*c)))
                } else if let Some((start, depth)) = solved.packings.get(&id) {
                    let start = start.map(|c| by.cycle(c));
                    let least = LEAST_CIRCLE_PX / pixels;
                    circles(&mut packed_circles(start, *depth, least).into_iter())
                } else if let Some(group) = solved.groups.get(&id) {
                    group.draw(by, &pencil)
                } else if solved.flow.is_some_and(|(flow, _)| flow == id) {
                    // Far out nobody sees a corner.
                    let bend = |a: Spot, m: Spot, b: Spot| match [a, m, b].map(Spot::at) {
                        [Some(a), Some(m), Some(b)] => {
                            a.length().min(b.length()) < 60.0
                                && cross(b - a, m - a).abs() * pixels > tolerance * (b - a).length()
                        }
                        _ => true,
                    };
                    let mut out = Vec::new();
                    for line in self.flow_lines(by, bend) {
                        out.extend([f64::NAN, f64::NAN]);
                        for s in line {
                            match s.at().filter(|p| p.length() <= REACH) {
                                Some(p) => out.extend([p.x, p.y]),
                                None => out.extend([f64::NAN, f64::NAN]),
                            }
                        }
                    }
                    out.drain(..2.min(out.len()));
                    out
                } else {
                    return None;
                };
                Some((id, run))
            })
            .collect()
    }

    /// The ways things take in the flow, between or round its poles, cut finely where three places of them `bend`.
    fn flow_lines(&self, by: Mobius, bend: impl Fn(Spot, Spot, Spot) -> bool) -> Vec<Vec<Spot>> {
        let motion = self.geometry.motion.unwrap_or_default();
        let [from, to] = self.flow_poles().map(|s| by.spot(s));
        let Some(level) = Mobius::new([from.w, from.z * -1.0, to.w, to.z * -1.0]) else {
            return Vec::new();
        };
        let back = level.back();
        let line = |k: usize| {
            let share = k as f64 / ORBITS as f64;
            // As far as the poles are apart in it, the picture has the size 1 there.
            let place = |s: f64| {
                back.spot(Spot::of(match motion.kind {
                    FlowKind::Turn => unit(PI * s) * (6.0 * (share - 0.46)).exp(),
                    FlowKind::Stretch => unit(TAU * share) * (7.0 * s).exp(),
                    FlowKind::Spiral => {
                        unit(TAU * share + 7.0 * s * PI / STRETCH) * (7.0 * s).exp()
                    }
                }))
            };
            const PIECES: i32 = 40;
            let mut out = vec![place(-1.0)];
            // The pieces that are still to be drawn, the next one last.
            let end = |i: i32| 2.0 * f64::from(i) / f64::from(PIECES) - 1.0;
            let mut left: Vec<(f64, u8)> = (1..=PIECES).rev().map(|i| (end(i), 0)).collect();
            let mut at = -1.0;
            while let Some((to, cuts)) = left.pop() {
                let (middle, last) = (0.5 * (at + to), place(to));
                if cuts < 5 && bend(out[out.len() - 1], place(middle), last) {
                    left.extend([(to, cuts + 1), (middle, cuts + 1)]);
                } else {
                    out.push(last);
                    at = to;
                }
            }
            out
        };
        (0..ORBITS).map(line).collect()
    }

    /// The vertex, the first direction and the anticlockwise turn to the second.
    fn inversive_angle(&self, solved: &Solution, kind: &ObjectKind) -> Option<(Spot, f64, f64)> {
        match kind {
            ObjectKind::Angle { a, vertex, b, .. } => {
                let at = |id: &ObjectId| solved.points.get(id)?.at();
                let (a, v, b) = (at(a)?, at(vertex)?, at(b)?);
                if a == v || b == v {
                    return None;
                }
                let (first, sweep) = kind.arc(heading(a - v), heading(b - v));
                Some((Spot::of(v), first, sweep))
            }
            ObjectKind::LineAngle { first, second } => {
                let found = solved.meetings(*first, *second);
                let (one, two) = (solved.curve(*first)?, solved.curve(*second)?);
                let at = found.into_iter().flatten().find_map(Spot::at)?;
                let way = one.way(at);
                Some((Spot::of(at), way, (two.way(at) - way).rem_euclid(PI)))
            }
            _ => None,
        }
    }

    pub(crate) fn inversive_angles(&self, by: Mobius) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let solved = self.inversive_solution();
        self.objects
            .iter()
            .filter_map(|o| {
                let (vertex, first, sweep) = self.inversive_angle(&solved, &o.kind)?;
                let turn = by.turn(vertex.at()?);
                Some((o.id, by.spot(vertex).at()?, first + turn, sweep, sweep))
            })
            .collect()
    }

    /// The cross-ratio `(a, b; c, d)` of four points, which every Möbius map keeps: a complex number, real when the four
    /// lie on one circle.
    pub fn cross_ratio(&self, id: ObjectId) -> Option<Vec2> {
        let ObjectKind::Measure {
            quantity: Quantity::CrossRatio,
            targets,
        } = &self.get(id)?.kind
        else {
            return None;
        };
        let solved = self.inversive_solution();
        let at: Vec<Spot> = targets
            .iter()
            .map(|id| solved.points.get(id).copied())
            .collect::<Option<_>>()?;
        let [a, b, c, d] = at[..] else {
            return None;
        };
        let over = times(c.against(a), d.against(b));
        let under = times(c.against(b), d.against(a));
        let whole = divide(over, under);
        let real = whole.y.abs() <= PARAMETER_TOLERANCE * whole.length().max(1.0);
        (under.length() > SAME * SAME && whole.is_valid()).then(|| {
            if real {
                Vec2::new(whole.x, 0.0)
            } else {
                whole
            }
        })
    }

    pub(crate) fn inversive_measurements(&self, by: Mobius) -> Vec<Measurement> {
        let places = self.inversive_positions(by);
        self.objects
            .iter()
            .filter_map(|o| {
                let ObjectKind::Measure { targets, .. } = &o.kind else {
                    return None;
                };
                let shown: Vec<Vec2> = targets
                    .iter()
                    .filter_map(|id| places.get(id).copied())
                    .filter(|p| p.length() < REACH)
                    .collect();
                let sum = shown.iter().fold(Vec2::ZERO, |sum, p| sum + *p);
                let anchor = if shown.is_empty() {
                    Vec2::new(f64::NAN, f64::NAN)
                } else {
                    sum * (1.0 / shown.len() as f64)
                };
                Some(Measurement {
                    id: o.id,
                    value: self.cross_ratio(o.id).map(|v| v.x),
                    anchor,
                    dimension: None,
                })
            })
            .collect()
    }

    /// The square grid of the plane as the motion takes it, in a part of the picture: each line a polyline with a NaN point
    /// before it, whose second number is 1 for every other one. Where infinity comes into the picture there is no end of
    /// lines; only each fifth is drawn where they are too close, and each fifth of those farther on.
    pub fn inversive_grid(&self, low: Vec2, high: Vec2, step: f64, pixels: f64) -> Vec<f64> {
        let mut out = Vec::new();
        if !(step > 0.0 && low.is_valid() && high.is_valid() && pixels > 0.0) {
            return out;
        }
        let by = self.inversive_motion().unwrap_or(Mobius::IDENTITY);
        let pencil = Pencil {
            pixels,
            tolerance: 0.5,
        };
        let back = by.back();
        // Where the picture's point at infinity is in the document, and how much larger things get towards it.
        let pole = back.spot(Spot::INFINITY).at();
        let strength = by.0[2].length();
        let shown = by.spot(Spot::INFINITY).at();
        let inside = |p: Vec2| p.x >= low.x && p.x <= high.x && p.y >= low.y && p.y <= high.y;
        // Without infinity in the picture, what is seen is a bounded part of the document.
        let mut seen: Option<(Vec2, Vec2)> = None;
        if !shown.is_some_and(inside) {
            let (wide, tall) = (high.x - low.x, high.y - low.y);
            for i in 0..=64 {
                let t = f64::from(i) / 64.0;
                for p in [
                    Vec2::new(low.x + wide * t, low.y),
                    Vec2::new(low.x + wide * t, high.y),
                    Vec2::new(low.x, low.y + tall * t),
                    Vec2::new(high.x, low.y + tall * t),
                ] {
                    let p = back.point(p);
                    if !p.is_valid() {
                        continue;
                    }
                    seen = Some(seen.map_or((p, p), |(a, b)| {
                        (
                            Vec2::new(a.x.min(p.x), a.y.min(p.y)),
                            Vec2::new(b.x.max(p.x), b.y.max(p.y)),
                        )
                    }));
                }
            }
        }
        for upright in [false, true] {
            let part = |p: Vec2| if upright { p.x } else { p.y };
            let mut each = 1.0_f64;
            for level in 0..8 {
                let gap = step * each;
                // On a line that passes the pole at a distance h things are at most 1 / (|c| h)² as large.
                let reach = pole.map_or(f64::INFINITY, |_| {
                    (gap * pixels / LEAST_GAP_PX).sqrt() / strength
                });
                let middle = pole.map_or(0.0, part);
                let (mut from, mut to) = (middle - reach, middle + reach);
                if let Some((a, b)) = seen {
                    (from, to) = (from.max(part(a) - gap), to.min(part(b) + gap));
                }
                each *= 5.0;
                let (first, last) = ((from / gap).ceil(), (to / gap).floor());
                let many = last - first;
                if many.is_nan() || many > 400.0 {
                    continue;
                }
                let mut k = first;
                while k <= last {
                    // Every fifth one belongs to the next level.
                    let at = k * gap;
                    let mine = level == 7 || k.rem_euclid(5.0) != 0.0;
                    if mine {
                        let line = by.cycle(Cycle {
                            a: 0.0,
                            b: if upright { ONE } else { Vec2::new(0.0, 1.0) },
                            d: -2.0 * at,
                        });
                        if crosses(line, low, high) {
                            let odd = f64::from(u8::from(level == 0 && k.rem_euclid(2.0) != 0.0));
                            out.extend([f64::NAN, odd]);
                            let mut run = Vec::new();
                            pencil.draw(line, None, &mut run);
                            out.append(&mut run);
                        }
                    }
                    k += 1.0;
                }
            }
        }
        out
    }

    /// A curve before it is made, through these places of the document: a `line`, `segment`, `ray` or `circle` of two, or
    /// the circle through three. A place that is not one is infinity.
    pub fn inversive_preview(
        &self,
        places: &[Vec2],
        kind: &str,
        by: Mobius,
        pixels: f64,
    ) -> Vec<f64> {
        let place = |p: &Vec2| {
            if p.is_valid() {
                Spot::of(*p)
            } else {
                Spot::INFINITY
            }
        };
        let spots: Vec<Spot> = places.iter().map(place).collect();
        let track = match (kind, spots.as_slice()) {
            ("circle", [centre, through]) => around(*centre, *through),
            ("segment", [a, b]) => straight(*a, *b, 0.0, 1.0),
            ("ray", [a, b]) => straight(*a, *b, 0.0, f64::INFINITY),
            (_, [a, b]) => straight(*a, *b, f64::NEG_INFINITY, f64::INFINITY),
            (_, [a, b, c]) => Mobius::through([*a, *b, *c]).map(|f| Track::whole(f, true)),
            _ => None,
        };
        let mut out = Vec::new();
        let pencil = Pencil {
            pixels,
            tolerance: 0.25,
        };
        if let Some(track) = track {
            pencil.track(&track, by, &mut out);
        }
        out
    }

    /// The figure on the Riemann sphere, infinity at the top, with the flat picture in the plane of its equator and the
    /// straight lines that join a point of one to the same point of the other. On the sphere it is drawn as the motion
    /// has it.
    pub fn riemann_sphere_items(&self) -> Vec<Item> {
        let by = self.inversive_motion().unwrap_or(Mobius::IDENTITY);
        let solved = self.inversive_solution();
        let mut out = Vec::new();
        let ring = |c: Cycle| sphere_run(c, None);
        // The net of the document turns with it: circles through infinity and the origin, and about them.
        let mut net = Vec::new();
        for k in 0..6 {
            let along = unit(PI * f64::from(k) / 6.0);
            net.push(ring(by.cycle(Cycle {
                a: 0.0,
                b: Vec2::new(-along.y, along.x),
                d: 0.0,
            })));
        }
        for k in -2..=2 {
            let r = EQUATOR * (f64::from(k) * PI / 12.0 + PI / 4.0).tan();
            net.push(ring(by.cycle(Cycle {
                a: 1.0 / r,
                b: Vec2::ZERO,
                d: -r,
            })));
        }
        let mut sphere = Item::polyline(None, net);
        sphere.opacity = 0.22;
        sphere.color = Some("#8aa0b8".into());
        out.push(sphere);
        let top = Vec3::new(0.0, 0.0, 1.0);
        let mut rays = Vec::new();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let id = object.id;
            let mut item = if let Some(s) = solved.points.get(&id) {
                let s = by.spot(*s);
                let place = s.on_sphere();
                if let Some(p) = s.at().filter(|p| p.length() < 4.0 * EQUATOR) {
                    let foot = Vec3::new(p.x / EQUATOR, p.y / EQUATOR, 0.0);
                    let end = if place.z > 0.0 { foot } else { place };
                    rays.push(vec![top, end]);
                }
                Item::point(object.drawn_name(), place)
            } else {
                let runs: Vec<Vec<Vec3>> = if let Some(tracks) = solved.curves.get(&id) {
                    let sides = tracks.iter().map(|t| {
                        let t = t.moved(by);
                        sphere_run(t.cycle(), (!t.is_whole()).then_some(&t))
                    });
                    if tracks.len() > 1 {
                        vec![sides.flatten().collect()]
                    } else {
                        sides.collect()
                    }
                } else if let Some(chain) = solved.chains.get(&id) {
                    chain.iter().map(|c| ring(by.cycle(*c))).collect()
                } else if let Some((start, depth)) = solved.packings.get(&id) {
                    // The size of a circle on the sphere is judged there.
                    packed_on_sphere(start.map(|c| by.cycle(c)), *depth)
                        .into_iter()
                        .map(ring)
                        .collect()
                } else if let Some(group) = solved.groups.get(&id) {
                    group.on_sphere(by)
                } else if solved.flow.is_some_and(|(flow, _)| flow == id) {
                    let bend = |a: Spot, m: Spot, b: Spot| {
                        let (a, m, b) = (a.on_sphere(), m.on_sphere(), b.on_sphere());
                        b.sub(a).cross(m.sub(a)).length() > 0.0015 * b.sub(a).length()
                    };
                    self.flow_lines(by, bend)
                        .into_iter()
                        .map(|line| line.into_iter().map(Spot::on_sphere).collect())
                        .collect()
                } else {
                    continue;
                };
                Item::polyline(None, runs)
            };
            item.id = Some(id.0);
            let style = object.style.as_ref();
            item.color = style.and_then(|s| s.color.clone());
            item.opacity = style.and_then(|s| s.opacity).unwrap_or(item.opacity);
            if matches!(object.kind, ObjectKind::Flow { .. }) {
                item.opacity *= FLOW_OPACITY;
            }
            out.push(item);
        }
        let mut light = Item::polyline(None, rays);
        light.opacity = 0.3;
        light.color = Some("#8aa0b8".into());
        // The view is not fitted to what has a number.
        light.id = Some(FADING_SOLIDS);
        out.push(light);
        out
    }

    /// The flat picture in the plane of the equator of the sphere, faint, as far as it is near.
    pub fn riemann_sphere_shadow(&self) -> Vec<Item> {
        let by = self.inversive_motion().unwrap_or(Mobius::IDENTITY);
        let far = 3.2 * EQUATOR;
        let (low, high) = (Vec2::new(-far, -far), Vec2::new(far, far));
        let flat = |p: Vec2| Vec3::new(p.x / EQUATOR, p.y / EQUATOR, 0.0);
        let mut out = Vec::new();
        for (id, run) in self.inversive_curves(by, 60.0, 0.5) {
            let object = self.get(id);
            if object.is_none_or(|o| o.hidden) {
                continue;
            }
            let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            let mut runs: Vec<Vec<Vec3>> = vec![Vec::new()];
            for pair in points.windows(2) {
                let d = pair[1] - pair[0];
                let part = (d.x.is_finite() && d.y.is_finite())
                    .then(|| clip_parameters(pair[0], d, 0.0, 1.0, low, high))
                    .flatten();
                let Some((a, b)) = part else {
                    runs.push(Vec::new());
                    continue;
                };
                let run = runs.last_mut().expect("there is always one");
                if run.is_empty() {
                    run.push(flat(pair[0] + d * a));
                }
                run.push(flat(pair[0] + d * b));
                if b < 1.0 {
                    runs.push(Vec::new());
                }
            }
            runs.retain(|run| run.len() > 1);
            if runs.is_empty() {
                continue;
            }
            let mut item = Item::polyline(None, runs);
            let style = object.and_then(|o| o.style.as_ref());
            item.color = style.and_then(|s| s.color.clone());
            item.opacity = 0.32;
            if object.is_some_and(|o| matches!(o.kind, ObjectKind::Flow { .. })) {
                item.opacity *= FLOW_OPACITY;
            }
            // As what fades on a surface: not to be picked, in the colour of its object.
            item.id = Some(id.0 + FADING_SOLIDS);
            out.push(item);
        }
        out
    }

    /// The place of the document that a direction on the sphere shows; none for its point at infinity.
    pub fn riemann_sphere_to_plane(&self, x: f64, y: f64, z: f64) -> Option<Vec2> {
        let size = (x * x + y * y + z * z).sqrt();
        if !(size > 0.0 && size.is_finite()) {
            return None;
        }
        let by = 1.0 / size;
        let shown = Spot::from_sphere(Vec3::new(x * by, y * by, z * by));
        let moved = self.inversive_motion().unwrap_or(Mobius::IDENTITY);
        moved.back().spot(shown).at()
    }
}

/// Whether a circle or line comes into a rectangle.
fn crosses(c: Cycle, low: Vec2, high: Vec2) -> bool {
    let middle = (low + high) * 0.5;
    let around = low.distance(high) * 0.5;
    c.nearest(middle).distance(middle) <= around
}

/// A circle of the sphere, or the part of it that a piece of a curve is.
fn sphere_run(c: Cycle, part: Option<&Track>) -> Vec<Vec3> {
    // The plane x · n = h that cuts it out, from the form on the sphere.
    let (a, d) = (c.a * EQUATOR, c.d / EQUATOR);
    let n = Vec3::new(2.0 * c.b.x, 2.0 * c.b.y, a - d);
    let size = n.length();
    let n = n.scale(1.0 / size);
    let h = -(a + d) / size;
    let radius = (1.0 - h * h).max(0.0).sqrt();
    let e = if n.z.abs() < 0.9 {
        Vec3::new(-n.y, n.x, 0.0)
    } else {
        Vec3::new(0.0, -n.z, n.y)
    };
    let e = e.scale(1.0 / e.length());
    let f = n.cross(e);
    let angle = |p: Vec3| p.dot(f).atan2(p.dot(e));
    let (from, sweep) = match part {
        None => (0.0, TAU),
        Some(t) => {
            let end = if t.to.is_finite() {
                t.at(t.to)
            } else {
                t.frame.spot(Spot::INFINITY)
            };
            let middle = if t.to.is_finite() {
                t.at((t.from + t.to) * 0.5)
            } else {
                t.at(t.from + 1.0)
            };
            let from = angle(t.at(t.from).on_sphere());
            let on = |s: Spot| (angle(s.on_sphere()) - from).rem_euclid(TAU);
            let (middle, end) = (on(middle), on(end));
            (from, if middle <= end { end } else { end - TAU })
        }
    };
    let pieces = (sweep.abs() * radius.sqrt() * 18.0).ceil().max(12.0) as usize;
    (0..=pieces)
        .map(|i| {
            let t = from + sweep * i as f64 / pieces as f64;
            n.scale(h)
                .add(e.scale(radius * t.cos()))
                .add(f.scale(radius * t.sin()))
        })
        .collect()
}

/// The circles of a packing that are large enough to be seen on the sphere.
fn packed_on_sphere(start: [Cycle; 4], depth: u8) -> Vec<Cycle> {
    let mut all = packed_circles(start, depth.min(6), 0.0);
    all.retain(|c| seen_on_sphere(*c));
    all
}

fn seen_on_sphere(c: Cycle) -> bool {
    // The sine of its angular radius is 1 over the size of its normal.
    let (a, d) = (c.a * EQUATOR, c.d / EQUATOR);
    let up = (a + d) * 0.5;
    1.0 / (1.0 + up * up).sqrt() > 0.012
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{History, ViewMap};

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn plane(points: &[(f64, f64)]) -> (Construction, Vec<ObjectId>) {
        let mut c = Construction::new_inversive();
        let ids = points
            .iter()
            .map(|p| c.add_point(v(p.0, p.1)).unwrap())
            .collect();
        (c, ids)
    }

    fn cycle(c: &Construction, id: ObjectId) -> Cycle {
        c.inversive_solution().curve(id).unwrap().cycle()
    }

    fn same(a: Cycle, b: Cycle) -> bool {
        let gap = |side: f64| a.plus(b.scaled(side)).largest();
        gap(1.0).min(gap(-1.0)) < 1e-9 * a.largest()
    }

    /// A turn of the sphere and a flow, both far from nothing.
    fn moved() -> MotionConfig {
        let half = 0.55_f64;
        let axis = v(0.6, 0.8) * half.sin();
        MotionConfig {
            flow: 0.37,
            kind: FlowKind::Spiral,
            ball: [half.cos(), axis.x, axis.y, 0.0],
        }
    }

    #[test]
    fn inverting_twice_gives_the_figure_back() {
        let (mut c, p) = plane(&[
            (1.0, 0.5),
            (3.0, 1.0),
            (-1.0, 2.0),
            (-2.5, -1.0),
            (0.5, -3.0),
        ]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let other = c.add_circle(p[2], p[3]).unwrap();
        let line = c.add_line(p[3], p[4]).unwrap();
        for mirror in [circle, line] {
            let once = c
                .add_inversive(ObjectKind::CurveInversion {
                    curve: other,
                    circle: mirror,
                })
                .unwrap();
            let twice = c
                .add_inversive(ObjectKind::CurveInversion {
                    curve: once,
                    circle: mirror,
                })
                .unwrap();
            assert!(!same(cycle(&c, other), cycle(&c, once)));
            assert!(same(cycle(&c, other), cycle(&c, twice)));
        }
        let once = c.add_inversion(p[2], circle).unwrap();
        let twice = c.add_inversion(once, circle).unwrap();
        let at = |id| c.point_position(id).unwrap();
        assert!(at(twice).distance(at(p[2])) < 1e-12);
        // The product of the distances to the centre is the square of the radius.
        let r2 = at(p[0]).distance(at(p[1])).powi(2);
        let product = at(p[2]).distance(at(p[0])) * at(once).distance(at(p[0]));
        assert!((product - r2).abs() < 1e-12 * r2);
    }

    #[test]
    fn infinity_is_a_point_like_any_other() {
        let (mut c, p) = plane(&[(0.0, 0.0), (2.0, 0.0), (1.0, 1.0), (1.0, -3.0)]);
        let far = c.add_inversive(ObjectKind::Infinity).unwrap();
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let image = c.add_inversion(p[0], circle).unwrap();
        assert!(!c.positions().contains_key(&image));
        assert!(c.inversive_object_defined(image));
        let centre = c.add_inversion(far, circle).unwrap();
        assert!(c.point_position(centre).unwrap().length() < 1e-15);
        // A circle through infinity is a line, and two lines meet there too.
        let line = c.add_circle_three(p[2], far, p[3]).unwrap();
        let axis = c.add_line(p[0], p[1]).unwrap();
        assert_eq!(cycle(&c, line).a, 0.0);
        let cross = c.add_intersection(axis, line, 0).unwrap();
        assert!(c.point_position(cross).unwrap().distance(v(1.0, 0.0)) < 1e-15);
        let there = c.add_intersection(axis, line, 1).unwrap();
        assert!(c.point_position(there).is_none());
        let marks = c.rim_points(Mobius::IDENTITY, v(-3.0, -2.0), v(5.0, 2.0));
        assert_eq!(marks.len(), 3);
        for (mark, id) in marks.iter().zip([far, image, there]) {
            assert_eq!(*mark, (id, v(1.0, 2.0)));
        }
        // Turned over, the sphere shows it at the origin.
        let mut over = MotionConfig {
            ball: [0.0, 1.0, 0.0, 0.0],
            ..MotionConfig::default()
        };
        c.set_motion(over).unwrap();
        let seen = c.view_positions(c.view_map());
        assert!(seen[&far].length() < 1e-15);
        assert!(!seen.contains_key(&p[0]));
        over.ball[1] = 2.0;
        assert!(c.set_motion(over).is_err());
    }

    #[test]
    fn a_mobius_map_keeps_angles_and_cross_ratios() {
        let (mut c, p) = plane(&[
            (0.0, 0.0),
            (2.0, 0.3),
            (0.4, 1.7),
            (-1.0, 0.8),
            (1.5, -2.0),
            (-0.5, -1.4),
        ]);
        let (from, to) = (vec![p[0], p[1], p[2]], vec![p[3], p[4], p[5]]);
        let ratio = c
            .add_measure(Quantity::CrossRatio, vec![p[0], p[1], p[2], p[3]])
            .unwrap();
        let images: Vec<ObjectId> = p[..4]
            .iter()
            .map(|point| {
                c.add_inversive(ObjectKind::MobiusImage {
                    point: *point,
                    from: from.clone(),
                    to: to.clone(),
                })
                .unwrap()
            })
            .collect();
        let at = |c: &Construction, id| c.point_position(id).unwrap();
        for i in 0..3 {
            assert!(at(&c, images[i]).distance(at(&c, to[i])) < 1e-12);
        }
        let after = c.add_measure(Quantity::CrossRatio, images.clone()).unwrap();
        let (one, two) = (c.cross_ratio(ratio).unwrap(), c.cross_ratio(after).unwrap());
        assert!(one.y.abs() > 1e-3 && one.distance(two) < 1e-12);

        let circle = c.add_circle(p[0], p[1]).unwrap();
        let line = c.add_line(p[2], p[4]).unwrap();
        let angle = c.add_line_angle(circle, line).unwrap();
        let turned: Vec<ObjectId> = [circle, line]
            .iter()
            .map(|curve| {
                c.add_inversive(ObjectKind::MobiusCurve {
                    curve: *curve,
                    from: from.clone(),
                    to: to.clone(),
                })
                .unwrap()
            })
            .collect();
        let image = c.add_line_angle(turned[0], turned[1]).unwrap();
        let sizes: HashMap<ObjectId, f64> = c
            .view_angles(c.view_map())
            .iter()
            .map(|a| (a.0, a.4))
            .collect();
        assert!((sizes[&angle] - sizes[&image]).abs() < 1e-10);
        // And so does the motion of the picture, which turns the arms with the curves.
        c.set_motion(moved()).unwrap();
        let map = c.view_map();
        let (_, vertex, first, sweep, _) = c.view_angles(map)[0];
        assert!((sweep - sizes[&angle]).abs() < 1e-12);
        let seen = cycle(&c, circle);
        let seen = map.motion().cycle(seen);
        let way = heading(vertex * seen.a + seen.b) - FRAC_PI_2;
        assert!((first - way).sin().abs() < 1e-9);
    }

    #[test]
    fn a_circle_at_right_angles_crosses_all_three_so() {
        let (mut c, p) = plane(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (5.0, 1.0),
            (6.5, 1.0),
            (2.0, 5.0),
            (2.0, 6.0),
            (1.0, 2.5),
        ]);
        let round = [(0, 1), (2, 3), (4, 5)].map(|(a, b)| c.add_circle(p[a], p[b]).unwrap());
        let line = c.add_line(p[4], p[3]).unwrap();
        for to in [
            vec![round[0], round[1], round[2]],
            vec![round[0], p[6], round[1]],
            vec![p[6], p[0], round[2]],
            vec![line, p[6], round[0]],
        ] {
            let id = c
                .add_inversive(ObjectKind::Orthogonal { to: to.clone() })
                .unwrap();
            let found = cycle(&c, id);
            assert!((found.dot(found) - 1.0).abs() < 1e-9);
            for id in to {
                let product = match c.point_position(id) {
                    Some(at) => found.dot(Spot::of(at).form()),
                    None => found.dot(cycle(&c, id)),
                };
                assert!(product.abs() < 1e-9, "{product}");
            }
        }
    }

    #[test]
    fn the_circles_of_apollonius_touch_all_three() {
        let (mut c, p) = plane(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (5.0, 1.0),
            (6.5, 1.0),
            (2.0, 5.0),
            (2.0, 6.0),
            (-3.0, 2.5),
            (-4.0, -3.0),
        ]);
        let round = [(0, 1), (2, 3), (4, 5)].map(|(a, b)| c.add_circle(p[a], p[b]).unwrap());
        let line = c.add_line(p[6], p[7]).unwrap();
        for (to, count) in [
            (vec![round[0], round[1], round[2]], 8),
            (vec![round[0], p[6], round[1]], 4),
            (vec![p[6], p[5], round[0]], 2),
            (vec![line, round[1], round[0]], 8),
            (vec![p[6], p[5], p[2]], 1),
        ] {
            let found = c.touching_circles(&to);
            assert_eq!(found.len(), count);
            for index in found {
                let id = c
                    .add_inversive(ObjectKind::Apollonius {
                        to: to.clone(),
                        index,
                    })
                    .unwrap();
                let circle = cycle(&c, id);
                assert!((circle.dot(circle) - 1.0).abs() < 1e-9);
                for id in &to {
                    let miss = match c.point_position(*id) {
                        Some(at) => circle.dot(Spot::of(at).form()),
                        None => circle.dot(cycle(&c, *id)).abs() - 1.0,
                    };
                    assert!(miss.abs() < 1e-9, "{miss}");
                }
            }
        }
        // Circles inside one another that no circle touches all three of.
        let (mut c, p) = plane(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)]);
        let nested = [1, 2, 3].map(|i| c.add_circle(p[0], p[i]).unwrap());
        assert!(c.touching_circles(&nested).is_empty());
        let to = nested.to_vec();
        assert!(c
            .add_inversive(ObjectKind::Apollonius { to, index: 0 })
            .is_err());
        assert_eq!(c.objects.len(), 7);
    }

    #[test]
    fn a_steiner_chain_closes_whatever_its_point_is() {
        for at in [(0.7, 0.4), (-1.9, 0.0), (4.0, 3.0), (0.0, 0.0)] {
            let (mut c, p) = plane(&[(0.0, 0.0), (2.0, 0.0), at]);
            let circle = c.add_circle(p[0], p[1]).unwrap();
            for count in [3, 7, 36] {
                let kind = ObjectKind::SteinerChain {
                    circle,
                    point: p[2],
                    count,
                    turn: 20.0,
                };
                let id = c.add_inversive(kind).unwrap();
                let made = c.inversive_solution().chains[&id].clone();
                assert_eq!(made.len(), usize::from(count) + 1);
                let (inner, ring) = made.split_last().unwrap();
                let outer = cycle(&c, circle);
                for (i, one) in ring.iter().enumerate() {
                    let next = ring[(i + 1) % ring.len()];
                    for touched in [next, outer, *inner] {
                        assert!((one.dot(touched).abs() - 1.0).abs() < 1e-7);
                    }
                }
            }
        }
        let (mut c, p) = plane(&[(0.0, 0.0), (2.0, 0.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let on = |count| ObjectKind::SteinerChain {
            circle,
            point: p[1],
            count,
            turn: 0.0,
        };
        assert!(
            c.add_inversive(on(5)).is_err(),
            "its point is on the circle"
        );
        assert!(c.add_inversive(on(2)).is_err());
    }

    #[test]
    fn the_circles_of_a_packing_touch_and_grow_with_its_depth() {
        let (mut c, p) = plane(&[(0.0, 0.0), (2.0, 0.5), (0.5, 2.0)]);
        let gasket = |depth| ObjectKind::Gasket {
            a: p[0],
            b: p[1],
            c: p[2],
            depth,
        };
        let id = c.add_inversive(gasket(4)).unwrap();
        let (start, depth) = c.inversive_solution().packings[&id];
        let all = packed_circles(start, depth, 0.0);
        // Three circles, two in the gaps between them, and three times as many after each.
        assert_eq!(all.len(), 3 + 2 * (1 + 3 + 9 + 27));
        for i in 0..3 {
            assert!((all[i].dot(all[(i + 1) % 3]) + 1.0).abs() < 1e-9);
        }
        for one in &all {
            assert!((one.dot(*one) - 1.0).abs() < 1e-6);
            let touched = all.iter().filter(|o| (o.dot(*one) + 1.0).abs() < 1e-6);
            assert!(touched.count() >= 3);
        }
        // The curvatures of four that touch one another (Descartes).
        let k: Vec<f64> = all[..4].iter().map(|c| c.a).collect();
        let (sum, squares) = (k.iter().sum::<f64>(), k.iter().map(|k| k * k).sum::<f64>());
        assert!((sum * sum - 2.0 * squares).abs() < 1e-9 * squares);
        assert!(packed_circles(start, 9, 0.02).len() < packed_circles(start, 9, 0.002).len());
        assert!(c.add_inversive(gasket(MOST_DEPTH + 1)).is_err());
    }

    #[test]
    fn the_flow_keeps_its_poles_and_the_sphere_turns_as_a_ball() {
        let (mut c, p) = plane(&[(-1.0, 1.0), (3.0, 0.0), (0.5, 0.2)]);
        let mut history = History::new();
        let flow = |from, to| vec![ObjectKind::Flow { from, to }];
        history.add_inversive(&mut c, flow(p[0], p[1])).unwrap();
        for kind in [FlowKind::Turn, FlowKind::Spiral, FlowKind::Stretch] {
            let motion = MotionConfig {
                flow: 0.6,
                kind,
                ..MotionConfig::default()
            };
            c.set_motion(motion).unwrap();
            let seen = c.view_positions(c.view_map());
            assert!(seen[&p[0]].distance(v(-1.0, 1.0)) < 1e-12);
            assert!(seen[&p[1]].distance(v(3.0, 0.0)) < 1e-12);
            assert!(seen[&p[2]].distance(v(0.5, 0.2)) > 0.1);
        }
        // A whole turn round the poles is none.
        let whole = MotionConfig {
            flow: 1.0,
            kind: FlowKind::Turn,
            ..MotionConfig::default()
        };
        c.set_motion(whole).unwrap();
        assert!(c.view_positions(c.view_map())[&p[2]].distance(v(0.5, 0.2)) < 1e-12);

        c.set_motion(moved()).unwrap();
        let map = c.view_map();
        let there = v(0.3, -1.2);
        assert!(map.back(map.point(there)).distance(there) < 1e-12);
        let turned = c.geometry.motion.unwrap().turned();
        let on_sphere = |p| Spot::of(p).on_sphere();
        let (a, b) = (v(1.0, 2.0), v(-3.0, 0.4));
        let before = on_sphere(a).dot(on_sphere(b));
        let after = on_sphere(turned.point(a)).dot(on_sphere(turned.point(b)));
        assert!((before - after).abs() < 1e-12);
        // About the upright axis the picture turns the way the ball does.
        let quarter = turned_by(unturned(), [0.5_f64.sqrt(), 0.0, 0.0, 0.5_f64.sqrt()]);
        let quarter = MotionConfig {
            ball: quarter,
            ..MotionConfig::default()
        };
        assert!(quarter.turned().point(v(1.0, 0.0)).distance(v(0.0, 1.0)) < 1e-12);
        // And about the x axis the top goes towards negative y.
        let tip = MotionConfig {
            ball: turned_by(unturned(), [0.5_f64.sqrt(), 0.5_f64.sqrt(), 0.0, 0.0]),
            ..MotionConfig::default()
        };
        let top = tip.turned().spot(Spot::INFINITY).on_sphere();
        assert!((top.y + 1.0).abs() < 1e-12, "{top:?}");

        // Dragged, the sphere takes the place under the pointer along.
        let (from, to) = (on_sphere(a), on_sphere(v(2.0, -1.0)));
        let held = moved().turned().inverse_point(a);
        let drag = moved().dragged(from, to);
        assert!(drag.is_valid());
        assert!(drag.turned().point(held).distance(v(2.0, -1.0)) < 1e-12);
        // It goes back the short way, and all the way.
        let halfway = drag.settled(0.5).settled(0.5);
        let quarter = drag.settled(0.75);
        for i in 0..4 {
            assert!((halfway.ball[i] - quarter.ball[i]).abs() < 1e-12);
        }
        assert!(halfway.is_valid());
        c.set_motion(MotionConfig {
            kind: FlowKind::default(),
            ..drag.settled(1.0)
        })
        .unwrap();
        assert!(c.geometry.motion.is_none() && c.view_map().is_plain());

        // The flow a plane is given on entering it goes when the entry is undone.
        let mut entering = History::new();
        let mut plane = Construction::new();
        plane.add_point(a).unwrap();
        let flat = plane.clone();
        entering
            .switch_plane(&mut plane, GeometryFamily::Inversive, false)
            .unwrap();
        entering
            .place_flow(&mut plane, v(-4.0, 0.0), v(4.0, 0.0))
            .unwrap();
        assert_eq!(plane.objects().len(), 4);
        assert!(entering.undo(&mut plane));
        assert_eq!(plane, flat);

        // A second flow takes the place of the first, in one step.
        history.add_inversive(&mut c, flow(p[1], p[2])).unwrap();
        let flows = |c: &Construction| {
            let flow = |o: &&GeometryObject| matches!(o.kind, ObjectKind::Flow { .. });
            c.objects.iter().filter(flow).count()
        };
        assert_eq!(flows(&c), 1);
        assert!(c.is_flow_pole(p[2]) && !c.is_flow_pole(p[0]));
        history.undo(&mut c);
        assert!(flows(&c) == 1 && c.is_flow_pole(p[0]));
        history.undo(&mut c);
        assert_eq!(flows(&c), 0);
    }

    /// The largest distance of a polyline from the circle it is, and the least from a point to the polyline.
    fn off(run: &[f64], c: Cycle) -> f64 {
        run.chunks(2)
            .filter(|p| !p[0].is_nan())
            .map(|p| v(p[0], p[1]))
            .map(|p| c.nearest(p).distance(p))
            .fold(0.0, f64::max)
    }

    #[test]
    fn curves_are_drawn_where_they_are_from_end_to_end() {
        let (mut c, p) = plane(&[(-1.0, 0.0), (1.0, 0.6), (0.3, 2.0), (2.5, -1.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let line = c.add_line(p[0], p[2]).unwrap();
        let segment = c.add_segment(p[1], p[2]).unwrap();
        let ray = c.add_ray(p[2], p[3]).unwrap();
        let polygon = c.add_polygon(&p).unwrap();
        for motion in [MotionConfig::default(), moved()] {
            c.set_motion(motion).unwrap();
            let map = c.view_map();
            let curves: HashMap<_, _> = c.view_curves(map, 52.0, 0.25).into_iter().collect();
            for id in [circle, line, segment, ray] {
                let seen = map.motion().cycle(cycle(&c, id));
                assert!(off(&curves[&id], seen) < 1e-6);
            }
            let at = c.view_positions(map);
            let ends = |run: &[f64]| {
                let n = run.len();
                (v(run[0], run[1]), v(run[n - 2], run[n - 1]))
            };
            let (a, b) = ends(&curves[&segment]);
            assert!(a.distance(at[&p[1]]) < 1e-9 && b.distance(at[&p[2]]) < 1e-9);
            let (a, b) = ends(&curves[&polygon]);
            assert!(a.distance(at[&p[0]]) < 1e-9 && b.distance(at[&p[0]]) < 1e-9);
            // Points of the curves are where the curves are drawn.
            let near = c.inversive_project(segment, v(0.7, 1.2)).unwrap();
            assert!((0.0..=1.0).contains(&near));
        }
        // A segment goes the short way, also when the picture's infinity is close to it.
        let run = &c.view_curves(ViewMap::PLAIN, 52.0, 0.25)[2].1;
        assert_eq!(run.len(), 4);
    }

    #[test]
    fn a_point_on_a_curve_stays_where_it_is_put() {
        let (mut c, p) = plane(&[(-1.0, 0.0), (1.0, 0.6), (0.3, 2.0), (2.5, -1.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let three = c.add_circle_three(p[0], p[2], p[3]).unwrap();
        let segment = c.add_segment(p[1], p[2]).unwrap();
        c.set_motion(moved()).unwrap();
        for curve in [circle, three, segment] {
            let on = c.add_point_on(curve, v(0.7, 1.4)).unwrap();
            let track = *c.inversive_solution().curve(curve).unwrap();
            let map = c.view_map();
            let (at, near) = (c.point_position(on).unwrap(), map.point(v(0.7, 1.4)));
            let nearest = map.motion().cycle(track.cycle()).nearest(near);
            if track.is_whole() {
                assert!(map.point(at).distance(nearest) < 1e-9);
            }
            assert!(track.cycle().nearest(at).distance(at) < 1e-9);
            c.move_point(on, v(-5.0, 9.0)).unwrap();
            assert!(c.point_position(on).is_some());
        }
    }

    #[test]
    fn the_net_covers_the_view_and_comes_to_an_end_at_infinity() {
        let mut c = Construction::new_inversive();
        let lines = |c: &Construction| {
            let net = c.inversive_grid(v(-10.0, -6.0), v(10.0, 6.0), 1.0, 52.0);
            net.chunks(2).filter(|p| p[0].is_nan()).count()
        };
        // A few more than those in view, just past its sides.
        assert!((21 + 13..45).contains(&lines(&c)));
        c.set_motion(moved()).unwrap();
        let some = lines(&c);
        assert!((20..600).contains(&some), "{some}");
        // Turned over, infinity is in the middle of the picture.
        c.set_motion(MotionConfig {
            ball: [0.0, 1.0, 0.0, 0.0],
            ..MotionConfig::default()
        })
        .unwrap();
        let over = lines(&c);
        assert!((20..600).contains(&over), "{over}");
    }

    #[test]
    fn the_sphere_carries_the_figure_and_gives_its_places_back() {
        let (mut c, p) = plane(&[(-1.0, 0.0), (1.0, 0.6), (9.0, 2.0)]);
        c.add_circle(p[0], p[1]).unwrap();
        c.add_segment(p[1], p[2]).unwrap();
        c.add_inversive(ObjectKind::Infinity).unwrap();
        c.set_motion(moved()).unwrap();
        let items = c.riemann_sphere_items();
        for item in &items {
            if let crate::space::ItemKind::Polyline { runs } = &item.kind {
                if item.id.is_some_and(|id| id < FADING_SOLIDS) {
                    for at in runs.iter().flatten() {
                        assert!((at.length() - 1.0).abs() < 1e-9);
                    }
                }
            }
        }
        let place = items
            .iter()
            .find_map(|i| match (&i.kind, i.id) {
                (crate::space::ItemKind::Point { position }, Some(id)) if id == p[2].0 => {
                    Some(*position)
                }
                _ => None,
            })
            .unwrap();
        let back = c
            .riemann_sphere_to_plane(place.x, place.y, place.z)
            .unwrap();
        assert!(back.distance(v(9.0, 2.0)) < 1e-9);
        assert!(!c.riemann_sphere_shadow().is_empty());
        // A name that is hidden is not written here either; the point stays.
        let style = crate::Style {
            name_hidden: true,
            ..Default::default()
        };
        c.set_style(p[0], Some(style)).unwrap();
        let items = c.riemann_sphere_items();
        let name = |id: ObjectId| &items.iter().find(|i| i.id == Some(id.0)).unwrap().label;
        assert!(name(p[0]).is_none() && name(p[1]).is_some());
    }

    #[test]
    fn a_document_comes_back_from_its_file_and_wrong_ones_are_refused() {
        let (mut c, p) = plane(&[(0.0, 0.0), (2.0, 0.3), (0.4, 1.7), (-1.0, 0.8), (1.5, -2.0)]);
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let line = c.add_line(p[2], p[4]).unwrap();
        let polygon = c.add_polygon(&p[..4]).unwrap();
        c.add_inversive(ObjectKind::Infinity).unwrap();
        c.add_line_angle(circle, line).unwrap();
        let triple = vec![p[0], p[1], p[2]];
        for kind in [
            ObjectKind::Orthogonal { to: triple.clone() },
            ObjectKind::CurveInversion {
                curve: polygon,
                circle,
            },
            ObjectKind::MobiusCurve {
                curve: polygon,
                from: triple.clone(),
                to: vec![p[1], p[2], p[3]],
            },
            ObjectKind::SteinerChain {
                circle,
                point: p[2],
                count: 6,
                turn: 0.0,
            },
            ObjectKind::Gasket {
                a: p[0],
                b: p[1],
                c: p[2],
                depth: 3,
            },
            ObjectKind::Flow {
                from: p[3],
                to: p[4],
            },
        ] {
            c.add_inversive(kind).unwrap();
        }
        c.set_motion(moved()).unwrap();
        let file = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&file).unwrap(), c);
        for (old, new) in [
            ("\"flow\": 0.37", "\"flow\": 1.5"),
            ("\"count\": 6", "\"count\": 200"),
            ("\"depth\": 3", "\"depth\": 30"),
            ("\"turn\": 0.0", "\"turn\": 1e300"),
            ("\"family\": \"inversive\"", "\"family\": \"euclidean\""),
        ] {
            assert!(file.contains(old), "{old}");
            assert!(
                Construction::from_json(&file.replace(old, new)).is_err(),
                "{new}"
            );
        }
        let kinds = |index| ObjectKind::Apollonius {
            to: vec![p[0], p[1], circle],
            index,
        };
        assert!(c.add_inversive(kinds(8)).is_err());
        let twice = ObjectKind::Orthogonal {
            to: vec![p[0], p[0], p[1]],
        };
        assert!(c.add_inversive(twice).is_err());
        assert!(Construction::new()
            .add_inversive(ObjectKind::Infinity)
            .is_err());
    }

    #[test]
    fn a_figure_goes_over_from_the_flat_plane_and_back() {
        let mut c = Construction::new();
        let a = c.add_point(v(0.0, 0.0)).unwrap();
        let b = c.add_point(v(2.0, 0.0)).unwrap();
        let d = c.add_point(v(1.0, 1.0)).unwrap();
        let circle = c.add_circle(a, b).unwrap();
        let line = c.add_line(d, b).unwrap();
        let meets: Vec<ObjectId> = (0..2)
            .map(|i| c.add_intersection(line, circle, i).unwrap())
            .collect();
        let on = c.add_point_on(circle, v(0.0, 3.0)).unwrap();
        let before = c.positions();
        let mut history = History::new();
        for family in [GeometryFamily::Inversive, GeometryFamily::Euclidean] {
            let report = history.switch_plane(&mut c, family, false).unwrap();
            assert!(report.blockers.is_empty());
            assert_eq!(c.geometry.family, family);
            for id in meets.iter().chain([&on]) {
                assert!(c.point_position(*id).unwrap().distance(before[id]) < 1e-9);
            }
        }
    }

    #[test]
    fn a_drag_of_the_number_of_a_chain_is_one_step() {
        let (mut c, p) = plane(&[(0.0, 0.0), (2.0, 0.0), (0.5, 0.3)]);
        let mut history = History::new();
        let circle = c.add_circle(p[0], p[1]).unwrap();
        let chain = ObjectKind::SteinerChain {
            circle,
            point: p[2],
            count: 6,
            turn: 0.0,
        };
        let id = history.add_inversive(&mut c, vec![chain.clone()]).unwrap()[0];
        history.begin_gesture();
        for count in 7..12 {
            history.set_circle_count(&mut c, id, count, 15.0).unwrap();
        }
        assert!(history.set_circle_count(&mut c, id, 40, 0.0).is_err());
        assert!(matches!(
            c.get(id).unwrap().kind,
            ObjectKind::SteinerChain { count: 11, .. }
        ));
        history.undo(&mut c);
        assert_eq!(c.get(id).unwrap().kind, chain);
        history.undo(&mut c);
        assert!(c.get(id).is_none());
    }
}
