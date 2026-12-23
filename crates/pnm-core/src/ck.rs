//! The nine Cayley–Klein planes as one formula.
//!
//! A point is `p = (1, x, y)` in the projective chart: `x` is space and `y` is time, as in `minkowski`. Two
//! numbers choose the geometry: `k1`, the curvature of distances (the `K` of the curvature slider), and `k2`,
//! the kind of angle (positive: a turn; zero: a Galilean shear; negative: a Lorentz boost, `k2 = −1/c²`).
//! Distances come from the form on points
//!
//! ```text
//! Q(p) = 1 + k1·k2·x² + k1·y²
//! ```
//!
//! and angles from the form on lines `(c, a, b)` (the line `a x + b y + c = 0`), `diag(k1·k2, 1, k2)`. Time
//! is the coordinate that carries `k1` alone (Herranz, Ortega and Santander, "Trigonometry of spacetimes",
//! arXiv math-ph/9910041, write the same form with time first), so that `k2 = 0` is the Galilean limit in
//! which time is absolute. Both forms exist at every signature, degenerate or not, so there are no cases:
//!
//! | | `k1 < 0` | `k1 = 0` | `k1 > 0` |
//! |---|---|---|---|
//! | `k2 > 0` | hyperbolic | Euclidean | elliptic |
//! | `k2 = 0` | co-Minkowski (expanding Newton–Hooke) | Galilean | co-Euclidean (oscillating Newton–Hooke) |
//! | `k2 < 0` | de Sitter | Minkowski | anti-de Sitter |
//!
//! Lines are straight in the chart. Distances are computed from `W`, the part of `Q(a)Q(b) − B(a,b)²` that
//! is left after taking out `k1`, so that they stay accurate, and continuous, as `k1` goes through zero. A
//! point where `Q ≤ 0` is outside the absolute and has no metric.

use crate::{Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};

/// What is this close to the light cone (or, at `k2 = 0`, to simultaneity), relative to the size of the
/// pair, is on it; the same margin as `minkowski`.
const LIGHT: f64 = 1.0e3 * RELATIVE_TOLERANCE;

/// The two numbers that choose one of the nine planes, each in `[-1, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Signature {
    pub k1: f64,
    pub k2: f64,
}

/// How a pair of points, or a direction, stands to the absolute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A distance of a plane whose angles turn (`k2 > 0`).
    Plain,
    /// A space-like interval (`k2 < 0`).
    Space,
    /// A time-like interval, or any pair that is not simultaneous at `k2 = 0`.
    Time,
    /// On a light line (`k2 < 0`): the interval is zero.
    Light,
    /// Two simultaneous events at `k2 = 0`, measured by the distance between them in space.
    Simultaneous,
}

/// A distance with its kind. `value` is never negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Separation {
    pub kind: Kind,
    pub value: f64,
}

impl Separation {
    /// One signed number, as `minkowski::interval` gives it: minus for a time.
    pub fn signed(self) -> f64 {
        if self.kind == Kind::Time {
            -self.value
        } else {
            self.value
        }
    }
}

/// The circle of a Cayley–Klein plane in the chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ring {
    /// The conic `A x² + B xy + C y² + D x + E y + F = 0`.
    Conic([f64; 6]),
    /// At `k2 = 0`: the two lines of simultaneous events `y = y0` and `y = y1`, `y0 < y1`.
    Pair(f64, f64),
}

