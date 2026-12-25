//! The slope of a graph `y = f(x)` at one place.
//!
//! A graph has a tangent where it is continuous and its slope from the left is its slope from the right. Both are
//! found by the rules of differentiation, going down the formula once for each side: a side keeps the value the
//! formula runs to and the slope it runs in with, so `|x|` at 0, a jump of `floor` and a broken `if(...)` show up as
//! two sides that differ. Where the rules say nothing (`0 · ∞`, `0 / 0`, or a function without a rule here) the
//! side is measured instead, by differences that must settle.

use crate::expr::{Env, Expr, Op, MAX_CALL_DEPTH};
use crate::{MAX_ABS_COORDINATE, PARAMETER_TOLERANCE};

/// How far beside a place a condition or a step is asked which way it goes (times the size of the place).
const BESIDE: f64 = 1e-7;
/// Two slopes closer than this part of their size are the same.
const SAME: f64 = 1e-6;
/// Measured slopes have settled when a shorter step changes them by no more than this part of their size.
const SETTLED: f64 = 1e-5;
/// The shortest step a slope is measured over: nearer than that, `x == 0` holds beside 0 as well.
const SHORTEST: f64 = 1e-11;

/// What a formula runs to on one side of a place. Not a number where the rules cannot tell.
#[derive(Clone, Copy, Debug)]
struct Side {
    value: f64,
    /// The one-sided derivative with respect to `x`.
    slope: f64,
}

const UNKNOWN: Side = Side {
    value: f64::NAN,
    slope: f64::NAN,
};

fn flat(value: f64) -> Side {
    Side { value, slope: 0.0 }
}

impl Side {
    fn plus(self, other: Side) -> Side {
        Side {
            value: self.value + other.value,
            slope: self.slope + other.slope,
        }
    }

    fn times(self, other: Side) -> Side {
        Side {
            value: self.value * other.value,
            slope: self.slope * other.value + self.value * other.slope,
        }
    }

    fn scaled(self, by: f64) -> Side {
        self.times(flat(by))
    }

    /// `1 / self`.
    fn inverse(self) -> Side {
        Side {
            value: 1.0 / self.value,
            slope: -self.slope / (self.value * self.value),
        }
    }

    /// A smooth function of this: its value, and its derivative there.
    fn through(self, value: f64, derivative: f64) -> Side {
        Side {
            value,
            slope: derivative * self.slope,
        }
    }

    fn known(self) -> bool {
        self.value.is_finite() && !self.slope.is_nan()
    }
}

/// Where a formula is looked at, from which side (`1.0` or `-1.0`), and what its names mean.
#[derive(Clone, Copy)]
struct Place<'a> {
    x: f64,
    from: f64,
    env: &'a Env<'a>,
    depth: usize,
}

