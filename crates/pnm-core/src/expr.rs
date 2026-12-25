//! A safe expression language for plotted functions `y = f(x)`, covering the functions,
//! operators and notations GeoGebra users write: all common one- and two-argument functions,
//! `if(cond, a, b)` (also chained), comparisons and `&&`/`||`, chained comparisons such as
//! `0 ≤ x < 1`, named parameters (sliders), other user functions by name, `|x|`, `x!`, `30°`,
//! `x²`, implicit multiplication (`2x`, `3(x+1)`, `a x`), and Unicode `π ℯ ≤ ≥ ≠ · × ÷ −`. `f'(x)` and `f''(x)`
//! are the derivatives of a function of the document, and `integral(f, a, b)` is its integral from a to b.
//!
//! Input is length- and depth-limited and evaluation never panics: undefined values are NaN.
//! The function table also drives auto-completion ([`suggest`]) and error help ([`check`]).

use crate::derivative::{self, Side, MOST_DERIVATIVES};
use crate::integral::Sums;
use crate::GeometryError;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;

pub const MAX_EXPRESSION_CHARS: usize = 512;
const MAX_DEPTH: usize = 48;
pub(crate) const MAX_CALL_DEPTH: usize = 16;

type Apply = fn(&[f64]) -> f64;

/// One built-in function: its names, accepted argument counts, and help text.
pub struct FuncInfo {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub min_args: usize,
    pub max_args: usize,
    pub signature: &'static str,
    pub doc: &'static str,
    apply: Apply,
}

const fn one(
    name: &'static str,
    signature: &'static str,
    doc: &'static str,
    apply: Apply,
) -> FuncInfo {
    FuncInfo {
        name,
        aliases: &[],
        min_args: 1,
        max_args: 1,
        signature,
        doc,
        apply,
    }
}

const fn alias(mut f: FuncInfo, aliases: &'static [&'static str]) -> FuncInfo {
    f.aliases = aliases;
    f
}

const fn many(
    name: &'static str,
    min: usize,
    max: usize,
    signature: &'static str,
    doc: &'static str,
    apply: Apply,
) -> FuncInfo {
    FuncInfo {
        name,
        aliases: &[],
        min_args: min,
        max_args: max,
        signature,
        doc,
        apply,
    }
}

