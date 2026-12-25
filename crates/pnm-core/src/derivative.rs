//! The derivatives of a graph `y = f(x)` at one place.
//!
//! A graph has a tangent where it is continuous and its slope from the left is its slope from the right. Both are found
//! by the rules of differentiation, going once through the formula for each side: a [`Side`] keeps the value the
//! formula runs to and how it changes on the way there, so `|x|` at 0, a jump of `floor` and a broken `if(...)` show up
//! as two sides that differ. The rules give every derivative as exactly as the first. Where they say nothing (`0 · ∞`,
//! `0 / 0`, or a function without a rule here) the slope is measured instead, by differences that must settle. A higher
//! derivative is only measured on one that the rules give, so it is never a difference of differences.

use crate::expr::{Env, Expr, Program};
use crate::{MAX_ABS_COORDINATE, PARAMETER_TOLERANCE};
use std::f64::consts::{LN_10, LN_2, PI, TAU};

/// The highest derivative that is followed.
pub(crate) const MOST_DERIVATIVES: usize = 6;
/// How far beside a place a condition or a step is asked which way it goes (times the size of the place).
const BESIDE: f64 = 1e-7;
/// Two slopes closer than this part of their size are the same.
const SAME: f64 = 1e-6;
/// Measured slopes have settled when a shorter step changes them by no more than this part of their size.
const SETTLED: f64 = 1e-5;
/// The shortest step a slope is measured over: nearer than that, `x == 0` holds beside 0 as well.
const SHORTEST: f64 = 1e-11;

/// A little to the side `from` of `x`.
pub(crate) fn beside(x: f64, from: f64) -> f64 {
    x + from * BESIDE * x.abs().max(1.0)
}

/// How a formula runs to a place on one side of it: `parts[0]` is the value it runs to, and `parts[k]` is what stands
/// before the power `k` of the way from the place, up to `order`. Not a number where the rules cannot tell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Side {
    parts: [f64; MOST_DERIVATIVES + 1],
    order: usize,
}

impl Side {
    fn made(order: usize, part: impl Fn(usize) -> f64) -> Self {
        let mut parts = [0.0; MOST_DERIVATIVES + 1];
        for (k, to) in parts.iter_mut().enumerate().take(order + 1) {
            *to = part(k);
        }
        Self { parts, order }
    }

    pub fn flat(value: f64, order: usize) -> Self {
        Self::made(order, |k| if k == 0 { value } else { 0.0 })
    }

    /// The place `x` itself.
    pub fn place(x: f64, order: usize) -> Self {
        Self::made(order, |k| [x, 1.0].get(k).copied().unwrap_or(0.0))
    }

    fn unknown(order: usize) -> Self {
        Self::made(order, |_| f64::NAN)
    }

    pub fn value(&self) -> f64 {
        self.parts[0]
    }

    fn known(&self) -> bool {
        self.value().is_finite() && !self.parts[1..=self.order].iter().any(|p| p.is_nan())
    }

    /// The derivative of this order.
    fn derivative(&self, order: usize) -> f64 {
        (1..=order).fold(self.parts[order], |p, k| p * k as f64)
    }

    /// The same up to one order less.
    fn shorter(self) -> Self {
        Self {
            order: self.order - 1,
            ..self
        }
    }

    pub fn plus(self, other: Self) -> Self {
        Self::made(self.order, |k| self.parts[k] + other.parts[k])
    }

    fn minus(self, other: Self) -> Self {
        self.plus(other.scaled(-1.0))
    }

    pub fn scaled(self, by: f64) -> Self {
        Self::made(self.order, |k| self.parts[k] * by)
    }

    pub fn times(self, other: Self) -> Self {
        Self::made(self.order, |k| {
            (0..=k).map(|j| self.parts[j] * other.parts[k - j]).sum()
        })
    }

    fn squared(self) -> Self {
        self.times(self)
    }

    pub fn over(self, other: Self) -> Self {
        let mut all = Self::flat(self.value() / other.value(), self.order);
        for k in 1..=self.order {
            let known: f64 = (1..=k).map(|j| other.parts[j] * all.parts[k - j]).sum();
            all.parts[k] = (self.parts[k] - known) / other.value();
        }
        all
    }

    /// `by / self`.
    fn under(self, by: f64) -> Self {
        Self::flat(by, self.order).over(self)
    }

