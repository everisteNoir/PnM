//! The surface with two holes in space, and how the octagon is laid on it.
//!
//! Turned by half a turn about its middle the octagon stays as it is, and six of its points stay where they are: the middle,
//! the corner and the middles of the four pairs of sides. So has a surface with two holes that is turned about its long axis.
//! Both are therefore a sphere taken twice, with six marked points on it, and the octagon is laid on the surface over that
//! sphere:
//!
//! 1. Octagon to sphere, keeping all angles. With `x = σ²` the six points are `x = 0` (the middle), `∞` (the corner) and the
//!    fourth roots of 1, and `w = σ·√(1 - x⁴)` tells the two places over one of the sphere apart. An eighth of the octagon is
//!    a triangle with known angles, so `σ` is the inverse of a quotient of two hypergeometric series.
//! 2. Sphere to sphere. The six points are corners of an octahedron, in turn above and below the equator seen from the middle
//!    of one of its faces. They are pushed onto the equator.
//! 3. Sphere to surface. The sphere is cut into rings by the height of the surface, the six points being the heights at which
//!    the long axis goes in or out. The square of `y + i·z` runs once round an oval on every ring, about 0 where the surface is
//!    in one piece at that height and beside it where there is a hole; so nothing meets itself.
//!
//! The octagon closes exactly, since both places of a glued pair have the same `x` and the same `w`.

use super::super::shared::{angle, dot, heading, unit};
use super::octagon::Octagon;
use crate::kappa::{conj, times};
use crate::space::Vec3;
use crate::Vec2;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_4, FRAC_PI_6, PI};

/// How many terms a series has: enough for ten digits where each of the two is used.
const TERMS: usize = 14;
/// How much farther out the series about the middle is used than the one about the corner.
const BALANCE: f64 = 0.9;
/// Half the height of the surface and its half width, in units of space, and the heights in parts of it: where the long axis
/// goes through the sides of the holes.
const SIZE: f64 = 0.8;
const HEIGHT: f64 = 1.8;
const WIDTH: f64 = 1.03;
/// How steeply the height runs over the sphere.
const STEEP: f64 = 1.5;

type Series = [f64; TERMS];

/// The hypergeometric series of `a`, `b` and `c`.
fn hypergeometric(a: f64, b: f64, c: f64) -> Series {
    let mut term = 1.0;
    std::array::from_fn(|k| {
        let now = term;
        let k = k as f64;
        term *= (a + k) * (b + k) / ((c + k) * (k + 1.0));
        now
    })
}

/// `a / b` for a series `b` that begins with 1.
fn quotient(a: &Series, b: &Series) -> Series {
    let mut out = [0.0; TERMS];
    for k in 0..TERMS {
        let sum: f64 = (1..=k).map(|i| b[i] * out[k - i]).sum();
        out[k] = a[k] - sum;
    }
    out
}

/// A power of a series that begins with 1.
fn power(a: &Series, p: f64) -> Series {
    let mut out = [1.0; TERMS];
    for k in 1..TERMS {
        let sum: f64 = (1..=k)
            .map(|i| (p * i as f64 - (k - i) as f64) * a[i] * out[k - i])
            .sum();
        out[k] = sum / k as f64;
    }
    out
}

/// The series `g` with `r = y·g(y⁸)` when `y = r·f(r⁸)`, by the formula of Lagrange.
fn inverse(f: &Series) -> Series {
    std::array::from_fn(|k| {
        let n = (8 * k + 1) as f64;
        power(f, -n)[k] / n
    })
}

/// `y·g(±y⁸)`.
fn sum(g: &Series, y: Vec2, sign: f64) -> Vec2 {
    let square = |v: Vec2| times(v, v);
    let eighth = square(square(square(y))) * sign;
    let whole = g
        .iter()
        .rev()
        .fold(Vec2::ZERO, |sum, a| times(sum, eighth) + Vec2::new(*a, 0.0));
    times(y, whole)
}