impl Place<'_> {
    /// The formula a little to this side.
    fn beside(&self, e: &Expr) -> f64 {
        e.eval_at(
            self.x + self.from * BESIDE * self.x.abs().max(1.0),
            self.env,
            self.depth,
        )
    }

    fn side(&self, e: &Expr) -> Side {
        match e {
            Expr::Number(v) => flat(*v),
            Expr::X => Side {
                value: self.x,
                slope: 1.0,
            },
            Expr::Y => flat(self.env.y),
            Expr::Var(_) => flat(e.eval_at(self.x, self.env, self.depth)),
            Expr::Neg(inner) => self.side(inner).scaled(-1.0),
            Expr::Not(_) => flat(self.beside(e)),
            Expr::Binary(op, l, r) => match op {
                Op::Add => self.side(l).plus(self.side(r)),
                Op::Sub => self.side(l).plus(self.side(r).scaled(-1.0)),
                Op::Mul => self.side(l).times(self.side(r)),
                Op::Div => self.side(l).times(self.side(r).inverse()),
                Op::Pow => power(self.side(l), self.side(r)),
                // Comparisons are 0 or 1, and stay so.
                _ => flat(self.beside(e)),
            },
            Expr::Call(name, args) => self.call(e, name, args),
            Expr::User(name, arg) => {
                let inner = self.side(arg);
                let Some(body) = self.env.functions.get(name.as_str()) else {
                    return UNKNOWN;
                };
                if self.depth >= MAX_CALL_DEPTH || !inner.known() {
                    return UNKNOWN;
                }
                // The side the argument comes from: by its slope, or by looking where it does not move at once.
                let heading = if inner.slope != 0.0 {
                    self.from * inner.slope
                } else {
                    self.beside(arg) - inner.value
                };
                if heading == 0.0 {
                    return flat(body.eval_at(inner.value, self.env, self.depth + 1));
                }
                let body = Place {
                    x: inner.value,
                    from: heading.signum(),
                    env: self.env,
                    depth: self.depth + 1,
                }
                .side(body);
                inner.through(body.value, body.slope)
            }
            Expr::If(branches, fallback) => {
                for (condition, value) in branches {
                    let c = self.beside(condition);
                    if c.is_nan() {
                        return UNKNOWN;
                    }
                    if c != 0.0 {
                        return self.side(value);
                    }
                }
                fallback.as_ref().map_or(UNKNOWN, |f| self.side(f))
            }
        }
    }

    fn call(&self, whole: &Expr, name: &str, args: &[Expr]) -> Side {
        let at: Vec<Side> = args.iter().map(|a| self.side(a)).collect();
        let u = at[0];
        let v = u.value;
        // Most functions: their value there, and their derivative.
        let smooth = |derivative: f64| {
            u.through(
                Expr::call(name, &at.iter().map(|s| s.value).collect::<Vec<_>>()),
                derivative,
            )
        };
        let abs = |s: Side| match s.value {
            v if v > 0.0 => s,
            v if v < 0.0 => s.scaled(-1.0),
            // Moving off zero either way, it grows.
            _ => Side {
                value: s.value.abs(),
                slope: self.from * s.slope.abs(),
            },
        };
        // The largest: of those that tie, the one that gets ahead on this side.
        let largest = |sides: &[Side]| {
            sides.iter().copied().fold(
                Side {
                    value: f64::NEG_INFINITY,
                    slope: 0.0,
                },
                |best, s| {
                    let ahead = self.from * (s.slope - best.slope) > 0.0;
                    if !s.known() || !best.known() && best.value != f64::NEG_INFINITY {
                        UNKNOWN
                    } else if s.value > best.value || s.value == best.value && ahead {
                        s
                    } else {
                        best
                    }
                },
            )
        };
        let smallest = |sides: &[Side]| {
            largest(&sides.iter().map(|s| s.scaled(-1.0)).collect::<Vec<_>>()).scaled(-1.0)
        };
        match name {
            "sin" => smooth(v.cos()),
            "cos" => smooth(-v.sin()),
            "tan" => smooth(1.0 / v.cos().powi(2)),
            "sec" => smooth(v.tan() / v.cos()),
            "csc" => smooth(-1.0 / (v.tan() * v.sin())),
            "cot" => smooth(-1.0 / v.sin().powi(2)),
            "asin" => smooth(1.0 / (1.0 - v * v).sqrt()),
            "acos" => smooth(-1.0 / (1.0 - v * v).sqrt()),
            "atan" => smooth(1.0 / (1.0 + v * v)),
            "asec" => smooth(1.0 / (v.abs() * (v * v - 1.0).sqrt())),
            "acsc" => smooth(-1.0 / (v.abs() * (v * v - 1.0).sqrt())),
            "acot" => smooth(-1.0 / (1.0 + v * v)),
            "sinh" => smooth(v.cosh()),
            "cosh" => smooth(v.sinh()),
            "tanh" => smooth(1.0 / v.cosh().powi(2)),
            "sech" => smooth(-v.tanh() / v.cosh()),
            "csch" => smooth(-1.0 / (v.tanh() * v.sinh())),
            "coth" => smooth(-1.0 / v.sinh().powi(2)),
            "asinh" => smooth(1.0 / (v * v + 1.0).sqrt()),
            "acosh" => smooth(1.0 / (v * v - 1.0).sqrt()),
            "atanh" => smooth(1.0 / (1.0 - v * v)),
            "sind" => smooth(v.to_radians().cos().to_radians()),
            "cosd" => smooth(-v.to_radians().sin().to_radians()),
            "tand" => smooth(1f64.to_radians() / v.to_radians().cos().powi(2)),
            "haversin" => smooth(v.sin() / 2.0),
            "versin" => smooth(v.sin()),
            "sinc" => smooth(if v == 0.0 {
                0.0
            } else {
                (v * v.cos() - v.sin()) / (v * v)
            }),
            "exp" => smooth(v.exp()),
            "exp2" => smooth(v.exp2() * std::f64::consts::LN_2),
            "expm1" => smooth(v.exp()),
            "ln" => smooth(1.0 / v),
            "ln1p" => smooth(1.0 / (1.0 + v)),
            "lg" => smooth(1.0 / (v * std::f64::consts::LN_10)),
            "ld" => smooth(1.0 / (v * std::f64::consts::LN_2)),
            "log" if at.len() == 1 => smooth(1.0 / v),
            "log" => logarithm(at[1]).times(logarithm(u).inverse()),
            "sqrt" => smooth(0.5 / v.sqrt()),
            "cbrt" => smooth(1.0 / (3.0 * v.cbrt().powi(2))),
            "nroot" if at[1].slope == 0.0 && at[1].value > 1.0 => smooth(if v == 0.0 {
                f64::INFINITY
            } else {
                Expr::call(name, &[v, at[1].value]) / (at[1].value * v)
            }),
            "sqr" => smooth(2.0 * v),
            "cube" => smooth(3.0 * v * v),
            "recip" => u.inverse(),
            "pow" => power(u, at[1]),
            "deg" => smooth(1f64.to_degrees()),
            "rad" => smooth(1f64.to_radians()),
            "erf" => smooth(2.0 / std::f64::consts::PI.sqrt() * (-v * v).exp()),
            "erfc" => smooth(-2.0 / std::f64::consts::PI.sqrt() * (-v * v).exp()),
            "logistic" => {
                let s = 1.0 / (1.0 + (-v).exp());
                smooth(s * (1.0 - s))
            }
            "abs" => abs(u),
            "min" => smallest(&at),
            "max" => largest(&at),
            "relu" => largest(&[u, flat(0.0)]),
            "clamp" => smallest(&[largest(&[u, at[1]]), at[2]]),
            // What is left when the divisor has been taken away as often as it is beside the place.
            "mod" => {
                let times = (self.beside(&args[0]) / self.beside(&args[1]).abs()).floor();
                u.plus(abs(at[1]).scaled(-times))
            }
            "sawtooth" => u.plus(flat(-self.beside(&args[0]).floor())),
            "fractionalPart" => u.plus(flat(-self.beside(&args[0]).trunc())),
            "triangle" => {
                let turns = 2.0 * (self.beside(&args[0]) / 2.0).floor();
                flat(1.0).plus(abs(u.plus(flat(-turns - 1.0))).scaled(-1.0))
            }
            "mean" => at
                .iter()
                .copied()
                .fold(flat(0.0), Side::plus)
                .scaled(1.0 / at.len() as f64),
            "lerp" => u.plus(at[1].plus(u.scaled(-1.0)).times(at[2])),
            "hypot" => {
                let value = u.value.hypot(at[1].value);
                Side {
                    value,
                    slope: (u.value * u.slope + at[1].value * at[1].slope) / value,
                }
            }
            // Steps: what they are on this side, and they stay so.
            "floor" | "ceil" | "trunc" | "sgn" | "heaviside" | "quotient" => {
                flat(self.beside(whole))
            }
            "round" if at.len() == 1 || at[1].slope == 0.0 => flat(self.beside(whole)),
            _ => UNKNOWN,
        }
    }
}