    /// A smooth function of this: its value, and its derivative there, which is only asked for if it is needed.
    fn through(self, value: f64, derivative: impl FnOnce(Self) -> Self) -> Self {
        let mut all = Self::flat(value, self.order);
        if self.order > 0 {
            let slope = derivative(self.shorter());
            for k in 1..=self.order {
                let grown = (1..=k).map(|j| j as f64 * self.parts[j] * slope.parts[k - j]);
                all.parts[k] = grown.sum::<f64>() / k as f64;
            }
        }
        all
    }

    /// `value · e^(self - its value)`.
    fn grown(self, value: f64) -> Self {
        let mut all = Self::flat(value, self.order);
        for k in 1..=self.order {
            let grown = (1..=k).map(|j| j as f64 * self.parts[j] * all.parts[k - j]);
            all.parts[k] = grown.sum::<f64>() / k as f64;
        }
        all
    }

    fn exp(self) -> Self {
        self.grown(self.value().exp())
    }

    fn ln(self) -> Self {
        self.through(self.value().ln(), |v| v.under(1.0))
    }

    fn sin(self) -> Self {
        self.through(self.value().sin(), Self::cos)
    }

    fn cos(self) -> Self {
        self.through(self.value().cos(), |v| v.sin().scaled(-1.0))
    }

    fn sinh(self) -> Self {
        self.through(self.value().sinh(), Self::cosh)
    }

    fn cosh(self) -> Self {
        self.through(self.value().cosh(), Self::sinh)
    }

    /// `1 + self²` and `1 - self²`.
    fn with_square(self, sign: f64) -> Self {
        Self::flat(1.0, self.order).plus(self.squared().scaled(sign))
    }

    /// This to the constant power `n`.
    pub fn raised(self, n: f64) -> Self {
        let value = Expr::power(self.value(), n);
        if n == 0.0 {
            return Self::flat(value, self.order);
        }
        self.through(value, |v| {
            let less = if v.value() == 0.0 {
                // Flat above the first power, a line at it, infinitely steep below.
                v.raised(n - 1.0)
            } else {
                v.raised(n).over(v)
            };
            less.scaled(n)
        })
    }

    pub fn to_the(self, exponent: Self) -> Self {
        if exponent.stands() {
            return self.raised(exponent.value());
        }
        let value = Expr::power(self.value(), exponent.value());
        exponent.times(self.ln()).grown(value)
    }

    /// Whether it does not change, as far as it is followed.
    fn stands(&self) -> bool {
        self.parts[1..=self.order].iter().all(|p| *p == 0.0)
    }

    /// Which way it sets off from its value on the side `from`: 1 up, -1 down, `None` when it stands still.
    fn heading(&self, from: f64) -> Option<f64> {
        let k = (1..=self.order).find(|k| self.parts[*k] != 0.0)?;
        let way = self.parts[k] * if k % 2 == 1 { from } else { 1.0 };
        (!way.is_nan()).then(|| way.signum())
    }

    fn abs(self, from: f64) -> Self {
        let sign = match self.value() {
            v if v > 0.0 => 1.0,
            v if v < 0.0 => -1.0,
            // Moving off zero either way, it grows.
            _ => self.heading(from).unwrap_or(1.0),
        };
        self.scaled(sign)
    }

    /// The larger of two: when they tie, the one that gets ahead on this side.
    fn or_larger(self, other: Self, from: f64) -> Self {
        let ahead = self.minus(other);
        if !self.known() || !other.known() {
            Self::unknown(self.order)
        } else if ahead.value() > 0.0
            || ahead.value() == 0.0 && ahead.heading(from).unwrap_or(1.0) > 0.0
        {
            self
        } else {
            other
        }
    }

    fn or_smaller(self, other: Self, from: f64) -> Self {
        let [a, b] = [self, other].map(|s| s.scaled(-1.0));
        a.or_larger(b, from).scaled(-1.0)
    }

    /// The function with the parts `of` about this value, taken along this.
    fn within(self, of: impl Fn(usize) -> f64) -> Self {
        let mut way = self;
        way.parts[0] = 0.0;
        (0..=self.order)
            .rev()
            .fold(Self::flat(0.0, self.order), |sum, k| {
                sum.times(way).plus(Self::flat(of(k), self.order))
            })
    }