/// The gamma function for positive numbers, by the approximation of Lanczos.
fn gamma(x: f64) -> f64 {
    const PARTS: [f64; 8] = [
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let z = x - 1.0;
    let parts = PARTS.iter().zip(1..).map(|(p, i)| p / (z + f64::from(i)));
    let t = z + 7.5;
    (2.0 * PI).sqrt()
        * t.powf(z + 0.5)
        * (-t).exp()
        * (0.999_999_999_999_809_9 + parts.sum::<f64>())
}

/// The root with a positive real part.
fn root(v: Vec2) -> Vec2 {
    let size = v.length();
    let part = |x: f64| ((size + x) / 2.0).max(0.0).sqrt();
    Vec2::new(part(v.x), part(-v.x).copysign(v.y))
}

/// A place of the sphere as two numbers whose quotient it is, with squares that add up to 1.
type Spinor = [Vec2; 2];

fn wedge(a: Spinor, b: Spinor) -> Vec2 {
    times(a[0], b[1]) - times(a[1], b[0])
}

/// The place of the equator with this longitude.
fn on_equator(turn: f64) -> Spinor {
    let size = 0.5_f64.sqrt();
    [heading(turn) * size, Vec2::new(size, 0.0)]
}

/// The octagon laid on the surface.
#[derive(Debug, Clone)]
pub(super) struct Surface {
    octagon: Octagon,
    /// The series about the middle and the one about the corner, and how large their variables are: the first is the
    /// place divided by `middle`; the second has the size `corner` in the middle of a side, which is `side` from the corner.
    about_middle: Series,
    about_corner: Series,
    middle: f64,
    corner: f64,
    side: f64,
    /// What a full turn about the corner is turned into.
    share: f64,
    /// The marked points before and after they are pushed.
    marked: [Spinor; 6],
    pushed: [Spinor; 6],
    /// Turns `w` so that it runs with the surface, and the surface so that it begins like the octagon.
    phase: Vec2,
    turn: Vec2,
}

/// The direction about which the marked points lie in turn above and below the equator, as a place of the sphere.
const POLE: Vec2 = Vec2::new(-0.366_025_403_784_438_6, 0.366_025_403_784_438_6);
/// How far above and below: a third of the sine squared.
const TILT: f64 = 0.615_479_708_670_387_3;

/// Turns the sphere so that that direction is its pole.
fn tilted([a, b]: Spinor) -> Spinor {
    let size = 1.0 / (1.0 + dot(POLE, POLE)).sqrt();
    let (over, under) = (times(conj(POLE), a) + b, times(POLE, b) - a);
    // The longitudes begin at the middle of the octagon.
    [times(over, POLE) * (size / POLE.length()), under * size]
}

/// Pushes the marked points onto the equator, every place along its meridian.
fn pushed([a, b]: Spinor) -> Spinor {
    let (high, low) = (a.length(), b.length());
    let latitude = 2.0 * high.atan2(low) - FRAC_PI_2;
    let (Some(over), Some(under)) = (unit(a), unit(b)) else {
        return [a, b];
    };
    let along = times(over, conj(under));
    let three = times(along, times(along, along)).x;
    let near = (latitude.sin() * three - TILT.sin()).exp();
    let shift = TILT * three * (latitude.cos() / TILT.cos()).powi(2) * near;
    let (sin, cos) = ((latitude - shift + FRAC_PI_2) / 2.0).sin_cos();
    [over * sin, under * cos]
}

/// The outline of the surface at a height, in parts of half of it: the square of its half width, what the square of the half
/// width of the hole is there, or less than 0 the square of half the thickness, and half the height of the oval that `y + i·z`
/// squared runs round.
fn outline(s: f64) -> [f64; 3] {
    // The heights at which the axis goes through the sides of the holes, squared.
    const NEAR: f64 = 0.044_555_592_446_064_26;
    const FAR: f64 = 0.410_430_344_223_279_2;
    // At the two ends the surface is an ellipse across; this is how long the one axis is of the other, in `2r/(1 + r²)`.
    const END: f64 = 0.998_571_497_314_853_1;
    let q = s * s;
    let wide = WIDTH * WIDTH * (1.0 - q) * (1.0 + 0.3 * q);
    let hole = -8.8 * (1.0 - q) * (NEAR - q) * (FAR - q) / (1.0 + 3.0 * q);
    [
        wide,
        hole,
        (wide - hole) / 2.0 * (1.0 - (1.0 - END) * q * q),
    ]
}

/// How much faster the oval is run at the axis than the ring of the sphere, so that the surface is smooth at the marked points:
/// as a polynomial of `1/cosh` of the place on the sphere between its ends.
const PACE: [f64; 2] = [-4.111_197_992_577_877, 6.330_961_335_898_539];

impl Surface {
    pub fn new(flat: f64) -> Self {
        let octagon = Octagon::new(flat);
        let eighths = |n: f64| n / 8.0;
        let about_middle = inverse(&quotient(
            &hypergeometric(eighths(3.0 + flat), eighths(2.0 - flat), eighths(9.0)),
            &hypergeometric(eighths(2.0 + flat), eighths(1.0 - flat), eighths(7.0)),
        ));
        let share = 1.0 / (1.0 + 2.0 * flat);
        let corner = quotient(
            &hypergeometric(
                eighths(2.0 + flat),
                eighths(3.0 + flat),
                eighths(9.0 + 2.0 * flat),
            ),
            &hypergeometric(
                eighths(1.0 - flat),
                eighths(2.0 - flat),
                eighths(7.0 - 2.0 * flat),
            ),
        );
        // The sums of the series where the side is met, by the theorem of Gauss.
        let g = |n: f64| gamma(eighths(n));
        let at_side =
            g(9.0) * g(5.0 - flat) * g(6.0 + flat) / (g(7.0) * g(6.0 - flat) * g(7.0 + flat));
        let other = g(9.0 + 2.0 * flat) * g(6.0 - flat) * g(5.0 - flat)
            / (g(7.0 - 2.0 * flat) * g(7.0 + flat) * g(6.0 + flat));
        let half = octagon
            .plane
            .distance(octagon.corners[0], octagon.corners[1])
            / 2.0;
        let roots = [
            [Vec2::ZERO, Vec2::new(1.0, 0.0)],
            [Vec2::new(0.0, -1.0), Vec2::new(1.0, 0.0)],
            [Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0)],
            [Vec2::new(1.0, 0.0), Vec2::ZERO],
            [Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)],
            [Vec2::new(1.0, 0.0), Vec2::new(1.0, 0.0)],
        ];
        let marked = roots.map(|[a, b]| {
            let size = 1.0 / (dot(a, a) + dot(b, b)).sqrt();
            tilted([a * size, b * size])
        });
        let mut out = Self {
            middle: octagon.edge(0.0) / at_side,
            corner: other.powf(share),
            side: 2.0 * octagon.plane.tn(half / 2.0),
            about_middle,
            about_corner: inverse(&power(&corner, share)),
            share,
            marked,
            pushed: marked.map(pushed),
            phase: Vec2::new(1.0, 0.0),
            turn: Vec2::new(1.0, 0.0),
            octagon,
        };
        out.phase = out.phase_there();
        let (way, _) = out.at(Vec2::new(1.0e-4, 0.0));
        out.turn = conj(way) * (1.0 / way.length());
        out
    }

    /// The place on the sphere and `w` there, both for numbers whose squares add up to 1.
    fn sphere(&self, z: Vec2) -> (Spinor, Vec2) {
        let plane = self.octagon.plane;
        let k = (angle(z) / FRAC_PI_4).floor();
        let corner = self.octagon.corners[k.rem_euclid(8.0) as usize];
        let from = plane.to(corner, z);
        let near = self.corner * (from.length() / self.side).powf(self.share);
        // Which half of its side the place is at: there `1 - x⁴` is on one side of 0 or the other.
        let side = (angle(z) / FRAC_PI_4).round() * FRAC_PI_4;
        let half = if angle(z) >= side { -1.0 } else { 1.0 };
        let branch = |v: Vec2| {
            let found = root(v);
            Vec2::new(found.x, found.y.abs() * half)
        };
        let square = |v: Vec2| times(v, v);
        let fourth = |v: Vec2| square(square(v));
        let one = Vec2::new(1.0, 0.0);
        if z.length() / self.middle <= BALANCE * near {
            let s = sum(&self.about_middle, z * (1.0 / self.middle), 1.0);
            let x = square(s);
            let size = 1.0 / (1.0 + dot(x, x)).sqrt();
            let w = times(s, branch(one - fourth(x))) * size.powi(3);
            return ([x * size, one * size], w);
        }
        // One over σ.
        let way = angle(times(from, conj(corner * -1.0))) * self.share;
        let r = sum(&self.about_corner, heading(way) * near, -1.0);
        let r = times(r, heading(-(k + 0.5) * FRAC_PI_4));
        let x = square(r);
        let size = 1.0 / (1.0 + dot(x, x)).sqrt();
        let eighth = fourth(x);
        let w = if dot(eighth, eighth) > 0.0 {
            let share = times(eighth - one, conj(eighth)) * (1.0 / dot(eighth, eighth));
            times(times(r, branch(share)), fourth(r)) * size.powi(3)
        } else {
            Vec2::ZERO
        };
        ([one * size, x * size], w)
    }

    /// Carries `w` from the sphere with the marked points to the one that is laid on the surface, where every other of them is
    /// run round the other way.
    fn carried(&self, at: Spinor, to: Spinor, w: Vec2) -> Vec2 {
        let mut w = w;
        for j in 0..6 {
            let (before, after) = (wedge(at, self.marked[j]), wedge(to, self.pushed[j]));
            let size = dot(before, before);
            if size == 0.0 {
                return Vec2::ZERO;
            }
            w = times(w, root(times(after, conj(before)) * (1.0 / size)));
            if let (1, Some(way)) = (j % 2, unit(after)) {
                w = times(w, conj(way));
            }
        }
        w
    }

    /// What `w` has to be turned by to be real where the axis is outside, seen at a place between the two ends.
    fn phase_there(&self) -> Vec2 {
        let between = on_equator(11.0 * FRAC_PI_6);
        let product = |at: Spinor| {
            let all = self.marked.iter();
            all.fold(Vec2::new(1.0, 0.0), |w, mark| times(w, wedge(at, *mark)))
        };
        // The square of `w` is the product of the distances from the marked points, but for a factor that any place tells.
        let (any, w) = self.sphere(Vec2::new(0.5, 0.2));
        let known = product(tilted(any));
        let square = times(times(times(w, w), conj(known)), product(between));
        let carried = self.carried(between, pushed(between), Vec2::new(1.0, 0.0));
        let whole = times(square, times(carried, carried));
        conj(root(whole * (1.0 / whole.length())))
    }

    /// Where a place of the octagon is on the surface: how far from the long axis, and how high in parts of half the height.
    fn at(&self, z: Vec2) -> (Vec2, f64) {
        let (on, w) = self.sphere(z);
        let on = tilted(on);
        let to = pushed(on);
        let w = times(self.carried(on, to, w), self.phase);
        // The sphere with the first marked point at 0, the last at infinity and those between on the positive axis.
        let end = heading(5.0 * FRAC_PI_3);
        let half = heading(5.0 * FRAC_PI_6);
        let even = times(half - end, conj(half - Vec2::new(1.0, 0.0)));
        let even = even * (1.0 / dot(half - Vec2::new(1.0, 0.0), half - Vec2::new(1.0, 0.0)));
        let m = times(to[0] - to[1], even);
        let n = to[0] - times(to[1], end);
        let (p, q) = (m.length(), n.length());
        let round = unit(times(m, conj(n))).unwrap_or(Vec2::new(1.0, 0.0));
        let s = STEEP * (p - q) / (p * q + (STEEP * (p - q)).powi(2)).sqrt();
        let between = 2.0 * p * q / (p * p + q * q);
        let pace = 1.0 + between * (PACE[0] + between * PACE[1]);
        let slow = Vec2::new((1.0 - pace) / (1.0 + pace), 0.0);
        let over = round + slow;
        let under = Vec2::new(1.0, 0.0) + round * slow.x;
        let round = times(over, conj(under)) * (1.0 / dot(under, under));
        let [wide, hole, high] = outline(s);
        let oval = Vec2::new(
            (wide + hole) / 2.0 - (wide - hole) / 2.0 * round.x,
            -high * round.y,
        );
        let square = times(w, w);
        let size = dot(square, square);
        if size == 0.0 || oval.length() == 0.0 {
            return (Vec2::ZERO, s);
        }
        let w = times(w, root(times(oval, conj(square)) * (1.0 / size)));
        (times(w, self.turn), s)
    }

    /// The place in space, `rise` of the way from the flat octagon. The middle of the octagon goes up and all the rest folds
    /// down from it, so that what is seen from above is seen from outside.
    pub fn place(&self, z: Vec2, rise: f64) -> Vec3 {
        let flat = z * (1.0 - rise);
        if rise == 0.0 {
            return Vec3::new(flat.x, flat.y, 0.0);
        }
        let (out, s) = self.at(z);
        let out = flat + out * (rise * SIZE);
        Vec3::new(out.x, out.y, -s * HEIGHT * SIZE * rise)
    }
}