fn gamma(x: f64) -> f64 {
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    let c = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let mut a = c[0];
    let t = x + 7.5;
    for (i, ci) in c.iter().enumerate().skip(1) {
        a += ci / (x + i as f64);
    }
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

fn erf(x: f64) -> f64 {
    // Abramowitz & Stegun 7.1.26 (|error| < 1.5e-7).
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let poly = ((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736)
        * t
        + 0.254_829_592;
    (1.0 - poly * t * (-x * x).exp()).copysign(x)
}

/// Natural log of |gamma(x)|, stable for large x.
fn lgamma(x: f64) -> f64 {
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin().abs()).ln()
            - lgamma(1.0 - x);
    }
    let c = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let mut a = c[0];
    let t = x + 7.5;
    for (i, ci) in c.iter().enumerate().skip(1) {
        a += ci / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Principal branch of the Lambert W function.
fn lambert_w(x: f64) -> f64 {
    let limit = -(-1.0f64).exp();
    if x.is_nan() || x < limit - 1e-12 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let mut w = if x < 1.0 {
        let p = (2.0 * (std::f64::consts::E * x + 1.0)).max(0.0).sqrt();
        -1.0 + p - p * p / 3.0
    } else {
        let l = x.ln();
        l - l.ln().max(0.0)
    };
    for _ in 0..40 {
        let e = w.exp();
        let f = w * e - x;
        let step = f / (e * (w + 1.0) - (w + 2.0) * f / (2.0 * w + 2.0));
        if !step.is_finite() {
            break;
        }
        w -= step;
        if step.abs() < 1e-14 * w.abs().max(1.0) {
            break;
        }
    }
    w
}

fn is_prime(n: f64) -> f64 {
    if n.fract() != 0.0 || !(0.0..=1e12).contains(&n) {
        return f64::NAN;
    }
    let n = n as u64;
    if n < 2 {
        return 0.0;
    }
    let mut d = 2u64;
    while d * d <= n {
        if n.is_multiple_of(d) {
            return 0.0;
        }
        d += if d == 2 { 1 } else { 2 };
    }
    1.0
}

fn totient(n: f64) -> f64 {
    if n.fract() != 0.0 || !(1.0..=1e12).contains(&n) {
        return f64::NAN;
    }
    let mut n = n as u64;
    let mut result = n;
    let mut d = 2u64;
    while d * d <= n {
        if n.is_multiple_of(d) {
            while n.is_multiple_of(d) {
                n /= d;
            }
            result -= result / d;
        }
        d += 1;
    }
    if n > 1 {
        result -= result / n;
    }
    result as f64
}

fn gcd(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = (a.abs().round(), b.abs().round());
    while b > 0.0 {
        (a, b) = (b, a % b);
    }
    a
}

pub static FUNCTIONS: &[FuncInfo] = &[
    one("sin", "sin(x)", "sine (radians)", |a| a[0].sin()),
    one("cos", "cos(x)", "cosine (radians)", |a| a[0].cos()),
    one("tan", "tan(x)", "tangent (radians)", |a| a[0].tan()),
    one("sec", "sec(x)", "secant", |a| 1.0 / a[0].cos()),
    alias(
        one("csc", "csc(x)", "cosecant", |a| 1.0 / a[0].sin()),
        &["cosec"],
    ),
    one("cot", "cot(x)", "cotangent", |a| 1.0 / a[0].tan()),
    one("asec", "asec(x)", "inverse secant", |a| (1.0 / a[0]).acos()),
    one("acsc", "acsc(x)", "inverse cosecant", |a| {
        (1.0 / a[0]).asin()
    }),
    one("acot", "acot(x)", "inverse cotangent", |a| {
        std::f64::consts::FRAC_PI_2 - a[0].atan()
    }),
    one("sech", "sech(x)", "hyperbolic secant", |a| {
        1.0 / a[0].cosh()
    }),
    one("csch", "csch(x)", "hyperbolic cosecant", |a| {
        1.0 / a[0].sinh()
    }),
    one("coth", "coth(x)", "hyperbolic cotangent", |a| {
        1.0 / a[0].tanh()
    }),
    one("fact", "fact(n)", "factorial n!", |a| {
        if a[0] >= 0.0 && a[0].fract() == 0.0 && a[0] <= 170.0 {
            gamma(a[0] + 1.0).round()
        } else {
            f64::NAN
        }
    }),
    alias(
        one("asin", "asin(x)", "inverse sine", |a| a[0].asin()),
        &["arcsin"],
    ),
    alias(
        one("acos", "acos(x)", "inverse cosine", |a| a[0].acos()),
        &["arccos"],
    ),
    alias(
        one("atan", "atan(x)", "inverse tangent", |a| a[0].atan()),
        &["arctan"],
    ),
    one("sinh", "sinh(x)", "hyperbolic sine", |a| a[0].sinh()),
    one("cosh", "cosh(x)", "hyperbolic cosine", |a| a[0].cosh()),
    one("tanh", "tanh(x)", "hyperbolic tangent", |a| a[0].tanh()),
    alias(
        one("asinh", "asinh(x)", "inverse hyperbolic sine", |a| {
            a[0].asinh()
        }),
        &["arcsinh"],
    ),
    alias(
        one("acosh", "acosh(x)", "inverse hyperbolic cosine", |a| {
            a[0].acosh()
        }),
        &["arccosh"],
    ),
    alias(
        one("atanh", "atanh(x)", "inverse hyperbolic tangent", |a| {
            a[0].atanh()
        }),
        &["arctanh"],
    ),
    one("sqrt", "sqrt(x)", "square root", |a| a[0].sqrt()),
    one("cbrt", "cbrt(x)", "cube root", |a| a[0].cbrt()),
    one("abs", "abs(x)", "absolute value", |a| a[0].abs()),
    alias(
        one("sgn", "sgn(x)", "sign: -1, 0 or 1", |a| {
            if a[0] == 0.0 {
                0.0
            } else {
                a[0].signum()
            }
        }),
        &["sign"],
    ),
    one("ln", "ln(x)", "natural logarithm", |a| a[0].ln()),
    one("exp", "exp(x)", "e to the power x", |a| a[0].exp()),
    alias(
        one("lg", "lg(x)", "base-10 logarithm", |a| a[0].log10()),
        &["log10"],
    ),
    alias(
        one("ld", "ld(x)", "base-2 logarithm", |a| a[0].log2()),
        &["log2"],
    ),
    one("floor", "floor(x)", "round down", |a| a[0].floor()),
    alias(
        one("ceil", "ceil(x)", "round up", |a| a[0].ceil()),
        &["ceiling"],
    ),
    many(
        "round",
        1,
        2,
        "round(x) or round(x, digits)",
        "round to the nearest integer, or to a number of decimals",
        |a| {
            if a.len() == 1 {
                a[0].round()
            } else {
                let k = 10f64.powf(a[1].round().clamp(-300.0, 300.0));
                (a[0] * k).round() / k
            }
        },
    ),
    alias(
        one("trunc", "trunc(x)", "drop the fractional part", |a| {
            a[0].trunc()
        }),
        &["integerPart"],
    ),
    alias(
        one(
            "fractionalPart",
            "fractionalPart(x)",
            "x minus its integer part",
            |a| a[0].fract(),
        ),
        &["frac"],
    ),
    one("gamma", "gamma(x)", "gamma function", |a| gamma(a[0])),
    one("erf", "erf(x)", "error function", |a| erf(a[0])),
    one("sqr", "sqr(x)", "x squared", |a| a[0] * a[0]),
    one("deg", "deg(x)", "radians to degrees", |a| a[0].to_degrees()),
    one("rad", "rad(x)", "degrees to radians", |a| a[0].to_radians()),
    many(
        "log",
        1,
        2,
        "log(x) or log(base, x)",
        "natural logarithm, or logarithm to a base",
        |a| {
            if a.len() == 1 {
                a[0].ln()
            } else {
                a[1].ln() / a[0].ln()
            }
        },
    ),
    many("nroot", 2, 2, "nroot(x, n)", "n-th root of x", |a| {
        if a[0] < 0.0 && (a[1] % 2.0).abs() == 1.0 {
            -(-a[0]).powf(1.0 / a[1])
        } else {
            a[0].powf(1.0 / a[1])
        }
    }),
    many("min", 2, 8, "min(a, b, ...)", "smallest value", |a| {
        a.iter().copied().fold(f64::INFINITY, f64::min)
    }),
    many("max", 2, 8, "max(a, b, ...)", "largest value", |a| {
        a.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }),
    many(
        "mod",
        2,
        2,
        "mod(a, b)",
        "remainder of a divided by b (never negative for b > 0)",
        |a| a[0].rem_euclid(a[1]),
    ),
    many(
        "atan2",
        2,
        2,
        "atan2(y, x)",
        "angle of the point (x, y)",
        |a| a[0].atan2(a[1]),
    ),
    many(
        "hypot",
        2,
        2,
        "hypot(a, b)",
        "square root of a² + b²",
        |a| a[0].hypot(a[1]),
    ),
    many("gcd", 2, 2, "gcd(a, b)", "greatest common divisor", |a| {
        gcd(a[0], a[1])
    }),
    many("lcm", 2, 2, "lcm(a, b)", "least common multiple", |a| {
        let g = gcd(a[0], a[1]);
        if g == 0.0 {
            0.0
        } else {
            (a[0] * a[1]).abs() / g
        }
    }),
    many("beta", 2, 2, "beta(a, b)", "beta function", |a| {
        gamma(a[0]) * gamma(a[1]) / gamma(a[0] + a[1])
    }),
    alias(
        many(
            "nCr",
            2,
            2,
            "nCr(n, r)",
            "number of ways to choose r of n",
            |a| (gamma(a[0] + 1.0) / (gamma(a[1] + 1.0) * gamma(a[0] - a[1] + 1.0))).round(),
        ),
        &["binomial"],
    ),
    // --- Added: more trigonometry ---
    one("sinc", "sinc(x)", "sin(x) / x, equal to 1 at 0", |a| {
        if a[0] == 0.0 {
            1.0
        } else {
            a[0].sin() / a[0]
        }
    }),
    one("sind", "sind(x)", "sine of an angle in degrees", |a| {
        a[0].to_radians().sin()
    }),
    one("cosd", "cosd(x)", "cosine of an angle in degrees", |a| {
        a[0].to_radians().cos()
    }),
    one("tand", "tand(x)", "tangent of an angle in degrees", |a| {
        a[0].to_radians().tan()
    }),
    one("haversin", "haversin(x)", "half versine, sin²(x/2)", |a| {
        (a[0] / 2.0).sin().powi(2)
    }),
    one("versin", "versin(x)", "versine, 1 − cos(x)", |a| {
        1.0 - a[0].cos()
    }),
    // --- Added: exponentials, roots and rounding ---
    one("exp2", "exp2(x)", "2 to the power x", |a| a[0].exp2()),
    one("expm1", "expm1(x)", "e^x − 1, exact near 0", |a| {
        a[0].exp_m1()
    }),
    alias(
        one("ln1p", "ln1p(x)", "ln(1 + x), exact near 0", |a| {
            a[0].ln_1p()
        }),
        &["log1p"],
    ),
    one("cube", "cube(x)", "x cubed", |a| a[0] * a[0] * a[0]),
    one("recip", "recip(x)", "reciprocal 1/x", |a| 1.0 / a[0]),
    many("pow", 2, 2, "pow(a, b)", "a to the power b", |a| {
        pow(a[0], a[1])
    }),
    many(
        "quotient",
        2,
        2,
        "quotient(a, b)",
        "whole number of times b fits in a (rounded down)",
        |a| (a[0] / a[1]).floor(),
    ),
    many(
        "copysign",
        2,
        2,
        "copysign(a, b)",
        "the size of a with the sign of b",
        |a| a[0].abs().copysign(a[1]),
    ),
    one(
        "heaviside",
        "heaviside(x)",
        "0 for x < 0, 1 for x ≥ 0",
        |a| {
            if a[0].is_nan() {
                f64::NAN
            } else if a[0] >= 0.0 {
                1.0
            } else {
                0.0
            }
        },
    ),
    one(
        "sawtooth",
        "sawtooth(x)",
        "repeats 0 to 1 with period 1",
        |a| a[0].rem_euclid(1.0),
    ),
    one(
        "triangle",
        "triangle(x)",
        "wave between 0 and 1 with period 2",
        |a| 1.0 - (a[0].rem_euclid(2.0) - 1.0).abs(),
    ),
    alias(
        one(
            "logistic",
            "logistic(x)",
            "S-shaped curve 1 / (1 + e^−x)",
            |a| 1.0 / (1.0 + (-a[0]).exp()),
        ),
        &["sigmoid"],
    ),
    one("relu", "relu(x)", "x for x > 0, otherwise 0", |a| {
        a[0].max(0.0)
    }),
    many(
        "clamp",
        3,
        3,
        "clamp(x, low, high)",
        "x limited to the range low..high",
        |a| a[0].max(a[1]).min(a[2]),
    ),
    many(
        "lerp",
        3,
        3,
        "lerp(a, b, t)",
        "a + (b − a)·t: the point a fraction t of the way from a to b",
        |a| a[0] + (a[1] - a[0]) * a[2],
    ),
    many(
        "smoothstep",
        3,
        3,
        "smoothstep(low, high, x)",
        "smooth 0 to 1 transition between low and high",
        |a| {
            let t = ((a[2] - a[0]) / (a[1] - a[0])).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        },
    ),
    many(
        "distance",
        4,
        4,
        "distance(x1, y1, x2, y2)",
        "distance between two points",
        |a| (a[2] - a[0]).hypot(a[3] - a[1]),
    ),
    // --- Added: special functions ---
    one(
        "lgamma",
        "lgamma(x)",
        "natural log of the gamma function",
        |a| lgamma(a[0]),
    ),
    one(
        "erfc",
        "erfc(x)",
        "complementary error function 1 − erf(x)",
        |a| 1.0 - erf(a[0]),
    ),
    alias(
        one(
            "lambertW",
            "lambertW(x)",
            "Lambert W: the w with w·e^w = x (x ≥ −1/e)",
            |a| lambert_w(a[0]),
        ),
        &["productLog"],
    ),
    // --- Added: number theory and counting ---
    many(
        "nPr",
        2,
        2,
        "nPr(n, r)",
        "number of ordered ways to pick r of n",
        |a| {
            if a[1] < 0.0 || a[1] > a[0] || a[0].fract() != 0.0 || a[1].fract() != 0.0 {
                f64::NAN
            } else {
                (lgamma(a[0] + 1.0) - lgamma(a[0] - a[1] + 1.0))
                    .exp()
                    .round()
            }
        },
    ),
    one(
        "fib",
        "fib(n)",
        "n-th Fibonacci number (0 ≤ n ≤ 78)",
        |a| {
            if a[0].fract() == 0.0 && (0.0..=78.0).contains(&a[0]) {
                let phi = (1.0 + 5f64.sqrt()) / 2.0;
                (phi.powf(a[0]) / 5f64.sqrt()).round()
            } else {
                f64::NAN
            }
        },
    ),
    one(
        "isPrime",
        "isPrime(n)",
        "1 if n is prime, otherwise 0",
        |a| is_prime(a[0]),
    ),
    one(
        "totient",
        "totient(n)",
        "how many of 1..n share no factor with n",
        |a| totient(a[0]),
    ),
    one(
        "sumDigits",
        "sumDigits(n)",
        "sum of the decimal digits of n",
        |a| {
            if a[0].fract() == 0.0 && a[0].abs() < 1e15 {
                let mut n = a[0].abs() as u64;
                let mut sum = 0u64;
                while n > 0 {
                    sum += n % 10;
                    n /= 10;
                }
                sum as f64
            } else {
                f64::NAN
            }
        },
    ),
    // --- Added: statistics and probability ---
    alias(
        many(
            "mean",
            2,
            8,
            "mean(a, b, ...)",
            "average of the values",
            |a| a.iter().sum::<f64>() / a.len() as f64,
        ),
        &["avg"],
    ),
    many("median", 2, 8, "median(a, b, ...)", "middle value", |a| {
        let mut v = a.to_vec();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        }
    }),
    many(
        "stdev",
        2,
        8,
        "stdev(a, b, ...)",
        "population standard deviation",
        |a| {
            let m = a.iter().sum::<f64>() / a.len() as f64;
            (a.iter().map(|v| (v - m).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
        },
    ),
    many(
        "normalPDF",
        1,
        3,
        "normalPDF(x) or normalPDF(x, mean, sd)",
        "bell curve (standard normal when only x is given)",
        |a| {
            let (m, sd) = (
                a.get(1).copied().unwrap_or(0.0),
                a.get(2).copied().unwrap_or(1.0),
            );
            let z = (a[0] - m) / sd;
            (-0.5 * z * z).exp() / (sd * (2.0 * std::f64::consts::PI).sqrt())
        },
    ),
    many(
        "normalCDF",
        1,
        3,
        "normalCDF(x) or normalCDF(x, mean, sd)",
        "probability of a normal value being at most x",
        |a| {
            let (m, sd) = (
                a.get(1).copied().unwrap_or(0.0),
                a.get(2).copied().unwrap_or(1.0),
            );
            0.5 * (1.0 + erf((a[0] - m) / (sd * std::f64::consts::SQRT_2)))
        },
    ),
    many(
        "binomialPMF",
        3,
        3,
        "binomialPMF(n, k, p)",
        "chance of exactly k successes in n tries with chance p",
        |a| {
            let (n, k, p) = (a[0], a[1], a[2]);
            if n < 0.0
                || k < 0.0
                || k > n
                || n.fract() != 0.0
                || k.fract() != 0.0
                || !(0.0..=1.0).contains(&p)
            {
                return f64::NAN;
            }
            if p == 0.0 {
                return if k == 0.0 { 1.0 } else { 0.0 };
            }
            if p == 1.0 {
                return if k == n { 1.0 } else { 0.0 };
            }
            (lgamma(n + 1.0) - lgamma(k + 1.0) - lgamma(n - k + 1.0)
                + k * p.ln()
                + (n - k) * (1.0 - p).ln())
            .exp()
        },
    ),
    many(
        "poissonPMF",
        2,
        2,
        "poissonPMF(k, rate)",
        "chance of exactly k events when the average is rate",
        |a| {
            if a[0] < 0.0 || a[0].fract() != 0.0 || a[1] < 0.0 {
                f64::NAN
            } else if a[1] == 0.0 {
                if a[0] == 0.0 {
                    1.0
                } else {
                    0.0
                }
            } else {
                (a[0] * a[1].ln() - a[1] - lgamma(a[0] + 1.0)).exp()
            }
        },
    ),
    many(
        "exponentialPDF",
        2,
        2,
        "exponentialPDF(x, rate)",
        "waiting-time curve rate·e^(−rate·x) for x ≥ 0",
        |a| {
            if a[0] < 0.0 || a[1] <= 0.0 {
                0.0
            } else {
                a[1] * (-a[1] * a[0]).exp()
            }
        },
    ),
];

/// Constants usable by name.
pub const CONSTANTS: &[(&str, f64, &str)] = &[
    ("pi", std::f64::consts::PI, "3.14159…"),
    ("e", std::f64::consts::E, "Euler's number 2.71828…"),
    ("tau", std::f64::consts::TAU, "2π"),
    ("phi", 1.618_033_988_749_895, "golden ratio"),
];

/// True for names the formula language already uses (functions, aliases, constants).
pub fn is_reserved(name: &str) -> bool {
    lookup_func(name).is_some() || lookup_const(name).is_some()
}

fn lookup_func(name: &str) -> Option<&'static FuncInfo> {
    FUNCTIONS
        .iter()
        .find(|f| f.name == name || f.aliases.contains(&name))
}

fn lookup_const(name: &str) -> Option<f64> {
    match name {
        "π" => Some(std::f64::consts::PI),
        "ℯ" => Some(std::f64::consts::E),
        _ => CONSTANTS.iter().find(|c| c.0 == name).map(|c| c.1),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    X,
    /// The second variable of an equation in `x` and `y`.
    Y,
    /// A named parameter (slider value).
    Var(String),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(&'static str, Vec<Expr>),
    /// Another function of the document, by name.
    User(String, Box<Expr>),
    /// The derivative of a function of the document, of the first order or a higher one.
    Derived(String, usize, Box<Expr>),
    /// The integral of the first part, whose `x` is its own, from the second to the third.
    Integral(Box<[Expr; 3]>),
    /// `(condition, value)` pairs tried in order, then the fallback (NaN when absent).
    If(Vec<(Expr, Expr)>, Option<Box<Expr>>),
}

/// Names the parser may resolve besides `x`, the constants and the built-ins.
#[derive(Debug, Default, Clone)]
pub struct Scope {
    pub params: Vec<String>,
    pub functions: Vec<String>,
    /// Accept `y` as a variable (equations such as `x^2 + y^2 = 1`).
    pub allow_y: bool,
}

/// Values the evaluator needs for [`Expr::Var`] and [`Expr::User`].
#[derive(Default)]
pub struct Env<'a> {
    /// Value of `y` for [`Expr::Y`].
    pub y: f64,
    pub params: HashMap<&'a str, f64>,
    pub functions: HashMap<&'a str, &'a Expr>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExprError {
    pub message: String,
    /// Character offset in the original text.
    pub position: usize,
    /// A likely intended name, when the mistake looks like a typo.
    pub suggestion: Option<String>,
}

impl From<ExprError> for GeometryError {
    fn from(e: ExprError) -> Self {
        GeometryError::InvalidProject(format!(
            "expression: {} (at character {})",
            e.message,
            e.position + 1
        ))
    }
}

impl Expr {
    /// Parses with only `x`, constants and built-ins in scope.
    pub fn parse(source: &str) -> Result<Self, GeometryError> {
        Self::parse_in(source, &Scope::default()).map_err(GeometryError::from)
    }

    pub fn parse_in(source: &str, scope: &Scope) -> Result<Self, ExprError> {
        let fail = |message: &str, position: usize| ExprError {
            message: message.into(),
            position,
            suggestion: None,
        };
        if source.chars().count() > MAX_EXPRESSION_CHARS {
            return Err(fail("too long", 0));
        }
        // `f(x) = ...` and `y = ...` are accepted: only the right-hand side matters.
        let (body, skipped) = strip_definition(source);
        let chars: Vec<char> = body.chars().collect();
        if chars.iter().all(|c| c.is_whitespace()) {
            return Err(fail("write a formula, for example sin(x)", 0));
        }
        let own = |mut e: ExprError| {
            if let Some(name) = defined_name(source).filter(|n| e.message == unknown(n)) {
                e.message = format!("{name} cannot be made from itself");
            }
            e
        };
        let mut parser = Parser {
            chars,
            at: 0,
            depth: 0,
            scope,
            offset: skipped,
        };
        let expr = parser.or().map_err(own)?;
        parser.skip_space();
        if parser.at != parser.chars.len() {
            return Err(parser.error(&format!("unexpected '{}'", parser.chars[parser.at])));
        }
        Ok(expr)
    }

    /// Parses `left = right` as the function `left - right`, whose zero set is the curve. `y`
    /// is a variable here.
    pub fn parse_equation(source: &str, scope: &Scope) -> Result<Self, ExprError> {
        let Some((left, right)) = split_equation(source) else {
            return Err(ExprError {
                message: "an equation needs one '=' sign, for example x^2 + y^2 = 1".into(),
                position: 0,
                suggestion: None,
            });
        };
        let cut = left.chars().count() + 1;
        Self::difference((&left, 0), (&right, cut), true, source, scope)
    }

    /// Parses an equation or one inequality as a function of `x` and `y`, and says which of its values belong to it.
    pub fn parse_relation(source: &str, scope: &Scope) -> Result<(Self, Relation), ExprError> {
        let Some(parts) = comparisons(source) else {
            return Ok((Self::parse_equation(source, scope)?, Relation::Equal));
        };
        let [(_, _, signs)] = parts.as_slice() else {
            return Err(NO_SIGN.with(0));
        };
        let [(at, wide)] = signs.as_slice() else {
            return Err(NO_SIGN.with(0));
        };
        let chars: Vec<char> = source.chars().collect();
        let left: String = chars[..*at].iter().collect();
        let right: String = chars[at + wide..].iter().collect();
        let (mut low, mut high) = ((left.as_str(), 0), (right.as_str(), at + wide));
        if matches!(chars[*at], '>' | '≥') {
            (low, high) = (high, low);
        }
        let relation = if *wide == 2 || matches!(chars[*at], '≤' | '≥') {
            Relation::AtMost
        } else {
            Relation::Below
        };
        Ok((Self::difference(low, high, false, source, scope)?, relation))
    }

    /// `left - right`, each with where it stands in `source`. Each side is parsed alone, so a side such as `y` is not
    /// taken for a function definition.
    fn difference(
        left: (&str, usize),
        right: (&str, usize),
        conditions: bool,
        source: &str,
        scope: &Scope,
    ) -> Result<Self, ExprError> {
        if source.chars().count() > MAX_EXPRESSION_CHARS {
            return Err(ExprError {
                message: "too long".into(),
                position: 0,
                suggestion: None,
            });
        }
        let mut scope = scope.clone();
        scope.allow_y = true;
        let side = |(text, offset): (&str, usize)| -> Result<Expr, ExprError> {
            if text.chars().all(char::is_whitespace) {
                return Err(ExprError {
                    message: if conditions {
                        "write something on both sides of '='".into()
                    } else {
                        "write something on both sides of the sign".into()
                    },
                    position: offset,
                    suggestion: None,
                });
            }
            let mut parser = Parser {
                chars: text.chars().collect(),
                at: 0,
                depth: 0,
                scope: &scope,
                offset,
            };
            let expr = if conditions {
                parser.or()?
            } else {
                parser.sum()?
            };
            parser.skip_space();
            if parser.at != parser.chars.len() {
                return Err(parser.error(&format!("unexpected '{}'", parser.chars[parser.at])));
            }
            Ok(expr)
        };
        Ok(Expr::Binary(
            Op::Sub,
            Box::new(side(left)?),
            Box::new(side(right)?),
        ))
    }

    pub fn eval(&self, x: f64) -> f64 {
        self.eval_in(x, &Env::default())
    }

    pub fn eval_in(&self, x: f64, env: &Env) -> f64 {
        self.go(x, env, 0)
    }

    /// Whether some part of the formula passes the test.
    pub(crate) fn mentions(&self, test: &dyn Fn(&Expr) -> bool) -> bool {
        test(self)
            || match self {
                Self::Number(_) | Self::X | Self::Y | Self::Var(_) => false,
                Self::Neg(e) | Self::Not(e) | Self::User(_, e) | Self::Derived(_, _, e) => {
                    e.mentions(test)
                }
                Self::Integral(parts) => {
                    let [of, from, to] = &**parts;
                    let outer = |e: &Expr| !matches!(e, Self::X) && test(e);
                    of.mentions(&outer) || from.mentions(test) || to.mentions(test)
                }
                Self::Binary(_, l, r) => l.mentions(test) || r.mentions(test),
                Self::Call(_, args) => args.iter().any(|a| a.mentions(test)),
                Self::If(branches, fallback) => {
                    branches
                        .iter()
                        .any(|(c, v)| c.mentions(test) || v.mentions(test))
                        || fallback.as_ref().is_some_and(|f| f.mentions(test))
                }
            }
    }

    /// Whether a part without `x` and `y` has no finite value, so that the formula says nothing anywhere.
    pub(crate) fn is_lost(&self, env: &Env) -> bool {
        if !self.mentions(&|e| matches!(e, Self::X | Self::Y)) {
            return !self.eval_in(0.0, env).is_finite();
        }
        match self {
            Self::Neg(e) | Self::Not(e) | Self::User(_, e) | Self::Derived(_, _, e) => {
                e.is_lost(env)
            }
            Self::Binary(_, l, r) => l.is_lost(env) || r.is_lost(env),
            Self::Call(_, args) => args.iter().any(|a| a.is_lost(env)),
            // Which of its cases are asked for depends on the place.
            _ => false,
        }
    }

    /// The value of a built-in function.
    pub(crate) fn call(name: &str, values: &[f64]) -> f64 {
        lookup_func(name).map_or(f64::NAN, |f| (f.apply)(values))
    }

    /// The value of `base ^ exponent`.
    pub(crate) fn power(base: f64, exponent: f64) -> f64 {
        pow(base, exponent)
    }

    fn go(&self, x: f64, env: &Env, depth: usize) -> f64 {
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        match self {
            Self::Number(v) => *v,
            Self::X => x,
            Self::Y => env.y,
            Self::Var(name) => env.params.get(name.as_str()).copied().unwrap_or(f64::NAN),
            Self::Neg(inner) => -inner.go(x, env, depth),
            Self::Not(inner) => b(inner.go(x, env, depth) == 0.0),
            Self::Binary(op, l, r) => {
                let (l, r) = (l.go(x, env, depth), r.go(x, env, depth));
                let close = |l: f64, r: f64| (l - r).abs() <= 1e-12 * l.abs().max(r.abs()).max(1.0);
                match op {
                    Op::Add => l + r,
                    Op::Sub => l - r,
                    Op::Mul => l * r,
                    Op::Div => l / r,
                    Op::Pow => pow(l, r),
                    Op::Lt => b(l < r),
                    Op::Gt => b(l > r),
                    Op::Le => b(l <= r),
                    Op::Ge => b(l >= r),
                    Op::Eq => b(close(l, r)),
                    Op::Ne => b(!close(l, r)),
                    Op::And => b(l != 0.0 && r != 0.0),
                    Op::Or => b(l != 0.0 || r != 0.0),
                }
            }
            Self::Call(name, args) => {
                let values: Vec<f64> = args.iter().map(|a| a.go(x, env, depth)).collect();
                lookup_func(name).map_or(f64::NAN, |f| (f.apply)(&values))
            }
            Self::User(name, arg) => match env.functions.get(name.as_str()) {
                Some(body) if depth < MAX_CALL_DEPTH => {
                    body.go(arg.go(x, env, depth), env, depth + 1)
                }
                _ => f64::NAN,
            },
            Self::Derived(name, order, arg) => {
                let at = arg.go(x, env, depth);
                let body = env.functions.get(name.as_str());
                body.filter(|_| depth < MAX_CALL_DEPTH)
                    .and_then(|body| body.compile_at(env, depth + 1, MAX_PROGRAM))
                    .and_then(|body| derivative::nth(&body, at, env.y, *order))
                    .unwrap_or(f64::NAN)
            }
            Self::Integral(parts) => {
                let [of, from, to] = &**parts;
                let (from, to) = (from.go(x, env, depth), to.go(x, env, depth));
                of.compile_at(env, depth, MAX_PROGRAM)
                    .and_then(|of| Sums::default().between(&of, env.y, from, to))
                    .unwrap_or(f64::NAN)
            }
            Self::If(branches, fallback) => {
                for (condition, value) in branches {
                    let c = condition.go(x, env, depth);
                    if c.is_nan() {
                        return f64::NAN;
                    }
                    if c != 0.0 {
                        return value.go(x, env, depth);
                    }
                }
                fallback.as_ref().map_or(f64::NAN, |f| f.go(x, env, depth))
            }
        }
    }
}

/// One step of a compiled expression (a stack machine; see [`Program`]).
#[derive(Clone, Copy)]
enum Instr {
    Const(f64),
    /// Push a local slot: slot 0 is `x`; each inlined user function gets one for its argument.
    Load(usize),
    LoadY,
    Neg,
    Not,
    Bin(Op),
    /// `x^n` for a small whole constant `n`: `powi` is several times cheaper than `powf`.
    PowInt(i32),
    Call(&'static FuncInfo, usize),
    /// Replaces a place by the derivative there of the inner program with this number.
    Derived(usize, usize),
    /// Replaces two places by the integral between them of the inner program with this number.
    Integral(usize),
    /// Pop into a local slot.
    Store(usize),
    /// Pop a condition: NaN pushes NaN and jumps to `end`, zero jumps to `next`, otherwise falls through.
    Cond {
        next: usize,
        end: usize,
    },
    Jump(usize),
}

/// An [`Expr`] compiled against a fixed [`Env`]: parameters become constants, other functions are inlined,
/// built-ins are resolved once, and evaluation allocates nothing. It gives exactly the values of
/// [`Expr::eval_in`]; use it to evaluate one expression at many points.
pub struct Program {
    code: Vec<Instr>,
    slots: usize,
    inner: Vec<Inner>,
    /// Whether one side of a place may differ from the other, and whether it takes a look beside the place to tell.
    sided: bool,
    looks: bool,
    /// Whether there is a derivative in it, and whether it asks for the second variable.
    derives: bool,
    asks_y: bool,
}

/// A function that is derived or integrated within another.
struct Inner {
    program: Program,
    sums: RefCell<Sums>,
}

/// Functions whose value or slope may change at once from one place to the next, and those of them that are asked a
/// little beside the place.
const SIDED: [&str; 5] = ["abs", "min", "max", "relu", "clamp"];
const LOOKED: [&str; 11] = [
    "mod",
    "sawtooth",
    "fractionalPart",
    "triangle",
    "floor",
    "ceil",
    "trunc",
    "sgn",
    "heaviside",
    "quotient",
    "round",
];

/// Reusable working memory for [`Program::eval`].
#[derive(Default)]
pub struct Scratch {
    stack: Vec<f64>,
    slots: Vec<f64>,
}

/// Programs larger than this (heavy inlining of user functions) stay on the tree-walking evaluator.
const MAX_PROGRAM: usize = 4096;
/// Beyond this a formula has no value where only a program will do.
const MAX_WHOLE: usize = 1 << 18;

struct Compiler<'a, 'e> {
    env: &'a Env<'e>,
    /// A name that is asked for as the second variable, the parameter of a curve.
    along: Option<&'a str>,
    code: Vec<Instr>,
    slots: usize,
    inner: Vec<Inner>,
    /// How many more steps there may be.
    left: usize,
}

impl Compiler<'_, '_> {
    fn emit(&mut self, instr: Instr) -> Option<usize> {
        self.left = self.left.checked_sub(1)?;
        self.code.push(instr);
        Some(self.code.len() - 1)
    }

    /// Keeps `body` as a program of its own, and gives its number.
    fn within(&mut self, body: &Expr, depth: usize) -> Option<usize> {
        // The functions of the document know nothing of the parameter of a curve.
        let along = self.along.filter(|_| depth == 0);
        let program = body.compile_along(along, self.env, depth, self.left)?;
        self.left -= program.steps();
        self.inner.push(Inner {
            program,
            sums: RefCell::default(),
        });
        Some(self.inner.len() - 1)
    }

    /// `x` reads local `slot`; `depth` counts user-function calls, as in the tree walk.
    fn compile(&mut self, expr: &Expr, slot: usize, depth: usize) -> Option<()> {
        match expr {
            Expr::Number(v) => {
                self.emit(Instr::Const(*v))?;
            }
            Expr::X => {
                self.emit(Instr::Load(slot))?;
            }
            Expr::Y => {
                self.emit(Instr::LoadY)?;
            }
            Expr::Var(name) if self.along == Some(name) => {
                self.emit(Instr::LoadY)?;
            }
            Expr::Var(name) => {
                let v = self.env.params.get(name.as_str()).copied();
                self.emit(Instr::Const(v.unwrap_or(f64::NAN)))?;
            }
            Expr::Neg(inner) => {
                self.compile(inner, slot, depth)?;
                self.emit(Instr::Neg)?;
            }
            Expr::Not(inner) => {
                self.compile(inner, slot, depth)?;
                self.emit(Instr::Not)?;
            }
            Expr::Binary(op, l, r) => {
                self.compile(l, slot, depth)?;
                // `base ^ 2`, `base ^ -1`...: the exponent is a literal whole number.
                let whole = match (op, &**r) {
                    (Op::Pow, Expr::Number(n)) if n.fract() == 0.0 && n.abs() <= 8.0 => {
                        Some(*n as i32)
                    }
                    _ => None,
                };
                if let Some(n) = whole {
                    self.emit(Instr::PowInt(n))?;
                } else {
                    self.compile(r, slot, depth)?;
                    self.emit(Instr::Bin(*op))?;
                }
            }
            Expr::Call(name, args) => match lookup_func(name) {
                Some(f) => {
                    for a in args {
                        self.compile(a, slot, depth)?;
                    }
                    self.emit(Instr::Call(f, args.len()))?;
                }
                None => {
                    self.emit(Instr::Const(f64::NAN))?;
                }
            },
            Expr::User(name, arg) => match self.env.functions.get(name.as_str()) {
                Some(body) if depth < MAX_CALL_DEPTH => {
                    self.compile(arg, slot, depth)?;
                    self.slots += 1;
                    let inner = self.slots;
                    self.emit(Instr::Store(inner))?;
                    let along = self.along.take();
                    self.compile(body, inner, depth + 1)?;
                    self.along = along;
                }
                _ => {
                    self.emit(Instr::Const(f64::NAN))?;
                }
            },
            Expr::Derived(name, order, arg) => match self.env.functions.get(name.as_str()) {
                Some(body) if depth < MAX_CALL_DEPTH => {
                    self.compile(arg, slot, depth)?;
                    let body = self.within(body, depth + 1)?;
                    self.emit(Instr::Derived(body, *order))?;
                }
                _ => {
                    self.emit(Instr::Const(f64::NAN))?;
                }
            },
            Expr::Integral(parts) => {
                let [of, from, to] = &**parts;
                self.compile(from, slot, depth)?;
                self.compile(to, slot, depth)?;
                let of = self.within(of, depth)?;
                self.emit(Instr::Integral(of))?;
            }
            Expr::If(branches, fallback) => {
                let mut ends = Vec::new();
                for (condition, value) in branches {
                    self.compile(condition, slot, depth)?;
                    let cond = self.emit(Instr::Cond { next: 0, end: 0 })?;
                    self.compile(value, slot, depth)?;
                    ends.push(self.emit(Instr::Jump(0))?);
                    let next = self.code.len();
                    ends.push(cond);
                    if let Instr::Cond { next: n, .. } = &mut self.code[cond] {
                        *n = next;
                    }
                }
                match fallback {
                    Some(f) => self.compile(f, slot, depth)?,
                    None => {
                        self.emit(Instr::Const(f64::NAN))?;
                    }
                }
                let end = self.code.len();
                for at in ends {
                    match &mut self.code[at] {
                        Instr::Jump(t) => *t = end,
                        Instr::Cond { end: e, .. } => *e = end,
                        _ => {}
                    }
                }
            }
        }
        Some(())
    }
}

impl Expr {
    /// Compiles against `env` (its parameters and functions are baked in; `y` stays a runtime input).
    /// `None` when the result would be unreasonably large; evaluate with [`Expr::eval_in`] then.
    pub fn compile(&self, env: &Env) -> Option<Program> {
        self.compile_at(env, 0, MAX_PROGRAM)
    }

    /// Compiles what is asked for only a few times, however large it is.
    pub(crate) fn program(&self, env: &Env) -> Program {
        self.whole(None, env)
    }

    /// The same as a function of the name `parameter`, which stands for no number in `env`.
    pub(crate) fn program_along(&self, parameter: &str, env: &Env) -> Program {
        self.whole(Some(parameter), env)
    }

    fn whole(&self, along: Option<&str>, env: &Env) -> Program {
        let nothing = || Expr::Number(f64::NAN).compile(env);
        self.compile_along(along, env, 0, MAX_WHOLE)
            .or_else(nothing)
            .expect("one step fits")
    }

    /// The same inside `depth` calls of other functions, in no more than `most` steps.
    pub(crate) fn compile_at(&self, env: &Env, depth: usize, most: usize) -> Option<Program> {
        self.compile_along(None, env, depth, most)
    }

    fn compile_along(
        &self,
        along: Option<&str>,
        env: &Env,
        depth: usize,
        most: usize,
    ) -> Option<Program> {
        let mut c = Compiler {
            env,
            along,
            code: Vec::new(),
            slots: 0,
            inner: Vec::new(),
            left: most,
        };
        c.compile(self, 0, depth)?;
        let looks = |i: &Instr| match i {
            Instr::Cond { .. } | Instr::Not => true,
            Instr::Bin(op) => !matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow),
            Instr::Call(f, _) => LOOKED.contains(&f.name),
            _ => false,
        };
        let sided = |i: &Instr| match i {
            Instr::Call(f, _) => SIDED.contains(&f.name),
            Instr::Derived(k, _) | Instr::Integral(k) => c.inner[*k].program.sided,
            _ => false,
        };
        let derives = |i: &Instr| match i {
            Instr::Derived(..) => true,
            Instr::Integral(k) => c.inner[*k].program.derives,
            _ => false,
        };
        let asks_y = |i: &Instr| match i {
            Instr::LoadY => true,
            Instr::Derived(k, _) | Instr::Integral(k) => c.inner[*k].program.asks_y,
            _ => false,
        };
        let looks = c.code.iter().any(looks);
        Some(Program {
            asks_y: c.code.iter().any(asks_y),
            derives: c.code.iter().any(derives),
            looks,
            sided: looks || c.code.iter().any(sided),
            code: c.code,
            slots: c.slots + 1,
            inner: c.inner,
        })
    }
}

/// The value of `l op r`; a comparison gives 1 or 0.
fn apply_op(op: Op, l: f64, r: f64) -> f64 {
    let b = |v: bool| if v { 1.0 } else { 0.0 };
    let close = |l: f64, r: f64| (l - r).abs() <= 1e-12 * l.abs().max(r.abs()).max(1.0);
    match op {
        Op::Add => l + r,
        Op::Sub => l - r,
        Op::Mul => l * r,
        Op::Div => l / r,
        Op::Pow => pow(l, r),
        Op::Lt => b(l < r),
        Op::Gt => b(l > r),
        Op::Le => b(l <= r),
        Op::Ge => b(l >= r),
        Op::Eq => b(close(l, r)),
        Op::Ne => b(!close(l, r)),
        Op::And => b(l != 0.0 && r != 0.0),
        Op::Or => b(l != 0.0 || r != 0.0),
    }
}

impl Inner {
    fn derivative(&self, x: f64, y: f64, order: usize) -> f64 {
        derivative::nth(&self.program, x, y, order).unwrap_or(f64::NAN)
    }

    fn integral(&self, y: f64, from: f64, to: f64) -> f64 {
        // What is known stays known while only something else changes.
        let y = if self.program.asks_y { y } else { 0.0 };
        let value = self.sums.borrow_mut().between(&self.program, y, from, to);
        value.unwrap_or(f64::NAN)
    }
}

impl Program {
    fn steps(&self) -> usize {
        let inner: usize = self.inner.iter().map(|i| i.program.steps()).sum();
        self.code.len() + inner
    }

    pub(crate) fn sided(&self) -> bool {
        self.sided
    }

    pub(crate) fn derives(&self) -> bool {
        self.derives
    }

    /// The program as a function of `x`, with working memory of its own.
    pub(crate) fn graph(&self, y: f64) -> impl Fn(f64) -> f64 + '_ {
        let scratch = RefCell::new(Scratch::default());
        move |x| self.eval(x, y, &mut scratch.borrow_mut())
    }

    /// A program made by [`Expr::program_along`] as a function of its parameter.
    pub(crate) fn along(&self) -> impl Fn(f64) -> f64 + '_ {
        let scratch = RefCell::new(Scratch::default());
        move |t| self.eval(0.0, t, &mut scratch.borrow_mut())
    }

    /// The value at `x`.
    pub(crate) fn at(&self, x: f64, y: f64) -> f64 {
        self.eval(x, y, &mut Scratch::default())
    }

    /// What the values run to at `x` from the side `from`, 1 or -1, and how they change on the way there, up to the derivative
    /// `order`. Places a little to that side are asked which way a condition or a step goes.
    pub(crate) fn side(&self, x: f64, y: f64, from: f64, order: usize) -> Side {
        let near = if self.looks {
            derivative::beside(x, from)
        } else {
            f64::NAN
        };
        let flat = |v: f64| Side::flat(v, order);
        let lost = (flat(f64::NAN), f64::NAN);
        let mut slots = vec![lost; self.slots];
        slots[0] = (Side::place(x, order), near);
        let mut stack: Vec<(Side, f64)> = Vec::new();
        let mut pc = 0;
        while let Some(instr) = self.code.get(pc) {
            pc += 1;
            let next = match *instr {
                Instr::Const(v) => (flat(v), v),
                Instr::Load(i) => slots[i],
                Instr::LoadY => (flat(y), y),
                Instr::Store(i) => {
                    slots[i] = stack.pop().unwrap_or(lost);
                    continue;
                }
                Instr::Cond { next, end } => {
                    let (_, c) = stack.pop().unwrap_or(lost);
                    if c.is_nan() {
                        stack.push(lost);
                        pc = end;
                    } else if c == 0.0 {
                        pc = next;
                    }
                    continue;
                }
                Instr::Jump(t) => {
                    pc = t;
                    continue;
                }
                Instr::Neg => {
                    let (v, near) = stack.pop().unwrap_or(lost);
                    (v.scaled(-1.0), -near)
                }
                Instr::Not => {
                    let (_, near) = stack.pop().unwrap_or(lost);
                    let near = if near == 0.0 { 1.0 } else { 0.0 };
                    (flat(near), near)
                }
                Instr::PowInt(n) => {
                    let (v, near) = stack.pop().unwrap_or(lost);
                    (v.raised(f64::from(n)), near.powi(n))
                }
                Instr::Bin(op) => {
                    let (r, right) = stack.pop().unwrap_or(lost);
                    let (l, left) = stack.pop().unwrap_or(lost);
                    let near = apply_op(op, left, right);
                    let side = match op {
                        Op::Add => l.plus(r),
                        Op::Sub => l.plus(r.scaled(-1.0)),
                        Op::Mul => l.times(r),
                        Op::Div => l.over(r),
                        Op::Pow => l.to_the(r),
                        // Comparisons are 0 or 1, and stay so.
                        _ => flat(near),
                    };
                    (side, near)
                }
                Instr::Call(f, n) => {
                    let args = stack.split_off(stack.len().saturating_sub(n));
                    let (at, beside): (Vec<Side>, Vec<f64>) = args.into_iter().unzip();
                    let near = if self.looks {
                        (f.apply)(&beside)
                    } else {
                        f64::NAN
                    };
                    let values: Vec<f64> = at.iter().map(Side::value).collect();
                    let value = (f.apply)(&values);
                    (
                        derivative::called(f.name, value, &at, (&beside, near), from),
                        near,
                    )
                }
                Instr::Derived(k, n) => {
                    let (u, near) = stack.pop().unwrap_or(lost);
                    let body = &self.inner[k];
                    let near = if self.looks {
                        body.derivative(near, y, n)
                    } else {
                        f64::NAN
                    };
                    (u.derived(&body.program, y, from, n), near)
                }
                Instr::Integral(k) => {
                    let (b, right) = stack.pop().unwrap_or(lost);
                    let (a, left) = stack.pop().unwrap_or(lost);
                    let body = &self.inner[k];
                    let near = if self.looks {
                        body.integral(y, left, right)
                    } else {
                        f64::NAN
                    };
                    let value = body.integral(y, a.value(), b.value());
                    let end = |u: Side| u.integrated(&body.program, y, from);
                    let grows = end(b).plus(end(a).scaled(-1.0));
                    (grows.plus(flat(value)), near)
                }
            };
            stack.push(next);
        }
        stack.pop().unwrap_or(lost).0
    }

    /// The values at all of `xs` with one `y`: those of [`Program::eval`], but each instruction is done for the whole
    /// row before the next, which is many times faster.
    pub fn eval_row(&self, xs: &[f64], y: f64, scratch: &mut Scratch) -> Vec<f64> {
        let branches = |i: &Instr| matches!(i, Instr::Cond { .. } | Instr::Jump(_));
        if self.code.iter().any(branches) {
            return xs.iter().map(|x| self.eval(*x, y, scratch)).collect();
        }
        fn each(row: &mut [f64], f: impl Fn(f64) -> f64) {
            row.iter_mut().for_each(|v| *v = f(*v));
        }
        fn both(l: &mut [f64], r: &[f64], f: impl Fn(f64, f64) -> f64) {
            l.iter_mut().zip(r).for_each(|(l, r)| *l = f(*l, *r));
        }
        let mut slots = vec![Vec::new(); self.slots];
        slots[0] = xs.to_vec();
        let mut stack: Vec<Vec<f64>> = Vec::new();
        for instr in &self.code {
            match *instr {
                Instr::Const(v) => stack.push(vec![v; xs.len()]),
                Instr::Load(i) => stack.push(slots[i].clone()),
                Instr::LoadY => stack.push(vec![y; xs.len()]),
                Instr::Store(i) => slots[i] = stack.pop().unwrap_or_default(),
                Instr::Bin(op) => {
                    let r = stack.pop().unwrap_or_default();
                    if let Some(l) = stack.last_mut() {
                        match op {
                            Op::Add => both(l, &r, |l, r| l + r),
                            Op::Sub => both(l, &r, |l, r| l - r),
                            Op::Mul => both(l, &r, |l, r| l * r),
                            _ => both(l, &r, |l, r| apply_op(op, l, r)),
                        }
                    }
                }
                Instr::Derived(k, n) => {
                    let inner = &self.inner[k];
                    let row = stack.last_mut().into_iter();
                    row.for_each(|v| each(v, |x| inner.derivative(x, y, n)));
                }
                Instr::Integral(k) => {
                    let to = stack.pop().unwrap_or_default();
                    if let Some(from) = stack.last_mut() {
                        both(from, &to, |a, b| self.inner[k].integral(y, a, b));
                    }
                }
                Instr::Call(FuncInfo { apply, .. }, n) => {
                    let args = stack.split_off(stack.len().saturating_sub(n));
                    let mut values = vec![f64::NAN; n];
                    let row = (0..xs.len()).map(|k| {
                        values.iter_mut().zip(&args).for_each(|(v, a)| *v = a[k]);
                        apply(&values)
                    });
                    stack.push(row.collect());
                }
                Instr::Neg => stack.last_mut().into_iter().for_each(|v| each(v, |v| -v)),
                Instr::Not => {
                    let not = |v| if v == 0.0 { 1.0 } else { 0.0 };
                    stack.last_mut().into_iter().for_each(|v| each(v, not));
                }
                Instr::PowInt(n) => {
                    let row = stack.last_mut().into_iter();
                    row.for_each(|v| each(v, |v| v.powi(n)));
                }
                Instr::Cond { .. } | Instr::Jump(_) => unreachable!("handled above"),
            }
        }
        stack.pop().unwrap_or_default()
    }

    /// Value at `x` (and `y` for equations); NaN where undefined.
    pub fn eval(&self, x: f64, y: f64, scratch: &mut Scratch) -> f64 {
        let Scratch { stack, slots } = scratch;
        stack.clear();
        slots.clear();
        slots.resize(self.slots, f64::NAN);
        slots[0] = x;
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        let mut pc = 0;
        while let Some(instr) = self.code.get(pc) {
            pc += 1;
            match *instr {
                Instr::Const(v) => stack.push(v),
                Instr::Load(i) => stack.push(slots[i]),
                Instr::LoadY => stack.push(y),
                Instr::Neg => {
                    if let Some(v) = stack.last_mut() {
                        *v = -*v;
                    }
                }
                Instr::Not => {
                    if let Some(v) = stack.last_mut() {
                        *v = b(*v == 0.0);
                    }
                }
                Instr::Bin(op) => {
                    let r = stack.pop().unwrap_or(f64::NAN);
                    let l = stack.pop().unwrap_or(f64::NAN);
                    stack.push(apply_op(op, l, r));
                }
                Instr::PowInt(n) => {
                    if let Some(v) = stack.last_mut() {
                        *v = v.powi(n);
                    }
                }
                Instr::Derived(k, n) => {
                    if let Some(v) = stack.last_mut() {
                        *v = self.inner[k].derivative(*v, y, n);
                    }
                }
                Instr::Integral(k) => {
                    let to = stack.pop().unwrap_or(f64::NAN);
                    let from = stack.pop().unwrap_or(f64::NAN);
                    stack.push(self.inner[k].integral(y, from, to));
                }
                Instr::Call(FuncInfo { apply, .. }, n) => {
                    let from = stack.len().saturating_sub(n);
                    let v = apply(&stack[from..]);
                    stack.truncate(from);
                    stack.push(v);
                }
                Instr::Store(i) => slots[i] = stack.pop().unwrap_or(f64::NAN),
                Instr::Cond { next, end } => {
                    let c = stack.pop().unwrap_or(f64::NAN);
                    if c.is_nan() {
                        stack.push(f64::NAN);
                        pc = end;
                    } else if c == 0.0 {
                        pc = next;
                    }
                }
                Instr::Jump(t) => pc = t,
            }
        }
        stack.pop().unwrap_or(f64::NAN)
    }
}

/// Splits `left = right` at its single `=` (not part of `<=`, `>=`, `!=` or `==`).
pub fn split_equation(source: &str) -> Option<(String, String)> {
    let chars: Vec<char> = source.chars().collect();
    let mut found = None;
    for (i, c) in chars.iter().enumerate() {
        if *c != '=' {
            continue;
        }
        let before = i.checked_sub(1).map(|j| chars[j]);
        let after = chars.get(i + 1).copied();
        if after == Some('=') || matches!(before, Some('<' | '>' | '!' | '=')) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(i);
    }
    let i = found?;
    Some((chars[..i].iter().collect(), chars[i + 1..].iter().collect()))
}

/// Which values of `left - right` belong to an equation or an inequality; the sides of `>` and `>=` change places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// 0: `=`.
    Equal,
    /// 0 and less: `<=` and `>=`.
    AtMost,
    /// Less than 0: `<` and `>`.
    Below,
}

struct Mistake(&'static str);
impl Mistake {
    fn with(&self, position: usize) -> ExprError {
        ExprError {
            message: self.0.into(),
            position,
            suggestion: None,
        }
    }
}
const NO_SIGN: Mistake = Mistake(
    "each part between commas needs one of < <= > >= (a decimal number is written with a point: 0.5)",
);

/// A part of a system of inequalities: where it starts and ends, and where its signs are and how long.
type Part = (usize, usize, Vec<(usize, usize)>);

/// The parts of `source` between commas or `&&`, with their `<`, `<=`, `>` and `>=` outside brackets. `None` when it is
/// no inequality: there is no such sign, or there is an `=`.
fn comparisons(source: &str) -> Option<Vec<Part>> {
    let chars: Vec<char> = source.chars().collect();
    let mut parts: Vec<Part> = vec![(0, chars.len(), Vec::new())];
    let (mut depth, mut i) = (0_i32, 0);
    while i < chars.len() {
        let next = chars.get(i + 1).copied();
        let mut wide = 1;
        match chars[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if depth > 0 => {}
            '<' | '>' | '≤' | '≥' => {
                if matches!(chars[i], '<' | '>') && next == Some('=') {
                    wide = 2;
                }
                parts.last_mut()?.2.push((i, wide));
            }
            '=' | '≠' => return None,
            sign => {
                if sign == '&' && next == Some('&') {
                    wide = 2;
                } else if !matches!(sign, ',' | '∧') {
                    i += 1;
                    continue;
                }
                parts.last_mut()?.1 = i;
                parts.push((i + wide, chars.len(), Vec::new()));
            }
        }
        i += wide;
    }
    parts
        .iter()
        .any(|(_, _, signs)| !signs.is_empty())
        .then_some(parts)
}

/// The single inequalities of a system such as `0 <= x <= 4, y > x`, each with where it starts; `None` when `source` is
/// an equation or a function.
pub fn inequalities(source: &str) -> Option<Vec<(usize, String)>> {
    let chars: Vec<char> = source.chars().collect();
    let mut all = Vec::new();
    for (start, end, signs) in comparisons(source)? {
        // `a < b < c` is `a < b` and `b < c`.
        let mut from = start;
        for (k, (at, wide)) in signs.iter().enumerate() {
            let to = signs.get(k + 1).map_or(end, |next| next.0);
            all.push((from, chars[from..to].iter().collect()));
            from = at + wide;
        }
        if signs.is_empty() {
            all.push((start, chars[start..end].iter().collect()));
        }
    }
    Some(all)
}

/// True when `source` is an equation of a curve rather than a function: it has an `=` and the
/// left side is not a plain `y` or `f(x)` heading.
pub fn is_curve_equation(source: &str) -> bool {
    let Some((left, _)) = split_equation(source) else {
        return false;
    };
    let head: String = left.chars().filter(|c| !c.is_whitespace()).collect();
    if head.is_empty() {
        return false;
    }
    let definition = head == "y"
        || (head.ends_with("(x)") && {
            let name = &head[..head.len() - 3];
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '\'')
                && !is_reserved(name)
        });
    !definition
}

/// The name a formula gives itself, as in `f(x) = x^2`, if a formula can call it by that.
pub(crate) fn defined_name(source: &str) -> Option<String> {
    let (head, _) = source.split_once('=')?;
    let head: String = head.chars().filter(|c| !c.is_whitespace()).collect();
    let name = head.strip_suffix("(x)")?;
    let mut chars = name.chars();
    let word = chars.next().is_some_and(char::is_alphabetic) && chars.all(is_word_char);
    let taken = matches!(name, "x" | "y" | "if" | "If" | INTEGRAL) || is_reserved(name);
    (word && !taken && !is_curve_equation(source)).then(|| name.to_string())
}

/// `source` with the function `old` called `new` wherever it is called or integrated.
pub(crate) fn with_call(source: &str, old: &str, new: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // Whether the word before this place integrates, and its bracket has been opened.
    let (mut integral, mut first) = (false, false);
    while i < chars.len() {
        let len = chars[i..].iter().take_while(|c| is_word_char(**c)).count();
        if len == 0 {
            first = integral && matches!(chars[i], '(' | '[') || first && chars[i].is_whitespace();
            integral = integral && chars[i].is_whitespace();
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let word: String = chars[i..i + len].iter().collect();
        i += len;
        let next = (chars[i..].iter()).find(|c| primes(**c) == 0 && !c.is_whitespace());
        let calls = matches!(next, Some('(' | '['));
        let called = word == old && (calls || first && matches!(next, Some(',' | ';')));
        out += if called { new } else { &word };
        (integral, first) = (word == INTEGRAL, false);
    }
    out
}

fn unknown(name: &str) -> String {
    format!("unknown name '{name}'")
}

/// The word that integrates. It gives way to a slider or a function of the document that has its name.
pub(crate) const INTEGRAL: &str = "integral";
const INTEGRAL_SIGNATURE: &str = "integral(f, a, b)";
const INTEGRAL_DOC: &str =
    "integral of a function f, or of a formula in x, from a to b; negative below the axis";

/// How many times a mark after the name of a function derives it, as phones and books write it.
pub(crate) fn primes(mark: char) -> usize {
    match mark {
        '\'' | '’' | '′' => 1,
        '"' | '”' | '″' => 2,
        _ => 0,
    }
}

/// Splits off an `f(x) =` / `y =` prefix; returns the body and how many characters were dropped.
fn strip_definition(source: &str) -> (String, usize) {
    let chars: Vec<char> = source.chars().collect();
    let Some(eq) = chars.iter().position(|c| *c == '=') else {
        return (source.to_string(), 0);
    };
    let head: String = chars[..eq].iter().filter(|c| !c.is_whitespace()).collect();
    let before = eq.checked_sub(1).map(|i| chars[i]);
    let after = chars.get(eq + 1).copied();
    let is_definition = !head.is_empty()
        && head
            .chars()
            .all(|c| c.is_alphanumeric() || "()_'".contains(c))
        && after != Some('=')
        && !matches!(before, Some('<' | '>' | '!' | '='));
    if is_definition {
        (chars[eq + 1..].iter().collect(), eq + 1)
    } else {
        (source.to_string(), 0)
    }
}

fn pow(base: f64, exponent: f64) -> f64 {
    // Odd roots of negatives are real: (-8)^(1/3) = -2.
    if base < 0.0 && exponent != 0.0 && exponent.fract() != 0.0 {
        let inv = 1.0 / exponent;
        if inv.fract() == 0.0 && inv % 2.0 != 0.0 {
            return -(-base).powf(exponent);
        }
    }
    base.powf(exponent)
}

/// A suggestion for completion.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub name: String,
    /// `function`, `constant`, `parameter` or `variable`.
    pub kind: &'static str,
    pub signature: String,
    pub doc: String,
    /// Text to insert (functions end with `(`).
    pub insert: String,
}

/// Completions for the identifier the user is typing (`prefix` may be empty for everything).
/// Names starting with the text come first, then names or descriptions that merely contain it.
pub fn suggest(prefix: &str, scope: &Scope, limit: usize) -> Vec<Suggestion> {
    let p = prefix.to_lowercase();
    let item =
        |name: &str, kind: &'static str, signature: String, doc: &str, insert: String| Suggestion {
            name: name.into(),
            kind,
            signature,
            doc: doc.into(),
            insert,
        };
    let mut all = vec![item(
        "x",
        "variable",
        "x".into(),
        "the horizontal coordinate",
        "x".into(),
    )];
    for f in FUNCTIONS {
        all.push(item(
            f.name,
            "function",
            f.signature.into(),
            f.doc,
            format!("{}(", f.name),
        ));
    }
    all.push(item(
        "if",
        "function",
        "if(condition, then, else)".into(),
        "piecewise definition; chain pairs for more cases",
        "if(".into(),
    ));
    all.push(item(
        INTEGRAL,
        "function",
        INTEGRAL_SIGNATURE.into(),
        INTEGRAL_DOC,
        format!("{INTEGRAL}("),
    ));
    for (name, value, doc) in CONSTANTS {
        all.push(item(
            name,
            "constant",
            format!("{name} = {value:.6}"),
            doc,
            (*name).into(),
        ));
    }
    for name in &scope.params {
        all.push(item(
            name,
            "parameter",
            name.clone(),
            "slider value",
            name.clone(),
        ));
    }
    for name in &scope.functions {
        all.push(item(
            name,
            "function",
            format!("{name}(x)"),
            "function from this document",
            format!("{name}("),
        ));
    }
    let mut ranked: Vec<(usize, Suggestion)> = all
        .into_iter()
        .filter_map(|s| {
            let n = s.name.to_lowercase();
            let rank = if p.is_empty() || n.starts_with(&p) {
                0
            } else if n.contains(&p) || s.doc.to_lowercase().contains(&p) {
                1
            } else {
                return None;
            };
            Some((rank, s))
        })
        .collect();
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.name.len().cmp(&b.1.name.len()))
            .then(a.1.name.cmp(&b.1.name))
    });
    ranked.into_iter().take(limit).map(|(_, s)| s).collect()
}