    /// How `body` runs to this value as this comes to it from `from`, up to `order`. `None` when the rules cannot tell; when this stands
    /// still, that must not matter.
    fn followed(self, body: &Program, y: f64, from: f64, order: usize) -> Option<Self> {
        if order > MOST_DERIVATIVES {
            return None;
        }
        let along = |way: f64| Some(body.side(self.value(), y, way, order)).filter(Self::known);
        match self.heading(from) {
            Some(way) => along(way),
            None => along(-1.0).and(along(1.0)),
        }
    }

    /// The derivative `n` of `body` at this.
    pub fn derived(self, body: &Program, y: f64, from: f64, n: usize) -> Self {
        if self.stands() {
            let value = ruled(body, self.value(), y, n).flatten();
            let told = self.order == 0 || self.followed(body, y, from, self.order + n).is_some();
            return match value.filter(|_| told) {
                Some(value) => Self::flat(value, self.order),
                None => Self::unknown(self.order),
            };
        }
        let Some(of) = self.followed(body, y, from, self.order + n) else {
            return Self::unknown(self.order);
        };
        self.within(|k| (k + 1..=k + n).fold(of.parts[k + n], |p, j| p * j as f64))
    }

    /// How the integral of `body` up to this grows from here.
    pub fn integrated(self, body: &Program, y: f64, from: f64) -> Self {
        if self.order == 0 {
            return Self::flat(0.0, 0);
        }
        match self.followed(body, y, from, self.order - 1) {
            Some(of) => self.within(|k| {
                if k == 0 {
                    0.0
                } else {
                    of.parts[k - 1] / k as f64
                }
            }),
            None => Self::unknown(self.order),
        }
    }
}