/// The length whose sine-like function squared is `s2` and cosine-like function is `c`, in a line of
/// curvature `k`: `atan2` when `k > 0`, so lengths up to `π/√k`; `asinh` when `k < 0`, where the cosine must
/// be positive (both points on one sheet); `√s2` when `k = 0`.
fn length(k: f64, s2: f64, c: f64) -> Option<f64> {
    let s2 = s2.max(0.0);
    let out = if k > 0.0 {
        (k * s2).sqrt().atan2(c) / k.sqrt()
    } else if k < 0.0 {
        if c <= 0.0 {
            return None;
        }
        (-k * s2).sqrt().asinh() / (-k).sqrt()
    } else {
        s2.sqrt()
    };
    out.is_finite().then_some(out)
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// The two lines `y = const` where `a y² + b y + c = 0`.
fn levels(a: f64, b: f64, c: f64) -> Option<Ring> {
    let disc = b * b - 4.0 * a * c;
    if !(a.abs() > RELATIVE_TOLERANCE && disc > 0.0) {
        return None;
    }
    let root = disc.sqrt();
    let q = -0.5 * (b + b.signum() * root);
    let (y0, y1) = (q / a, c / q);
    (y0.is_finite() && y1.is_finite()).then(|| Ring::Pair(y0.min(y1), y0.max(y1)))
}

impl Signature {
    /// The signature `(k1, k2)`; `None` unless both are finite and in `[-1, 1]`.
    pub fn new(k1: f64, k2: f64) -> Option<Self> {
        let fits = |k: f64| (-1.0..=1.0).contains(&k);
        (fits(k1) && fits(k2)).then_some(Self { k1, k2 })
    }

    /// The form on points, `Q(p)`.
    pub fn q(self, p: Vec2) -> f64 {
        1.0 + self.k1 * (self.k2 * p.x * p.x + p.y * p.y)
    }

    /// The bilinear form of `Q`.
    fn b(self, p: Vec2, q: Vec2) -> f64 {
        1.0 + self.k1 * (self.k2 * p.x * q.x + p.y * q.y)
    }

    /// Whether `p` is inside the absolute, where the metric lives.
    pub fn inside(self, p: Vec2) -> bool {
        let size = 1.0 + self.k1.abs() * (p.x * p.x + p.y * p.y);
        p.is_finite() && self.q(p) > RELATIVE_TOLERANCE * size
    }

    /// `(Q(a)Q(b) − B(a,b)²) / k1`, written so that it has a meaning at `k1 = 0`, and a size to measure it
    /// against.
    fn w(self, a: Vec2, b: Vec2) -> (f64, f64) {
        let d = b - a;
        let c = cross(a, b);
        let w = self.k2 * d.x * d.x + d.y * d.y + self.k1 * self.k2 * c * c;
        (w, d.x * d.x + d.y * d.y + self.k1.abs() * c * c)
    }

    /// The distance from `a` to `b`, with its kind; `None` when either point is outside the absolute, or the
    /// two are not joined by a segment of the plane (on two sheets, or past the end of a closed line).
    pub fn separation(self, a: Vec2, b: Vec2) -> Option<Separation> {
        if !(self.inside(a) && self.inside(b)) {
            return None;
        }
        let (qa, qb) = (self.q(a), self.q(b));
        let (w, size) = self.w(a, b);
        let norm = qa * qb;
        let c = self.b(a, b) / norm.sqrt();
        let flat = w.abs() <= LIGHT * size;
        let (kind, value) = if self.k2 > 0.0 {
            (Kind::Plain, length(self.k1, w / norm, c)?)
        } else if flat && self.k2 == 0.0 {
            // Simultaneous: W / k2 tends to Δx²·Q while k2 tends to zero (both points have one Q).
            (Kind::Simultaneous, (b.x - a.x).abs() / qa.sqrt())
        } else if flat {
            (Kind::Light, 0.0)
        } else if w > 0.0 {
            (Kind::Time, length(self.k1, w / norm, c)?)
        } else {
            // A space-like line curves the other way.
            (Kind::Space, length(-self.k1, -w / norm, c)?)
        };
        Some(Separation { kind, value })
    }

    /// The distance from `a` to `b` as one number that changes continuously with the signature: a plain or
    /// time-like length, minus a space-like one, zero on a light line (and between simultaneous events, which
    /// the plane only measures in the limit `k2 → 0`). `None` where [`Signature::separation`] has none.
    pub fn interval(self, a: Vec2, b: Vec2) -> Option<f64> {
        if !(self.inside(a) && self.inside(b)) {
            return None;
        }
        let norm = self.q(a) * self.q(b);
        let (w, _) = self.w(a, b);
        let c = self.b(a, b) / norm.sqrt();
        if self.k2 > 0.0 || w >= 0.0 {
            length(self.k1, w / norm, c)
        } else {
            length(-self.k1, -w / norm, c).map(|v| -v)
        }
    }

    /// The metric at `v` on two directions, up to a positive factor: `Q(v)·(k2 uₓvₓ + u_y v_y) − k1·(…)(…)`.
    fn g(self, v: Vec2, u: Vec2, w: Vec2) -> f64 {
        let lean = |d: Vec2| self.k2 * v.x * d.x + v.y * d.y;
        self.q(v) * (self.k2 * u.x * w.x + u.y * w.y) - self.k1 * lean(u) * lean(w)
    }

    /// The kind of the direction `u` at `v`: `Plain`, `Space`, `Time`, or `Light` for an isotropic one (a
    /// light line, or at `k2 = 0` a line of simultaneous events).
    pub fn direction_kind(self, v: Vec2, u: Vec2) -> Kind {
        let guu = self.g(v, u, u);
        let size = self.q(v).abs() * (u.x * u.x + u.y * u.y)
            + self.k1.abs() * (v.x * u.x + v.y * u.y).powi(2);
        if self.k2 > 0.0 {
            Kind::Plain
        } else if guu.abs() <= LIGHT * size {
            Kind::Light
        } else if guu > 0.0 {
            Kind::Time
        } else {
            Kind::Space
        }
    }

    /// The two light directions at `v`, where the metric there vanishes (`k2 < 0`, `v` inside), ordered so
    /// that their sum is time-like: the wedge between them holds the time-like directions. `None` when there
    /// are not two.
    pub fn light(self, v: Vec2) -> Option<[Vec2; 2]> {
        if self.k2 >= 0.0 || !self.inside(v) {
            return None;
        }
        let q = self.q(v);
        // G(u, u) = a uₓ² + 2 b uₓ u_y + c u_y².
        let a = q * self.k2 - self.k1 * self.k2 * self.k2 * v.x * v.x;
        let b = -self.k1 * self.k2 * v.x * v.y;
        let c = q - self.k1 * v.y * v.y;
        let disc = b * b - a * c;
        if disc.is_nan() || disc <= 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let out = if a.abs() >= c.abs() {
            [(-b + root) / a, (-b - root) / a].map(|x| Vec2::new(x, 1.0))
        } else {
            [(-b + root) / c, (-b - root) / c].map(|y| Vec2::new(1.0, y))
        };
        if !out.iter().all(|d| d.is_finite()) {
            return None;
        }
        let [a, b] = out;
        Some(if self.direction_kind(v, a + b) == Kind::Time {
            [a, b]
        } else {
            [a, b * -1.0]
        })
    }

    /// The angle at `v` from the direction `u` to `w`: in `[0, π]` when angles turn; a rapidity, or at
    /// `k2 = 0` a difference of speeds, between two directions of one kind on the same side otherwise.
    pub fn angle(self, v: Vec2, u: Vec2, w: Vec2) -> Option<f64> {
        if !self.inside(v) {
            return None;
        }
        let (ku, kw) = (self.direction_kind(v, u), self.direction_kind(v, w));
        if ku == Kind::Light || ku != kw {
            return None;
        }
        let (guu, gww, guw) = (self.g(v, u, u), self.g(v, w, w), self.g(v, u, w));
        let norm = guu * gww;
        if norm <= 0.0 {
            return None;
        }
        // The determinant of the metric is k2 / Q³, so this is the sine-like function squared.
        let s2 = self.q(v) * cross(u, w).powi(2) / norm;
        let c = guw * guu.signum() / norm.sqrt();
        length(self.k2, s2, c)
    }

    /// The pole of the line through `origin` along `direction` with respect to the absolute, as a homogeneous
    /// `(x0, x, y)`, and the form of that line `Q*(l)`.
    fn pole(self, origin: Vec2, direction: Vec2) -> ([f64; 3], f64) {
        let (a, b) = (direction.y, -direction.x);
        let c = -(a * origin.x + b * origin.y);
        let pole = [self.k1 * self.k2 * c, a, self.k2 * b];
        (pole, self.k1 * self.k2 * c * c + a * a + self.k2 * b * b)
    }

    /// The direction of the line through `p` perpendicular to the line through `origin` along `direction`:
    /// the line from `p` to the pole. `None` when the line is isotropic (its own perpendicular), or `p` is its
    /// pole.
    pub fn perpendicular(self, p: Vec2, origin: Vec2, direction: Vec2) -> Option<Vec2> {
        let ([x0, x, y], _) = self.pole(origin, direction);
        let out = Vec2::new(x - x0 * p.x, y - x0 * p.y);
        let size = out.length() * direction.length();
        (size > 0.0 && cross(out, direction).abs() > LIGHT * size && out.is_finite()).then_some(out)
    }

    /// `p` reflected in the line through `origin` along `direction`: the harmonic homology whose centre is the
    /// pole of the line and whose axis is the line. `None` for an isotropic line, or an image at infinity.
    pub fn reflect(self, p: Vec2, origin: Vec2, direction: Vec2) -> Option<Vec2> {
        let ([x0, x, y], form) = self.pole(origin, direction);
        let size = direction.x * direction.x + direction.y * direction.y;
        if form.abs() <= LIGHT * size * (1.0 + self.k1.abs() * origin.length().powi(2)) {
            return None;
        }
        let on = cross(direction, p - origin);
        // l·p over l·pole, l = (c, a, b) with (a, b) = (dy, -dx).
        let t = 2.0 * (-on) / form;
        let h = [1.0 - t * x0, p.x - t * x, p.y - t * y];
        let out = Vec2::new(h[1] / h[0], h[2] / h[0]);
        out.is_valid().then_some(out)
    }

    /// The midpoint of the segment from `a` to `b`: `a/√Q(a) + b/√Q(b)`. `None` outside the absolute.
    pub fn midpoint(self, a: Vec2, b: Vec2) -> Option<Vec2> {
        if !(self.inside(a) && self.inside(b)) {
            return None;
        }
        let (sa, sb) = (1.0 / self.q(a).sqrt(), 1.0 / self.q(b).sqrt());
        let w = sa + sb;
        let out = (a * sa + b * sb) * (1.0 / w);
        out.is_valid().then_some(out)
    }

    /// The circle with centre `center` through `through`: the points at the same distance, of the same kind.
    /// `None` for a light-like (or simultaneous) radius, a centre outside the absolute, or a circle with no
    /// real point.
    pub fn circle(self, center: Vec2, through: Vec2) -> Option<Ring> {
        let s = self.separation(center, through)?;
        if matches!(s.kind, Kind::Light | Kind::Simultaneous) || s.value <= 0.0 {
            return None;
        }
        // r2·Q(c) where r2 = W / (Q(t) Q(c)): the same sine-like value at every point of the circle.
        let rq = self.w(through, center).0 / self.q(through);
        let (k1, k2) = (self.k1, self.k2);
        let (cx, cy) = (center.x, center.y);
        if k2 == 0.0 {
            // (1 − rq k1) y² − 2 cy y + cy² − rq = 0: two lines of simultaneous events.
            return levels(1.0 - rq * k1, -2.0 * cy, cy * cy - rq);
        }
        Some(Ring::Conic([
            k2 + k1 * k2 * cy * cy - rq * k1 * k2,
            -2.0 * k1 * k2 * cx * cy,
            1.0 + k1 * k2 * cx * cx - rq * k1,
            -2.0 * k2 * cx,
            -2.0 * cy,
            k2 * cx * cx + cy * cy - rq,
        ]))
    }

    /// The conic with foci `f1` and `f2` through `through`: where the two distances to the foci have the same
    /// sum as there (`sum`), or the same difference. `None` unless `through` has distances of one kind to both,
    /// neither light-like nor simultaneous, and where the conic falls apart, as the points as far from one focus
    /// as from the other do.
    ///
    /// With `c`, `s` the cosine- and sine-like functions of the two distances and `C`, `S` those of their sum or
    /// difference `D`, both cases are `c1² + c2² − 2C c1c2 = k1 S²`. On the chart `c = b(p)/√Q(p)` with `b`
    /// linear, so this is a conic. Written with `b = 1 + k1 β` it can be divided by `k1²`, and has a meaning at
    /// `k1 = 0`:
    /// `(β1 − β2)² = S² (k2 x² + y² − β1 − β2 − k1 β1β2) − S⁴ b1b2 / (1 + C)²`.
    pub fn focal(self, f1: Vec2, f2: Vec2, through: Vec2, sum: bool) -> Option<Ring> {
        let kinds = [f1, f2].map(|f| self.separation(f, through).map(|s| s.kind));
        let kind = kinds[0]?;
        if kinds[1] != kinds[0] || matches!(kind, Kind::Light | Kind::Simultaneous) {
            return None;
        }
        let (k1, k2) = (self.k1, self.k2);
        // The sine-like functions squared are negative for a space-like distance.
        let sign = if kind == Kind::Space { -1.0 } else { 1.0 };
        let [(s1, c1), (s2, c2)] = [f1, f2].map(|f| {
            let norm = self.q(f) * self.q(through);
            let s = (self.w(f, through).0 / norm).abs().sqrt();
            (s, self.b(f, through) / norm.sqrt())
        });
        let way = if sum { 1.0 } else { -1.0 };
        let (s, c) = (s1 * c2 + way * s2 * c1, c1 * c2 - way * k1 * sign * s1 * s2);
        let near = (s1 * c2).abs() + (s2 * c1).abs();
        if s.abs() <= PARAMETER_TOLERANCE * near {
            return None;
        }
        // β = u x + v y + w for each focus.
        let [(u1, v1, w1), (u2, v2, w2)] = [f1, f2].map(|f| {
            let root = self.q(f).sqrt();
            let size = k2 * f.x * f.x + f.y * f.y;
            (k2 * f.x / root, f.y / root, -size / (root * (1.0 + root)))
        });
        let ss = sign * s * s;
        let g = ss * ss / (1.0 + c).powi(2);
        let (du, dv, dw) = (u1 - u2, v1 - v2, w1 - w2);
        let (e1, e2) = (1.0 + k1 * w1, 1.0 + k1 * w2);
        // β1β2 stands in both terms: k1 S² β1β2 and, through b1b2, k1² g β1β2.
        let both = k1 * ss + k1 * k1 * g;
        let co = [
            du * du - ss * k2 + both * u1 * u2,
            2.0 * du * dv + both * (u1 * v2 + v1 * u2),
            dv * dv - ss + both * v1 * v2,
            2.0 * du * dw
                + ss * (u1 + u2)
                + k1 * ss * (u1 * w2 + w1 * u2)
                + k1 * g * (u1 * e2 + u2 * e1),
            2.0 * dv * dw
                + ss * (v1 + v2)
                + k1 * ss * (v1 * w2 + w1 * v2)
                + k1 * g * (v1 * e2 + v2 * e1),
            dw * dw + ss * (w1 + w2) + k1 * ss * w1 * w2 + g * e1 * e2,
        ];
        if !co.iter().all(|v| v.is_finite()) {
            return None;
        }
        if k2 == 0.0 {
            // Only times count: two lines of simultaneous events, like a circle. The times to the foci add up to
            // the time between them at every event in between, and differ by it at every other: no curve.
            let apart = self.w(f1, f2).0 / (self.q(f1) * self.q(f2));
            if (ss - apart).abs() <= PARAMETER_TOLERANCE * ss {
                return None;
            }
            let size = co.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            return levels(co[2] / size, co[4] / size, co[5] / size);
        }
        Some(Ring::Conic(co))
    }

    /// `p` turned half way round `x`: the harmonic homology with centre `x` and axis its polar, which in the
    /// homogeneous `(1, x, y)` with the form of `Q` is `v − 2 B(v, x) / Q(x) · x`. `None` for `x` on or past the
    /// absolute, or an image at infinity.
    pub fn half_turn(self, p: Vec2, x: Vec2) -> Option<Vec2> {
        if !self.inside(x) {
            return None;
        }
        let t = 2.0 * self.b(p, x) / self.q(x);
        let h = [1.0 - t, p.x - t * x.x, p.y - t * x.y];
        let out = Vec2::new(h[1] / h[0], h[2] / h[0]);
        out.is_valid().then_some(out)
    }

    /// `p` moved along the line from `from` to `to` by the interval between them: the half turn about `from`,
    /// then about the midpoint, which takes `from` to `to`. `None` where a point is outside the absolute, the
    /// midpoint does not exist, or the image is at infinity.
    pub fn translate(self, p: Vec2, from: Vec2, to: Vec2) -> Option<Vec2> {
        if (to - from).length() == 0.0 {
            return Some(p);
        }
        let middle = self.midpoint(from, to)?;
        self.half_turn(self.half_turn(p, from)?, middle)
    }

    /// `p` turned about `center` by the angle `angle` of the plane (radians when angles turn, a rapidity for a
    /// boost, a difference of speeds for a Galilean shear), anticlockwise. About the origin it is the linear
    /// map keeping `k2 x² + y²`; about another centre it is that, carried there by a translation.
    pub fn rotate(self, p: Vec2, center: Vec2, angle: f64) -> Option<Vec2> {
        if !self.inside(center) || !angle.is_finite() {
            return None;
        }
        let k = self.k2;
        let (c, s) = if k > 0.0 {
            (
                (k.sqrt() * angle).cos(),
                (k.sqrt() * angle).sin() / k.sqrt(),
            )
        } else if k < 0.0 {
            (
                ((-k).sqrt() * angle).cosh(),
                ((-k).sqrt() * angle).sinh() / (-k).sqrt(),
            )
        } else {
            (1.0, angle)
        };
        let turn = |v: Vec2| Vec2::new(c * v.x - s * v.y, c * v.y + k * s * v.x);
        let out = if center.length() == 0.0 {
            turn(p)
        } else {
            let there = self.translate(p, center, Vec2::ZERO)?;
            self.translate(turn(there), Vec2::ZERO, center)?
        };
        out.is_valid().then_some(out)
    }

    /// The turn about `center` that takes `start` onto the side of `end`, as an angle for [`Self::rotate`]. Where
    /// angles turn it is anticlockwise, less than a whole turn; a boost or a shear goes the one way there is, and
    /// there is none between directions of two kinds or on two sides, nor along a light direction.
    pub fn sweep(self, center: Vec2, start: Vec2, end: Vec2) -> Option<f64> {
        let (u, w) = (start - center, end - center);
        let size = self.angle(center, u, w)?;
        let left = cross(u, w) >= 0.0;
        let sweep = if self.k2 > 0.0 {
            if left {
                size
            } else {
                std::f64::consts::TAU / self.k2.sqrt() - size
            }
        } else if left == (self.direction_kind(center, u) != Kind::Space) {
            // A boost moves the space-like directions the other way round.
            size
        } else {
            -size
        };
        (sweep != 0.0).then_some(sweep)
    }

    /// Whether two chart points on one circle about `center` are on the same side of the chart's line at
    /// infinity as seen from there: a circle that runs through infinity changes side.
    pub fn same_side(self, center: Vec2, a: Vec2, b: Vec2) -> bool {
        self.b(center, a) * self.b(center, b) > 0.0
    }

    /// Where the line `origin + t direction` meets the absolute, as `[t0, t1]` with `t0 < t1`; `None` at
    /// `k1 = 0` (the absolute is at infinity) or where they do not meet in two points.
    pub fn absolute_meets(self, origin: Vec2, direction: Vec2) -> Option<[f64; 2]> {
        if self.k1 == 0.0 {
            return None;
        }
        // Q(o + t d) = a t² + 2 b t + c.
        let a = self.k1 * (self.k2 * direction.x * direction.x + direction.y * direction.y);
        let b = self.k1 * (self.k2 * origin.x * direction.x + origin.y * direction.y);
        let c = self.q(origin);
        let disc = b * b - a * c;
        if a == 0.0 || disc.is_nan() || disc <= 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let (t0, t1) = ((-b - root) / a, (-b + root) / a);
        Some(if t0 < t1 { [t0, t1] } else { [t1, t0] })
    }

    /// The absolute in the chart as `A x² + B xy + C y² + D x + E y + F = 0`; `None` at `k1 = 0`, where it
    /// is the line at infinity (with two points of it).
    pub fn absolute(self) -> Option<[f64; 6]> {
        (self.k1 != 0.0).then_some([self.k1 * self.k2, 0.0, self.k1, 0.0, 0.0, 1.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyperbolic::DiskPoint;
    use crate::space::Vec3;
    use crate::spherical::SpherePoint;

    fn sig(k1: f64, k2: f64) -> Signature {
        Signature::new(k1, k2).unwrap()
    }

    #[test]
    fn translations_and_turns_keep_intervals_and_angles() {
        for (k1, k2) in [
            (-1.0, 1.0),
            (1.0, 1.0),
            (-0.6, 0.0),
            (0.4, 0.0),
            (-1.0, -1.0),
            (0.7, -0.5),
            (0.0, 0.5),
        ] {
            let plane = sig(k1, k2);
            let (a, b) = (Vec2::new(0.1, 0.05), Vec2::new(-0.12, 0.2));
            let (from, to) = (Vec2::new(-0.05, -0.1), Vec2::new(0.15, -0.02));
            let (ta, tb) = (
                plane.translate(a, from, to).unwrap(),
                plane.translate(b, from, to).unwrap(),
            );
            let (before, after) = (
                plane.interval(a, b).unwrap(),
                plane.interval(ta, tb).unwrap(),
            );
            assert!((before - after).abs() < 1e-9, "{k1} {k2}: {before} {after}");
            assert!(plane.translate(from, from, to).unwrap().distance(to) < 1e-9);
            let c = Vec2::new(0.08, -0.04);
            let (ra, rb) = (
                plane.rotate(a, c, 0.3).unwrap(),
                plane.rotate(b, c, 0.3).unwrap(),
            );
            let after = plane.interval(ra, rb).unwrap();
            assert!((before - after).abs() < 1e-9, "{k1} {k2}: {before} {after}");
            assert!(plane.rotate(c, c, 0.3).unwrap().distance(c) < 1e-9);
            // It turns by the angle the plane measures.
            if plane.direction_kind(c, a - c) == plane.direction_kind(c, ra - c) {
                let turned = plane.angle(c, a - c, ra - c).unwrap();
                assert!((turned - 0.3).abs() < 1e-9, "{k1} {k2}: {turned}");
            }
        }
    }

    const NINE: [(f64, f64); 9] = [
        (-1.0, 1.0),
        (0.0, 1.0),
        (1.0, 1.0),
        (-1.0, 0.0),
        (0.0, 0.0),
        (1.0, 0.0),
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
    ];

    /// Points that are inside the absolute of every one of the nine planes.
    const POINTS: [Vec2; 5] = [
        Vec2::new(0.1, 0.05),
        Vec2::new(-0.3, 0.2),
        Vec2::new(0.25, -0.4),
        Vec2::new(0.4, 0.45),
        Vec2::new(-0.15, -0.1),
    ];

    fn close(a: f64, b: f64, tol: f64) {
        assert!(
            (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs())),
            "{a} != {b}"
        );
    }

    #[test]
    fn signatures_outside_the_square_are_refused() {
        assert!(Signature::new(1.5, 0.0).is_none());
        assert!(Signature::new(0.0, f64::NAN).is_none());
        assert!(Signature::new(-1.0, 1.0).is_some());
    }

    #[test]
    fn the_flat_plane_is_euclid() {
        let e = sig(0.0, 1.0);
        for a in POINTS {
            for b in POINTS {
                let s = e.separation(a, b).unwrap();
                close(s.value, a.distance(b), 1e-12);
                assert_eq!(s.kind, Kind::Plain);
            }
        }
        let (u, w) = (Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0));
        close(
            e.angle(POINTS[0], u, w).unwrap(),
            std::f64::consts::FRAC_PI_4,
            1e-12,
        );
        let d = e
            .perpendicular(POINTS[1], POINTS[0], Vec2::new(2.0, 1.0))
            .unwrap();
        close(d.x * 2.0 + d.y, 0.0, 1e-12);
        let m = e.midpoint(POINTS[0], POINTS[2]).unwrap();
        close(m.x, 0.175, 1e-12);
        close(m.y, -0.175, 1e-12);
    }

    #[test]
    fn the_klein_disk_is_the_hyperbolic_plane() {
        let h = sig(-1.0, 1.0);
        // The Klein point k is the Poincaré point k / (1 + √(1 − |k|²)).
        let poincare = |k: Vec2| {
            let r = 1.0 + (1.0 - k.x * k.x - k.y * k.y).sqrt();
            DiskPoint::new(k * (1.0 / r)).unwrap()
        };
        for a in POINTS {
            for b in POINTS {
                let s = h.separation(a, b).unwrap();
                close(s.value, poincare(a).distance(poincare(b)), 1e-10);
            }
        }
        let (v, a, b) = (POINTS[0], POINTS[1], POINTS[3]);
        let angle = h.angle(v, a - v, b - v).unwrap();
        close(
            angle,
            poincare(v).angle(poincare(a), poincare(b)).unwrap(),
            1e-10,
        );
        let m = h.midpoint(a, b).unwrap();
        let pm = poincare(a).midpoint(poincare(b)).position();
        close(poincare(m).position().x, pm.x, 1e-10);
        close(poincare(m).position().y, pm.y, 1e-10);
    }

    #[test]
    fn the_gnomonic_chart_is_the_sphere() {
        let s = sig(1.0, 1.0);
        let up = |p: Vec2| SpherePoint::new(Vec3::new(p.x, p.y, 1.0)).unwrap();
        for a in POINTS {
            for b in POINTS {
                close(
                    s.separation(a, b).unwrap().value,
                    up(a).distance(up(b)),
                    1e-12,
                );
            }
        }
        let (a, b) = (POINTS[2], POINTS[3]);
        let m = s.midpoint(a, b).unwrap();
        let sm = up(a).midpoint(up(b)).unwrap().vector();
        close(m.x, sm.x / sm.z, 1e-12);
        close(m.y, sm.y / sm.z, 1e-12);
        // Distances on a great circle reach past a quarter turn.
        let far = s
            .separation(Vec2::new(-3.0, 0.0), Vec2::new(3.0, 0.0))
            .unwrap();
        close(far.value, 2.0 * 3f64.atan(), 1e-12);
    }

    #[test]
    fn the_flat_lorentz_plane_is_minkowski() {
        let m = sig(0.0, -1.0);
        for a in POINTS {
            for b in POINTS {
                let s = m.separation(a, b).unwrap();
                close(s.signed(), crate::minkowski::interval(a, b), 1e-12);
            }
        }
        let (up, moving) = (Vec2::new(0.0, 1.0), Vec2::new(0.6, 1.0));
        close(
            m.angle(Vec2::ZERO, up, moving).unwrap(),
            crate::minkowski::angle(up, moving).unwrap(),
            1e-12,
        );
        assert!(m.angle(Vec2::ZERO, up, moving * -1.0).is_none());
        assert!(m.angle(Vec2::ZERO, up, Vec2::new(1.0, 0.0)).is_none());
        let d = m
            .perpendicular(Vec2::ZERO, Vec2::ZERO, Vec2::new(3.0, 1.0))
            .unwrap();
        close(crate::minkowski::dot(d, Vec2::new(3.0, 1.0)), 0.0, 1e-12);
        assert!(m
            .perpendicular(Vec2::ZERO, Vec2::ZERO, Vec2::new(1.0, 1.0))
            .is_none());
        let p = Vec2::new(2.0, 3.0);
        let image = m.reflect(p, Vec2::ZERO, Vec2::new(4.0, 1.0)).unwrap();
        let expected = crate::minkowski::reflect(p, Vec2::ZERO, Vec2::new(4.0, 1.0)).unwrap();
        close(image.x, expected.x, 1e-12);
        close(image.y, expected.y, 1e-12);
    }

    #[test]
    fn light_directions_are_isotropic() {
        for (k1, k2) in [(0.0, -1.0), (1.0, -1.0), (-1.0, -0.5)] {
            let g = sig(k1, k2);
            let v = Vec2::new(0.2, -0.3);
            for d in g.light(v).unwrap() {
                assert_eq!(g.direction_kind(v, d), Kind::Light, "({k1}, {k2})");
            }
        }
        for (k1, k2) in [(0.0, -1.0), (1.0, -1.0), (-1.0, -0.5)] {
            let g = sig(k1, k2);
            let v = Vec2::new(0.2, -0.3);
            let [a, b] = g.light(v).unwrap();
            assert_eq!(g.direction_kind(v, a + b), Kind::Time);
        }
        assert!(sig(0.0, 0.0).light(Vec2::ZERO).is_none());
        assert!(sig(0.0, 1.0).light(Vec2::ZERO).is_none());
    }

    #[test]
    fn the_galilean_plane_has_absolute_time() {
        let g = sig(0.0, 0.0);
        let (a, b) = (Vec2::new(1.0, 2.0), Vec2::new(5.0, 4.5));
        let s = g.separation(a, b).unwrap();
        assert_eq!(s.kind, Kind::Time);
        close(s.value, 2.5, 1e-12);
        // Two events at one time are as far apart as they are in space.
        let s = g.separation(a, Vec2::new(-2.0, 2.0)).unwrap();
        assert_eq!(s.kind, Kind::Simultaneous);
        close(s.value, 3.0, 1e-12);
        // Every perpendicular is a line of simultaneous events; such a line has none.
        let d = g.perpendicular(a, b, Vec2::new(1.0, 3.0)).unwrap();
        assert_eq!(d.y, 0.0);
        assert!(g.perpendicular(a, b, Vec2::new(1.0, 0.0)).is_none());
        // An angle is a difference of speeds.
        let speed = g
            .angle(a, Vec2::new(0.5, 1.0), Vec2::new(2.0, 1.0))
            .unwrap();
        close(speed, 1.5, 1e-12);
        // A circle is two lines of simultaneous events.
        assert_eq!(g.circle(a, b), Some(Ring::Pair(-0.5, 4.5)));
    }

    #[test]
    fn lengths_go_on_smoothly_through_zero_curvature() {
        for k2 in [1.0, 0.0, -1.0] {
            let flat = sig(0.0, k2);
            for e in [1e-3, -1e-3] {
                let near = sig(e, k2);
                for a in POINTS {
                    for b in POINTS {
                        let (s, t) = (
                            flat.separation(a, b).unwrap(),
                            near.separation(a, b).unwrap(),
                        );
                        // On the light cone the cone itself moves with k1.
                        if s.kind == Kind::Light && a != b {
                            continue;
                        }
                        assert_eq!(s.kind, t.kind);
                        assert!(
                            (s.value - t.value).abs() < 1e-2 * (1.0 + s.value),
                            "{k2} {e}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn reflections_keep_distances_and_kinds_in_all_nine() {
        for (k1, k2) in NINE {
            let g = sig(k1, k2);
            let (o, d) = (Vec2::new(0.05, -0.02), Vec2::new(0.3, 1.0));
            for a in POINTS {
                for b in POINTS {
                    let (Some(ra), Some(rb)) = (g.reflect(a, o, d), g.reflect(b, o, d)) else {
                        continue;
                    };
                    let (Some(s), Some(t)) = (g.separation(a, b), g.separation(ra, rb)) else {
                        continue;
                    };
                    assert_eq!(s.kind, t.kind, "({k1}, {k2})");
                    close(s.value, t.value, 1e-9);
                }
                // A reflection twice is no reflection.
                let back = g.reflect(g.reflect(a, o, d).unwrap(), o, d).unwrap();
                close(back.x, a.x, 1e-10);
                close(back.y, a.y, 1e-10);
            }
        }
    }

    #[test]
    fn midpoints_halve_and_perpendiculars_are_perpendicular_in_all_nine() {
        for (k1, k2) in NINE {
            let g = sig(k1, k2);
            for a in POINTS {
                for b in POINTS {
                    let Some(s) = g.separation(a, b) else {
                        continue;
                    };
                    if s.value == 0.0 || s.kind == Kind::Light {
                        continue;
                    }
                    let m = g.midpoint(a, b).unwrap();
                    close(g.separation(a, m).unwrap().value, s.value / 2.0, 1e-9);
                    close(g.separation(m, b).unwrap().value, s.value / 2.0, 1e-9);
                    let p = Vec2::new(0.02, 0.33);
                    if let Some(d) = g.perpendicular(p, a, b - a) {
                        // The foot of the perpendicular, where the metric there makes the two square.
                        let (t, e) = (b - a, d);
                        let det = cross(t, e);
                        let foot = a + t * (cross(p - a, e) / det);
                        let size = g.q(foot).abs() * t.length() * e.length();
                        assert!(
                            g.g(foot, t, e).abs() <= 1e-9 * size.max(1e-300),
                            "({k1}, {k2})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn distance_and_angle_are_dual() {
        // The line (c, a, b) of (k1, k2) is the point (c/a, b/a) of (k2, k1); the angle between two lines is
        // the distance between their points.
        let mut compared = 0;
        for (k1, k2) in NINE {
            let (g, dual) = (sig(k1, k2), sig(k2, k1));
            let v = Vec2::new(0.1, -0.2);
            let point_of = |u: Vec2| {
                let (a, b) = (u.y, -u.x);
                let c = -(a * v.x + b * v.y);
                Vec2::new(c / a, b / a)
            };
            for (u, w) in [
                (Vec2::new(0.4, 1.0), Vec2::new(-0.3, 1.0)),
                (Vec2::new(0.2, 1.0), Vec2::new(0.7, 1.0)),
            ] {
                let (Some(angle), Some(apart)) =
                    (g.angle(v, u, w), dual.separation(point_of(u), point_of(w)))
                else {
                    continue;
                };
                // Lines have no direction: the angle is one of the two that the pair of lines makes.
                let other = if k2 > 0.0 {
                    std::f64::consts::PI / k2.sqrt() - angle
                } else {
                    angle
                };
                assert!(
                    (angle - apart.value).abs() < 1e-9 || (other - apart.value).abs() < 1e-9,
                    "({k1}, {k2}): {angle} {apart:?}"
                );
                compared += 1;
            }
        }
        assert!(compared >= 9, "{compared}");
    }

    #[test]
    fn a_circle_holds_the_points_at_its_radius() {
        for (k1, k2) in NINE {
            let g = sig(k1, k2);
            let (c, t) = (Vec2::new(0.05, 0.1), Vec2::new(0.3, 0.4));
            let radius = g.separation(c, t).unwrap();
            let Some(Ring::Conic(co)) = g.circle(c, t) else {
                assert_eq!(k2, 0.0);
                continue;
            };
            let value = |p: Vec2| {
                co[0] * p.x * p.x
                    + co[1] * p.x * p.y
                    + co[2] * p.y * p.y
                    + co[3] * p.x
                    + co[4] * p.y
                    + co[5]
            };
            close(value(t), 0.0, 1e-12);
            // Points at the radius in other directions, found along rays from the centre.
            for angle in [0.3f64, 1.4, 2.6, 4.0] {
                let dir = Vec2::new(angle.cos(), angle.sin());
                let (mut lo, mut hi) = (0.0, 0.9);
                let at = |s: f64| g.separation(c, c + dir * s);
                if at(hi).is_none_or(|s| s.kind != radius.kind || s.value < radius.value) {
                    continue;
                }
                if at(1e-6).is_none_or(|s| s.kind != radius.kind) {
                    continue;
                }
                for _ in 0..80 {
                    let mid = (lo + hi) / 2.0;
                    match at(mid) {
                        Some(s) if s.kind == radius.kind && s.value >= radius.value => hi = mid,
                        _ => lo = mid,
                    }
                }
                close(value(c + dir * hi), 0.0, 1e-8);
            }
        }
    }

    #[test]
    fn the_absolute_is_a_conic_of_its_own_kind() {
        assert_eq!(sig(0.0, -1.0).absolute(), None);
        let disk = sig(-1.0, 1.0).absolute().unwrap();
        assert_eq!(disk, [-1.0, 0.0, -1.0, 0.0, 0.0, 1.0]);
        assert!(!sig(-1.0, 1.0).inside(Vec2::new(1.0, 0.5)));
        // de Sitter: inside where 1 + x² − y² > 0.
        assert!(sig(-1.0, -1.0).inside(Vec2::new(0.0, 0.9)));
        assert!(!sig(-1.0, -1.0).inside(Vec2::new(0.0, 1.1)));
        assert!(sig(-1.0, -1.0).inside(Vec2::new(5.0, 1.1)));
    }
}