/// Edit distance between two short words.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let current = row[j + 1];
            row[j + 1] = (previous + usize::from(ca != cb))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            previous = current;
        }
    }
    row[b.len()]
}

fn closest_name(word: &str, scope: &Scope) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    let names = FUNCTIONS
        .iter()
        .flat_map(|f| std::iter::once(f.name).chain(f.aliases.iter().copied()))
        .map(str::to_string)
        .chain(scope.params.iter().cloned())
        .chain(scope.functions.iter().cloned());
    for name in names {
        let d = distance(&word.to_lowercase(), &name.to_lowercase());
        if d <= 2 && d < word.chars().count() && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, name));
        }
    }
    best.map(|b| b.1)
}

struct Parser<'s> {
    chars: Vec<char>,
    at: usize,
    depth: usize,
    scope: &'s Scope,
    /// Characters removed from the front (an `f(x) =` prefix), to report positions in the original text.
    offset: usize,
}

impl Parser<'_> {
    fn error(&self, message: &str) -> ExprError {
        ExprError {
            message: message.into(),
            position: self.offset + self.at,
            suggestion: None,
        }
    }

    fn error_at(&self, message: String, start: usize) -> ExprError {
        ExprError {
            message,
            position: self.offset + start,
            suggestion: None,
        }
    }

    fn skip_space(&mut self) {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_space();
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, text: &str) -> bool {
        self.skip_space();
        let wanted: Vec<char> = text.chars().collect();
        if self.chars[self.at..].starts_with(&wanted) {
            self.at += wanted.len();
            true
        } else {
            false
        }
    }

    fn enter(&mut self) -> Result<(), ExprError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error("too deeply nested"));
        }
        Ok(())
    }

    fn or(&mut self) -> Result<Expr, ExprError> {
        self.enter()?;
        let mut left = self.and()?;
        while self.eat("||") || self.eat("∨") {
            left = Expr::Binary(Op::Or, Box::new(left), Box::new(self.and()?));
        }
        self.depth -= 1;
        Ok(left)
    }

    fn and(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.comparison()?;
        while self.eat("&&") || self.eat("∧") {
            left = Expr::Binary(Op::And, Box::new(left), Box::new(self.comparison()?));
        }
        Ok(left)
    }

    /// `a < b <= c` means `a < b && b <= c`.
    fn comparison(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.sum()?;
        let mut result: Option<Expr> = None;
        loop {
            let op = if self.eat("<=") || self.eat("≤") {
                Op::Le
            } else if self.eat(">=") || self.eat("≥") {
                Op::Ge
            } else if self.eat("==") {
                Op::Eq
            } else if self.eat("!=") || self.eat("≠") {
                Op::Ne
            } else if self.eat("<") {
                Op::Lt
            } else if self.eat(">") {
                Op::Gt
            } else {
                break;
            };
            let right = self.sum()?;
            let link = Expr::Binary(op, Box::new(left.clone()), Box::new(right.clone()));
            result = Some(match result {
                None => link,
                Some(previous) => Expr::Binary(Op::And, Box::new(previous), Box::new(link)),
            });
            left = right;
        }
        Ok(result.unwrap_or(left))
    }

    fn sum(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.product()?;
        loop {
            let op = if self.eat("+") {
                Op::Add
            } else if self.eat("-") || self.eat("−") {
                Op::Sub
            } else {
                return Ok(left);
            };
            left = Expr::Binary(op, Box::new(left), Box::new(self.product()?));
        }
    }

    /// Implicit multiplication: `2x`, `3(x)`, `(a)(b)`, `x sin(x)`, `2pi`.
    fn starts_operand(&mut self) -> bool {
        self.peek()
            .is_some_and(|c| is_word_char(c) || c == '(' || c == '.')
    }

    fn product(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.unary()?;
        loop {
            let op = if self.eat("*") || self.eat("·") || self.eat("×") {
                Op::Mul
            } else if self.eat("/") || self.eat("÷") {
                Op::Div
            } else if self.starts_operand() {
                Op::Mul
            } else {
                return Ok(left);
            };
            left = Expr::Binary(op, Box::new(left), Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> Result<Expr, ExprError> {
        self.enter()?;
        let result = if self.eat("-") || self.eat("−") {
            Expr::Neg(Box::new(self.unary()?))
        } else if self.eat("+") {
            self.unary()?
        } else if self.peek() == Some('!') && self.chars.get(self.at + 1) != Some(&'=') {
            self.at += 1;
            Expr::Not(Box::new(self.unary()?))
        } else {
            self.power()?
        };
        self.depth -= 1;
        Ok(result)
    }

    fn power(&mut self) -> Result<Expr, ExprError> {
        let base = self.postfix()?;
        if self.eat("^") {
            // Right-associative, and the exponent may carry a sign: 2^-3.
            let exponent = self.unary()?;
            return Ok(Expr::Binary(Op::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    /// Factorial, degrees and superscript digits.
    fn postfix(&mut self) -> Result<Expr, ExprError> {
        let mut atom = self.atom()?;
        loop {
            match self.chars.get(self.at).copied() {
                Some('!') if self.chars.get(self.at + 1) != Some(&'=') => {
                    self.at += 1;
                    atom = Expr::Call(
                        "gamma",
                        vec![Expr::Binary(
                            Op::Add,
                            Box::new(atom),
                            Box::new(Expr::Number(1.0)),
                        )],
                    );
                }
                Some('°') => {
                    self.at += 1;
                    atom = Expr::Binary(
                        Op::Mul,
                        Box::new(atom),
                        Box::new(Expr::Number(std::f64::consts::PI / 180.0)),
                    );
                }
                Some(c @ ('²' | '³')) => {
                    self.at += 1;
                    let exponent = if c == '²' { 2.0 } else { 3.0 };
                    atom = Expr::Binary(Op::Pow, Box::new(atom), Box::new(Expr::Number(exponent)));
                }
                _ => return Ok(atom),
            }
        }
    }

    fn arguments(&mut self, close: char) -> Result<Vec<Expr>, ExprError> {
        let mut args = Vec::new();
        if self.peek() == Some(close) {
            self.at += 1;
            return Ok(args);
        }
        loop {
            args.push(self.or()?);
            if self.eat(",") || self.eat(";") {
                continue;
            }
            if self.peek() == Some(close) {
                self.at += 1;
                return Ok(args);
            }
            return Err(self.error(&format!("expected ',' or '{close}'")));
        }
    }

    fn atom(&mut self) -> Result<Expr, ExprError> {
        self.enter()?;
        let result = self.atom_inner();
        self.depth -= 1;
        result
    }

    fn atom_inner(&mut self) -> Result<Expr, ExprError> {
        let Some(c) = self.peek() else {
            return Err(self.error("the formula ends too early; something is missing"));
        };
        if c == '(' {
            self.at += 1;
            let inner = self.or()?;
            if !self.eat(")") {
                return Err(self.error("missing ')'"));
            }
            return Ok(inner);
        }
        if c == '|' {
            self.at += 1;
            let inner = self.sum()?;
            if !self.eat("|") {
                return Err(self.error("missing closing '|'"));
            }
            return Ok(Expr::Call("abs", vec![inner]));
        }
        if c.is_ascii_digit() || c == '.' {
            return self.number();
        }
        if c == 'π' || c == 'ℯ' {
            self.at += 1;
            return Ok(Expr::Number(
                lookup_const(&c.to_string()).unwrap_or(f64::NAN),
            ));
        }
        if c.is_alphabetic() || c == '_' {
            return self.word();
        }
        Err(self.error(&format!("unexpected '{c}'")))
    }

    fn number(&mut self) -> Result<Expr, ExprError> {
        let start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|c| c.is_ascii_digit() || *c == '.')
        {
            self.at += 1;
        }
        // Scientific notation: 1e-3, 2E5 (only when digits follow, so `2e` stays 2·e).
        if matches!(self.chars.get(self.at), Some('e' | 'E')) {
            let mut look = self.at + 1;
            if matches!(self.chars.get(look), Some('+' | '-')) {
                look += 1;
            }
            if self.chars.get(look).is_some_and(char::is_ascii_digit) {
                self.at = look;
                while self.chars.get(self.at).is_some_and(char::is_ascii_digit) {
                    self.at += 1;
                }
            }
        }
        let text: String = self.chars[start..self.at].iter().collect();
        text.parse::<f64>()
            .map(Expr::Number)
            .map_err(|_| self.error_at(format!("'{text}' is not a number"), start))
    }

    fn bracket(&mut self) -> char {
        if self.eat("(") {
            ')'
        } else {
            self.at += 1;
            ']'
        }
    }

    fn word(&mut self) -> Result<Expr, ExprError> {
        let start = self.at;
        while self.chars.get(self.at).is_some_and(|c| is_word_char(*c)) {
            self.at += 1;
        }
        let name: String = self.chars[start..self.at].iter().collect();
        let order = self.marks();
        let followed_by_bracket = matches!(self.peek(), Some('(' | '['));
        if order > 0 {
            return self.derived(name, order, followed_by_bracket, start);
        }
        if name == "if" || name == "If" {
            if !followed_by_bracket {
                return Err(self.error("write if(condition, then, else)"));
            }
            let close = self.bracket();
            let args = self.arguments(close)?;
            return self.build_if(args, start);
        }
        if followed_by_bracket {
            if let Some(f) = lookup_func(&name) {
                let close = self.bracket();
                let args = self.arguments(close)?;
                if args.len() < f.min_args || args.len() > f.max_args {
                    return Err(
                        self.error_at(format!("{} takes {}", f.signature, arity_text(f)), start)
                    );
                }
                return Ok(Expr::Call(f.name, args));
            }
            if self.scope.functions.contains(&name) {
                let close = self.bracket();
                let mut args = self.arguments(close)?;
                if args.len() != 1 {
                    return Err(self.error_at(format!("{name}(x) takes one argument"), start));
                }
                return Ok(Expr::User(name, Box::new(args.remove(0))));
            }
            if name == INTEGRAL && !self.scope.params.contains(&name) {
                return self.integral(start);
            }
            // `a(x+1)` with `a` a parameter is multiplication; handled below.
        }
        if name == "x" {
            return Ok(Expr::X);
        }
        if name == "y" && self.scope.allow_y {
            return Ok(Expr::Y);
        }
        if self.scope.params.contains(&name) {
            return Ok(Expr::Var(name));
        }
        if let Some(value) = lookup_const(&name) {
            return Ok(Expr::Number(value));
        }
        if let Some(f) = lookup_func(&name) {
            // A function name without brackets: `sin x`.
            if f.max_args == 1 {
                let argument = self.power()?;
                return Ok(Expr::Call(f.name, vec![argument]));
            }
            return Err(self.error_at(format!("{} needs brackets: {}", f.name, f.signature), start));
        }
        // `ax`, `2pi` written together: split into known single names.
        if let Some(parts) = self.split_known(&name) {
            let mut iter = parts.into_iter();
            let mut expr = iter.next().expect("at least two parts");
            for part in iter {
                expr = Expr::Binary(Op::Mul, Box::new(expr), Box::new(part));
            }
            return Ok(expr);
        }
        Err(self.unknown(&name, start))
    }

    fn unknown(&self, name: &str, start: usize) -> ExprError {
        ExprError {
            message: unknown(name),
            position: self.offset + start,
            suggestion: closest_name(name, self.scope),
        }
    }

    /// Reads the marks after the name of a function: how many times it is derived.
    fn marks(&mut self) -> usize {
        let mut order = 0;
        while let Some(n) = self.chars.get(self.at).map(|c| primes(*c)) {
            if n == 0 {
                break;
            }
            self.at += 1;
            order += n;
        }
        order
    }

    /// `f'(x)`, from its bracket on.
    fn derived(
        &mut self,
        name: String,
        order: usize,
        bracket: bool,
        start: usize,
    ) -> Result<Expr, ExprError> {
        if !self.scope.functions.contains(&name) {
            return Err(if is_reserved(&name) {
                let message = format!("write f(x) = {name}(x) first, and then f'(x)");
                self.error_at(message, start)
            } else {
                self.unknown(&name, start)
            });
        }
        if order > MOST_DERIVATIVES {
            let message = format!("at most {MOST_DERIVATIVES} derivatives can be taken");
            return Err(self.error_at(message, start));
        }
        if !bracket {
            return Err(self.error_at(format!("write {name}'(x)"), start));
        }
        let close = self.bracket();
        let mut args = self.arguments(close)?;
        if args.len() != 1 {
            return Err(self.error_at(format!("{name}'(x) takes one argument"), start));
        }
        Ok(Expr::Derived(name, order, Box::new(args.remove(0))))
    }

    /// `integral(f, a, b)`, from its bracket on. The first part is the name of a function or a formula in `x`.
    fn integral(&mut self, start: usize) -> Result<Expr, ExprError> {
        let close = self.bracket();
        self.skip_space();
        let from = self.at;
        let len = self.chars[from..]
            .iter()
            .take_while(|c| is_word_char(**c))
            .count();
        let name: String = self.chars[from..from + len].iter().collect();
        self.at += len;
        let order = self.marks();
        let alone = matches!(self.peek(), Some(',' | ';'));
        let x = || Box::new(Expr::X);
        let whole = match lookup_func(&name) {
            _ if !alone => None,
            _ if self.scope.functions.contains(&name) && order == 0 => Some(Expr::User(name, x())),
            _ if self.scope.functions.contains(&name) && order <= MOST_DERIVATIVES => {
                Some(Expr::Derived(name, order, x()))
            }
            Some(f) if order == 0 && f.min_args == 1 => Some(Expr::Call(f.name, vec![Expr::X])),
            _ => None,
        };
        let mut args = match whole {
            Some(of) => {
                self.at += 1;
                let mut args = vec![of];
                args.extend(self.arguments(close)?);
                args
            }
            None => {
                self.at = from;
                self.arguments(close)?
            }
        };
        let wrong = format!("{INTEGRAL_SIGNATURE} takes a function and the two ends");
        let (Some(to), Some(low), Some(of), true) =
            (args.pop(), args.pop(), args.pop(), args.is_empty())
        else {
            return Err(self.error_at(wrong, start));
        };
        Ok(Expr::Integral(Box::new([of, low, to])))
    }

    fn split_known(&self, name: &str) -> Option<Vec<Expr>> {
        let chars: Vec<char> = name.chars().collect();
        let mut at = 0;
        let mut parts = Vec::new();
        while at < chars.len() {
            let mut found = None;
            for end in (at + 1..=chars.len()).rev() {
                let word: String = chars[at..end].iter().collect();
                let part = if word == "x" {
                    Some(Expr::X)
                } else if word == "y" && self.scope.allow_y {
                    Some(Expr::Y)
                } else if self.scope.params.contains(&word) {
                    Some(Expr::Var(word.clone()))
                } else {
                    lookup_const(&word).map(Expr::Number)
                };
                if let Some(part) = part {
                    found = Some((end, part));
                    break;
                }
            }
            let (end, part) = found?;
            parts.push(part);
            at = end;
        }
        (parts.len() > 1).then_some(parts)
    }

    fn build_if(&self, mut args: Vec<Expr>, start: usize) -> Result<Expr, ExprError> {
        if args.len() < 2 {
            return Err(self.error_at(
                "if(condition, then, else) needs at least a condition and a value".into(),
                start,
            ));
        }
        let fallback = (args.len() % 2 == 1).then(|| Box::new(args.pop().expect("odd length")));
        let mut branches = Vec::new();
        let mut iter = args.into_iter();
        while let (Some(condition), Some(value)) = (iter.next(), iter.next()) {
            branches.push((condition, value));
        }
        Ok(Expr::If(branches, fallback))
    }
}

/// Letters, ASCII digits and `_`; superscript digits are exponents, not part of a name.
fn is_word_char(c: char) -> bool {
    c.is_alphabetic() || c.is_ascii_digit() || c == '_'
}

fn arity_text(f: &FuncInfo) -> String {
    if f.min_args == f.max_args {
        format!(
            "{} argument{}",
            f.min_args,
            if f.min_args == 1 { "" } else { "s" }
        )
    } else {
        format!("{} to {} arguments", f.min_args, f.max_args)
    }
}

/// One entry of the built-in function reference.
#[derive(Debug, Clone, Serialize)]
pub struct DocEntry {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub signature: &'static str,
    pub doc: &'static str,
}

/// Everything the formula language offers, for the in-app reference: functions with their other
/// names, and constants.
#[derive(Debug, Clone, Serialize)]
pub struct Reference {
    pub functions: Vec<DocEntry>,
    pub constants: Vec<(&'static str, String, &'static str)>,
}

pub fn reference() -> Reference {
    Reference {
        functions: FUNCTIONS
            .iter()
            .map(|f| DocEntry {
                name: f.name,
                aliases: f.aliases,
                signature: f.signature,
                doc: f.doc,
            })
            .chain([DocEntry {
                name: INTEGRAL,
                aliases: &[],
                signature: INTEGRAL_SIGNATURE,
                doc: INTEGRAL_DOC,
            }])
            .collect(),
        constants: CONSTANTS
            .iter()
            .map(|(name, value, doc)| (*name, format!("{value}"), *doc))
            .collect(),
    }
}

/// Checks a formula without keeping the result; the error carries a position and a suggestion.
pub fn check(source: &str, scope: &Scope) -> Result<(), ExprError> {
    if let Some(parts) = inequalities(source) {
        return parts.iter().try_for_each(|(start, part)| {
            Expr::parse_relation(part, scope)
                .map(|_| ())
                .map_err(|e| ExprError {
                    position: e.position + start,
                    ..e
                })
        });
    }
    if is_curve_equation(source) {
        return Expr::parse_equation(source, scope).map(|_| ());
    }
    Expr::parse_in(source, scope).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(source: &str, x: f64) -> f64 {
        Expr::parse(source).unwrap().eval(x)
    }

    fn with(source: &str, scope: &Scope, params: &[(&str, f64)], x: f64) -> f64 {
        let e = Expr::parse_in(source, scope).unwrap();
        let env = Env {
            params: params.iter().copied().collect(),
            functions: HashMap::new(),
            ..Env::default()
        };
        e.eval_in(x, &env)
    }

    #[test]
    fn evaluates_precedence_powers_and_implicit_multiplication() {
        assert_eq!(at("1 + 2 * 3", 0.0), 7.0);
        assert_eq!(at("-x^2", 3.0), -9.0);
        assert_eq!(at("2^3^2", 0.0), 512.0);
        assert_eq!(at("2x + 3(x + 1)", 2.0), 13.0);
        assert!((at("sin(pi/2) + cos(0)", 0.0) - 2.0).abs() < 1e-12);
        assert_eq!(at("2^-1", 0.0), 0.5);
        assert!((at("2pi", 0.0) - std::f64::consts::TAU).abs() < 1e-12);
        assert_eq!(at("x²+x³", 2.0), 12.0);
        assert!((at("30°", 0.0) - std::f64::consts::PI / 6.0).abs() < 1e-12);
        assert_eq!(at("5!", 0.0).round(), 120.0);
        assert_eq!(at("|x - 3|", 1.0), 2.0);
        assert_eq!(at("1.5e2 + 2e-1", 0.0), 150.2);
    }

    #[test]
    fn geogebra_functions_and_aliases() {
        assert!(
            (at("log(e)", 0.0) - 1.0).abs() < 1e-12,
            "log is natural, as in GeoGebra"
        );
        assert!((at("log(2, 8)", 0.0) - 3.0).abs() < 1e-12);
        assert_eq!(at("lg(1000)", 0.0).round(), 3.0);
        assert_eq!(at("ld(8)", 0.0).round(), 3.0);
        assert_eq!(at("nroot(-8, 3)", 0.0).round(), -2.0);
        assert_eq!(at("(-8)^(1/3)", 0.0).round(), -2.0);
        assert_eq!(at("max(1, 5, 3) - min(4, 2)", 0.0), 3.0);
        assert_eq!(at("mod(-1, 5)", 0.0), 4.0);
        assert_eq!(at("sgn(-4) + sign(2)", 0.0), 0.0);
        assert_eq!(at("gcd(12, 18) + lcm(4, 6)", 0.0), 18.0);
        assert!((at("gamma(5)", 0.0) - 24.0).abs() < 1e-9);
        assert!((at("erf(1)", 0.0) - 0.842_700_79).abs() < 1e-6);
        assert!((at("sec(0) + cot(pi/4)", 0.0) - 2.0).abs() < 1e-12);
        assert!((at("atan2(1, 1)", 0.0) - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
        assert_eq!(at("round(2.5) + floor(-0.5) + ceil(0.2)", 0.0), 3.0);
        assert_eq!(at("nCr(5, 2)", 0.0), 10.0);
        assert!((at("sin x", std::f64::consts::FRAC_PI_2) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn piecewise_comparisons_and_chains() {
        assert_eq!(at("if(x < 0, -x, x)", -3.0), 3.0);
        assert_eq!(at("if(x < 0, 1, x < 1, 2, 3)", 0.5), 2.0);
        assert_eq!(at("if(x < 0, 1, x < 1, 2, 3)", 5.0), 3.0);
        assert!(at("if(x > 0, 1)", -1.0).is_nan());
        assert_eq!(at("If[x ≥ 0, x]", 2.0), 2.0);
        assert_eq!(at("if(0 ≤ x < 1, 1, 0)", 0.5), 1.0);
        assert_eq!(at("if(0 ≤ x < 1, 1, 0)", 1.0), 0.0);
        assert_eq!(at("if(x > 0 && x < 2 || x == 10, 1, 0)", 10.0), 1.0);
        assert_eq!(at("if(!(x > 0), 1, 0)", -1.0), 1.0);
        assert_eq!(at("if(x != 1, 1, 0)", 1.0), 0.0);
    }

    #[test]
    fn parameters_user_functions_and_definitions() {
        let scope = Scope {
            params: vec!["a".into(), "sigma".into()],
            functions: vec!["g".into()],
            ..Scope::default()
        };
        assert_eq!(with("a x + 1", &scope, &[("a", 3.0)], 2.0), 7.0);
        assert_eq!(with("ax", &scope, &[("a", 3.0)], 2.0), 6.0);
        assert_eq!(with("a(x+1)", &scope, &[("a", 3.0)], 1.0), 6.0);
        assert_eq!(with("f(x) = a x", &scope, &[("a", 2.0)], 4.0), 8.0);
        assert_eq!(with("y = x + 1", &scope, &[], 1.0), 2.0);
        let bell = "1 / (sigma sqrt(2π)) e^(-x²/(2 sigma²))";
        assert!((with(bell, &scope, &[("sigma", 1.0)], 0.0) - 0.398_942_28).abs() < 1e-7);
        let body = Expr::parse("x + 10").unwrap();
        let e = Expr::parse_in("g(x) * 2", &scope).unwrap();
        let env = Env {
            params: HashMap::new(),
            functions: HashMap::from([("g", &body)]),
            ..Env::default()
        };
        assert_eq!(e.eval_in(1.0, &env), 22.0);
    }

    #[test]
    fn errors_have_positions_and_suggestions() {
        let scope = Scope {
            params: vec!["radius".into()],
            functions: vec![],
            ..Scope::default()
        };
        let e = Expr::parse_in("2 + sinn(x)", &scope).unwrap_err();
        assert_eq!(e.position, 4);
        assert!(e.message.contains("sinn"));
        let e = Expr::parse_in("sqrt(x) + radis", &scope).unwrap_err();
        assert_eq!(e.suggestion.as_deref(), Some("radius"));
        assert_eq!(
            Expr::parse_in("(x + 1", &scope).unwrap_err().message,
            "missing ')'"
        );
        assert!(Expr::parse_in("sin(", &scope).is_err());
        assert!(Expr::parse_in("max(1)", &scope)
            .unwrap_err()
            .message
            .contains("max(a, b"));
        assert!(Expr::parse_in("", &scope).is_err());
        assert!(check("x +", &scope).is_err());
        assert!(check("x + 1", &scope).is_ok());
    }

    #[test]
    fn suggestions_complete_names_and_describe_them() {
        let scope = Scope {
            params: vec!["slider".into()],
            functions: vec!["gauss".into()],
            ..Scope::default()
        };
        let s = suggest("si", &scope, 10);
        assert_eq!(s[0].name, "sin", "{s:?}");
        assert!(s.iter().any(|x| x.name == "sinh"));
        let g = suggest("ga", &scope, 5);
        assert!(
            g.iter().any(|x| x.name == "gamma")
                && g.iter().any(|x| x.name == "gauss" && x.insert == "gauss(")
        );
        assert_eq!(suggest("slid", &scope, 5)[0].kind, "parameter");
        assert!(suggest("", &scope, 200).len() > 40);
        assert!(suggest("zzzz", &scope, 5).is_empty());
        assert!(
            suggest("root", &scope, 5).iter().any(|x| x.name == "nroot"),
            "doc text is searched too"
        );
    }

    #[test]
    fn undefined_values_are_nan_not_panics() {
        assert!(at("1/x", 0.0).is_infinite());
        assert!(at("sqrt(x)", -1.0).is_nan());
        assert!(at("ln(x)", -1.0).is_nan());
        assert!(at("0/0", 0.0).is_nan());
    }

    #[test]
    fn rejects_hostile_input() {
        assert!(Expr::parse(&"(".repeat(200)).is_err());
        assert!(Expr::parse(&"-".repeat(2000)).is_err());
        assert!(Expr::parse(&"x+".repeat(400)).is_err());
        assert!(Expr::parse("x $ 2").is_err());
        assert!(
            Expr::parse("random()").is_err(),
            "random values are not reproducible"
        );
    }

    #[test]
    fn equations_are_told_from_function_definitions() {
        for equation in ["x^2+y^2=1", "x = 2", "y^2 = x", "sin(x) = y^2", "x*y=1"] {
            assert!(is_curve_equation(equation), "{equation}");
        }
        for function in ["y = x^2", "f(x) = sin(x)", "sin(x)", "x^2", "x <= 2"] {
            assert!(!is_curve_equation(function), "{function}");
        }
    }

    #[test]
    fn an_equation_is_left_minus_right_in_x_and_y() {
        let e = Expr::parse_equation("x^2 + y^2 = 1", &Scope::default()).unwrap();
        let at = |x: f64, y: f64| {
            e.eval_in(
                x,
                &Env {
                    y,
                    ..Env::default()
                },
            )
        };
        assert_eq!(at(1.0, 0.0), 0.0);
        assert_eq!(at(0.0, 2.0), 3.0);
        assert!(Expr::parse_equation("x^2 + y^2", &Scope::default()).is_err());
        assert!(Expr::parse_equation("x = ", &Scope::default()).is_err());
        // `y` is not a variable of an ordinary function.
        assert!(Expr::parse("x + y").is_err());
    }

    #[test]
    fn the_reference_lists_every_function() {
        let r = reference();
        assert_eq!(r.functions.len(), FUNCTIONS.len() + 1, "and the integral");
        assert!(r.functions.iter().any(|f| f.name == "sin"));
        assert!(r.constants.iter().any(|c| c.0 == "pi"));
    }

    #[test]
    fn the_added_functions_give_known_values() {
        let near = |source: &str, want: f64| {
            let got = at(source, 0.5);
            assert!(
                (got - want).abs() < 1e-6 * want.abs().max(1.0),
                "{source} = {got}, want {want}"
            );
        };
        near("sinc(0)", 1.0);
        near("sind(30)", 0.5);
        near("round(2.71828, 2)", 2.72);
        near("round(2.5)", 3.0);
        near("clamp(5, 0, 3)", 3.0);
        near("lerp(10, 20, 0.25)", 12.5);
        near("lgamma(5)", 24f64.ln());
        near("lambertW(0)", 0.0);
        near("lambertW(e)", 1.0);
        near("lambertW(-1/e)", -1.0);
        near("nPr(5, 2)", 20.0);
        near("fib(10)", 55.0);
        near("isPrime(97)", 1.0);
        near("isPrime(91)", 0.0);
        near("totient(36)", 12.0);
        near("sumDigits(12345)", 15.0);
        near("mean(1, 2, 6)", 3.0);
        near("median(9, 1, 5, 3)", 4.0);
        near("stdev(2, 4, 4, 4, 5, 5, 7, 9)", 2.0);
        near("normalCDF(0)", 0.5);
        near("normalPDF(0)", 0.398_942_28);
        near("binomialPMF(4, 2, 0.5)", 0.375);
        near("poissonPMF(0, 2)", (-2f64).exp());
        near("quotient(7, 2)", 3.0);
        near("heaviside(-1)", 0.0);
        near("triangle(1)", 1.0);
        near("distance(0, 0, 3, 4)", 5.0);
        near("log2(8) + log10(1000)", 6.0);
        assert!(at("lambertW(-1)", 0.0).is_nan());
    }

    #[test]
    fn every_function_name_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for f in FUNCTIONS {
            for name in std::iter::once(&f.name).chain(f.aliases) {
                assert!(seen.insert(*name), "duplicate function name {name}");
            }
        }
    }
}

#[cfg(test)]
mod program_tests {
    use super::*;

    /// A compiled program must agree with the tree walk, NaN for NaN, at every point.
    #[test]
    fn compiled_matches_tree_walk() {
        let scope = Scope {
            params: vec!["a".into(), "b".into()],
            functions: vec!["f".into(), "g".into()],
            allow_y: true,
        };
        let f = Expr::parse_in("x^2 + a", &scope).unwrap();
        let g = Expr::parse_in("f(x) * 2 - f(x + 1)", &scope).unwrap();
        let mut env = Env::default();
        env.params.insert("a", 1.5);
        env.params.insert("b", -2.0);
        env.functions.insert("f", &f);
        env.functions.insert("g", &g);
        let sources = [
            "sin(x) / x",
            "a*x + b",
            "g(x) + f(g(x))",
            "f(f(f(x)))",
            "if(x < 0, -x, x^2)",
            "sqrt(x) + ln(x)",
            "(-8)^(1/3) + x",
            "max(x, a, b) - min(x, 2)",
            "x != 1 && x >= -2 || !(x > 3)",
            "x^2 - x^3 + x^-1 + 2^x + x^0 + (x - 1)^8",
            "tan(x) + 1/(x - 1)",
            "x * y - f(y) + max(x, y, 1)",
            "!(x < y) + (x >= y && x != 0) + (x == y || y > 1)",
            "unknown_free + 1",
        ];
        let mut scratch = Scratch::default();
        for source in sources {
            let Ok(e) = Expr::parse_in(source, &scope) else {
                continue;
            };
            let program = e.compile(&env).expect("small enough");
            for i in -60..=60 {
                let x = i as f64 * 0.37;
                let (a, b) = (e.eval_in(x, &env), program.eval(x, 0.0, &mut scratch));
                // `x^n` uses powi, which may differ from powf in the last bit.
                let same = a == b
                    || (a.is_nan() && b.is_nan())
                    || (a - b).abs() <= 1e-12 * a.abs().max(1.0);
                assert!(same, "{source} at {x}: tree {a} vs compiled {b}");
            }
            // A whole row at once has the very same values.
            let xs: Vec<f64> = (-60..=60).map(|i| i as f64 * 0.37).collect();
            for y in [0.0, 0.37, -1.9] {
                let row = program.eval_row(&xs, y, &mut scratch);
                assert_eq!(row.len(), xs.len());
                for (x, value) in xs.iter().zip(row) {
                    let one = program.eval(*x, y, &mut scratch);
                    let same = one == value || one.is_nan() && value.is_nan();
                    assert!(same, "{source} at {x}, {y}: {one} alone, {value} in a row");
                }
            }
        }
    }

    #[test]
    fn compiled_equation_uses_y() {
        let scope = Scope::default();
        let e = Expr::parse_equation("x^2 + y^2 = 4", &scope).unwrap();
        let program = e.compile(&Env::default()).unwrap();
        let mut scratch = Scratch::default();
        assert_eq!(program.eval(2.0, 0.0, &mut scratch), 0.0);
        assert_eq!(program.eval(1.0, 1.0, &mut scratch), -2.0);
    }
}