/// What a built-in function with this `value` makes of its arguments. `near` are those a little to the side `from`, and
/// what the function is there.
pub(crate) fn called(
    name: &str,
    value: f64,
    at: &[Side],
    (near, there): (&[f64], f64),
    from: f64,
) -> Side {
    let u = at[0];
    let flat = |v: f64| Side::flat(v, u.order);
    let one = |v: Side| Side::flat(1.0, v.order);
    let smooth = |derivative: &dyn Fn(Side) -> Side| u.through(value, derivative);
    let turn = 1f64.to_radians();
    match name {
        "sin" => u.sin(),
        "cos" => u.cos(),
        "tan" => smooth(&|v| v.cos().squared().under(1.0)),
        "sec" => smooth(&|v| v.sin().over(v.cos().squared())),
        "csc" => smooth(&|v| v.cos().over(v.sin().squared()).scaled(-1.0)),
        "cot" => smooth(&|v| v.sin().squared().under(-1.0)),
        "asin" => smooth(&|v| v.with_square(-1.0).raised(-0.5)),
        "acos" => smooth(&|v| v.with_square(-1.0).raised(-0.5).scaled(-1.0)),
        "atan" => smooth(&|v| v.with_square(1.0).under(1.0)),
        "acot" => smooth(&|v| v.with_square(1.0).under(-1.0)),
        "asec" | "acsc" => smooth(&|v| {
            let sign = if name == "asec" { 1.0 } else { -1.0 };
            let root = v.squared().minus(one(v)).raised(0.5);
            v.abs(from).times(root).under(sign)
        }),
        "sinh" => u.sinh(),
        "cosh" => u.cosh(),
        "tanh" => smooth(&|v| v.cosh().squared().under(1.0)),
        "sech" => smooth(&|v| v.sinh().over(v.cosh().squared()).scaled(-1.0)),
        "csch" => smooth(&|v| v.cosh().over(v.sinh().squared()).scaled(-1.0)),
        "coth" => smooth(&|v| v.sinh().squared().under(-1.0)),
        "asinh" => smooth(&|v| v.with_square(1.0).raised(-0.5)),
        "acosh" => smooth(&|v| v.squared().minus(one(v)).raised(-0.5)),
        "atanh" => smooth(&|v| v.with_square(-1.0).under(1.0)),
        "sind" => u.scaled(turn).sin(),
        "cosd" => u.scaled(turn).cos(),
        "tand" => smooth(&|v| v.scaled(turn).cos().squared().under(turn)),
        "haversin" => smooth(&|v| v.sin().scaled(0.5)),
        "versin" => smooth(&|v| v.sin()),
        "sinc" => smooth(&|v| {
            if v.value().abs() > 1.0 {
                return v.cos().minus(v.sin().over(v)).over(v);
            }
            // -x/3 + x³/30 - …, whose parts cancel in the formula above.
            let square = v.squared();
            let sum = (1..12).rev().fold(one(v), |sum, k| {
                let k = f64::from(k);
                let part = 1.0 / (2.0 * k * (2.0 * k + 3.0));
                one(v).minus(sum.times(square).scaled(part))
            });
            v.times(sum).scaled(-1.0 / 3.0)
        }),
        "exp" => u.exp(),
        "expm1" => u.grown(u.value().exp()).minus(flat(1.0)),
        "exp2" => u.scaled(LN_2).grown(value),
        "ln" => u.ln(),
        "ln1p" => smooth(&|v| one(v).plus(v).under(1.0)),
        "lg" => u.ln().scaled(1.0 / LN_10),
        "ld" => u.ln().scaled(1.0 / LN_2),
        "log" if at.len() == 1 => u.ln(),
        "log" => at[1].ln().over(u.ln()),
        "sqrt" => u.raised(0.5),
        "cbrt" => smooth(&|v| {
            // The root of a negative number is one too.
            let root = called("cbrt", v.value().cbrt(), &[v], (&[], 0.0), from);
            root.squared().under(1.0 / 3.0)
        }),
        "nroot" if at[1].stands() && at[1].value() > 1.0 => smooth(&|v| {
            let n = at[1].value();
            if v.value() == 0.0 {
                return Side::flat(f64::INFINITY, v.order);
            }
            let root = Expr::call(name, &[v.value(), n]);
            let n = Side::flat(n, v.order);
            called(name, root, &[v, n], (&[], 0.0), from).over(v.times(n))
        }),
        "sqr" => u.squared(),
        "cube" => u.squared().times(u),
        "recip" => u.under(1.0),
        "pow" => u.to_the(at[1]),
        "deg" => u.scaled(1.0 / turn),
        "rad" => u.scaled(turn),
        "erf" | "erfc" => smooth(&|v| {
            let sign = if name == "erf" { 2.0 } else { -2.0 };
            v.squared().scaled(-1.0).exp().scaled(sign / PI.sqrt())
        }),
        "logistic" => one(u).plus(u.scaled(-1.0).exp()).under(1.0),
        "normalPDF" | "normalCDF" => {
            let or = |k: usize, v: f64| at.get(k).copied().unwrap_or(flat(v));
            let spread = or(2, 1.0);
            let z = u.minus(or(1, 0.0)).over(spread);
            let bell = |z: Side| z.squared().scaled(-0.5).exp().scaled(1.0 / TAU.sqrt());
            if name == "normalPDF" {
                bell(z).over(spread)
            } else {
                z.through(value, bell)
            }
        }
        "atan2" => {
            let x = at[1];
            let (over, sign) = if x.value().abs() >= u.value().abs() {
                (u.over(x), 1.0)
            } else {
                (x.over(u), -1.0)
            };
            over.through(value, |v| v.with_square(1.0).under(sign))
        }
        "abs" => u.abs(from),
        "min" | "max" => at[1..].iter().fold(u, |best, s| {
            if name == "max" {
                best.or_larger(*s, from)
            } else {
                best.or_smaller(*s, from)
            }
        }),
        "relu" => u.or_larger(flat(0.0), from),
        "clamp" => u.or_larger(at[1], from).or_smaller(at[2], from),
        // What is left when the divisor has been taken away as often as it is beside the place.
        "mod" => {
            let times = (near[0] / near[1].abs()).floor();
            u.minus(at[1].abs(from).scaled(times))
        }
        "sawtooth" => u.minus(flat(near[0].floor())),
        "fractionalPart" => u.minus(flat(near[0].trunc())),
        "triangle" => {
            let turns = 2.0 * (near[0] / 2.0).floor();
            flat(1.0).minus(u.minus(flat(turns + 1.0)).abs(from))
        }
        "mean" => at[1..]
            .iter()
            .fold(u, |sum, s| sum.plus(*s))
            .scaled(1.0 / at.len() as f64),
        "lerp" => u.plus(at[1].minus(u).times(at[2])),
        "hypot" => u.squared().plus(at[1].squared()).raised(0.5),
        // Steps: what they are on this side, and they stay so.
        "floor" | "ceil" | "trunc" | "sgn" | "heaviside" | "quotient" => flat(there),
        "round" if at.len() == 1 || at[1].stands() => flat(there),
        // A number that does not change, whatever is made of it.
        _ if u.order == 0 => flat(value),
        _ => Side::unknown(u.order),
    }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME * a.abs().max(b.abs()).max(1.0)
}