fn logarithm(u: Side) -> Side {
    u.through(u.value.ln(), 1.0 / u.value)
}

fn power(base: Side, exponent: Side) -> Side {
    let (b, n) = (base.value, exponent.value);
    let value = Expr::power(b, n);
    if exponent.slope == 0.0 {
        let derivative = if n == 0.0 {
            0.0
        } else if b == 0.0 {
            // Flat above the first power, a line at it, infinitely steep below.
            match n.partial_cmp(&1.0) {
                Some(std::cmp::Ordering::Greater) => 0.0,
                Some(std::cmp::Ordering::Equal) => 1.0,
                _ => f64::INFINITY,
            }
        } else {
            n * value / b
        };
        return base.through(value, derivative);
    }
    Side {
        value,
        slope: value * (exponent.slope * b.ln() + n * base.slope / b),
    }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME * a.abs().max(b.abs()).max(1.0)
}

/// The one-sided slope from differences over shorter and shorter steps, or `None` when they do not settle.
fn measured(f: impl Fn(f64) -> f64, x: f64, here: f64, from: f64) -> Option<f64> {
    let size = x.abs().max(1.0);
    let over = |h: f64| (f(x + from * h) - here) / (from * h);
    let mut last: Option<f64> = None;
    let mut best: Option<(f64, f64)> = None;
    let mut h = 1e-2 * size;
    // Away from 0 a step must stay well above the last digits of the place.
    while h > SHORTEST && h > 1e-9 * x.abs() {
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

/// The slopes with which `y = e(x)` runs to `x` from the left and from the right, which may be infinite; `None` for a side
/// from which it does not run to its value there.
pub(crate) fn sides(e: &Expr, x: f64, env: &Env) -> [Option<f64>; 2] {
    let here = e.eval_in(x, env);
    if !here.is_finite() {
        return [None, None];
    }
    [-1.0, 1.0].map(|from: f64| {
        let side = Place {
            x,
            from,
            env,
            depth: 0,
        }
        .side(e);
        if side.known() {
            // The value it runs to must be the value it has.
            ((side.value - here).abs() <= PARAMETER_TOLERANCE * here.abs().max(1.0))
                .then_some(side.slope)
        } else {
            measured(|x| e.eval_in(x, env), x, here, from)
        }
    })
}

/// The slope of `y = e(x)` at `x`; `None` where the graph has no tangent that can be written `y = m x + c`.
pub(crate) fn slope(e: &Expr, x: f64, env: &Env) -> Option<f64> {
    let [Some(left), Some(right)] = sides(e, x, env) else {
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