/// The one-sided slope from differences over shorter and shorter steps, or `None` when they do not settle.
fn measured(f: impl Fn(f64) -> f64, x: f64, here: f64, from: f64, shortest: f64) -> Option<f64> {
    let size = x.abs().max(1.0);
    let over = |h: f64| (f(x + from * h) - here) / (from * h);
    let mut last: Option<f64> = None;
    let mut best: Option<(f64, f64)> = None;
    let mut h = 1e-2 * size;
    // Away from 0 a step must stay well above the last digits of the place.
    while h > shortest && h > 1e-9 * x.abs() {
        // Two steps together cancel the first error, so a smooth function settles long before rounding is felt.
        let slope = 2.0 * over(h / 2.0) - over(h);
        if let (Some(before), true) = (last, slope.is_finite()) {
            let change = (slope - before).abs();
            if best.is_none_or(|(least, _)| change < least) {
                best = Some((change, slope));
            }
        }
        last = slope.is_finite().then_some(slope);
        h /= 4.0;
    }
    best.filter(|(change, slope)| *change <= SETTLED * slope.abs().max(1.0))
        .map(|(_, slope)| slope)
}

/// The two sides of `y = f(x)` at `x` by the rules, up to `order`; `None` for one that they do not know.
fn both(f: &Program, x: f64, y: f64, order: usize) -> [Option<Side>; 2] {
    let side = |from: f64| Some(f.side(x, y, from, order)).filter(Side::known);
    let left = side(-1.0);
    [left, if f.sided() { side(1.0) } else { left }]
}

/// The value a side runs to must be the value there is.
fn joins(side: &Side, here: f64) -> bool {
    (side.value() - here).abs() <= PARAMETER_TOLERANCE * here.abs().max(1.0)
}

/// The derivative of `f` by the rules: the outer `None` when they do not know it, the inner one when there is none.
fn ruled(f: &Program, x: f64, y: f64, order: usize) -> Option<Option<f64>> {
    let here = f.at(x, y);
    if !here.is_finite() {
        return Some(None);
    }
    let [Some(left), Some(right)] = both(f, x, y, order) else {
        return None;
    };
    let there = joins(&left, here)
        && joins(&right, here)
        && (1..=order).all(|k| {
            let (a, b) = (left.derivative(k), right.derivative(k));
            a.is_finite() && b.is_finite() && same(a, b)
        });
    let value = 0.5 * (left.derivative(order) + right.derivative(order));
    Some(there.then_some(value))
}

/// The derivative of this order of `f` at `x`, where `y` is as given; `None` where there is none, or where it cannot be told exactly.
pub(crate) fn nth(f: &Program, x: f64, y: f64, order: usize) -> Option<f64> {
    if let Some(known) = ruled(f, x, y, order) {
        return known;
    }
    // The slope of the derivative before it, which beside the place has to be exact.
    let before = |x: f64| match order {
        1 => exactly(f, x, y),
        _ => ruled(f, x, y, order - 1).flatten().unwrap_or(f64::NAN),
    };
    let here = match order {
        1 => f.at(x, y),
        _ => nth(f, x, y, order - 1)?,
    };
    // Beside a hole that is filled the first derivative has lost digits, twice as many as the function.
    let shortest = if order == 1 {
        SHORTEST
    } else {
        SHORTEST.sqrt()
    };
    let [left, right] = [-1.0, 1.0].map(|from| measured(before, x, here, from, shortest));
    let (left, right) = (left?, right?);
    same(left, right).then_some(0.5 * (left + right))
}

/// The value of `f` at `x`, if no derivative in it had to be measured.
fn exactly(f: &Program, x: f64, y: f64) -> f64 {
    if f.derives() {
        f.side(x, y, 1.0, 0).value()
    } else {
        f.at(x, y)
    }
}

/// The slopes with which `y = f(x)` runs to `x` from the left and from the right, which may be infinite; `None` for a side
/// from which it does not run to its value there.
pub(crate) fn sides(f: &Program, x: f64) -> [Option<f64>; 2] {
    let here = f.at(x, 0.0);
    if !here.is_finite() {
        return [None, None];
    }
    let [left, right] = both(f, x, 0.0, 1);
    [(left, -1.0), (right, 1.0)].map(|(side, from)| match side {
        Some(side) => joins(&side, here).then_some(side.parts[1]),
        None => measured(|x| exactly(f, x, 0.0), x, here, from, SHORTEST),
    })
}

/// The slope of `y = e(x)` at `x`; `None` where the graph has no tangent that can be written `y = m x + c`.
pub(crate) fn slope(e: &Expr, x: f64, env: &Env) -> Option<f64> {
    slope_of(&e.program(env), x)
}

pub(crate) fn slope_of(f: &Program, x: f64) -> Option<f64> {
    let [Some(left), Some(right)] = sides(f, x) else {
        return None;
    };
    (left.is_finite() && right.is_finite() && left.abs() <= MAX_ABS_COORDINATE && same(left, right))
        .then_some((left + right) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Scope;

    fn at(source: &str, x: f64) -> Option<f64> {
        slope(&Expr::parse(source).unwrap(), x, &Env::default())
    }

    #[test]
    fn slopes_follow_the_rules_of_differentiation() {
        for (source, x, expected) in [
            ("3", 2.0, 0.0),
            ("x^2", 1.5, 3.0),
            ("x^2", 0.0, 0.0),
            ("x^3 - 2x", -1.0, 1.0),
            ("1/x", 2.0, -0.25),
            ("(x+1)/(x-1)", 3.0, -0.5),
            ("sin(x)", 0.0, 1.0),
            ("sin(2x) + cos(x)", 0.7, 2.0 * 1.4f64.cos() - 0.7f64.sin()),
            ("e^x", 1.0, std::f64::consts::E),
            ("2^x", 0.0, std::f64::consts::LN_2),
            ("x^x", 2.0, 4.0 * (1.0 + 2f64.ln())),
            ("ln(x)", 4.0, 0.25),
            ("log(2, x)", 4.0, 0.25 / std::f64::consts::LN_2),
            ("sqrt(x)", 4.0, 0.25),
            ("cbrt(x)", 8.0, 1.0 / 12.0),
            ("x^(1/3)", -8.0, 1.0 / 12.0),
            ("nroot(x, 3)", -8.0, 1.0 / 12.0),
            ("tan(x)", 0.0, 1.0),
            ("atan(x)", 1.0, 0.5),
            ("abs(x)", -3.0, -1.0),
            ("abs(x)^3", 0.0, 0.0),
            ("x * abs(x)", 0.0, 0.0),
            ("max(x, 1)", 2.0, 1.0),
            ("min(x^2, x^4)", 0.0, 0.0),
            ("mod(x, 3)", 4.0, 1.0),
            ("floor(x)", 0.5, 0.0),
            ("hypot(x, 3)", 4.0, 0.8),
            // Broken pieces that join smoothly.
            ("if(x < 0, 0, x^2)", 0.0, 0.0),
            ("if(x < 1, x^2, 2x - 1)", 1.0, 2.0),
        ] {
            let got = at(source, x);
            assert!(
                got.is_some_and(|m| (m - expected).abs() <= 1e-9 * expected.abs().max(1.0)),
                "{source} at {x}: {got:?}, expected {expected}"
            );
        }
    }

    #[test]
    fn there_is_no_slope_at_a_corner_a_jump_a_hole_or_where_the_graph_stands_upright() {
        for (source, x) in [
            ("abs(x)", 0.0),
            ("abs(x^2 - 1)", 1.0),
            ("sqrt(x^2)", 0.0),
            ("max(x, -x)", 0.0),
            ("relu(x)", 0.0),
            ("clamp(x, 0, 1)", 1.0),
            ("triangle(x)", 1.0),
            ("1/x", 0.0),
            ("ln(x)", -1.0),
            ("ln(x)", 0.0),
            ("if(x < 0, 0, 1)", 0.0),
            ("if(x < 0, -x, x)", 0.0),
            ("if(x == 0, 5, x)", 0.0),
            ("floor(x)", 2.0),
            ("sgn(x)", 0.0),
            ("frac(x)", 1.0),
            ("mod(x, 2)", 2.0),
            ("cbrt(x)", 0.0),
            ("x^(1/3)", 0.0),
            ("nroot(x, 3)", 0.0),
            // The graph ends here.
            ("sqrt(x)", 0.0),
            ("sqrt(1 - x^2)", 1.0),
            ("if(x > 0, x)", 0.0),
            // Swings ever faster.
            ("if(x == 0, 0, x*sin(1/x))", 0.0),
        ] {
            assert_eq!(at(source, x), None, "{source} at {x}");
        }
    }

    #[test]
    fn what_the_rules_do_not_know_is_measured() {
        for (source, x, expected) in [
            // The derivative of gamma at 1 is minus the Euler–Mascheroni constant.
            ("gamma(x)", 1.0, -0.577_215_664_9),
            ("lambertW(x)", 0.0, 1.0),
            ("normalPDF(x)", 0.0, 0.0),
            ("if(x == 0, 1, sin(x)/x)", 0.0, 0.0),
            ("cbrt(x)^3", 0.0, 1.0),
            ("sqrt(x^4)", 0.0, 0.0),
            ("if(x == 0, 0, x^2*sin(1/x))", 0.0, 0.0),
            ("x * sqrt(abs(x))", 0.0, 0.0),
        ] {
            let got = at(source, x);
            assert!(
                got.is_some_and(|m| (m - expected).abs() < 1e-5),
                "{source} at {x}: {got:?}, expected {expected}"
            );
        }
    }

    /// The derivative of `f`, written as a formula of it: `f''(x)`.
    fn of(f: &str, formula: &str, x: f64) -> f64 {
        let f = Expr::parse(f).unwrap();
        let scope = Scope {
            functions: vec!["f".into()],
            ..Scope::default()
        };
        let env = Env {
            functions: [("f", &f)].into(),
            ..Env::default()
        };
        let formula = Expr::parse_in(formula, &scope).unwrap();
        let (tree, program) = (formula.eval_in(x, &env), formula.program(&env).at(x, 0.0));
        assert!(tree == program || tree.is_nan() && program.is_nan());
        tree
    }

    #[test]
    fn second_derivatives_are_as_exact_as_first_ones() {
        // Every rule once more, against differences of the first derivative.
        for source in [
            "x^3 - 2x",
            "1/x",
            "(x+1)/(x-1)",
            "sin(2x) + cos(x)",
            "e^x",
            "2^x",
            "x^x",
            "ln(x)",
            "log(2, x)",
            "sqrt(x)",
            "cbrt(x)",
            "nroot(x, 3)",
            "x^2.5",
            "tan(x)",
            "sec(x)",
            "csc(x)",
            "cot(x)",
            "asin(x/3)",
            "acos(x/3)",
            "atan(x)",
            "acot(x)",
            "asec(x + 1)",
            "acsc(x + 1)",
            "sinh(x)",
            "cosh(x)",
            "tanh(x)",
            "sech(x)",
            "csch(x)",
            "coth(x)",
            "asinh(x)",
            "acosh(x + 1)",
            "atanh(x/3)",
            "sind(x)",
            "cosd(x)",
            "tand(x)",
            "haversin(x)",
            "versin(x)",
            "sinc(x)",
            "sinc(2x)",
            "exp(x)",
            "expm1(x)",
            "exp2(x)",
            "ln1p(x)",
            "lg(x)",
            "ld(x)",
            "sqr(x)",
            "cube(x)",
            "recip(x)",
            "pow(x, 3)",
            "erf(x)",
            "erfc(x)",
            "logistic(x)",
            "normalPDF(x)",
            "normalPDF(x, 1, 2)",
            "normalCDF(x, 1, 2)",
            "atan2(x, 2)",
            "atan2(2, x)",
            "hypot(x, 3)",
            "x * abs(x)",
            "max(x, x^2)",
            "mod(x^2, 3)",
            "lerp(x, x^2, x)",
            "mean(x, x^2)",
            "if(x > 1, x^3, x)",
            "triangle(x)",
            "f(f(x) + 1)".replace("f(", "sin(").as_str(),
        ] {
            for x in [0.8, 1.3] {
                let h = 1e-5;
                let rough = (of(source, "f'(x)", x + h) - of(source, "f'(x)", x - h)) / (2.0 * h);
                let got = of(source, "f''(x)", x);
                assert!(
                    (got - rough).abs() <= 1e-4 * rough.abs().max(1.0),
                    "{source} at {x}: {got}, about {rough}"
                );
            }
        }
        for (f, formula, x, expected) in [
            ("sin(x)", "f''(x)", 1.0, -1f64.sin()),
            ("sin(x)", "f''''(x)", 1.0, 1f64.sin()),
            ("x^3", "f'(2x)", 1.0, 12.0),
            ("x^3", "f''(x) - f'(1)", 2.0, 9.0),
            ("x^2", "f'''(x)", 0.0, 0.0),
            ("e^(-x^2)", "f''(x)", 0.0, -2.0),
            ("sinc(x)", "f''(x)", 0.0, -1.0 / 3.0),
            ("sinc(x)", "f''(x)", 1e-5, -1.0 / 3.0),
            // Where the rules say nothing about one place, it is measured on the first derivative beside it.
            ("if(x == 0, 1, sin(x)/x)", "f''(x)", 0.0, -1.0 / 3.0),
        ] {
            let got = of(f, formula, x);
            assert!(
                (got - expected).abs() <= 1e-8,
                "{formula} of {f} at {x}: {got}"
            );
        }
    }

    #[test]
    fn there_is_no_derivative_where_the_graph_has_none() {
        assert!(of("abs(x)", "f'(x)", 0.0).is_nan());
        assert_eq!(of("abs(x)", "f'(x)", 1e-9), 1.0);
        assert_eq!(of("abs(x)", "f'(x)", -1e-9), -1.0);
        assert!(of("x * abs(x)", "f''(x)", 0.0).is_nan());
        assert!(of("abs(x)", "f''(x)", 0.0).is_nan());
        assert!(of("ln(x)", "f'(x)", -1.0).is_nan());
        assert!(of("floor(x)", "f'(x)", 2.0).is_nan());
        // The first derivative of gamma is a measured one: a second one would only be rough.
        assert!(of("gamma(x)", "f'(x)", 2.0).is_finite());
        assert!(of("gamma(x)", "f''(x)", 2.0).is_nan());
    }

    #[test]
    fn an_integral_is_undone_by_the_derivative() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
        near(of("sin(x)", "integral(f, 0, pi)", 0.0), 2.0);
        near(of("sin(x)", "integral(f, pi, 0)", 0.0), -2.0);
        near(of("x^2", "integral(f', 1, x)", 3.0), 8.0);
        near(of("x^2", "integral(f(x) + 1, 0, x)", 3.0), 12.0);
        near(of("x^2", "integral(sin, 0, x)", PI), 2.0);
        near(
            of("integral(sin(x)/x, 0, x)", "f'(x)", 2.0),
            2f64.sin() / 2.0,
        );
        near(of("integral(x^3, x, 2x)", "f'(x)", 1.0), 15.0);
        near(of("integral(x^3, x, 2x)", "f''(x)", 1.0), 45.0);
        near(of("integral(floor(x), 0, x)", "f'(x)", 1.5), 1.0);
        assert!(of("integral(floor(x), 0, x)", "f'(x)", 2.0).is_nan());
        assert!(of("1/x", "integral(f, -1, 1)", 0.0).is_nan());
        assert!(of("1/x", "integral(f, 1, x)", -1.0).is_nan());
        near(of("1/x", "integral(f, 1, x)", 2.0), LN_2);
    }

    #[test]
    fn a_function_that_calls_its_own_derivative_does_not_hang() {
        for f in [
            "f'(x) + 1",
            "f'(x) * f'(x + 1) - f''(x)",
            "integral(f, 0, x) + integral(f', 0, 1)",
        ] {
            let scope = Scope {
                functions: vec!["f".into()],
                ..Scope::default()
            };
            let f = Expr::parse_in(f, &scope).unwrap();
            let env = Env {
                functions: [("f", &f)].into(),
                ..Env::default()
            };
            assert!(f.eval_in(1.0, &env).is_nan());
            assert!(f.program(&env).at(1.0, 0.0).is_nan());
        }
    }

    #[test]
    fn sliders_and_other_functions_are_seen_through() {
        let scope = Scope {
            params: vec!["k".into()],
            functions: vec!["f".into()],
            allow_y: false,
        };
        let f = Expr::parse_in("abs(x) + k x", &scope).unwrap();
        let env = Env {
            y: 0.0,
            params: [("k", 2.0)].into(),
            functions: [("f", &f)].into(),
        };
        let g = |source: &str| Expr::parse_in(source, &scope).unwrap();
        assert_eq!(slope(&g("f(3x)"), 1.0, &env), Some(9.0));
        assert_eq!(slope(&g("f(-x)"), 1.0, &env), Some(-1.0));
        assert_eq!(slope(&g("f(x)"), 0.0, &env), None);
        // The corner of f is reached standing still.
        assert_eq!(slope(&g("f(x^2)"), 0.0, &env), Some(0.0));
        assert_eq!(slope(&g("f(0)"), 1.0, &env), Some(0.0));
    }
}
